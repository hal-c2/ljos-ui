//! A light probe on the device: what a material's indirect light and the
//! sky box read, made once per probe image on the GPU.
//!
//! The image is laid on a cube with a full chain of mipmaps (the
//! environment), from which two maps are kept: the radiance prefiltered
//! for six roughnesses, a level each, and the irradiance each normal
//! gathers, 32 texels a side, as the lit shader's diffuse light varies
//! slowly. The environment and the uploaded image are dropped as soon as
//! the passes that read them are recorded.
//!
//! The prefiltered map is half floats, 512 texels a side at most: for a
//! 2048 by 1024 probe that is 512² × 6 faces × 8 bytes × 4/3 for the
//! mipmaps, 16.8 MB, which a rough surface's blur and the sky box share.
//! A side of 512 is about one image texel per cube texel for a 2k probe, so
//! the sky box is as sharp as the image; a larger image is read at that
//! size. Making the maps also needs the environment (as much again) and
//! the image (8 MB) until the GPU has run the passes.

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use bytemuck::{Pod, Zeroable};

use crate::custom::{Sky, UniformValue};
use crate::programs::{Header, Programs, Reads};
use crate::scene::LightProbe;
use crate::texture::{BakedCube, PixelEncoding, Sampling, Texture, TexturePixels};

/// The format of the probe's maps: light beyond 1 needs more than a byte.
/// The levels of a reflection probe's cube, the last the irradiance.
const MIRROR_LEVELS: u32 = 6;
const IDENTITY: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const LEAST_SIDE: u32 = 512;
const SPECULAR_LEVELS: u32 = 6;
// What Qt sums each level over, and a level's light depends on it.
const SPECULAR_SAMPLES: u32 = 1024;
const IRRADIANCE_SAMPLES: u32 = 1024;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    face: u32,
    encoding: u32,
    samples: u32,
    _pad: u32,
    roughness: f32,
    texel: f32,
    last_level: f32,
    _pad2: f32,
}

struct Probe {
    image: Weak<dyn TexturePixels>,
    group: wgpu::BindGroup,
    last_level: f32,
    /// The first level that is wholly rough, which a sky blurred wholly
    /// shows.
    rough_level: f32,
    bytes: u64,
}

/// The maps of a SkyMaterial, made again when what it draws changes.
struct SkyCube {
    /// The sky material's, gone with it.
    owner: Weak<()>,
    made: SkyMade,
    group: wgpu::BindGroup,
    last_level: f32,
    rough_level: f32,
    bytes: u64,
}

/// What a sky's maps were made of.
#[derive(PartialEq)]
struct SkyMade {
    program: u64,
    values: Vec<UniformValue>,
    /// Each texture's image and how it is sampled.
    textures: Vec<Option<(u64, Sampling)>>,
    side: u32,
}

impl SkyMade {
    /// What `sky`'s maps are made of on a cube `side` across.
    fn of(sky: &Sky, side: u32) -> SkyMade {
        SkyMade {
            program: sky.program.id(),
            values: sky.values.clone(),
            textures: sky
                .textures
                .iter()
                .map(|t| t.as_ref().map(|t| (t.image.id(), t.sampling)))
                .collect(),
            side,
        }
    }
}

/// The way each texel of a cube's face looks along, as `ibl.wgsl`'s
/// `face_dir` has it, made a matrix of the place on the face from -1 to 1,
/// y up, at a depth of 1: its columns are what the place's x, its y and
/// the depth each add.
const FACE_TURNS: [[[f32; 3]; 3]; 6] = [
    [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
    [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]],
    [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
    [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]],
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]],
];

/// `columns` as the first three columns of a matrix, the way a program's
/// `qt_eyeDir` is made with.
pub(crate) fn eye_turn(columns: [[f32; 3]; 3]) -> [[f32; 4]; 4] {
    let [a, b, c] = columns;
    [
        [a[0], a[1], a[2], 0.0],
        [b[0], b[1], b[2], 0.0],
        [c[0], c[1], c[2], 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// What a frame binds for the probe it is lit by.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bound {
    None,
    Probe(u64),
    /// A SkyMaterial's maps, by its program.
    Sky(u64),
    /// The cube of a reflection probe, by its key.
    Mirror(u64),
}

/// The cube a reflection probe is drawn into and read from.
pub(crate) struct MirrorCube {
    /// What each side is drawn into, before it is turned to lie on the cube.
    pub(crate) sides: Vec<wgpu::TextureView>,
    steps: Vec<(MirrorStep, wgpu::TextureView, wgpu::BindGroup)>,
    group: wgpu::BindGroup,
}

#[derive(Clone, Copy)]
enum MirrorStep {
    Side,
    Down,
    Gloss,
    Round,
}

pub(crate) struct Ibl {
    /// Group 3 of the lit and sky pipelines.
    pub(crate) layout: wgpu::BindGroupLayout,
    /// Bound where there is no probe; made with the first frame, as the
    /// renderer is made without a queue.
    none: Option<wgpu::BindGroup>,
    sampler: wgpu::Sampler,
    source_layout: wgpu::BindGroupLayout,
    cube_layout: wgpu::BindGroupLayout,
    equirect: wgpu::RenderPipeline,
    downsample: wgpu::RenderPipeline,
    specular: wgpu::RenderPipeline,
    irradiance: wgpu::RenderPipeline,
    side: wgpu::RenderPipeline,
    gloss: wgpu::RenderPipeline,
    mirrors: HashMap<u64, MirrorCube>,
    probes: HashMap<u64, Probe>,
    skies: HashMap<u64, SkyCube>,
    params_stride: u64,
    max_side: u32,
    /// What this renderer's probes upload, among other renderers'.
    reader: crate::uploads::Reader,
}

fn cube_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::Cube,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn params_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn cube_texture(
    device: &wgpu::Device,
    label: &str,
    side: u32,
    levels: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    crate::counted::create_texture(
        device,
        &wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 6,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        },
    )
}

fn cube_view(texture: &wgpu::Texture, base: u32, levels: Option<u32>) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("ljos_3d probe cube"),
        dimension: Some(wgpu::TextureViewDimension::Cube),
        base_mip_level: base,
        mip_level_count: levels,
        ..Default::default()
    })
}

fn face_view(texture: &wgpu::Texture, level: u32, face: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("ljos_3d probe face"),
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_mip_level: level,
        mip_level_count: Some(1),
        base_array_layer: face,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

/// The side of the cube a probe image `height` texels high is laid on, as Qt
/// has it: half its height, and never under 512.
fn cube_side(height: u32, max_side: u32) -> u32 {
    (height / 2).max(LEAST_SIDE).min(max_side)
}

/// The side of the level a rough surface takes its light from: the smallest
/// of the cube's six.
fn irradiance_side(side: u32) -> u32 {
    (side >> (SPECULAR_LEVELS - 1)).max(1)
}

fn levels_of(side: u32) -> u32 {
    32 - side.leading_zeros()
}

/// Bytes a cube of `side` with `levels` levels of half floats takes.
fn cube_bytes(side: u32, levels: u32) -> u64 {
    (0..levels)
        .map(|l| {
            let s = u64::from((side >> l).max(1));
            s * s * 6 * 8
        })
        .sum()
}

fn params_slot(buffer: &wgpu::Buffer, stride: usize, i: usize) -> wgpu::BindingResource<'_> {
    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
        buffer,
        offset: (i * stride) as u64,
        size: wgpu::BufferSize::new(std::mem::size_of::<Params>() as u64),
    })
}

/// One pass drawing `vertices` with `pipeline` over the whole of `target`.
fn draw_face(
    encoder: &mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
    vertices: u32,
) {
    let mut pass = crate::counted::Pass::begin(
        encoder,
        &wgpu::RenderPassDescriptor {
            label: Some("ljos_3d probe pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        },
    );
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..vertices, 0..1);
}

/// The probe's group the lit shader binds: its two cube maps and their
/// sampler.
pub(crate) fn probe_entries() -> [wgpu::BindGroupLayoutEntry; 3] {
    [cube_entry(0), cube_entry(1), sampler_entry(2)]
}

impl Ibl {
    /// Who this renderer's uploads of this kind are kept by.
    pub(crate) fn reader(&self) -> &crate::uploads::Reader {
        &self.reader
    }

    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ljos_3d probe"),
            entries: &probe_entries(),
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ljos_3d probe"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let source_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ljos_3d probe image"),
            entries: &[
                params_entry(),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let cube_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ljos_3d probe environment"),
            entries: &[params_entry(), cube_entry(2), sampler_entry(3)],
        });
        let shader = crate::counted::create_shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("ljos_3d probe"),
                source: wgpu::ShaderSource::Wgsl(include_str!("shaders/ibl.wgsl").into()),
            },
        );
        let pipeline = |layout: &wgpu::BindGroupLayout, entry: &str| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ljos_3d probe"),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            crate::counted::create_render_pipeline(
                device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("ljos_3d probe"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: FORMAT,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                },
            )
        };
        let equirect = pipeline(&source_layout, "fs_equirect");
        let downsample = pipeline(&cube_layout, "fs_downsample");
        let specular = pipeline(&cube_layout, "fs_specular");
        let irradiance = pipeline(&cube_layout, "fs_irradiance");
        let side = pipeline(&source_layout, "fs_side");
        let gloss = pipeline(&cube_layout, "fs_gloss");
        let align = u64::from(device.limits().min_uniform_buffer_offset_alignment);
        let size = std::mem::size_of::<Params>() as u64;
        Ibl {
            layout,
            none: None,
            sampler,
            source_layout,
            cube_layout,
            equirect,
            downsample,
            specular,
            irradiance,
            side,
            gloss,
            mirrors: HashMap::new(),
            probes: HashMap::new(),
            skies: HashMap::new(),
            params_stride: size.div_ceil(align) * align,
            max_side: device.limits().max_texture_dimension_2d,
            reader: crate::uploads::Reader::new(crate::uploads::Kind::Probes),
        }
    }

    /// Makes what is bound without a probe; before any frame is drawn.
    pub(crate) fn ready(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.none.is_some() {
            return;
        }
        // Without a probe the shaders skip the maps, but a group is bound
        // all the same: black cubes of bytes, which every device has.
        let black = cube_texture(
            device,
            "ljos_3d no probe",
            1,
            1,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        crate::counted::write_texture(
            queue,
            wgpu::TexelCopyTextureInfo {
                texture: &black,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[0; 24],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 6,
            },
        );
        let black_view = cube_view(&black, 0, None);
        self.none = Some(crate::counted::create_bind_group(
            device,
            &wgpu::BindGroupDescriptor {
                label: Some("ljos_3d no probe"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&black_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&black_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            },
        ));
    }

    pub(crate) fn group(&self, bound: Bound) -> &wgpu::BindGroup {
        let none = self.none.as_ref().expect("ready before any frame");
        match bound {
            Bound::Probe(id) => self.probes.get(&id).map_or(none, |p| &p.group),
            Bound::Sky(id) => self.skies.get(&id).map_or(none, |p| &p.group),
            Bound::Mirror(key) => self.mirrors.get(&key).map_or(none, |m| &m.group),
            Bound::None => none,
        }
    }

    /// The prefiltered map's last level for the probe, which a roughness
    /// of 1 reads.
    pub(crate) fn last_level(&self, bound: Bound) -> f32 {
        match bound {
            Bound::Probe(id) => self.probes.get(&id).map_or(0.0, |p| p.last_level),
            Bound::Sky(id) => self.skies.get(&id).map_or(0.0, |p| p.last_level),
            Bound::Mirror(_) => (MIRROR_LEVELS - 1) as f32,
            Bound::None => 0.0,
        }
    }

    /// The first level of the probe's prefiltered map that is wholly
    /// rough: a light probe's last level repeats it, a baked cube's last
    /// level is what is all round and is not counted.
    pub(crate) fn rough_level(&self, bound: Bound) -> f32 {
        match bound {
            Bound::Probe(id) => self.probes.get(&id).map_or(0.0, |p| p.rough_level),
            Bound::Sky(id) => self.skies.get(&id).map_or(0.0, |p| p.rough_level),
            Bound::Mirror(_) | Bound::None => self.last_level(bound),
        }
    }

    /// Makes the maps of `probe` if they are not made yet, recording the
    /// passes into `encoder`, ahead of the scene's that read them.
    /// [`Bound::None`] for an image that holds no pixels.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        probe: &LightProbe,
    ) -> Bound {
        self.prepare_texture(device, queue, encoder, &probe.texture)
    }

    /// As [`Ibl::prepare`], for a picture a material lights itself by.
    pub(crate) fn prepare_texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        texture: &Texture,
    ) -> Bound {
        let image = &texture.image;
        let id = image.id();
        if self.probes.contains_key(&id) {
            return Bound::Probe(id);
        }
        let Some((group, (last_level, rough_level), bytes)) =
            self.make(device, queue, encoder, &**image)
        else {
            return Bound::None;
        };
        self.probes.insert(
            id,
            Probe {
                image: Arc::downgrade(&image.0),
                group,
                last_level,
                rough_level,
                bytes,
            },
        );
        crate::uploads::uploaded(&self.reader, [image]);
        Bound::Probe(id)
    }

    /// The cube of the reflection probe `key`, `across` wide, made if it
    /// is not. What each side is drawn into comes with it.
    pub(crate) fn mirror(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: u64,
        across: u32,
    ) -> &MirrorCube {
        if !self.mirrors.contains_key(&key) {
            let cube = self.make_mirror(device, queue, across);
            self.mirrors.insert(key, cube);
        }
        &self.mirrors[&key]
    }

    pub(crate) fn forget_mirror(&mut self, key: u64) {
        self.mirrors.remove(&key);
    }

    /// Lays what was drawn of the probe's sides on its cube and blurs that
    /// level by level, as Qt does: few ways, the same for each place of a
    /// level, since it is made over while the scene moves.
    pub(crate) fn finish_mirror(&self, encoder: &mut wgpu::CommandEncoder, key: u64) {
        let Some(cube) = self.mirrors.get(&key) else {
            return;
        };
        for (step, target, group) in &cube.steps {
            let mut pass = crate::counted::Pass::begin(
                encoder,
                &wgpu::RenderPassDescriptor {
                    label: Some("ljos_3d reflection probe"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                },
            );
            pass.set_pipeline(match step {
                MirrorStep::Side => &self.side,
                MirrorStep::Down => &self.downsample,
                MirrorStep::Gloss => &self.gloss,
                MirrorStep::Round => &self.irradiance,
            });
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn make_mirror(&self, device: &wgpu::Device, queue: &wgpu::Queue, across: u32) -> MirrorCube {
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let sides: Vec<wgpu::TextureView> = (0..6)
            .map(|_| {
                crate::counted::create_texture(
                    device,
                    &wgpu::TextureDescriptor {
                        label: Some("ljos_3d reflection probe side"),
                        size: wgpu::Extent3d {
                            width: across,
                            height: across,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: FORMAT,
                        usage,
                        view_formats: &[],
                    },
                )
                .create_view(&wgpu::TextureViewDescriptor::default())
            })
            .collect();
        let levels = levels_of(across);
        let raw = cube_texture(
            device,
            "ljos_3d reflection probe",
            across,
            levels,
            FORMAT,
            usage,
        );
        let spec = cube_texture(
            device,
            "ljos_3d reflection probe radiance",
            across,
            MIRROR_LEVELS - 1,
            FORMAT,
            usage,
        );
        let irr = cube_texture(
            device,
            "ljos_3d reflection probe irradiance",
            irradiance_side(across),
            1,
            FORMAT,
            usage,
        );
        let texel = 4.0 * std::f32::consts::PI / (6.0 * (across * across) as f32);
        let base = Params {
            face: 0,
            encoding: 0,
            samples: 1,
            _pad: 0,
            roughness: 0.0,
            texel,
            last_level: (levels - 1) as f32,
            _pad2: 0.0,
        };
        let mut params = Vec::new();
        for _ in 0..levels {
            for face in 0..6 {
                params.push(Params { face, ..base });
            }
        }
        for level in 0..MIRROR_LEVELS - 1 {
            for face in 0..6 {
                params.push(Params {
                    face,
                    roughness: level as f32 / (MIRROR_LEVELS - 2) as f32,
                    ..base
                });
            }
        }
        // Qt sums what a probe gives all round over a quarter as many ways
        // as a side is across, each read of the cube's first level: fewer
        // ways, and no smaller level to even them out, than a light probe
        // has, and a surface lit by it is as bright as those few say.
        for face in 0..6 {
            params.push(Params {
                face,
                samples: (across / 4).max(1),
                last_level: 0.0,
                ..base
            });
        }
        let stride = self.params_stride as usize;
        let mut bytes = vec![0u8; params.len() * stride];
        for (i, p) in params.iter().enumerate() {
            bytes[i * stride..i * stride + std::mem::size_of::<Params>()]
                .copy_from_slice(bytemuck::bytes_of(p));
        }
        let buffer = crate::counted::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("ljos_3d reflection probe passes"),
                size: bytes.len() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        crate::counted::write_buffer(queue, &buffer, 0, &bytes);
        let slot = |i: usize| {
            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &buffer,
                offset: (i * stride) as u64,
                size: wgpu::BufferSize::new(std::mem::size_of::<Params>() as u64),
            })
        };
        let of_cube = |i: usize, view: &wgpu::TextureView| {
            crate::counted::create_bind_group(
                device,
                &wgpu::BindGroupDescriptor {
                    label: Some("ljos_3d reflection probe pass"),
                    layout: &self.cube_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: slot(i),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                },
            )
        };
        let mut steps = Vec::new();
        let mut i = 0;
        for (face, side) in sides.iter().enumerate() {
            let group = crate::counted::create_bind_group(
                device,
                &wgpu::BindGroupDescriptor {
                    label: Some("ljos_3d reflection probe pass"),
                    layout: &self.source_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: slot(i),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(side),
                        },
                    ],
                },
            );
            steps.push((MirrorStep::Side, face_view(&raw, 0, face as u32), group));
            i += 1;
        }
        for level in 1..levels {
            let above = cube_view(&raw, level - 1, Some(1));
            for face in 0..6 {
                steps.push((
                    MirrorStep::Down,
                    face_view(&raw, level, face),
                    of_cube(i, &above),
                ));
                i += 1;
            }
        }
        let whole = cube_view(&raw, 0, None);
        for level in 0..MIRROR_LEVELS - 1 {
            for face in 0..6 {
                steps.push((
                    MirrorStep::Gloss,
                    face_view(&spec, level, face),
                    of_cube(i, &whole),
                ));
                i += 1;
            }
        }
        for face in 0..6 {
            steps.push((
                MirrorStep::Round,
                face_view(&irr, 0, face),
                of_cube(i, &whole),
            ));
            i += 1;
        }
        let spec_view = cube_view(&spec, 0, None);
        let irr_view = cube_view(&irr, 0, None);
        let group = crate::counted::create_bind_group(
            device,
            &wgpu::BindGroupDescriptor {
                label: Some("ljos_3d reflection probe"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&spec_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&irr_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            },
        );
        MirrorCube {
            sides,
            steps,
            group,
        }
    }

    /// Lets go of the maps of probes no scene holds any more.
    pub(crate) fn sweep(&mut self) {
        self.probes.retain(|_, p| p.image.strong_count() > 0);
        self.skies.retain(|_, p| p.owner.strong_count() > 0);
    }

    /// Bytes the probes' maps take on the device.
    pub(crate) fn bytes(&self) -> u64 {
        self.probes.values().map(|p| p.bytes).sum::<u64>()
            + self.skies.values().map(|p| p.bytes).sum::<u64>()
    }

    /// Makes the maps of `sky` if they are not made of what it draws now,
    /// recording the passes into `encoder`: its program is run for each
    /// face of a cube `sky.side` across, which is then filtered as a
    /// probe's is. `textures` are what its samplers read, in its order.
    pub(crate) fn prepare_sky(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        programs: &mut Programs,
        sky: &Sky,
        textures: &[(wgpu::TextureView, wgpu::Sampler)],
    ) -> Bound {
        let program = &sky.program;
        let key = sky.id.id();
        let side = sky.side.min(self.max_side);
        let made = SkyMade::of(sky, side);
        if self.skies.get(&key).is_some_and(|c| c.made == made) {
            return Bound::Sky(key);
        }
        let env = self.environment(device, side);
        // Made first, as the groups are made from the program's layout.
        programs.effect_pipeline(device, program, FORMAT);
        let s = side as f32;
        let groups: Vec<wgpu::BindGroup> = FACE_TURNS
            .iter()
            .map(|turn| {
                let header = Header {
                    model: eye_turn(*turn),
                    normal: eye_turn(*turn),
                    view: IDENTITY,
                    projection: IDENTITY,
                    inverse_projection: IDENTITY,
                    view_projection: IDENTITY,
                    camera: [0.0; 4],
                    direction: [0.0, 0.0, -1.0, 0.0],
                    clip: [0.0; 4],
                    sizes: [s, s, s, s],
                    morph_by: [[0.0; 4]; 2],
                    morphs: [0.0; 4],
                };
                let bytes = crate::programs::block(program, &header, &sky.values);
                let buffer = crate::counted::create_buffer_init(
                    device,
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("ljos_3d sky face"),
                        contents: &bytes,
                        usage: wgpu::BufferUsages::UNIFORM,
                    },
                );
                programs.group(device, program, &buffer, textures, Reads::default())
            })
            .collect();
        let pipeline = programs.effect_pipeline(device, program, FORMAT);
        for (face, group) in groups.iter().enumerate() {
            draw_face(
                encoder,
                &face_view(&env, 0, face as u32),
                pipeline,
                group,
                4,
            );
        }
        let (group, (last_level, rough_level), bytes) = self.filter(
            device,
            queue,
            encoder,
            &env,
            side,
            // Qt 6.12: the picture barely changes with `iblSampleCount`
            // (6 levels in 255 from 32 to 1024), and is the one this filter
            // makes from as many samples as a probe's.
            (SPECULAR_SAMPLES, IRRADIANCE_SAMPLES),
        );
        self.skies.insert(
            key,
            SkyCube {
                owner: sky.id.watch(),
                made,
                group,
                last_level,
                rough_level,
                bytes,
            },
        );
        Bound::Sky(key)
    }

    /// A cube that needs no blurring: its last level is what a surface takes
    /// from all round and those before it are read by roughness. That last
    /// level is copied rather than viewed, as WebGL2 cannot bind one texture
    /// at two ranges of levels.
    fn make_baked(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cube: &BakedCube,
    ) -> Option<(wgpu::BindGroup, (f32, f32), u64)> {
        let levels = cube.levels.len() as u32;
        if levels == 0 || cube.across == 0 {
            return None;
        }
        let write = |texture: &wgpu::Texture, into: u32, level: u32| {
            let across = (cube.across >> level).max(1);
            let bytes = &cube.levels[level as usize];
            let side = (across * across * 8) as usize;
            if bytes.len() != side * 6 {
                return;
            }
            for (face, data) in bytes.chunks_exact(side).enumerate() {
                crate::counted::write_texture(
                    queue,
                    wgpu::TexelCopyTextureInfo {
                        texture,
                        mip_level: into,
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
        };
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let spec = cube_texture(
            device,
            "ljos_3d baked radiance",
            cube.across,
            levels,
            FORMAT,
            usage,
        );
        for level in 0..levels {
            write(&spec, level, level);
        }
        let last = levels - 1;
        let round_side = (cube.across >> last).max(1);
        let irr = cube_texture(
            device,
            "ljos_3d baked irradiance",
            round_side,
            1,
            FORMAT,
            usage,
        );
        write(&irr, 0, last);
        let spec_view = cube_view(&spec, 0, None);
        let irr_view = cube_view(&irr, 0, None);
        let group = crate::counted::create_bind_group(
            device,
            &wgpu::BindGroupDescriptor {
                label: Some("ljos_3d probe"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&spec_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&irr_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            },
        );
        let last = levels.saturating_sub(2) as f32;
        Some((
            group,
            (last, last),
            cube_bytes(cube.across, levels) + cube_bytes(round_side, 1),
        ))
    }

    fn make(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        image: &dyn TexturePixels,
    ) -> Option<(wgpu::BindGroup, (f32, f32), u64)> {
        if let Some(cube) = image.baked() {
            return self.make_baked(device, queue, cube);
        }
        let (w, h, pixels) = self.source_pixels(image)?;
        let encoding = match image.encoding() {
            PixelEncoding::Srgb8Premultiplied => 0,
            PixelEncoding::Rgbe => 1,
            PixelEncoding::Srgb8Straight => 2,
        };
        let source = crate::counted::create_texture(
            device,
            &wgpu::TextureDescriptor {
                label: Some("ljos_3d probe image"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
        );
        crate::counted::write_texture(
            queue,
            wgpu::TexelCopyTextureInfo {
                texture: &source,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * w),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        let source_view = source.create_view(&wgpu::TextureViewDescriptor::default());

        let side = cube_side(h, self.max_side);
        let env = self.environment(device, side);
        let base = Params {
            face: 0,
            encoding,
            samples: 1,
            _pad: 0,
            roughness: 0.0,
            texel: 0.0,
            last_level: 0.0,
            _pad2: 0.0,
        };
        let params: Vec<Params> = (0..6).map(|face| Params { face, ..base }).collect();
        let (buffer, stride) = self.params_buffer(device, queue, &params);
        for face in 0..6 {
            let group = crate::counted::create_bind_group(
                device,
                &wgpu::BindGroupDescriptor {
                    label: Some("ljos_3d probe pass"),
                    layout: &self.source_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: params_slot(&buffer, stride, face as usize),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&source_view),
                        },
                    ],
                },
            );
            draw_face(
                encoder,
                &face_view(&env, 0, face),
                &self.equirect,
                &group,
                3,
            );
        }
        Some(self.filter(
            device,
            queue,
            encoder,
            &env,
            side,
            (SPECULAR_SAMPLES, IRRADIANCE_SAMPLES),
        ))
    }

    /// The cube a probe's first level is drawn into, with room for its
    /// mipmaps.
    fn environment(&self, device: &wgpu::Device, side: u32) -> wgpu::Texture {
        let target = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        cube_texture(
            device,
            "ljos_3d probe environment",
            side,
            levels_of(side),
            FORMAT,
            target,
        )
    }

    /// Every pass's parameters in one buffer, a slot each, and the slots'
    /// stride.
    fn params_buffer(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        params: &[Params],
    ) -> (wgpu::Buffer, usize) {
        let stride = self.params_stride as usize;
        let mut bytes = vec![0u8; params.len() * stride];
        for (i, p) in params.iter().enumerate() {
            bytes[i * stride..i * stride + std::mem::size_of::<Params>()]
                .copy_from_slice(bytemuck::bytes_of(p));
        }
        let buffer = crate::counted::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("ljos_3d probe passes"),
                size: bytes.len() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        crate::counted::write_buffer(queue, &buffer, 0, &bytes);
        (buffer, stride)
    }

    /// From an environment whose first level is drawn: its mipmaps, then
    /// the radiance prefiltered for each roughness and the irradiance, each
    /// texel gathered from `samples` ways (the radiance's, the
    /// irradiance's). The group binding the two, the radiance's last level
    /// and its first wholly rough one, and the bytes the two take.
    fn filter(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        env: &wgpu::Texture,
        side: u32,
        (specular_samples, irradiance_samples): (u32, u32),
    ) -> (wgpu::BindGroup, (f32, f32), u64) {
        let env_levels = levels_of(side);
        let spec_levels = SPECULAR_LEVELS.min(env_levels);
        let target = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let spec = cube_texture(
            device,
            "ljos_3d probe radiance",
            side,
            spec_levels,
            FORMAT,
            target,
        );
        let irr = cube_texture(
            device,
            "ljos_3d probe irradiance",
            irradiance_side(side),
            1,
            FORMAT,
            target,
        );

        let texel = 4.0 * std::f32::consts::PI / (6.0 * (side * side) as f32);
        let last_env = (env_levels - 1) as f32;
        let mut params = Vec::new();
        let base = Params {
            face: 0,
            encoding: 0,
            samples: 1,
            _pad: 0,
            roughness: 0.0,
            texel,
            last_level: last_env,
            _pad2: 0.0,
        };
        for _ in 1..env_levels {
            for face in 0..6 {
                params.push(Params { face, ..base });
            }
        }
        for level in 0..spec_levels {
            // Qt's levels reach full roughness one short of its last, which
            // is the irradiance; here that one has a cube of its own.
            let roughness = if spec_levels > 2 {
                (level as f32 / (spec_levels - 2) as f32).min(1.0)
            } else {
                0.0
            };
            for face in 0..6 {
                params.push(Params {
                    face,
                    samples: specular_samples,
                    roughness,
                    ..base
                });
            }
        }
        for face in 0..6 {
            params.push(Params {
                face,
                samples: irradiance_samples,
                ..base
            });
        }
        let (buffer, stride) = self.params_buffer(device, queue, &params);
        let cube_group = |i: usize, view: &wgpu::TextureView| {
            crate::counted::create_bind_group(
                device,
                &wgpu::BindGroupDescriptor {
                    label: Some("ljos_3d probe pass"),
                    layout: &self.cube_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: params_slot(&buffer, stride, i),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                },
            )
        };

        let mut i = 0;
        // Each level from the one above: one bilinear tap of the level
        // twice the size is the mean of four texels.
        for level in 1..env_levels {
            let above = cube_view(env, level - 1, Some(1));
            for face in 0..6 {
                let group = cube_group(i, &above);
                draw_face(
                    encoder,
                    &face_view(env, level, face),
                    &self.downsample,
                    &group,
                    3,
                );
                i += 1;
            }
        }
        let whole = cube_view(env, 0, None);
        for level in 0..spec_levels {
            for face in 0..6 {
                let group = cube_group(i, &whole);
                draw_face(
                    encoder,
                    &face_view(&spec, level, face),
                    &self.specular,
                    &group,
                    3,
                );
                i += 1;
            }
        }
        for face in 0..6 {
            let group = cube_group(i, &whole);
            draw_face(
                encoder,
                &face_view(&irr, 0, face),
                &self.irradiance,
                &group,
                3,
            );
            i += 1;
        }

        let spec_view = cube_view(&spec, 0, None);
        let irr_view = cube_view(&irr, 0, None);
        let group = crate::counted::create_bind_group(
            device,
            &wgpu::BindGroupDescriptor {
                label: Some("ljos_3d probe"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&spec_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&irr_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            },
        );
        // Qt's levels reach full roughness one short of the last.
        let rough = if spec_levels > 2 {
            spec_levels - 2
        } else {
            spec_levels - 1
        };
        (
            group,
            ((spec_levels - 1) as f32, rough as f32),
            cube_bytes(side, spec_levels) + cube_bytes(irradiance_side(side), 1),
        )
    }

    /// The image's pixels, every other one dropped until it fits the
    /// device, as the cube it is laid on is smaller still.
    fn source_pixels(&self, image: &dyn TexturePixels) -> Option<(u32, u32, Vec<u8>)> {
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
        let step = w.max(h).div_ceil(self.max_side).max(1);
        if step == 1 {
            return Some((w, h, data));
        }
        let (nw, nh) = ((w / step).max(1), (h / step).max(1));
        let mut out = Vec::with_capacity(nw as usize * nh as usize * 4);
        for y in 0..nh {
            for x in 0..nw {
                let i = ((y * step) as usize * w as usize + (x * step) as usize) * 4;
                out.extend_from_slice(&data[i..i + 4]);
            }
        }
        Some((nw, nh, out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skies_sharing_a_program_keep_cubes_of_their_own() {
        use crate::custom::{Program, ProgramKind, UniformKind};
        let program = Arc::new(Program::new(
            ProgramKind::Sky,
            String::new(),
            vec![("level".into(), UniformKind::Float)],
            vec!["picture".into()],
            false,
        ));
        let (mut one, mut two) = (Sky::new(program.clone()), Sky::new(program));
        one.values = vec![UniformValue::Float(0.25)];
        two.values = vec![UniformValue::Float(0.75)];
        // One slot each, so neither's cube is made again for the other's.
        assert_ne!(one.id.id(), two.id.id());
        assert_eq!(one.id.clone().id(), one.id.id());
        assert!(SkyMade::of(&one, 64) != SkyMade::of(&two, 64));
        // The size it is drawn at is what it is made of too.
        assert!(SkyMade::of(&one, 64) != SkyMade::of(&one, 128));
        // Dropped with its material, so a sweep lets its cube go.
        let watch = one.id.watch();
        assert!(watch.strong_count() > 0);
        drop(one);
        assert_eq!(watch.strong_count(), 0);
    }

    #[test]
    fn a_sky_s_cube_is_made_again_when_a_sampler_changes() {
        use crate::custom::{Program, ProgramKind};
        use crate::texture::Filter;
        use crate::texture_data::DataPixels;
        let program = Arc::new(Program::new(
            ProgramKind::Sky,
            String::new(),
            Vec::new(),
            vec!["picture".into()],
            false,
        ));
        let image = crate::texture::TextureImage::new(DataPixels {
            id: 7,
            size: [1, 1],
            encoding: PixelEncoding::Srgb8Straight,
            opaque: true,
            pixels: vec![255; 4],
        });
        let mut sky = Sky::new(program);
        sky.textures = vec![Some(Texture::new(image))];
        let before = SkyMade::of(&sky, 64);
        assert!(before == SkyMade::of(&sky, 64));
        if let Some(t) = &mut sky.textures[0] {
            t.sampling.mag = Filter::Nearest;
        }
        assert!(before != SkyMade::of(&sky, 64));
    }

    #[test]
    fn a_2k_probe_lies_on_a_cube_of_512() {
        assert_eq!(cube_side(1024, 8192), 512);
        assert_eq!(cube_side(32, 8192), 512);
        assert_eq!(cube_side(4096, 8192), 2048);
        assert_eq!(cube_side(4096, 1024), 1024);
        assert_eq!(levels_of(512), 10);
    }

    #[test]
    fn a_2k_probes_maps_take_under_17_megabytes() {
        let bytes = cube_bytes(512, SPECULAR_LEVELS) + cube_bytes(irradiance_side(512), 1);
        assert_eq!(bytes, 16_785_408);
    }
}
