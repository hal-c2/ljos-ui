//! The file a bake writes and a scene reads its lightmaps from.
//!
//! Qt documents what its file holds (each model's lightmap, by key, and
//! the mesh it was laid out on) but not how; this is Ljós's own layout,
//! little endian throughout:
//!
//! ```text
//! b"LJOSLMAP"  u32 version  u32 entries
//! per entry:
//!   u32 key length, the key's UTF-8
//!   u32 vertices, per vertex 12 f32: position, normal, uv, uv1, lightmap uv
//!   u8 has uv1, u8 has colours, (colours: per vertex 4 f32)
//!   u32 indices, the u32 indices
//!   u32 width, u32 height, per texel 4 f32: linear red, green, blue and
//!   whether a surface covers it
//!   u32 parts, per part u32 sub-mesh, u32 first index, u32 indices
//! ```
//!
//! Version 1 had no parts.

use std::sync::Arc;

use crate::mesh::Mesh;

const MAGIC: &[u8; 8] = b"LJOSLMAP";
const VERSION: u32 = 2;

/// The lightmaps of one bake, each with the mesh laid out for it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lightmaps {
    pub entries: Vec<Entry>,
}

/// One model's lightmap.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The `BakedLightmap.key` it was baked for.
    pub key: Arc<str>,
    /// The model's mesh, in its own space, its vertices split where the
    /// layout cuts it, with [`Mesh::lightmap_uvs`].
    pub mesh: Mesh,
    pub width: u32,
    pub height: u32,
    /// Rows top first: linear light, and in the fourth channel 1 where a
    /// surface covers the texel.
    pub texels: Vec<[f32; 4]>,
    /// Where the model is drawn by its mesh's sub-meshes, each one's
    /// triangles in `mesh`; empty for a model drawn by one mesh.
    pub parts: Vec<Part>,
}

/// A sub-mesh's run of [`Entry::mesh`]'s indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    /// Which sub-mesh of the model's mesh it is.
    pub part: u32,
    /// Its first index in the entry's mesh.
    pub first: u32,
    /// How many indices it has, three a triangle.
    pub count: u32,
}

impl Lightmaps {
    pub fn get(&self, key: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| &*e.key == key)
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FileError {
    #[error("not a lightmap file")]
    NotLightmaps,
    #[error("lightmap file version {0}, which this build does not read")]
    Version(u32),
    #[error("the lightmap file ends early")]
    Short,
    #[error("the lightmap file's entry {0} does not add up")]
    Inconsistent(usize),
}

/// The bytes of `lightmaps`.
pub fn write(lightmaps: &Lightmaps) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    put_u32(&mut out, VERSION);
    put_u32(&mut out, lightmaps.entries.len() as u32);
    for e in &lightmaps.entries {
        put_u32(&mut out, e.key.len() as u32);
        out.extend_from_slice(e.key.as_bytes());
        let m = &e.mesh;
        put_u32(&mut out, m.positions.len() as u32);
        for v in 0..m.positions.len() {
            let floats = [
                m.positions[v].as_slice(),
                m.normals.get(v).map_or(&[0.0; 3], |n| n),
                m.uvs.get(v).map_or(&[0.0; 2], |u| u),
                m.uv1.get(v).map_or(&[0.0; 2], |u| u),
                m.lightmap_uvs.get(v).map_or(&[0.0; 2], |u| u),
            ];
            for f in floats.concat() {
                out.extend_from_slice(&f.to_le_bytes());
            }
        }
        out.push(u8::from(!m.uv1.is_empty()));
        out.push(u8::from(!m.colors.is_empty()));
        for c in &m.colors {
            for f in c {
                out.extend_from_slice(&f.to_le_bytes());
            }
        }
        put_u32(&mut out, m.indices.len() as u32);
        for i in &m.indices {
            put_u32(&mut out, *i);
        }
        put_u32(&mut out, e.width);
        put_u32(&mut out, e.height);
        for t in &e.texels {
            for f in t {
                out.extend_from_slice(&f.to_le_bytes());
            }
        }
        put_u32(&mut out, e.parts.len() as u32);
        for p in &e.parts {
            put_u32(&mut out, p.part);
            put_u32(&mut out, p.first);
            put_u32(&mut out, p.count);
        }
    }
    out
}

/// The lightmaps `bytes` hold.
pub fn read(bytes: &[u8]) -> Result<Lightmaps, FileError> {
    let mut r = Reader { bytes, at: 0 };
    if r.take(8)? != MAGIC {
        return Err(FileError::NotLightmaps);
    }
    let version = r.u32()?;
    if !(1..=VERSION).contains(&version) {
        return Err(FileError::Version(version));
    }
    let count = r.u32()? as usize;
    let mut entries = Vec::new();
    for n in 0..count {
        let len = r.u32()? as usize;
        let key = std::str::from_utf8(r.take(len)?).map_err(|_| FileError::Inconsistent(n))?;
        let vertices = r.u32()? as usize;
        let mut mesh = Mesh::default();
        let mut uv1 = Vec::new();
        for _ in 0..vertices {
            let f = r.floats::<12>()?;
            mesh.positions.push([f[0], f[1], f[2]]);
            mesh.normals.push([f[3], f[4], f[5]]);
            mesh.uvs.push([f[6], f[7]]);
            uv1.push([f[8], f[9]]);
            mesh.lightmap_uvs.push([f[10], f[11]]);
        }
        let has_uv1 = r.take(1)?[0] != 0;
        let has_colors = r.take(1)?[0] != 0;
        if has_uv1 {
            mesh.uv1 = uv1;
        }
        if has_colors {
            for _ in 0..vertices {
                mesh.colors.push(r.floats::<4>()?);
            }
        }
        let indices = r.u32()? as usize;
        for _ in 0..indices {
            let i = r.u32()?;
            if i as usize >= vertices {
                return Err(FileError::Inconsistent(n));
            }
            mesh.indices.push(i);
        }
        let width = r.u32()?;
        let height = r.u32()?;
        // A map of no texels could not be drawn from, yet would take the
        // live lights it was baked from away.
        if width == 0 || height == 0 {
            return Err(FileError::Inconsistent(n));
        }
        // Sizes come off the wire: a product too big to count is a file
        // too short to hold it.
        let texel_count = (width as usize)
            .checked_mul(height as usize)
            .filter(|n| n.checked_mul(16).is_some_and(|b| b <= r.bytes.len() - r.at))
            .ok_or(FileError::Short)?;
        let mut texels = Vec::with_capacity(texel_count);
        for _ in 0..texel_count {
            texels.push(r.floats::<4>()?);
        }
        let mut parts = Vec::new();
        if version >= 2 {
            for _ in 0..r.u32()? {
                let part = Part {
                    part: r.u32()?,
                    first: r.u32()?,
                    count: r.u32()?,
                };
                // Read from the file: on a 32-bit target the sum may not fit.
                let end = (part.first as usize).saturating_add(part.count as usize);
                if !part.first.is_multiple_of(3)
                    || !part.count.is_multiple_of(3)
                    || end > mesh.indices.len()
                {
                    return Err(FileError::Inconsistent(n));
                }
                parts.push(part);
            }
            // Each part becomes a geometry of its own: runs that overlap
            // would let a small file copy its mesh once per part. A bake
            // writes its runs one after another, so they never share an
            // index, and a file whose runs do does not add up.
            let mut runs: Vec<(u32, u32)> =
                parts.iter().map(|p| (p.first, p.first + p.count)).collect();
            runs.sort_unstable();
            if runs.windows(2).any(|w| w[1].0 < w[0].1) {
                return Err(FileError::Inconsistent(n));
            }
        }
        entries.push(Entry {
            key: Arc::from(key),
            mesh,
            width,
            height,
            texels,
            parts,
        });
    }
    Ok(Lightmaps { entries })
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], FileError> {
        let end = self.at.checked_add(n).ok_or(FileError::Short)?;
        let out = self.bytes.get(self.at..end).ok_or(FileError::Short)?;
        self.at = end;
        Ok(out)
    }

    fn u32(&mut self) -> Result<u32, FileError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn floats<const N: usize>(&mut self) -> Result<[f32; N], FileError> {
        let b = self.take(4 * N)?;
        Ok(std::array::from_fn(|i| {
            f32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]])
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: &str) -> Entry {
        Entry {
            key: Arc::from(key),
            mesh: Mesh {
                positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                normals: vec![[0.0, 0.0, 1.0]; 3],
                uvs: vec![[0.0, 1.0], [1.0, 1.0], [0.0, 0.0]],
                lightmap_uvs: vec![[0.1, 0.9], [0.9, 0.9], [0.1, 0.1]],
                colors: vec![[1.0, 0.5, 0.25, 1.0]; 3],
                indices: vec![0, 1, 2],
                ..Mesh::default()
            },
            width: 2,
            height: 1,
            texels: vec![[0.5, 2.0, 0.0, 1.0], [0.0, 0.0, 0.0, 0.0]],
            parts: Vec::new(),
        }
    }

    #[test]
    fn what_is_written_reads_back_the_same() {
        let maps = Lightmaps {
            entries: vec![entry("floor"), entry("wall")],
        };
        let back = read(&write(&maps)).unwrap();
        assert_eq!(back, maps);
        assert_eq!(back.get("wall").unwrap().width, 2);
    }

    #[test]
    fn a_model_of_sub_meshes_reads_back_its_parts() {
        let mut pair = entry("pair");
        pair.mesh.indices.extend([2, 1, 0]);
        pair.parts = vec![
            Part {
                part: 0,
                first: 0,
                count: 3,
            },
            Part {
                part: 2,
                first: 3,
                count: 3,
            },
        ];
        let maps = Lightmaps {
            entries: vec![pair.clone()],
        };
        assert_eq!(read(&write(&maps)).unwrap(), maps);
        // A part past the mesh's indices does not add up.
        pair.parts[1].count = 6;
        let bytes = write(&Lightmaps {
            entries: vec![pair],
        });
        assert_eq!(read(&bytes), Err(FileError::Inconsistent(0)));
    }

    #[test]
    fn runs_that_share_indices_do_not_add_up() {
        let mut pair = entry("pair");
        pair.mesh.indices.extend([2, 1, 0]);
        // Each run lies inside the mesh, but every part copying the same
        // triangles would multiply the mesh by the number of parts.
        pair.parts = (0..1000)
            .map(|part| Part {
                part,
                first: 0,
                count: 6,
            })
            .collect();
        let bytes = write(&Lightmaps {
            entries: vec![pair.clone()],
        });
        assert_eq!(read(&bytes), Err(FileError::Inconsistent(0)));
        // Listed out of order, runs that only touch still read.
        pair.parts = vec![
            Part {
                part: 1,
                first: 3,
                count: 3,
            },
            Part {
                part: 0,
                first: 0,
                count: 3,
            },
        ];
        let maps = Lightmaps {
            entries: vec![pair],
        };
        assert_eq!(read(&write(&maps)).unwrap(), maps);
    }

    #[test]
    fn a_first_version_file_still_reads() {
        let maps = Lightmaps {
            entries: vec![entry("floor")],
        };
        let mut bytes = write(&maps);
        // Version 1: the same, without the count of parts at the end.
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes.truncate(bytes.len() - 4);
        assert_eq!(read(&bytes).unwrap(), maps);
    }

    #[test]
    fn a_cut_file_or_another_file_is_refused() {
        let bytes = write(&Lightmaps {
            entries: vec![entry("floor")],
        });
        assert_eq!(read(&bytes[..bytes.len() - 3]), Err(FileError::Short));
        assert_eq!(read(b"PNG....."), Err(FileError::NotLightmaps));
    }

    #[test]
    fn a_map_of_no_texels_does_not_add_up() {
        let mut empty = entry("floor");
        empty.width = 0;
        empty.texels.clear();
        let bytes = write(&Lightmaps {
            entries: vec![empty],
        });
        assert_eq!(read(&bytes), Err(FileError::Inconsistent(0)));
    }

    #[test]
    fn a_size_too_big_to_count_is_a_short_file() {
        let mut bytes = write(&Lightmaps {
            entries: vec![entry("floor")],
        });
        // The width and height sit before the two texels and the count
        // of parts.
        let at = bytes.len() - 4 - 2 * 16 - 8;
        assert_eq!(bytes[at..at + 8], [2, 0, 0, 0, 1, 0, 0, 0]);
        let side = (1u32 << 30).to_le_bytes();
        bytes[at..at + 4].copy_from_slice(&side);
        bytes[at + 4..at + 8].copy_from_slice(&side);
        assert_eq!(read(&bytes), Err(FileError::Short));
    }
}
