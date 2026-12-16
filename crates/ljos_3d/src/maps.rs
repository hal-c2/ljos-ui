//! A material's maps on the device: each image uploaded once, shared by
//! every material and view that samples it, and let go when no scene holds
//! the image any more.
//!
//! Pixels are uploaded straight, not premultiplied, as a material reads a
//! map's channels one by one. Colour maps (base, diffuse, emissive) are
//! sRGB textures, so the sampler hands the shader linear light; the maps of
//! single values and the normal map are read as they are stored. Mipmaps
//! are made on the CPU, once, while the pixels are in memory anyway: no
//! pipeline is kept for it, and WebGL2 makes them the same way.

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use rustc_hash::FxHashMap;

use crate::scene::Material;
use crate::texture::{Filter, PixelEncoding, Sampling, Texture, TexturePixels, Tiling};
pub(crate) use crate::texture_data::rgbe_to_linear;

/// The maps a material binds, in the order of their bindings: base colour
/// (or diffuse), metalness (or a `DefaultMaterial`'s specular), roughness,
/// normal, emissive, occlusion, opacity, transmission, height, clearcoat, its roughness and its normals. Each
/// sampler's binding is its texture's plus [`MAPS`].
pub(crate) const MAPS: usize = 12;
pub(crate) const BASE: usize = 0;
pub(crate) const METALNESS: usize = 1;
pub(crate) const ROUGHNESS: usize = 2;
pub(crate) const NORMAL: usize = 3;
pub(crate) const EMISSIVE: usize = 4;
pub(crate) const OCCLUSION: usize = 5;
pub(crate) const OPACITY: usize = 6;
pub(crate) const TRANSMISSION: usize = 7;
pub(crate) const HEIGHT: usize = 8;
pub(crate) const CLEARCOAT: usize = 9;
pub(crate) const CLEARCOAT_ROUGHNESS: usize = 10;
pub(crate) const CLEARCOAT_NORMAL: usize = 11;
/// The baked lightmap a model is drawn with, after the material's maps:
/// a slot of the group, bound at 24 and its sampler at 25, with no UV
/// transform of its own.
pub(crate) const LIGHTMAP: usize = MAPS;
/// Slots in a group: the material's maps and the lightmap.
pub(crate) const SLOTS: usize = MAPS + 1;

/// Where slot `i`'s texture is bound, and its sampler.
fn bindings(i: usize) -> (u32, u32) {
    if i < MAPS {
        (i as u32, (MAPS + i) as u32)
    } else {
        (2 * MAPS as u32, 2 * MAPS as u32 + 1)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TextureKey {
    image: u64,
    srgb: bool,
    mipmapped: bool,
    /// Uploaded as a cube map's six faces.
    cube: bool,
    /// Uploaded as half floats, light beyond 1 kept: a lightmap.
    float: bool,
}

struct Uploaded {
    image: Weak<dyn TexturePixels>,
    view: wgpu::TextureView,
    bytes: u64,
}

/// What one material binds: per map, the texture and how it is read.
pub(crate) type GroupKey = [Option<(TextureKey, Sampling)>; SLOTS];

/// The maps' group: each slot's texture and its sampler, the lightmap's
/// unless `lightmap` is false. A wireframe drawn from its edges on GL
/// binds its group without one ([`Maps::unbaked`]).
pub(crate) fn layout_entries(lightmap: bool) -> Vec<wgpu::BindGroupLayoutEntry> {
    let slots = if lightmap { SLOTS } else { MAPS };
    let mut entries = Vec::with_capacity(slots * 2);
    for i in 0..slots {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: bindings(i).0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        });
    }
    for i in 0..slots {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: bindings(i).1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        });
    }
    entries
}

/// A bind group of maps by where it is among those made, which a draw
/// carries in place of its [`GroupKey`]: a thousand draws are compared,
/// hashed and copied each frame, and the key is a dozen maps long. Good
/// for the frame it is given in, as [`Maps::sweep`] runs before any draw.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct GroupId(u32);

/// The maps of `material` in binding order, each with whether it is a
/// colour, and so sRGB.
pub(crate) fn slots(material: &Material) -> [Option<(&Texture, bool)>; MAPS] {
    let mut out = [None; MAPS];
    match material {
        Material::Default(m) => {
            out[BASE] = m.diffuse_map.as_ref().map(|t| (t, true));
            out[METALNESS] = m.maps.specular.as_ref().map(|t| (t, true));
            out[ROUGHNESS] = m.maps.roughness.as_ref().map(|t| (t, false));
            out[NORMAL] = m.maps.normal.as_ref().map(|t| (t, false));
            out[EMISSIVE] = m.maps.emissive.as_ref().map(|t| (t, true));
            out[OPACITY] = m.maps.opacity.as_ref().map(|t| (t, false));
        }
        Material::Principled(m) => {
            let maps = &m.maps;
            // Fractions are light already, to Qt only as a PrincipledMaterial's
            // colour: everywhere else they are read as a screen shows them.
            out[BASE] = maps
                .base_color
                .as_ref()
                .map(|t| (t, t.image.encoding() != PixelEncoding::Rgbe));
            // A specular-glossy material's specular map, in this place, is a
            // colour.
            let specular = maps.surface.specular_glossy.is_some();
            out[METALNESS] = maps.metalness.as_ref().map(|t| (t, specular));
            out[ROUGHNESS] = maps.roughness.as_ref().map(|t| (t, false));
            out[NORMAL] = maps.normal.as_ref().map(|t| (t, false));
            out[EMISSIVE] = maps.emissive.as_ref().map(|t| (t, true));
            out[OCCLUSION] = maps.occlusion.as_ref().map(|t| (t, false));
            out[OPACITY] = maps.opacity.as_ref().map(|t| (t, false));
            out[TRANSMISSION] = maps.transmission.as_ref().map(|t| (t, false));
            out[HEIGHT] = maps.height.as_ref().map(|t| (t, false));
            out[CLEARCOAT] = maps.clearcoat.as_ref().map(|t| (t, false));
            out[CLEARCOAT_ROUGHNESS] = maps.clearcoat_roughness.as_ref().map(|t| (t, false));
            out[CLEARCOAT_NORMAL] = maps.clearcoat_normal.as_ref().map(|t| (t, false));
        }
        // A custom material's textures are its own samplers, bound apart.
        Material::Custom(_) => {}
    }
    out
}

pub(crate) struct Maps {
    pub(crate) layout: wgpu::BindGroupLayout,
    /// [`Maps::layout`] without the lightmap ([`Maps::unbaked`]).
    pub(crate) unbaked_layout: wgpu::BindGroupLayout,
    /// Where a material has no map it reads white, which multiplies
    /// nothing away; the normal map is skipped by the shader instead. Made
    /// with the first frame, as the renderer is made without a queue.
    white: Option<wgpu::TextureView>,
    no_sampler: wgpu::Sampler,
    textures: HashMap<TextureKey, Uploaded>,
    samplers: HashMap<Sampling, wgpu::Sampler>,
    /// Asked for each model each frame, by a key a dozen maps long and
    /// whether the group has the lightmap's slot.
    groups: FxHashMap<(GroupKey, bool), GroupId>,
    /// The bind groups and what they bind, where their ids say.
    made: Vec<((GroupKey, bool), wgpu::BindGroup)>,
    max_side: u32,
    /// What this renderer's maps upload, among other renderers'.
    reader: crate::uploads::Reader,
}

impl Maps {
    /// Who this renderer's uploads of this kind are kept by.
    pub(crate) fn reader(&self) -> &crate::uploads::Reader {
        &self.reader
    }

    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ljos_3d maps"),
            entries: &layout_entries(true),
        });
        let unbaked_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ljos_3d maps without a lightmap"),
            entries: &layout_entries(false),
        });
        let no_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ljos_3d no map"),
            ..Default::default()
        });
        Maps {
            layout,
            unbaked_layout,
            white: None,
            no_sampler,
            textures: HashMap::new(),
            samplers: HashMap::new(),
            groups: FxHashMap::default(),
            made: Vec::new(),
            max_side: device.limits().max_texture_dimension_2d,
            reader: crate::uploads::Reader::new(crate::uploads::Kind::Maps),
        }
    }

    /// Uploads what `material` samples, and the model's `lightmap`, that
    /// is not on the device yet, and makes their bind group; the key
    /// [`Maps::group`] takes.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        material: &Material,
        lightmap: Option<&Texture>,
    ) -> GroupId {
        self.white(device, queue);
        let mut key: GroupKey = [None; SLOTS];
        // Let go once the material's maps are up: it may read one image two
        // ways, as a colour and as numbers, each an upload of its own.
        let mut up: [Option<&Texture>; SLOTS] = [None; SLOTS];
        let mut maps = [None; SLOTS];
        maps[..MAPS].copy_from_slice(&slots(material));
        maps[LIGHTMAP] = lightmap.map(|t| (t, false));
        for (i, ((slot, map), up)) in key.iter_mut().zip(maps).zip(&mut up).enumerate() {
            let Some((texture, srgb)) = map else {
                continue;
            };
            let float = i == LIGHTMAP;
            let k = TextureKey {
                image: texture.image.id(),
                srgb,
                mipmapped: texture.sampling.mipmapped() && !float,
                cube: false,
                float,
            };
            if !self.textures.contains_key(&k) {
                let Some(uploaded) = self.upload(device, queue, texture, k) else {
                    continue;
                };
                self.textures.insert(k, uploaded);
                *up = Some(texture);
            }
            self.samplers
                .entry(texture.sampling)
                .or_insert_with(|| sampler(device, texture.sampling));
            *slot = Some((k, texture.sampling));
        }
        crate::uploads::uploaded(&self.reader, up.iter().flatten().map(|t| &t.image));
        self.id(device, (key, true))
    }

    /// The group of [`Maps::unbaked_layout`] binding the maps of group
    /// `id` but its lightmap, which a wireframe's edges on GL are drawn
    /// without: their 16 texture units have no room for it beside the
    /// triangles' corners.
    pub(crate) fn unbaked(&mut self, device: &wgpu::Device, id: GroupId) -> GroupId {
        let (mut key, _) = self.made[id.0 as usize].0;
        key[LIGHTMAP] = None;
        self.id(device, (key, false))
    }

    /// The id of the group `key` binds, which is made unless it is there.
    fn id(&mut self, device: &wgpu::Device, key: (GroupKey, bool)) -> GroupId {
        if let Some(&id) = self.groups.get(&key) {
            return id;
        }
        let id = GroupId(self.made.len() as u32);
        self.made.push((key, self.make_group(device, key)));
        self.groups.insert(key, id);
        id
    }

    /// One texture a custom material or an effect samples by its own
    /// sampler: uploaded unless it is there, and read as it is stored, as
    /// a snippet decides itself what its channels hold. `None` for an
    /// image with no pixels.
    pub(crate) fn single(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &Texture,
    ) -> Option<(wgpu::TextureView, wgpu::Sampler)> {
        let k = TextureKey {
            image: texture.image.id(),
            srgb: false,
            mipmapped: texture.sampling.mipmapped(),
            cube: false,
            float: false,
        };
        if !self.textures.contains_key(&k) {
            let uploaded = self.upload(device, queue, texture, k)?;
            self.textures.insert(k, uploaded);
            crate::uploads::uploaded(&self.reader, [&texture.image]);
        }
        let sampler = self
            .samplers
            .entry(texture.sampling)
            .or_insert_with(|| sampler(device, texture.sampling));
        Some((self.textures[&k].view.clone(), sampler.clone()))
    }

    /// Uploads `texture` as a colour map unless it is there: what a
    /// `ResourceLoader` lists, kept on the device before anything draws
    /// it. Kept as long as a scene holds its image, as a drawn map is.
    pub(crate) fn keep(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, texture: &Texture) {
        let k = TextureKey {
            image: texture.image.id(),
            srgb: true,
            mipmapped: texture.sampling.mipmapped(),
            cube: false,
            float: false,
        };
        if self.textures.contains_key(&k) {
            return;
        }
        if let Some(uploaded) = self.upload(device, queue, texture, k) {
            self.textures.insert(k, uploaded);
            crate::uploads::uploaded(&self.reader, [&texture.image]);
        }
    }

    /// The cube map `texture` as a `samplerCube` reads it; `None` unless
    /// its pixels are a cube's.
    pub(crate) fn cube(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &Texture,
    ) -> Option<(wgpu::TextureView, wgpu::Sampler)> {
        let k = TextureKey {
            image: texture.image.id(),
            srgb: false,
            mipmapped: false,
            cube: true,
            float: false,
        };
        let view = match self.textures.entry(k) {
            std::collections::hash_map::Entry::Occupied(o) => o.get().view.clone(),
            std::collections::hash_map::Entry::Vacant(v) => {
                let (view, bytes) = crate::cube::upload(device, queue, texture.image.baked()?)?;
                let image = Arc::downgrade(&texture.image.0);
                v.insert(Uploaded { image, view, bytes }).view.clone()
            }
        };
        let sampler = self
            .samplers
            .entry(texture.sampling)
            .or_insert_with(|| sampler(device, texture.sampling));
        Some((view, sampler.clone()))
    }

    /// How a Buffer of an effect is read.
    pub(crate) fn effect_sampler(
        &mut self,
        device: &wgpu::Device,
        filter: Filter,
        tiling: Tiling,
    ) -> wgpu::Sampler {
        let sampling = Sampling {
            min: filter,
            mag: filter,
            mip: Filter::None,
            tiling_u: tiling,
            tiling_v: tiling,
            generate_mipmaps: false,
        };
        self.samplers
            .entry(sampling)
            .or_insert_with(|| sampler(device, sampling))
            .clone()
    }

    pub(crate) fn group(&self, id: GroupId) -> &wgpu::BindGroup {
        &self.made[id.0 as usize].1
    }

    fn white(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.white.is_none() {
            let level = (1, 1, vec![255; 4]);
            self.white = Some(upload(device, queue, "ljos_3d no map", false, &[level]));
        }
    }

    /// The group of a material with no maps.
    pub(crate) fn plain(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> GroupId {
        self.white(device, queue);
        self.id(device, ([None; SLOTS], true))
    }

    /// Lets go of the textures whose image no scene holds any more, and of
    /// the groups that bound them.
    pub(crate) fn sweep(&mut self) {
        let before = self.textures.len();
        self.textures.retain(|_, t| t.image.strong_count() > 0);
        if self.textures.len() != before {
            let textures = &self.textures;
            self.made
                .retain(|((k, _), _)| k.iter().flatten().all(|(t, _)| textures.contains_key(t)));
            // No draw holds an id yet, so the groups kept are numbered
            // again from the start.
            self.groups.clear();
            self.groups
                .extend((self.made.iter().enumerate()).map(|(i, (k, _))| (*k, GroupId(i as u32))));
        }
    }

    /// Bytes the uploaded maps take on the device.
    pub(crate) fn bytes(&self) -> u64 {
        self.textures.values().map(|t| t.bytes).sum()
    }

    fn make_group(&self, device: &wgpu::Device, (key, baked): (GroupKey, bool)) -> wgpu::BindGroup {
        let key = &key[..if baked { SLOTS } else { MAPS }];
        let mut entries = Vec::with_capacity(key.len() * 2);
        for (i, slot) in key.iter().enumerate() {
            let white = self.white.as_ref().expect("made before any group");
            let view = slot.map_or(white, |(t, _)| &self.textures[&t].view);
            entries.push(wgpu::BindGroupEntry {
                binding: bindings(i).0,
                resource: wgpu::BindingResource::TextureView(view),
            });
        }
        for (i, slot) in key.iter().enumerate() {
            let s = slot.map_or(&self.no_sampler, |(_, s)| &self.samplers[&s]);
            entries.push(wgpu::BindGroupEntry {
                binding: bindings(i).1,
                resource: wgpu::BindingResource::Sampler(s),
            });
        }
        crate::counted::create_bind_group(
            device,
            &wgpu::BindGroupDescriptor {
                label: Some("ljos_3d maps"),
                layout: if baked {
                    &self.layout
                } else {
                    &self.unbaked_layout
                },
                entries: &entries,
            },
        )
    }

    fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &Texture,
        key: TextureKey,
    ) -> Option<Uploaded> {
        let image = &texture.image;
        if key.float {
            let (view, bytes) = upload_float(device, queue, &**image, self.max_side)?;
            return Some(Uploaded {
                image: Arc::downgrade(&image.0),
                view,
                bytes,
            });
        }
        let mut level = straight_rgba8(&**image, key.srgb)?;
        // Larger than the device takes (WebGL2 promises 2048): halved
        // until it fits, as a mipmap would be.
        while level.0.max(level.1) > self.max_side {
            level = halve(&level, key.srgb);
        }
        let mut levels = vec![level];
        if key.mipmapped {
            while let Some(last) = levels.last()
                && last.0.max(last.1) > 1
            {
                let next = halve(last, key.srgb);
                levels.push(next);
            }
        }
        let bytes = levels.iter().map(|l| l.2.len() as u64).sum();
        let view = upload(device, queue, "ljos_3d map", key.srgb, &levels);
        Some(Uploaded {
            image: Arc::downgrade(&image.0),
            view,
            bytes,
        })
    }
}

/// One level of a texture: width, height and its RGBA8 pixels.
pub(crate) type Level = (u32, u32, Vec<u8>);

pub(crate) fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    srgb: bool,
    levels: &[Level],
) -> wgpu::TextureView {
    let (w, h, _) = levels[0];
    let texture = crate::counted::create_texture(
        device,
        &wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if srgb {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
    );
    for (mip, (w, h, data)) in levels.iter().enumerate() {
        crate::counted::write_texture(
            queue,
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: mip as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * w),
                rows_per_image: Some(*h),
            },
            wgpu::Extent3d {
                width: *w,
                height: *h,
                depth_or_array_layers: 1,
            },
        );
    }
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// `image` as linear light in half floats, halved until the device takes
/// it: a lightmap, whose light goes past 1. Its view and its bytes.
fn upload_float(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    image: &dyn TexturePixels,
    max_side: u32,
) -> Option<(wgpu::TextureView, u64)> {
    let [mut w, mut h] = image.size();
    let mut texels: Vec<[f32; 3]> = Vec::new();
    image.with_pixels(&mut |p| {
        if p.len() == (w * h * 4) as usize {
            texels = p
                .as_chunks::<4>()
                .0
                .iter()
                .map(|t| match image.encoding() {
                    PixelEncoding::Rgbe => rgbe_to_linear(*t),
                    _ => [t[0], t[1], t[2]].map(|c| f32::from(c) / 255.0),
                })
                .collect();
        }
    });
    if texels.is_empty() {
        return None;
    }
    while w.max(h) > max_side.max(1) {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let at = |x: u32, y: u32| texels[(y.min(h - 1) * w + x.min(w - 1)) as usize];
        texels = (0..nh)
            .flat_map(|y| (0..nw).map(move |x| (x, y)))
            .map(|(x, y)| {
                let q = [
                    at(2 * x, 2 * y),
                    at(2 * x + 1, 2 * y),
                    at(2 * x, 2 * y + 1),
                    at(2 * x + 1, 2 * y + 1),
                ];
                [0, 1, 2].map(|c| q.iter().map(|t| t[c]).sum::<f32>() / 4.0)
            })
            .collect();
        (w, h) = (nw, nh);
    }
    let data: Vec<u8> = texels
        .iter()
        .flat_map(|t| [t[0], t[1], t[2], 1.0])
        .flat_map(|c| crate::cube::to_half(c).to_le_bytes())
        .collect();
    let size = wgpu::Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    };
    let texture = crate::counted::create_texture(
        device,
        &wgpu::TextureDescriptor {
            label: Some("ljos_3d lightmap"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
    );
    crate::counted::write_texture(
        queue,
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(8 * w),
            rows_per_image: Some(h),
        },
        size,
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    Some((view, data.len() as u64))
}

fn sampler(device: &wgpu::Device, s: Sampling) -> wgpu::Sampler {
    let address = |t: Tiling| match t {
        Tiling::ClampToEdge => wgpu::AddressMode::ClampToEdge,
        Tiling::MirroredRepeat => wgpu::AddressMode::MirrorRepeat,
        Tiling::Repeat => wgpu::AddressMode::Repeat,
    };
    // None is no filter for minification or magnification: the nearest
    // pixel, which is what reading without one gives.
    let filter = |f: Filter| match f {
        Filter::Linear => wgpu::FilterMode::Linear,
        Filter::None | Filter::Nearest => wgpu::FilterMode::Nearest,
    };
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("ljos_3d map"),
        address_mode_u: address(s.tiling_u),
        address_mode_v: address(s.tiling_v),
        mag_filter: filter(s.mag),
        min_filter: filter(s.min),
        mipmap_filter: match s.mip {
            Filter::Linear => wgpu::MipmapFilterMode::Linear,
            Filter::None | Filter::Nearest => wgpu::MipmapFilterMode::Nearest,
        },
        ..Default::default()
    })
}

/// The pixels of `image` as straight RGBA8, sRGB ones where `srgb` says
/// they are read as a colour. `None` when it holds none.
fn straight_rgba8(image: &dyn TexturePixels, srgb: bool) -> Option<Level> {
    let [w, h] = image.size();
    let len = w as usize * h as usize * 4;
    let mut data = Vec::new();
    image.with_pixels(&mut |p| {
        if p.len() == len {
            data = p.to_vec();
        }
    });
    if data.is_empty() || len == 0 {
        return None;
    }
    match image.encoding() {
        PixelEncoding::Srgb8Straight => {}
        PixelEncoding::Srgb8Premultiplied => {
            for p in data.as_chunks_mut::<4>().0 {
                let a = u32::from(p[3]);
                if a > 0 && a < 255 {
                    for c in &mut p[..3] {
                        *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
                    }
                }
            }
        }
        // Light beyond 1 is clamped: a material's map holds a colour. The
        // numbers go as they are; which materials read them as a screen
        // shows them is `slots`' to say. One read so is brought to light by
        // Qt's own fit, which takes its dark end darker than sRGB does: the
        // byte is the one the texture's sRGB reading gives that light back
        // for.
        PixelEncoding::Rgbe => {
            let edges = &srgb_tables().edges;
            for p in data.as_chunks_mut::<4>().0 {
                let rgb = rgbe_to_linear(*p);
                for (c, v) in p[..3].iter_mut().zip(rgb) {
                    let v = v.clamp(0.0, 1.0);
                    *c = if srgb {
                        edges.partition_point(|&e| e <= qt_to_linear(v)) as u8
                    } else {
                        (v * 255.0).round() as u8
                    };
                }
                p[3] = 255;
            }
        }
    }
    Some((w, h, data))
}

// Qt 6.11: the fit to sRGB its shaders read a colour by, where the texture
// holds numbers and not sRGB bytes.
fn qt_to_linear(c: f32) -> f32 {
    c * (c * (c * 0.305_306_02 + 0.682_171_1) + 0.012_522_878)
}

pub(crate) fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

// Only the tests' reference mean goes back from light to bytes this way;
// `halve` uses the edges in `SrgbTables` instead.
#[cfg(test)]
pub(crate) fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// The next mipmap level: each pixel the mean of up to four. Colours are
/// averaged in linear light and by their alpha, so that neither a dark
/// fringe nor a clear pixel's colour bleeds in.
///
/// It runs on the thread that draws, for every level of every mipmapped
/// map (two 2048-pixel maps make 2.8 million pixels), so it is written to
/// be cheap: whole numbers where the colours are numbers, and tables where
/// they are sRGB, never a power or a rounding call per pixel.
fn halve(level: &Level, srgb: bool) -> Level {
    if srgb {
        let tables = srgb_tables();
        halve_with(level, |four| srgb_mean(tables, four))
    } else {
        halve_with(level, number_mean)
    }
}

/// `level` halved, each new pixel what `mean` makes of the four beneath it
/// (the last row and column repeated where the size is odd).
fn halve_with(&(w, h, ref data): &Level, mean: impl Fn([[u8; 4]; 4]) -> [u8; 4]) -> Level {
    let (w, h) = (w as usize, h as usize);
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let (pixels, _) = data.as_chunks::<4>();
    let row = |y: usize| &pixels[y.min(h - 1) * w..][..w];
    let mut out = vec![0u8; nw * nh * 4];
    let (written, _) = out.as_chunks_mut::<4>();
    for (y, line) in written.chunks_exact_mut(nw).enumerate() {
        let (top, bottom) = (row(2 * y), row(2 * y + 1));
        for (x, pixel) in line.iter_mut().enumerate() {
            let (left, right) = (2 * x, (2 * x + 1).min(w - 1));
            *pixel = mean([top[left], top[right], bottom[left], bottom[right]]);
        }
    }
    (nw as u32, nh as u32, out)
}

/// The mean of four pixels whose colours are numbers, weighted by alpha
/// and rounded half up, exactly: Σ(c·a) / Σa in whole numbers.
fn number_mean(four: [[u8; 4]; 4]) -> [u8; 4] {
    let alpha: u32 = four.iter().map(|p| u32::from(p[3])).sum();
    let mut out = [0, 0, 0, ((alpha + 2) / 4) as u8];
    if alpha == 4 * 255 {
        // Opaque, as most maps are: the weights are all the same.
        for (c, o) in out[..3].iter_mut().enumerate() {
            let sum: u32 = four.iter().map(|p| u32::from(p[c])).sum();
            *o = ((sum + 2) / 4) as u8;
        }
    } else if alpha > 0 {
        for (c, o) in out[..3].iter_mut().enumerate() {
            let sum: u32 = four.iter().map(|p| u32::from(p[c]) * u32::from(p[3])).sum();
            // round(sum / alpha), at most 255 since every c is.
            *o = ((2 * sum + alpha) / (2 * alpha)) as u8;
        }
    }
    out
}

/// The mean of four sRGB pixels, in linear light and weighted by alpha.
fn srgb_mean(SrgbTables { linear, edges }: &SrgbTables, four: [[u8; 4]; 4]) -> [u8; 4] {
    let alpha: u32 = four.iter().map(|p| u32::from(p[3])).sum();
    let mut out = [0, 0, 0, ((alpha + 2) / 4) as u8];
    if alpha > 0 {
        let weight = 1.0 / alpha as f32;
        for (c, o) in out[..3].iter_mut().enumerate() {
            let sum: f32 = four
                .iter()
                .map(|p| linear[usize::from(p[c])] * f32::from(p[3]))
                .sum();
            // The sRGB byte whose span of light holds the mean: as many
            // as the edges at or below it.
            *o = edges.partition_point(|&e| e <= sum * weight) as u8;
        }
    }
    out
}

struct SrgbTables {
    /// The light each sRGB byte stands for.
    linear: [f32; 256],
    /// The light half way between byte k and byte k + 1, where rounding
    /// to the nearer byte changes from one to the other.
    edges: [f32; 255],
}

fn srgb_tables() -> &'static SrgbTables {
    static TABLES: std::sync::OnceLock<SrgbTables> = std::sync::OnceLock::new();
    TABLES.get_or_init(|| SrgbTables {
        linear: std::array::from_fn(|b| srgb_to_linear(b as f32 / 255.0)),
        edges: std::array::from_fn(|k| srgb_to_linear((k as f32 + 0.5) / 255.0)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mipmap_of_red_beside_clear_stays_red() {
        let level = (2, 1, vec![255, 0, 0, 255, 0, 0, 255, 0]);
        let (w, h, px) = halve(&level, true);
        assert_eq!((w, h), (1, 1));
        assert_eq!(px, [255, 0, 0, 128]);
    }

    #[test]
    fn colours_average_in_linear_light() {
        let level = (2, 1, vec![255, 255, 255, 255, 0, 0, 0, 255]);
        let (_, _, px) = halve(&level, true);
        // Half of white's light is sRGB 188, not 128.
        assert_eq!(px[0], 188);
        let (_, _, data) = halve(&level, false);
        assert_eq!(data[0], 128);
    }

    /// What `halve` made before it was made cheap, in floating point with
    /// a power and a rounding per channel: the measure it is held to.
    fn halve_reference((w, h, data): &Level, srgb: bool) -> Level {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut out = vec![0u8; nw as usize * nh as usize * 4];
        for y in 0..nh {
            for x in 0..nw {
                let mut sum = [0.0f32; 3];
                let mut alpha = 0.0f32;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((2 * x + dx).min(w - 1), (2 * y + dy).min(h - 1));
                    let i = (sy as usize * *w as usize + sx as usize) * 4;
                    let a = f32::from(data[i + 3]) / 255.0;
                    for c in 0..3 {
                        let v = f32::from(data[i + c]) / 255.0;
                        sum[c] += if srgb { srgb_to_linear(v) } else { v } * a;
                    }
                    alpha += a;
                }
                let o = (y as usize * nw as usize + x as usize) * 4;
                for c in 0..3 {
                    let v = if alpha > 0.0 { sum[c] / alpha } else { 0.0 };
                    let v = if srgb { linear_to_srgb(v) } else { v };
                    out[o + c] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
                out[o + 3] = (alpha / 4.0 * 255.0).round() as u8;
            }
        }
        (nw, nh, out)
    }

    /// Pixels of every kind: noise, opaque and clear runs, and every byte
    /// beside every other, at sizes even and odd.
    fn levels() -> Vec<Level> {
        let mut seed = 0x9e37_79b9u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        let mut levels = Vec::new();
        for (w, h) in [(64, 64), (33, 17), (1, 9), (7, 1), (2, 2)] {
            let noise = (0..w * h * 4).map(|_| next() as u8).collect();
            levels.push((w, h, noise));
            let opaque = (0..w * h * 4)
                .map(|i| if i % 4 == 3 { 255 } else { next() as u8 })
                .collect();
            levels.push((w, h, opaque));
        }
        let ramp = (0..256 * 256)
            .flat_map(|i| {
                let (a, b) = ((i % 256) as u8, (i / 256) as u8);
                [a, b, a ^ b, if i % 3 == 0 { 255 } else { b }]
            })
            .collect();
        levels.push((256, 256, ramp));
        levels
    }

    /// The exact mean of each four number pixels: Σ(c·a) / Σa and Σa / 4,
    /// rounded half up. A double holds them well enough for that: a mean
    /// that is not a half lies at least 1/2040 from one.
    fn halve_exact((w, h, data): &Level) -> Level {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut out = Vec::with_capacity(nw as usize * nh as usize * 4);
        let half_up = |v: f64| (v + 0.5).floor() as u8;
        for y in 0..nh {
            for x in 0..nw {
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
                    let (sx, sy) = ((2 * x + dx).min(w - 1), (2 * y + dy).min(h - 1));
                    let i = (sy as usize * *w as usize + sx as usize) * 4;
                    [0, 1, 2, 3].map(|c| f64::from(data[i + c]))
                });
                let alpha: f64 = four.iter().map(|p| p[3]).sum();
                for c in 0..3 {
                    let sum: f64 = four.iter().map(|p| p[c] * p[3]).sum();
                    out.push(if alpha > 0.0 { half_up(sum / alpha) } else { 0 });
                }
                out.push(half_up(alpha / 4.0));
            }
        }
        (nw, nh, out)
    }

    #[test]
    fn whole_number_means_are_the_exact_ones() {
        for level in levels() {
            let fast = halve(&level, false);
            let exact = halve_exact(&level);
            assert_eq!((fast.0, fast.1), (exact.0, exact.1));
            for (i, (f, e)) in fast.2.iter().zip(&exact.2).enumerate() {
                assert_eq!(f, e, "{}x{} byte {i}", fast.0, fast.1);
            }
        }
    }

    #[test]
    fn whole_number_means_are_the_floating_point_ones() {
        for level in levels() {
            let (w, h, fast) = halve(&level, false);
            let (rw, rh, slow) = halve_reference(&level, false);
            assert_eq!((w, h), (rw, rh));
            // The floating point mean can fall a hair short of a half and
            // round down where the exact one rounds up; nothing else differs.
            for (i, (f, s)) in fast.iter().zip(&slow).enumerate() {
                assert!(f.abs_diff(*s) <= 1, "{w}x{h} byte {i}: {f} against {s}");
            }
        }
    }

    #[test]
    fn table_means_in_linear_light_are_the_powered_ones() {
        for level in levels() {
            let (w, h, fast) = halve(&level, true);
            let (_, _, slow) = halve_reference(&level, true);
            for (i, (f, s)) in fast.iter().zip(&slow).enumerate() {
                assert!(f.abs_diff(*s) <= 1, "{w}x{h} byte {i}: {f} against {s}");
            }
        }
    }

    #[test]
    fn rgbe_reads_as_radiance_writes_it() {
        assert_eq!(rgbe_to_linear([128, 128, 128, 128]), [0.5; 3]);
        assert_eq!(rgbe_to_linear([1, 2, 3, 0]), [0.0; 3]);
    }
}
