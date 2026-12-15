//! A cube map's pixels (`CubeMapTexture`): six square faces in the order
//! a cube file keeps them, +X, -X, +Y, -Y, +Z, -Z, each first row first.
//!
//! They are held as a [`BakedCube`] of one level, so a renderer uploads
//! them as it uploads a baked light probe, onto a cube texture of half
//! floats, and whatever reads a cube (the sky box, a material's
//! `samplerCube`, a sky painted into a cube) binds that one upload.

use crate::texture::{BakedCube, PixelEncoding, TexturePixels, fresh_pixels_id};

/// Six faces of linear light on a cube, under an id of their own.
#[derive(Debug)]
pub struct CubePixels {
    id: u64,
    cube: BakedCube,
}

impl CubePixels {
    /// The faces `light`, one after another, `across` pixels a side, in
    /// linear red, green, blue and alpha. None unless there are six of
    /// that size.
    pub fn from_light(across: u32, light: &[[f32; 4]]) -> Option<Self> {
        let side = across as usize * across as usize;
        if across == 0 || light.len() != side * 6 {
            return None;
        }
        let bytes = light
            .iter()
            .flat_map(|p| p.map(|c| to_half(c).to_le_bytes()))
            .flatten()
            .collect();
        Some(CubePixels {
            id: fresh_pixels_id(),
            cube: BakedCube {
                across,
                levels: vec![bytes],
            },
        })
    }

    /// From six pictures of sRGB bytes with straight alpha, as a texture's
    /// file decodes: the colour is brought to linear light, the alpha kept.
    pub fn from_srgb(across: u32, faces: [&[u8]; 6]) -> Option<Self> {
        let side = across as usize * across as usize * 4;
        if faces.iter().any(|f| f.len() != side) {
            return None;
        }
        let light: Vec<[f32; 4]> = faces
            .iter()
            .flat_map(|f| f.as_chunks::<4>().0)
            .map(|p| {
                let c = |b: u8| srgb_to_linear(f32::from(b) / 255.0);
                [c(p[0]), c(p[1]), c(p[2]), f32::from(p[3]) / 255.0]
            })
            .collect();
        Self::from_light(across, &light)
    }

    /// From Radiance's shared-exponent pixels, the six faces one under
    /// another (`across` wide, six times as tall), as a KTX cube decodes.
    pub fn from_rgbe(across: u32, strip: &[u8]) -> Option<Self> {
        let light: Vec<[f32; 4]> = strip
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| {
                if p[3] == 0 {
                    return [0.0, 0.0, 0.0, 1.0];
                }
                let scale = 2f32.powi(i32::from(p[3]) - 128 - 8);
                [
                    f32::from(p[0]) * scale,
                    f32::from(p[1]) * scale,
                    f32::from(p[2]) * scale,
                    1.0,
                ]
            })
            .collect();
        Self::from_light(across, &light)
    }

    /// Across one face.
    pub fn across(&self) -> u32 {
        self.cube.across
    }
}

impl TexturePixels for CubePixels {
    fn id(&self) -> u64 {
        self.id
    }

    /// One face across, six faces down.
    fn size(&self) -> [u32; 2] {
        [self.cube.across, self.cube.across * 6]
    }

    fn encoding(&self) -> PixelEncoding {
        // Not read: a cube is uploaded from its baked level.
        PixelEncoding::Rgbe
    }

    fn opaque(&self) -> bool {
        true
    }

    fn with_pixels(&self, f: &mut dyn FnMut(&[u8])) {
        f(&self.cube.levels[0]);
    }

    fn baked(&self) -> Option<&BakedCube> {
        Some(&self.cube)
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// `f` as the nearest half float; beyond the largest half, infinity, and
/// a NaN stays one.
pub(crate) fn to_half(f: f32) -> u16 {
    let bits = f.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32;
    let fraction = bits & 0x7f_ffff;
    if exponent == 0xff {
        return sign | 0x7c00 | if fraction != 0 { 0x200 } else { 0 };
    }
    let e = exponent - 127 + 15;
    if e >= 31 {
        return sign | 0x7c00;
    }
    if e <= 0 {
        // Below the smallest normal half: the fraction, with its leading
        // one, shifted down, rounding to the nearest even.
        if e < -10 {
            return sign;
        }
        let m = fraction | 0x80_0000;
        let shift = (14 - e) as u32;
        let half = m >> shift;
        let rest = m & ((1 << shift) - 1);
        let mid = 1 << (shift - 1);
        let up = rest > mid || (rest == mid && half & 1 == 1);
        return sign | (half + u32::from(up)) as u16;
    }
    let half = ((e as u32) << 10) | (fraction >> 13);
    let rest = fraction & 0x1fff;
    // A carry out of the fraction steps the exponent, as it should.
    let up = rest > 0x1000 || (rest == 0x1000 && half & 1 == 1);
    sign | (half + u32::from(up)) as u16
}

/// Uploads the first level of `cube` onto a cube texture of half floats
/// and gives a cube view of it, with the bytes it takes. What a material's
/// `samplerCube` binds; the sky binds the same faces through the probes'
/// path, which also keeps what a surface takes from all round.
#[cfg(feature = "gpu")]
pub(crate) fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    cube: &BakedCube,
) -> Option<(wgpu::TextureView, u64)> {
    let across = cube.across;
    let bytes = cube.levels.first()?;
    let side = across as usize * across as usize * 8;
    if across == 0 || bytes.len() != side * 6 {
        return None;
    }
    let texture = crate::counted::create_texture(
        device,
        &wgpu::TextureDescriptor {
            label: Some("ljos_3d cube map"),
            size: wgpu::Extent3d {
                width: across,
                height: across,
                depth_or_array_layers: 6,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
    );
    for (face, data) in bytes.chunks_exact(side).enumerate() {
        crate::counted::write_texture(
            queue,
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: face as u32,
                },
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(across * 8),
                rows_per_image: Some(across),
            },
            wgpu::Extent3d {
                width: across,
                height: across,
                depth_or_array_layers: 1,
            },
        );
    }
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("ljos_3d cube map"),
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    });
    Some((view, (side * 6) as u64))
}

/// A cube of opaque black, what a `samplerCube` with no cube map reads.
#[cfg(feature = "gpu")]
pub(crate) fn black(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let black = [to_half(0.0), to_half(0.0), to_half(0.0), to_half(1.0)];
    let bytes: Vec<u8> = (0..6)
        .flat_map(|_| black)
        .flat_map(u16::to_le_bytes)
        .collect();
    let cube = BakedCube {
        across: 1,
        levels: vec![bytes],
    };
    upload(device, queue, &cube)
        .expect("six faces of one pixel")
        .0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_round_to_the_nearest() {
        assert_eq!(to_half(0.0), 0);
        assert_eq!(to_half(1.0), 0x3c00);
        assert_eq!(to_half(0.25), 0x3400);
        assert_eq!(to_half(-2.0), 0xc000);
        assert_eq!(to_half(65504.0), 0x7bff);
        assert_eq!(to_half(1e6), 0x7c00);
        assert_eq!(to_half(f32::NAN) & 0x7c00, 0x7c00);
        // The smallest half below normal, 2⁻²⁴.
        assert_eq!(to_half(2f32.powi(-24)), 1);
        assert_eq!(to_half(1.0 + 1.0 / 1024.0), 0x3c01);
    }

    #[test]
    fn six_faces_make_a_cube_and_fewer_do_not() {
        let face = [255u8, 0, 0, 255];
        let blue = [0u8, 0, 255, 255];
        let cube = CubePixels::from_srgb(1, [&face, &face, &face, &face, &face, &blue]).unwrap();
        assert_eq!(cube.size(), [1, 6]);
        let baked = cube.baked().unwrap();
        assert_eq!(baked.across, 1);
        let level = &baked.levels[0];
        assert_eq!(level.len(), 6 * 8);
        let half = |at: usize| u16::from_le_bytes([level[at], level[at + 1]]);
        // Red of the first face, blue of the last, at full light.
        assert_eq!(half(0), 0x3c00);
        assert_eq!(half(5 * 8 + 4), 0x3c00);
        assert_eq!(half(5 * 8), 0);
        assert!(CubePixels::from_srgb(2, [&face; 6]).is_none());
        assert!(CubePixels::from_light(1, &[[0.0; 4]; 5]).is_none());
    }

    #[test]
    fn an_srgb_face_is_brought_to_linear_light() {
        let grey = [128u8, 128, 128, 255];
        let cube = CubePixels::from_srgb(1, [&grey; 6]).unwrap();
        let level = &cube.baked().unwrap().levels[0];
        let v = u16::from_le_bytes([level[0], level[1]]);
        // sRGB 128 is about 0.216 of the light.
        assert_eq!(v, to_half(srgb_to_linear(128.0 / 255.0)));
    }

    #[test]
    fn rgbe_faces_keep_their_light() {
        // 1.0 and 0.25 in Radiance's shared exponent.
        let mut strip = Vec::new();
        for f in 0..6 {
            strip.extend(if f % 2 == 0 {
                [128, 128, 128, 129]
            } else {
                [128, 128, 128, 127]
            });
        }
        let cube = CubePixels::from_rgbe(1, &strip).unwrap();
        let level = &cube.baked().unwrap().levels[0];
        let red = |f: usize| u16::from_le_bytes([level[f * 8], level[f * 8 + 1]]);
        assert_eq!(red(0), 0x3c00);
        assert_eq!(red(1), 0x3400);
    }
}
