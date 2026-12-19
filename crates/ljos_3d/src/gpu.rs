//! The renderer: a [`Scene`] drawn into a [`Target`] on a device someone
//! else owns.
//!
//! The device is the host's: egui-wgpu's natively, so the 3D pass and the
//! 2D pass share one device and one queue, and the browser's on the web.
//! The renderer never makes one of its own except in [`crate::offscreen`].
//!
//! Drawing has two halves, because a host's 2D pass is already open when
//! it reaches the view: [`Renderer::render`] records the 3D pass into the
//! host's encoder before the 2D pass begins, and [`Renderer::blit`] draws
//! the picture into the 2D pass over the view's rect. A target that holds
//! the scene's revision at its size is not drawn again, so a still 3D view
//! costs one textured triangle per 2D frame and nothing when no 2D frame
//! is drawn.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Weak};

use bytemuck::{Pod, Zeroable};

use crate::batch;
use crate::copies::{self, HeldCopies};
use crate::custom::{CustomMaterial, Screen};
use crate::gbuffer;
use crate::geometry::CustomGeometry;
use crate::gpu_extra::{self, InstanceRow, JOINT_SLOT, JointSlot, Rows};
use crate::ibl::{self, Bound, Ibl};
use crate::maps::{self, GroupId, Maps};
use crate::math::{Mat4, Quat, Vec3};
use crate::mesh::{Mesh, Topology};
use crate::post::{self, Buffers, Chain, Pipes};
use crate::programs::{self, Header, MaterialKey, Programs, Slot};
use crate::scene::{
    AlphaMode, Background, BakeMode, BlendMode, Camera, CullMode, Environment, Light, LightProbe,
    Lighting, Material, MeshSource, Model, Node, NodeId, NodeKind, Primitive, ReflectionProbe,
    Scene, Tonemap,
};
use crate::screen::ScreenTexture;
use crate::shadow::{self, Layer as ShadowLayer, Plan};
use crate::texture::Channel;
use crate::uniform_slots::UniformSlots;
use crate::wire::{self, Wire};

/// What the picture is kept in: sRGB values written by the shader, so the
/// same bytes blend in a 2D pass that works in gamma space.
pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The depth format every backend has, WebGL2 included.
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;

/// The most lights a scene is lit by; those after it in the tree are left
/// out. Sixteen keep the frame's uniforms near a kilobyte, well inside
/// WebGL2's smallest uniform block, and the shader's loop short.
pub const MAX_LIGHTS: usize = 16;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq)]
struct LightUniform {
    /// w: 0 directional, 1 point, 2 spot.
    position: [f32; 4],
    /// w: the cosine of half the cone.
    direction: [f32; 4],
    /// w: the cosine of half the inner cone.
    color: [f32; 4],
    fade: [f32; 4],
    /// The first shadow map (below 0 for none), how many, the shadow's
    /// factor and its bias.
    shadow: [f32; 4],
    /// The samples' radius, their count and the cascades' blend.
    shadow2: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq)]
struct FrameUniform {
    view_proj: [[f32; 4]; 4],
    /// w is 1 for an orthographic camera.
    camera: [f32; 4],
    camera_dir: [f32; 4],
    /// Every light's ambient colour, summed, and the probe's first level
    /// that is wholly rough.
    ambient: [f32; 4],
    counts: [u32; 4],
    /// The inverse of the camera's projection and turn: a pixel's ray.
    sky: [[f32; 4]; 4],
    /// Turns a direction in the scene into the probe's.
    probe_rot: [[f32; 4]; 4],
    /// The probe's exposure, its horizon, the prefiltered map's last level
    /// and 1 where there is a probe.
    env: [f32; 4],
    /// The tone mapping mode, the exposure, the white point and the sky
    /// box's blur.
    tone: [f32; 4],
    lights: [LightUniform; MAX_LIGHTS],
    shadow_layers: [ShadowLayer; shadow::MAX_LAYERS],
    /// The fog's linear colour and density.
    fog: [f32; 4],
    /// Where the distance's fog starts and is whole, its curve, 1 when on.
    fog_depth: [f32; 4],
    /// The y of the least and of the most, the curve, 1 when on.
    fog_height: [f32; 4],
    /// The transmission's curve, 1 when on, and 1 where highlights are
    /// widened against aliasing.
    fog_transmit: [f32; 4],
    /// x: the DebugSettings term drawn in place of the light, 0 for none.
    /// y: 1 when the frame is drawn upside down, the same `upside_down` the
    /// draws' pipeline keys turn to `FrontFace::Cw`; a wireframe's vertex
    /// stage (`edge_facing`) turns its triangles' sign by it, so their edges
    /// show the side the rasterizer would cull by. z, w: unused.
    debug: [f32; 4],
    /// The way an orthographic camera's parallel rays run: its forward,
    /// unless a custom projection shears them.
    rays: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq)]
struct ModelUniform {
    world: [[f32; 4]; 4],
    normal: [[f32; 4]; 4],
    base: [f32; 4],
    emissive: [f32; 4],
    /// Lit, metal-roughness, metalness, roughness.
    params: [f32; 4],
    /// Mask cutoff (below 0 for none), specular amount and roughness, and
    /// 1 where shadows fall on the model.
    params2: [f32; 4],
    /// Per map, two rows taking a mesh UV to the image's.
    uv: [[f32; 4]; maps::MAPS * 2],
    /// A bit per map that is there; the channels the maps of one value
    /// read, two bits each; a bit per map read through the second UV set;
    /// 1 where the model's joints bend its mesh.
    maps: [u32; 4],
    /// The normal map's strength and the occlusion map's amount.
    map_params: [f32; 4],
    /// A dielectric's reflection: its amount, its tint, what it is head on,
    /// and the Fresnel power; a `DefaultMaterial` has the power alone.
    shine: [f32; 4],
    /// The Fresnel scale and bias, the clearcoat's amount and its roughness.
    edge: [f32; 4],
    /// The clearcoat's Fresnel power, scale and bias, and the transmission.
    coat_edge: [f32; 4],
    /// A `DefaultMaterial`'s linear specular tint; w the height amount.
    tint: [f32; 4],
    /// A bit per light that lights it, 1 to use the vertices' colours, the
    /// fewest and most height samples (low and high half), and the channels
    /// of transmission (bits 0-1) and height (2-3).
    flags: [u32; 4],
    /// The ambient of the lights scoped to it.
    ambient: [f32; 4],
    /// Its own probe's last level, 1 where it has one, and its exposure.
    probe: [f32; 4],
    /// Where a reflection probe looked from, 1 where what is read of it is
    /// put right; and the corners of its box.
    mirror_at: [f32; 4],
    mirror_min: [f32; 4],
    mirror_max: [f32; 4],
    /// An instanced model's copies are each placed by their entry inside
    /// these, the instancing's place in front and its inverse behind: the
    /// rows then hold the table as it is and need writing only when it
    /// changes, not when what holds it moves. Identities for a model drawn
    /// once.
    copies_global: [[f32; 4]; 4],
    copies_back: [[f32; 4]; 4],
    /// A specular-glossy material's linear specular colour.
    gloss: [f32; 4],
    /// The values (`*Mask` flags) the vertex colour's channels stand for.
    masks: [u32; 4],
}

/// What a sky shows: the light probe, turned and exposed as the
/// environment says, or a cube map's faces as they are.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum SkyFace {
    Probe,
    Cube,
}

/// A reflection probe of this frame, as the models near it read it.
#[derive(Clone, Copy)]
struct Mirror {
    key: u64,
    at: Vec3,
    min: Vec3,
    max: Vec3,
    parallax: bool,
}

/// What is kept of a reflection probe between frames.
struct HeldMirror {
    across: u32,
    /// A side each, each with its own uniforms: those are written ahead of
    /// the commands, so one target could not be drawn through six times.
    targets: Vec<Target>,
    /// What it last saw, for one that looks once.
    there: Option<(u64, bool, usize)>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    /// Along the image's u; w says which way its v runs.
    tangent: [f32; 4],
}

struct GpuMesh {
    vertices: wgpu::Buffer,
    /// Whether its vertices name joints: only then does a skin bend it.
    has_joints: bool,
    /// The second UV set and the joints, for a mesh that has either.
    extra: Option<wgpu::Buffer>,
    indices: wgpu::Buffer,
    count: u32,
    topology: Topology,
    /// What its wireframe is drawn with, outlined ([`Wire::Polygon`]) or
    /// as a line list ([`Wire::Edges`]): made the first time one is drawn.
    outline: Option<WireMesh>,
    edges: Option<WireMesh>,
}

impl GpuMesh {
    fn wire(&self, wire: Wire) -> Option<&WireMesh> {
        match wire {
            Wire::Off => None,
            Wire::Polygon => self.outline.as_ref(),
            Wire::Edges => self.edges.as_ref(),
        }
    }

    fn wire_mut(&mut self, wire: Wire) -> Option<&mut Option<WireMesh>> {
        match wire {
            Wire::Off => None,
            Wire::Polygon => Some(&mut self.outline),
            Wire::Edges => Some(&mut self.edges),
        }
    }
}

/// A mesh's wireframe, each vertex of its own ([`wire::End`]): a vertex
/// carries which vertices of the mesh its triangle's other corners are,
/// and one several triangles share is a vertex of each. Every vertex of
/// the mesh is in `texels` ([`gpu_extra::corner_texels`]), so the vertex
/// stage places each corner from its own attributes.
struct WireMesh {
    /// Names it among the wireframes a target binds ([`Target::wire_groups`]).
    id: u64,
    vertices: wgpu::Buffer,
    extra: Option<wgpu::Buffer>,
    corners: wgpu::Buffer,
    /// `None` for a mesh with more vertices than a texture of the
    /// device's largest size holds: its triangles show their front.
    texels: Option<wgpu::TextureView>,
    count: u32,
}

/// A custom geometry as last uploaded. `None` for one that cannot be
/// drawn: it is not decoded again until it is revised.
struct CustomMesh {
    revision: u64,
    source: Weak<CustomGeometry>,
    mesh: Option<GpuMesh>,
}

/// What a pipeline differs by.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PipelineKey {
    cull: CullMode,
    /// A blended model tests depth but leaves it for what is behind it.
    depth_write: bool,
    samples: u32,
    /// Drawn with a second vertex buffer, by `vs_extra`.
    extra: bool,
    /// The picture's, or the half floats a post-processed scene is drawn
    /// into.
    format: wgpu::TextureFormat,
    topology: Topology,
    blend: BlendMode,
    /// Off, a surface is drawn over all that was drawn before it.
    depth_test: bool,
    /// Drawn upside down, where a face turned to the camera winds the
    /// other way: see [`Target::draw_bottom_up`].
    upside_down: bool,
    /// `DebugSettings.wireframeEnabled`: its triangles drawn as edges.
    wire: Wire,
}

/// The pipelines and meshes of one device. One per device, shared by every
/// view drawn on it.
pub struct Renderer {
    shader: wgpu::ShaderModule,
    pipeline_layout: wgpu::PipelineLayout,
    /// What a wireframe's edges are drawn with: the model's group binds
    /// its corners too ([`gpu_extra::model_entries`]).
    edge_pipeline_layout: wgpu::PipelineLayout,
    pipelines: HashMap<PipelineKey, wgpu::RenderPipeline>,
    frame_layout: wgpu::BindGroupLayout,
    model_layout: wgpu::BindGroupLayout,
    edge_model_layout: wgpu::BindGroupLayout,
    /// Whether a wireframe's edges are drawn without the lightmap, for
    /// want of a texture unit for it beside the corners: on GL, which has
    /// [`GL_TEXTURE_UNITS`] for every group of a pipeline together.
    unbaked_edges: bool,
    model_stride: u64,
    meshes: HashMap<Primitive, GpuMesh>,
    /// An application's geometries by id: uploaded once per revision, and
    /// gone once no scene holds the geometry any more.
    custom: HashMap<u64, CustomMesh>,
    custom_uploads: u64,
    blit_layout: wgpu::BindGroupLayout,
    blit_sampler: wgpu::Sampler,
    /// By the picture's format and whether it is upside down.
    blits: HashMap<(wgpu::TextureFormat, bool), wgpu::RenderPipeline>,
    maps: Maps,
    ibl: Ibl,
    sky_shader: wgpu::ShaderModule,
    skies: HashMap<(u32, wgpu::TextureFormat, SkyFace), wgpu::RenderPipeline>,
    /// The authors' programs: custom materials and effects.
    programs: Programs,
    post: Pipes,
    /// Copies the picture for the materials that read the screen.
    screen: crate::screen::Pipes,
    /// Whether the device renders into and filters half floats, which the
    /// probe's maps are; without, the scene draws with no probe.
    probes: bool,
    /// Whether models alike are drawn as one ([`Renderer::set_batching`]).
    batching: bool,
    /// Whether a wireframe is drawn as outlined triangles where the
    /// device can ([`Renderer::set_polygon_lines`]).
    polygon_lines: bool,
    /// Bumped by each setting that changes the picture of a scene that
    /// has not changed, so a target drawn before it draws again.
    settings: u64,
    /// The lists a frame's draws are made in, kept for the next frame's.
    lists: Lists,
    mirrors: HashMap<u64, HeldMirror>,
    /// Sample counts both the picture's and the depth's format take,
    /// ascending; 1 always among them.
    sample_counts: Vec<u32>,
    shadow_shader: wgpu::ShaderModule,
    shadow_layout: wgpu::PipelineLayout,
    layer_layout: wgpu::BindGroupLayout,
    layer_stride: u64,
    /// By cull mode, and whether the mesh has a second vertex buffer.
    shadow_pipelines: HashMap<(CullMode, bool), wgpu::RenderPipeline>,
    surfaces: gbuffer::Surfaces,
    shadow_sampler: wgpu::Sampler,
    /// What a frame without shadows binds where the maps go.
    no_shadows: shadow::Maps,
    /// What a wireframe's model group binds as its corners when its mesh
    /// has none ([`gpu_extra::no_corners`]).
    no_corners: wgpu::TextureView,
}

impl std::fmt::Debug for Renderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renderer")
            .field("meshes", &self.meshes.len())
            .field("custom_meshes", &self.custom.len())
            .field("probes", &self.probes)
            .field("sample_counts", &self.sample_counts)
            .finish_non_exhaustive()
    }
}

/// The multisampled attachments a picture is drawn into before it is
/// resolved into the target's texture.
struct Multisample {
    samples: u32,
    format: wgpu::TextureFormat,
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
}

/// Where one view's picture is drawn and kept.
pub struct Target {
    size: [u32; 2],
    color: wgpu::Texture,
    color_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    /// Made when a scene first asks for multisampling, and again when it
    /// asks for another count.
    multisample: Option<Multisample>,
    blit_group: wgpu::BindGroup,
    // The uniforms are the target's, not the renderer's: writes to a
    // buffer land before the submission that holds the passes, so two
    // views drawn in one submission from one buffer would both see the
    // last view's.
    frame_buffer: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    /// One slot per model, the renderer's stride apart; grown, never
    /// shrunk while the target lives.
    model_buffer: wgpu::Buffer,
    /// Which model's uniforms are in which of those slots.
    model_slots: UniformSlots<UniformKey>,
    /// What is kept of the instanced models' copies between frames.
    copies: HeldCopies,
    model_group: wgpu::BindGroup,
    /// The model group again with each wireframe's corners bound in
    /// place of none, by [`WireMesh::id`]: made when a wireframe is first
    /// drawn, kept while it is drawn and the model group stays.
    wire_groups: HashMap<u64, wgpu::BindGroup>,
    model_capacity: u64,
    /// The copies every draw reads a range of; row 0 is the identity, a
    /// model drawn once.
    instances: Rows<InstanceRow>,
    /// A slot per skinned model, bound in the model's group; slot 0 for
    /// every other.
    joints: Rows<JointSlot>,
    /// What the buffers hold, so a frame writes only what changed: one
    /// model moving in a hundred uploads one slot, not a hundred.
    frame_written: Option<FrameUniform>,
    slots_written: Vec<ModelUniform>,
    /// What the slots are to hold this frame, made in the room the last
    /// frame's left: it and `slots_written` change places once written.
    slots_next: Vec<ModelUniform>,
    /// Where runs of changed slots are laid out, the stride apart, before
    /// they are written; kept to save allocating each frame.
    staging: Vec<u8>,
    /// The scene revision the picture shows, and the renderer's
    /// [`Renderer::settings`] it was drawn under; `None` until drawn.
    drawn: Option<(u64, u64)>,
    /// Drawn into in place of the half floats of a post-processed scene:
    /// a side of a reflection probe's cube.
    capture: Option<wgpu::TextureView>,
    /// How many models the last drawing drew.
    drawn_models: usize,
    /// The shadow maps, while a light casts shadows.
    shadows: Option<Shadows>,
    /// Shadow maps drawn, a pass each, since the target was made.
    shadow_passes: u64,
    /// The camera's layer the depth passes draw with, and what it holds:
    /// made once, written when the camera moves.
    camera_depth: Option<(wgpu::Buffer, wgpu::BindGroup, ShadowLayer)>,
    /// The GPU's timestamps of its frames, where the device has them.
    timer: Option<crate::timing::Timer>,
    /// What each custom material drawn binds, in the order drawn.
    custom_slots: Vec<Slot>,
    /// The pictures between the post-processing passes.
    post: Buffers,
    /// What a material's DEPTH_TEXTURE reads, also when nothing is post-processed.
    material_depth: Buffers,
    /// The scene behind the materials that read it, while one does.
    screen: Option<ScreenTexture>,
    /// Draws the picture `screen` holds, while a material reads it.
    behind: Option<Box<Target>>,
    /// How many times the picture was drawn: the programs' FRAME.
    frames: u64,
    /// The picture is drawn in GL's order of rows where it can be: see
    /// [`Target::draw_bottom_up`].
    bottom_up: bool,
    /// The picture as last drawn is upside down, and the blit turns it.
    upside_down: bool,
}

/// A target's shadow maps and what they were last drawn from.
struct Shadows {
    maps: shadow::Maps,
    /// A slot per layer, the renderer's layer stride apart.
    layer_buffer: wgpu::Buffer,
    layer_group: wgpu::BindGroup,
    /// `None` until drawn, or when the maps were made again.
    drawn: Option<ShadowKey>,
}

/// Everything a scene's shadow maps show: while it stays the same, so do
/// they, and they are not drawn again.
/// A caster as its shadow shows it: mesh, mesh revision, world, culling,
/// copies, and what places the copies' rows.
type CasterKey = (
    MeshKey,
    u64,
    [[f32; 4]; 4],
    CullMode,
    Copies,
    [[[f32; 4]; 4]; 2],
);

#[derive(Default, PartialEq)]
struct ShadowKey {
    layers: Vec<ShadowLayer>,
    casters: Vec<CasterKey>,
    /// Every copy and joint of the frame, as the casters' ranges and
    /// slots point into them.
    instances: Vec<InstanceRow>,
    joints: Vec<JointSlot>,
}

/// Which rows of the instance buffer a draw reads, and which joint slot.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Copies {
    first: u32,
    count: u32,
    joints: u32,
}

impl Copies {
    const ONE: Copies = Copies {
        first: 0,
        count: 1,
        joints: 0,
    };
}

/// A model drawn into the shadow maps.
struct Caster {
    mesh: MeshKey,
    cull: CullMode,
    copies: Copies,
    /// What its uniforms put in front of a copy's row and behind it.
    places: (Mat4, Mat4),
    extra: bool,
    world: Mat4,
    centre: Vec3,
    radius: f32,
    /// Its uniforms' slot.
    slot: u32,
}

impl std::fmt::Debug for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Target")
            .field("size", &self.size)
            .field("drawn", &self.drawn)
            .field("drawn_models", &self.drawn_models)
            .finish_non_exhaustive()
    }
}

fn attachment(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    samples: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    crate::counted::create_texture(
        device,
        &wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        },
    )
}

impl Target {
    /// A picture `size` device pixels large; a side of 0 is taken as 1.
    pub fn new(device: &wgpu::Device, renderer: &Renderer, size: [u32; 2]) -> Self {
        let size = [size[0].max(1), size[1].max(1)];
        let color = attachment(
            device,
            "ljos_3d picture",
            size,
            1,
            COLOR_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
        );
        let depth = attachment(
            device,
            "ljos_3d depth",
            size,
            1,
            DEPTH_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let color_view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
        let blit_group = crate::counted::create_bind_group(
            device,
            &wgpu::BindGroupDescriptor {
                label: Some("ljos_3d blit"),
                layout: &renderer.blit_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&color_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&renderer.blit_sampler),
                    },
                ],
            },
        );
        let frame_buffer = crate::counted::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("ljos_3d frame"),
                size: std::mem::size_of::<FrameUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let frame_group = frame_group(device, renderer, &frame_buffer, &renderer.no_shadows);
        let model_capacity = 16;
        let instances = Rows::new(device, "ljos_3d copies", wgpu::BufferUsages::VERTEX, 16);
        let joints = Rows::new(device, "ljos_3d joints", wgpu::BufferUsages::UNIFORM, 1);
        let (model_buffer, model_group) = model_slots(
            device,
            &renderer.model_layout,
            model_capacity,
            renderer.model_stride,
            &joints.buffer,
            None,
        );
        Target {
            capture: None,
            size,
            color,
            color_view,
            depth_view,
            multisample: None,
            blit_group,
            frame_buffer,
            frame_group,
            model_buffer,
            model_group,
            wire_groups: HashMap::new(),
            model_capacity,
            instances,
            joints,
            frame_written: None,
            model_slots: UniformSlots::default(),
            copies: HeldCopies::default(),
            slots_written: Vec::new(),
            slots_next: Vec::new(),
            staging: Vec::new(),
            drawn: None,
            drawn_models: 0,
            shadows: None,
            shadow_passes: 0,
            camera_depth: None,
            timer: crate::timing::Timer::new(device),
            custom_slots: Vec::new(),
            post: Buffers::default(),
            material_depth: Buffers::default(),
            screen: None,
            behind: None,
            frames: 0,
            bottom_up: false,
            upside_down: false,
        }
    }

    /// Has the picture drawn bottom row first, as GL keeps a picture,
    /// wherever nothing reads it by where on the screen it is, and the
    /// blit turn it back. A GPU lays its multisampling pattern over the
    /// rows as they lie in memory, and wgpu lays a picture's top row
    /// first on every backend: drawn so, every edge and line meets the
    /// pattern turned over and is covered otherwise than GL's own drawing
    /// covers it, Qt's on GL and a browser's WebGL. For a picture that is
    /// presented; one read back keeps wgpu's order.
    pub fn draw_bottom_up(&mut self, yes: bool) {
        if self.bottom_up != yes {
            self.bottom_up = yes;
            self.drawn = None;
        }
    }

    /// Whether the picture as last drawn lies bottom row first: what a
    /// host that reads the picture itself, rather than through the blit,
    /// has to turn.
    pub fn drawn_bottom_up(&self) -> bool {
        self.upside_down
    }

    /// How long the GPU took to draw the picture (its shadow maps and its
    /// scene pass) the last time that was read back: of a drawing one in
    /// [`crate::TIMED_EVERY`], two drawings behind it, as nothing waits for
    /// the GPU. `None` where the device was not asked for
    /// [`crate::timing_features`], or before a reading.
    pub fn last_gpu_time(&self) -> Option<std::time::Duration> {
        self.timer.as_ref().and_then(crate::timing::Timer::last)
    }

    /// [`Self::last_gpu_time`], only if it was read since the last time
    /// this was asked: a report of frames counts each reading once, while a
    /// view that is not drawn again keeps its last.
    pub fn take_gpu_time(&mut self) -> Option<std::time::Duration> {
        self.timer.as_mut().and_then(crate::timing::Timer::take)
    }

    /// How long the GPU took for the passes after the scene pass the last
    /// time that was read back: the camera's depth, ambient occlusion,
    /// effects, depth of field, glow, the final tonemap and FXAA, where
    /// the environment post-processes. Not in [`Self::last_gpu_time`].
    pub fn last_gpu_post_time(&self) -> Option<std::time::Duration> {
        self.timer
            .as_ref()
            .and_then(crate::timing::Timer::last_post)
    }

    /// [`Self::last_gpu_post_time`], only if it was read since the last
    /// time this was asked.
    pub fn take_gpu_post_time(&mut self) -> Option<std::time::Duration> {
        self.timer
            .as_mut()
            .and_then(crate::timing::Timer::take_post)
    }

    /// How many shadow maps were drawn since the target was made: a
    /// scene that keeps its casters, receivers and lights where they are
    /// draws none again.
    pub fn shadow_passes(&self) -> u64 {
        self.shadow_passes
    }

    /// Makes the shadow maps the plan needs, unless they are there, or
    /// drops them for a scene without shadows.
    fn shadows(&mut self, device: &wgpu::Device, renderer: &Renderer, plan: &Plan) {
        if plan.layers.is_empty() {
            if self.shadows.take().is_some() {
                self.frame_group =
                    frame_group(device, renderer, &self.frame_buffer, &renderer.no_shadows);
            }
            return;
        }
        let layers = shadow::layer_count(plan.layers.len());
        if self
            .shadows
            .as_ref()
            .is_some_and(|s| s.maps.size == plan.size && s.maps.layers == layers)
        {
            return;
        }
        let maps = shadow::maps(device, plan.size, layers);
        self.frame_group = frame_group(device, renderer, &self.frame_buffer, &maps);
        let (layer_buffer, layer_group) = match self.shadows.take() {
            Some(s) => (s.layer_buffer, s.layer_group),
            None => {
                let buffer = crate::counted::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some("ljos_3d shadow layers"),
                        size: shadow::MAX_LAYERS as u64 * renderer.layer_stride,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    },
                );
                let group = crate::counted::create_bind_group(
                    device,
                    &wgpu::BindGroupDescriptor {
                        label: Some("ljos_3d shadow layers"),
                        layout: &renderer.layer_layout,
                        entries: &[wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &buffer,
                                offset: 0,
                                size: wgpu::BufferSize::new(
                                    std::mem::size_of::<ShadowLayer>() as u64
                                ),
                            }),
                        }],
                    },
                );
                (buffer, group)
            }
        };
        self.shadows = Some(Shadows {
            maps,
            layer_buffer,
            layer_group,
            drawn: None,
        });
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// The picture, for a host that reads it back (a test, a reference
    /// renderer) or samples it itself.
    pub fn texture(&self) -> &wgpu::Texture {
        &self.color
    }

    /// How many models the last drawing drew: those the camera's frustum
    /// left in.
    pub fn drawn_models(&self) -> usize {
        self.drawn_models
    }

    /// The samples a pixel was drawn with last; 1 without multisampling.
    pub fn samples(&self) -> u32 {
        self.multisample.as_ref().map_or(1, |m| m.samples)
    }

    fn multisample(&mut self, device: &wgpu::Device, samples: u32, format: wgpu::TextureFormat) {
        if samples <= 1 {
            self.multisample = None;
            return;
        }
        if self
            .multisample
            .as_ref()
            .is_some_and(|m| m.samples == samples && m.format == format)
        {
            return;
        }
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let color = attachment(device, "ljos_3d samples", self.size, samples, format, usage);
        let depth = attachment(
            device,
            "ljos_3d sampled depth",
            self.size,
            samples,
            DEPTH_FORMAT,
            usage,
        );
        self.multisample = Some(Multisample {
            samples,
            format,
            color: color.create_view(&wgpu::TextureViewDescriptor::default()),
            depth: depth.create_view(&wgpu::TextureViewDescriptor::default()),
        });
    }
}

fn frame_group(
    device: &wgpu::Device,
    renderer: &Renderer,
    buffer: &wgpu::Buffer,
    maps: &shadow::Maps,
) -> wgpu::BindGroup {
    crate::counted::create_bind_group(
        device,
        &wgpu::BindGroupDescriptor {
            label: Some("ljos_3d frame"),
            layout: &renderer.frame_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&maps.array),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&renderer.shadow_sampler),
                },
            ],
        },
    )
}

fn uniform_layout(device: &wgpu::Device, label: &str, dynamic: bool) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

fn model_slots(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    capacity: u64,
    stride: u64,
    joints: &wgpu::Buffer,
    corners: Option<&wgpu::TextureView>,
) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buffer = crate::counted::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some("ljos_3d models"),
            size: capacity * stride,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        },
    );
    let group = model_group(device, layout, &buffer, joints, corners);
    (buffer, group)
}

fn model_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    models: &wgpu::Buffer,
    joints: &wgpu::Buffer,
    corners: Option<&wgpu::TextureView>,
) -> wgpu::BindGroup {
    let corners = corners.map(|view| wgpu::BindGroupEntry {
        binding: 2,
        resource: wgpu::BindingResource::TextureView(view),
    });
    let entries = [
        wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: models,
                offset: 0,
                size: wgpu::BufferSize::new(std::mem::size_of::<ModelUniform>() as u64),
            }),
        },
        wgpu::BindGroupEntry {
            binding: 1,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: joints,
                offset: 0,
                size: wgpu::BufferSize::new(JOINT_SLOT),
            }),
        },
    ];
    let entries: Vec<_> = entries.into_iter().chain(corners).collect();
    crate::counted::create_bind_group(
        device,
        &wgpu::BindGroupDescriptor {
            label: Some("ljos_3d models"),
            layout,
            entries: &entries,
        },
    )
}

/// The textures, and as many samplers, one pipeline may bind on GL, which
/// WebGL 2 draws with: wgpu numbers every texture of every group of a
/// pipeline layout into one table of 16 units, whether a stage reads it or
/// not. WebGPU counts by stage and allows 16 to each.
pub(crate) const GL_TEXTURE_UNITS: u32 = 16;

/// [`GL_TEXTURE_UNITS`] where `device` draws on GL; there is no such sum
/// to keep to on another backend.
fn texture_units(device: &wgpu::Device) -> Option<u32> {
    (device.adapter_info().backend == wgpu::Backend::Gl).then_some(GL_TEXTURE_UNITS)
}

/// The textures and the samplers among `entries`, each one unit.
fn units(entries: &[wgpu::BindGroupLayoutEntry]) -> (u32, u32) {
    entries.iter().fold((0, 0), |(t, s), e| match e.ty {
        wgpu::BindingType::Texture { .. } | wgpu::BindingType::StorageTexture { .. } => (t + 1, s),
        wgpu::BindingType::Sampler(_) => (t, s + 1),
        _ => (t, s),
    })
}

/// The textures a wireframe's edges bind, with the lightmap or without.
fn edge_textures(lightmap: bool) -> u32 {
    [
        units(&shadow::frame_entries()).0,
        units(&gpu_extra::model_entries(true)).0,
        units(&maps::layout_entries(lightmap)).0,
        units(&ibl::probe_entries()).0,
    ]
    .iter()
    .sum()
}

/// The six planes of what `view_proj` sees, each `(normal, d)` with the
/// inside where `normal · p + d >= 0`; normals of unit length. Read off
/// the matrix's rows, with wgpu's depth of 0 to 1.
fn frustum(view_proj: &Mat4) -> [[f32; 4]; 6] {
    let m = &view_proj.0;
    let row = |r: usize| [m[0][r], m[1][r], m[2][r], m[3][r]];
    let (r0, r1, r2, r3) = (row(0), row(1), row(2), row(3));
    let add = |a: [f32; 4], b: [f32; 4], s: f32| {
        [
            a[0] + s * b[0],
            a[1] + s * b[1],
            a[2] + s * b[2],
            a[3] + s * b[3],
        ]
    };
    let mut planes = [
        add(r3, r0, 1.0),
        add(r3, r0, -1.0),
        add(r3, r1, 1.0),
        add(r3, r1, -1.0),
        r2,
        add(r3, r2, -1.0),
    ];
    for p in &mut planes {
        let l = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        if l > 0.0 {
            for c in p.iter_mut() {
                *c /= l;
            }
        }
    }
    planes
}

/// Whether a sphere is wholly outside one of the planes.
fn outside(planes: &[[f32; 4]; 6], centre: Vec3, radius: f32) -> bool {
    planes
        .iter()
        .any(|p| p[0] * centre.x + p[1] * centre.y + p[2] * centre.z + p[3] < -radius)
}

/// The longest a unit vector becomes under `world`: what a bounding
/// sphere's radius is scaled by.
pub(crate) fn largest_scale(world: &Mat4) -> f32 {
    (0..3)
        .map(|c| {
            let v = world.0[c];
            (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
        })
        .fold(0.0, f32::max)
}

fn transform_point(m: &Mat4, p: Vec3) -> Vec3 {
    m.transform_vector(p) + m.translation()
}

fn light_uniform(light: &Light, world: &Mat4) -> LightUniform {
    let (color, brightness, _) = light.common();
    let c = color.to_linear();
    let p = world.translation();
    let d = world.forward();
    let mut u = LightUniform {
        position: [p.x, p.y, p.z, 0.0],
        direction: [d.x, d.y, d.z, 0.0],
        color: [c[0] * brightness, c[1] * brightness, c[2] * brightness, 0.0],
        fade: [1.0, 0.0, 0.0, 0.0],
        shadow: [-1.0, 0.0, 0.0, 0.0],
        shadow2: [0.0; 4],
    };
    match *light {
        Light::Directional { .. } => {}
        Light::Point { fade, .. } => {
            u.position[3] = 1.0;
            u.fade = [
                fade.constant,
                fade.linear * 0.01,
                fade.quadratic * 0.0001,
                0.0,
            ];
        }
        Light::Spot {
            fade,
            cone_angle,
            inner_cone_angle,
            ..
        } => {
            u.position[3] = 2.0;
            u.fade = [
                fade.constant,
                fade.linear * 0.01,
                fade.quadratic * 0.0001,
                0.0,
            ];
            let outer = cone_angle.clamp(0.0, 180.0);
            let inner = inner_cone_angle.clamp(0.0, outer);
            u.direction[3] = (outer * 0.5).to_radians().cos();
            u.color[3] = (inner * 0.5).to_radians().cos();
        }
    }
    u
}

fn model_uniform(material: &Material, world: &Mat4) -> ModelUniform {
    let mut u = ModelUniform {
        world: world.0,
        normal: world.normal_matrix().0,
        base: [0.0; 4],
        emissive: [0.0; 4],
        params: [0.0; 4],
        params2: [-1.0, 0.0, 0.0, 0.0],
        uv: [[0.0; 4]; maps::MAPS * 2],
        maps: [0; 4],
        map_params: [1.0, 1.0, 1.0, 0.0],
        shine: [1.0, 0.0, 0.04, 5.0],
        edge: [1.0, 0.0, 0.0, 0.0],
        coat_edge: [5.0, 1.0, 0.0, 0.0],
        tint: [1.0, 1.0, 1.0, 0.0],
        flags: [u32::MAX, 0, 0, 0],
        ambient: [0.0; 4],
        probe: [0.0; 4],
        mirror_at: [0.0; 4],
        mirror_min: [0.0; 4],
        mirror_max: [0.0; 4],
        copies_global: Mat4::IDENTITY.0,
        copies_back: Mat4::IDENTITY.0,
        gloss: [0.0; 4],
        masks: [0; 4],
    };
    for (i, slot) in maps::slots(material).iter().enumerate() {
        let Some((texture, _)) = slot else {
            continue;
        };
        u.maps[0] |= 1 << i;
        if texture.uv_set > 0 {
            u.maps[2] |= 1 << i;
        }
        let [r0, r1] = texture.uv.rows();
        u.uv[i * 2] = [r0[0], r0[1], r0[2], 0.0];
        u.uv[i * 2 + 1] = [r1[0], r1[1], r1[2], 0.0];
    }
    let lit = |l: Lighting| f32::from(u8::from(l == Lighting::Fragment));
    match material {
        Material::Default(m) => {
            u.base = m.diffuse_color.to_linear();
            u.params[0] = lit(m.lighting);
            u.params2[1] = m.specular_amount.clamp(0.0, 1.0);
            u.params2[2] = m.specular_roughness.clamp(0.0, 1.0);
            u.maps[1] = m.opacity_channel.index() << 6
                | u32::from(m.invert_opacity_map_value) << 8
                | u32::from(m.specular_in_light_color) << 10;
            u.map_params[0] = m.bump_amount;
            u.emissive = [m.emissive[0], m.emissive[1], m.emissive[2], 0.0];
            let tint = m.specular_tint.to_linear();
            u.tint = [tint[0], tint[1], tint[2], 0.0];
            u.shine[2] = ((m.index_of_refraction - 1.0) / (m.index_of_refraction + 1.0)).powi(2);
            u.shine[3] = m.fresnel_power;
            u.flags[1] = u32::from(m.vertex_colors);
            u.base[3] = material.alpha().clamp(0.0, 1.0);
        }
        Material::Principled(m) => {
            let c = m.base_color.to_linear();
            // A solid surface's colour alpha only cuts it out; its opacity
            // still lays it over what is behind, as Qt draws it.
            let solid = matches!(m.alpha_mode, AlphaMode::Opaque | AlphaMode::Mask);
            let alpha = match m.alpha_mode {
                AlphaMode::Opaque => 1.0,
                AlphaMode::Mask => m.base_color.a.clamp(0.0, 1.0),
                _ => material.alpha().clamp(0.0, 1.0),
            };
            u.base = [c[0], c[1], c[2], alpha];
            u.emissive = [m.emissive[0], m.emissive[1], m.emissive[2], 0.0];
            u.params = [
                lit(m.lighting),
                1.0,
                m.metalness.clamp(0.0, 1.0),
                m.roughness.clamp(0.0, 1.0),
            ];
            if m.alpha_mode == AlphaMode::Mask {
                u.params2[0] = m.alpha_cutoff.max(0.0);
            }
            let maps = &m.maps;
            u.maps[1] = maps.metalness_channel.index()
                | maps.roughness_channel.index() << 2
                | maps.occlusion_channel.index() << 4
                | maps.opacity_channel.index() << 6
                | u32::from(maps.invert_opacity_map_value) << 8
                | u32::from(solid) << 9;
            if solid {
                u.params2[2] = m.opacity.clamp(0.0, 1.0);
            }
            u.map_params = [
                maps.normal_strength,
                // With no picture nothing is taken away, whatever the amount.
                maps.occlusion
                    .as_ref()
                    .map_or(1.0, |_| maps.occlusion_amount.clamp(0.0, 1.0)),
                1.0,
                0.0,
            ];
            let s = &maps.surface;
            let ior = s.index_of_refraction;
            let f0 = ((ior - 1.0) / (ior + 1.0)).powi(2);
            u.shine = [
                s.specular_amount.clamp(0.0, 1.0),
                s.specular_tint.clamp(0.0, 1.0),
                f0,
                s.fresnel.power,
            ];
            u.edge = [
                s.fresnel.scale,
                s.fresnel.bias,
                s.clearcoat_amount.clamp(0.0, 1.0),
                s.clearcoat_roughness.clamp(0.0, 1.0),
            ];
            u.coat_edge = [
                s.clearcoat_fresnel.power,
                s.clearcoat_fresnel.scale,
                s.clearcoat_fresnel.bias,
                s.transmission_factor.clamp(0.0, 1.0),
            ];
            u.tint[3] = s.height_amount;
            u.tint[0] = maps.clearcoat_normal_strength;
            u.flags[1] = u32::from(s.vertex_colors);
            u.flags[2] = s.height_samples[0].min(0xffff) | s.height_samples[1].min(0xffff) << 16;
            u.flags[3] = maps.transmission_channel.index()
                | maps.height_channel.index() << 2
                | maps.clearcoat_channel.index() << 4
                | maps.clearcoat_roughness_channel.index() << 6;
            if let Some(sg) = &s.specular_glossy {
                // The shader reads `params.w` as glossiness here.
                u.params[1] = 2.0;
                u.gloss = [sg.specular[0], sg.specular[1], sg.specular[2], 0.0];
                let single =
                    |c: Option<Channel>, bit: u32| c.map_or(0, |c| (1 | c.index() << 1) << bit);
                u.maps[1] |= single(sg.albedo_channel, 11)
                    | single(sg.specular_channel, 14)
                    | single(sg.emissive_channel, 17);
                if s.vertex_colors {
                    u.masks = sg.masks;
                }
            }
        }
        // Its snippets read only the matrices and whether it takes shadows.
        Material::Custom(_) => u.base = [1.0; 4],
    }
    u
}

/// How a surface is laid over what is behind it. The shader's colours are
/// premultiplied, which is what these factors take.
fn blend_state(mode: BlendMode) -> wgpu::BlendState {
    use wgpu::{BlendComponent, BlendFactor, BlendOperation, BlendState};
    let color = |src_factor, dst_factor| BlendComponent {
        src_factor,
        dst_factor,
        operation: BlendOperation::Add,
    };
    let alpha = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::OneMinusSrcAlpha,
        operation: BlendOperation::Add,
    };
    match mode {
        BlendMode::SourceOver => BlendState::PREMULTIPLIED_ALPHA_BLENDING,
        BlendMode::Screen => BlendState {
            color: color(BlendFactor::One, BlendFactor::OneMinusSrc),
            alpha,
        },
        BlendMode::Multiply => BlendState {
            color: color(BlendFactor::Dst, BlendFactor::OneMinusSrcAlpha),
            alpha,
        },
    }
}

/// Writes the environment's fog and whether highlights are widened.
/// A depth fog with no far of its own is whole at the camera's far clip.
/// A far clip plane as the GPU is given it: one at infinity, an infinite
/// projection's, as the largest number, which divides to nothing as
/// infinity does without a shader compiler folding it into a NaN.
fn finite_far(far: f32) -> f32 {
    far.min(f32::MAX)
}

/// What the shaders unproject a point of the view with: the exact inverse
/// of `proj`, whatever its scale as a whole, as a custom material may read
/// it without a divide by `w`. Where that inverse's entries are more than
/// an f32 holds, the projective one, right up to its scale; the identity
/// only for a projection with neither.
fn unprojection(proj: &Mat4) -> Mat4 {
    proj.inverse()
        .or_else(|| proj.inverse_projective())
        .unwrap_or(Mat4::IDENTITY)
}

/// The sky's unprojection: from a point of the view to the direction the
/// camera looks through it, turned with the camera but not moved with it.
/// The sky divides by `w`, so it takes the projective inverse, whose
/// entries lie near 1 whatever the projection's scale: the exact one's of
/// a projection scaled by 2^-80 overflow the shader's products.
fn sky_unprojection(proj: &Mat4, view: &Mat4) -> Mat4 {
    let mut turn = *view;
    turn.0[3] = [0.0, 0.0, 0.0, 1.0];
    (*proj * turn)
        .inverse_projective()
        .unwrap_or(Mat4::IDENTITY)
}

/// The way the parallel rays of the orthographic projection `proj` run
/// through the scene, for a camera placed at `world`: from a point of the
/// near plane to the far plane's point under it. A custom projection may
/// shear them off the camera's forward. `None` for one with no inverse.
fn parallel_rays(proj: &Mat4, world: &Mat4) -> Option<Vec3> {
    let inv = proj.inverse_projective()?;
    let at = |depth: f32| {
        let [x, y, z, w] = inv.project(Vec3::new(0.0, 0.0, depth));
        (w != 0.0).then(|| Vec3::new(x, y, z) * (1.0 / w))
    };
    let along = world.transform_vector(at(1.0)? - at(0.0)?).normalized();
    (along.length() > 0.0 && along.x.is_finite() && along.y.is_finite() && along.z.is_finite())
        .then_some(along)
}

fn fog_uniforms(frame: &mut FrameUniform, environment: &Environment, clip_far: f32) {
    frame.fog_transmit[2] = f32::from(u8::from(environment.specular_aa));
    let Some(fog) = &environment.fog else {
        return;
    };
    let c = fog.color.to_linear();
    frame.fog = [c[0], c[1], c[2], fog.density];
    if let Some([near, far, curve]) = fog.depth {
        let far = if far > 0.0 { far } else { clip_far };
        frame.fog_depth = [near, far, curve, 1.0];
    }
    if let Some([least, most, curve]) = fog.height {
        frame.fog_height = [least, most, curve, 1.0];
    }
    if let Some(curve) = fog.transmit {
        frame.fog_transmit[0] = curve;
        frame.fog_transmit[1] = 1.0;
    }
}

fn pick_samples(counts: &[u32], wanted: u32) -> u32 {
    if wanted <= 1 {
        return 1;
    }
    let more = || counts.iter().copied().filter(|&n| n > 1);
    more()
        .filter(|&n| n <= wanted)
        .max()
        .or_else(|| more().min())
        .unwrap_or(1)
}

/// Writes the slots whose uniforms in `target.slots_next` differ from what
/// the buffer holds, a run of neighbours in one write.
fn write_slots(queue: &wgpu::Queue, target: &mut Target, stride: u64) {
    let size = std::mem::size_of::<ModelUniform>();
    let stride = stride as usize;
    let uniforms = &target.slots_next;
    let written = &target.slots_written;
    let changed = |i: usize| written.get(i) != Some(&uniforms[i]);
    let mut i = 0;
    while i < uniforms.len() {
        if !changed(i) {
            i += 1;
            continue;
        }
        let start = i;
        while i < uniforms.len() && changed(i) {
            i += 1;
        }
        let staging = &mut target.staging;
        staging.clear();
        staging.resize((i - start - 1) * stride + size, 0);
        for (k, uniform) in uniforms[start..i].iter().enumerate() {
            staging[k * stride..k * stride + size].copy_from_slice(bytemuck::bytes_of(uniform));
        }
        crate::counted::write_buffer(
            queue,
            &target.model_buffer,
            (start * stride) as u64,
            staging,
        );
    }
    // What was written is what the buffer holds now, and what it held is
    // the room the next frame's are made in.
    std::mem::swap(&mut target.slots_written, &mut target.slots_next);
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum MeshKey {
    Primitive(Primitive),
    Custom(u64),
}

/// A model's draw, or that of models drawn as one. Small and copied: a
/// frame's draws are made in the room the last frame's left, and put in
/// their order by sorting keys ([`draw_key`]), not them.
#[derive(Clone, Copy)]
struct Draw {
    mesh: MeshKey,
    /// The mesh as the passes that do not run a custom material's program
    /// draw it: `mesh`, but for a program that goes towards its targets
    /// itself.
    shape: MeshKey,
    /// A custom material's pipeline, which binds in place of the maps.
    custom: Option<Custom>,
    /// The material's maps, as every pass but the lit one binds them.
    maps: GroupId,
    /// The maps as the lit pass binds them: `maps`, but for a wireframe on
    /// GL (Renderer::unbaked_edges), whose pipeline has no room for the
    /// lightmap's binding.
    lit_maps: GroupId,
    key: PipelineKey,
    /// Where its uniforms are in the frame's list of them.
    uniform: u32,
    /// Where its uniforms are in the target's buffer.
    slot: u32,
    copies: Copies,
    /// How far in front of the camera: blended models are drawn from the
    /// farthest.
    depth: f32,
    /// The box it takes in the scene: where it may meet another.
    reach: batch::Reach,
    /// The material's own light probe, bound for it in place of the scene's.
    probe: Option<Bound>,
    /// Whether a depth bias orders it: drawn last of those at one depth,
    /// it is the one seen there.
    biased: bool,
    /// Where it is in the scene's declaration order, which the depth sort
    /// keeps among those at one depth.
    order: u32,
    /// The model drawn, or the first of those drawn with it as one.
    node: NodeId,
    /// How many models it draws.
    models: u32,
}

/// What a draw knows of its custom material.
#[derive(Clone, Copy)]
struct Custom {
    key: MaterialKey,
    /// Where the material is in the frame's list of them.
    material: u32,
    reads_depth: bool,
}

/// Which of a frame's runs of draws a draw is in, in the order they are
/// drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pass {
    /// What nothing is seen through, nearest first, as Qt has it: where
    /// one does not hide, the farther is drawn over it.
    Opaque,
    /// What reads the picture, from the farthest in, before all that is
    /// seen through however far each is, as Qt has it. Of two as far, the
    /// opaque one goes first.
    Reading { blends: bool },
    /// What is seen through, from the farthest in: each blends over what
    /// is behind it.
    Blended,
}

impl Pass {
    /// The run of a draw that `blends` or not and `reads` the picture or not.
    fn of(blends: bool, reads: bool) -> Pass {
        match (blends, reads) {
            (false, false) => Pass::Opaque,
            (blends, true) => Pass::Reading { blends },
            (true, false) => Pass::Blended,
        }
    }
}

/// Where a draw goes among a frame's: by its run, then its depth, then
/// where it is in the scene's declaration order, which keeps the tree's
/// order where two are as far. No two draws have one key, so sorting the
/// keys puts the draws where stable sorts of them by depth did, and the
/// draws themselves, many times the size, are moved once.
fn draw_key(pass: Pass, depth: f32, index: u32) -> u128 {
    // The float's bits, turned so that as integers they are in
    // `f32::total_cmp`'s order.
    let bits = depth.to_bits();
    let nearer = if bits & 0x8000_0000 != 0 {
        !bits
    } else {
        bits | 0x8000_0000
    };
    let (run, depth, blends) = match pass {
        Pass::Opaque => (0u8, nearer, false),
        Pass::Reading { blends } => (1, !nearer, blends),
        Pass::Blended => (2, !nearer, false),
    };
    (u128::from(run) << 96)
        | (u128::from(depth) << 64)
        | (u128::from(blends) << 32)
        | u128::from(index)
}

/// Whether the draw `key` is of is in the first run, [`Pass::Opaque`].
fn opaque_key(key: u128) -> bool {
    key >> 96 == 0
}

/// Where in the scene's declaration order the draw `key` is of is.
fn key_index(key: u128) -> usize {
    key as u32 as usize
}

/// The lists a frame is drawn from, kept from frame to frame: of a
/// thousand models, the draws and their uniforms are megabytes, which made
/// again and grown each frame were most of what preparing one asked of the
/// allocator.
#[derive(Default)]
struct Lists {
    /// The frame's draws, in the scene's declaration order.
    listed: Vec<Draw>,
    /// Where each goes ([`draw_key`]).
    keys: Vec<u128>,
    /// The draws in the order they are drawn, those drawn as one in one.
    draws: Vec<Draw>,
    /// Every model's uniforms and slot, drawn or not, and those of the
    /// models drawn as one.
    uniforms: Vec<(u32, ModelUniform)>,
    casters: Vec<Caster>,
    bounds: Vec<(Vec3, f32)>,
    rows: Vec<InstanceRow>,
    joint_slots: Vec<JointSlot>,
    batch: BatchRoom,
}

impl Lists {
    fn clear(&mut self) {
        self.listed.clear();
        self.keys.clear();
        self.draws.clear();
        self.uniforms.clear();
        self.casters.clear();
        self.bounds.clear();
        self.rows.clear();
        self.joint_slots.clear();
    }
}

/// What a slot in a target's model buffer holds the uniforms of: a model,
/// or the models drawn as one with it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum UniformKey {
    Model(NodeId),
    Batch(NodeId),
}

/// What draws are drawn as one by: the same mesh, pipeline and maps, and
/// uniforms the same but for where each model is and its colour, those
/// hashed ([`unplaced`]).
type BatchKey = (MeshKey, PipelineKey, GroupId, u64);

/// A model's uniforms but for its place and colour, which a row of the
/// instance buffer carries for the models drawn as one: the shader puts
/// the row's place in front of the uniforms' and multiplies the row's
/// colour into the uniforms' base, so the same figures come out.
fn unplaced(u: &ModelUniform) -> ModelUniform {
    ModelUniform {
        world: Mat4::IDENTITY.0,
        normal: Mat4::IDENTITY.0,
        base: [1.0; 4],
        ..*u
    }
}

/// Where in a model's uniforms what [`unplaced`] keeps begins: the place
/// and colour come first, so what models drawn as one share is the rest,
/// read where it is rather than copied out.
const SHARED: usize = std::mem::offset_of!(ModelUniform, emissive);
const _: () = assert!(
    std::mem::offset_of!(ModelUniform, world) < SHARED
        && std::mem::offset_of!(ModelUniform, normal) < SHARED
        && std::mem::offset_of!(ModelUniform, base) < SHARED
        && SHARED.is_multiple_of(8)
        && size_of::<ModelUniform>().is_multiple_of(8)
);

/// What models drawn as one share of `u`'s uniforms.
fn shared(u: &ModelUniform) -> &[u8] {
    &bytemuck::bytes_of(u)[SHARED..]
}

/// What `draw` is drawn as one with others by, or `None` for a draw drawn
/// alone. The models of a batch are drawn in one order, so only those whose
/// order the depth test has the last word on are drawn together. It passes
/// at equal depth, so of two surfaces in one place the one drawn last shows,
/// and a depth bias is how a scene says which: a biased model draws alone.
/// What a row cannot carry draws alone too: a model's own copies, a skin,
/// morphs or vertex colours, a light probe of its own, a program reading
/// its own uniforms.
fn batch_key(draw: &Draw, uniforms: &[(u32, ModelUniform)]) -> Option<BatchKey> {
    let alone = draw.custom.is_some()
        || draw.copies != Copies::ONE
        || draw.key.extra
        || draw.probe.is_some()
        || draw.biased
        || !draw.key.depth_write
        || !draw.key.depth_test;
    if alone {
        return None;
    }
    // FNV-1a over four lanes of eight bytes: a thousand models' uniforms are
    // hashed each frame, the lanes do not wait on each other, and a
    // collision only costs the comparison `batched` makes.
    let mut lanes = [0xcbf2_9ce4_8422_2325_u64; 4];
    for chunk in shared(&uniforms[draw.uniform as usize].1).chunks(32) {
        for (lane, word) in lanes.iter_mut().zip(chunk.chunks(8)) {
            let word = u64::from_le_bytes(word.try_into().expect("eight bytes"));
            *lane = (*lane ^ word).wrapping_mul(0x0100_0000_01b3);
        }
    }
    let hash = lanes.iter().fold(0, |h: u64, &l| h.rotate_left(17) ^ l);
    Some((draw.mesh, draw.key, draw.maps, hash))
}

/// What [`batched`] works in, kept with the frame's lists.
#[derive(Default)]
struct BatchRoom {
    batching: batch::Batching<BatchKey>,
    keys: Vec<Option<BatchKey>>,
    reach: Vec<batch::Reach>,
    order: Vec<u32>,
    /// The draws that are the firsts of their groups, and each group's
    /// model first declared.
    nearest: Vec<usize>,
    leads: Vec<NodeId>,
    /// The groups of more than one, in their models' declaration order,
    /// and each group's first row.
    laid_out: Vec<usize>,
    first_row: Vec<u32>,
}

/// Draws those of `draws` [`batch_key`] finds alike as one, where the
/// nearest of them is: each model's place and colour in a row of `rows`, and
/// the uniforms they share in a slot of their own, at the end of `uniforms`.
fn batched(
    draws: &mut Vec<Draw>,
    rows: &mut Vec<InstanceRow>,
    slots: &mut UniformSlots<UniformKey>,
    uniforms: &mut Vec<(u32, ModelUniform)>,
    room: &mut BatchRoom,
) {
    let BatchRoom {
        batching,
        keys,
        reach,
        order,
        nearest,
        leads,
        laid_out,
        first_row,
    } = room;
    // A batch is drawn where its nearest is, before what is drawn between
    // its models, and its rows are in their declaration order; the depth
    // test lets the one drawn last show where two are as deep. So no batch
    // reaches across a draw drawn alone, which may be the one seen there (a
    // depth bias says so without moving it, a draw that writes no depth is
    // seen by its order), nor turns round two models that may meet.
    keys.clear();
    keys.extend(draws.iter().map(|d| batch_key(d, uniforms)));
    let uniform = |i: usize| &uniforms[draws[i].uniform as usize].1;
    let alike = |a: usize, b: usize| keys[a] == keys[b] && shared(uniform(a)) == shared(uniform(b));
    reach.clear();
    reach.extend(draws.iter().map(|d| d.reach));
    order.clear();
    order.extend(draws.iter().map(|d| d.order));
    batching.firsts(keys, alike, reach, order);
    batching.group();
    let groups = batching.len();
    if groups == draws.len() {
        return;
    }
    // A group is drawn where its nearest is; its rows are laid out in the
    // scene's declaration order, which a camera that moves changes neither
    // within a batch nor between batches. The rows are then written again
    // only when a model moves or a batch gains or loses one. Two that may
    // meet and came in the other order are not in one batch (`firsts`).
    // No two draws are declared at one place, so the sorts are exact.
    nearest.clear();
    leads.clear();
    for g in 0..groups {
        let members = batching.members(g);
        nearest.push(members[0]);
        members.sort_unstable_by_key(|&i| draws[i].order);
        leads.push(draws[members[0]].node);
    }
    laid_out.clear();
    laid_out.extend((0..groups).filter(|&g| batching.members(g).len() > 1));
    laid_out.sort_unstable_by_key(|&g| draws[batching.members(g)[0]].order);
    first_row.clear();
    first_row.resize(groups, 0);
    for &g in laid_out.iter() {
        first_row[g] = rows.len() as u32;
        rows.extend(batching.members(g).iter().map(|&i| {
            let u = &uniforms[draws[i].uniform as usize].1;
            InstanceRow::new(&Mat4(u.world), u.base, [0.0; 4])
        }));
    }
    // A group's nearest is its first draw, so the groups' nearest come in
    // the draws' order: each draw kept is a group's, in place.
    let (mut at, mut g) = (0, 0);
    draws.retain_mut(|draw| {
        let kept = nearest.get(g) == Some(&at);
        at += 1;
        if !kept {
            return false;
        }
        let count = batching.members(g).len();
        if count > 1 {
            let shared = unplaced(&uniforms[draw.uniform as usize].1);
            draw.slot = slots.slot(UniformKey::Batch(leads[g]));
            draw.uniform = uniforms.len() as u32;
            uniforms.push((draw.slot, shared));
            draw.copies = Copies {
                first: first_row[g],
                count: count as u32,
                joints: 0,
            };
            draw.models = count as u32;
        }
        g += 1;
        true
    });
}

/// Masks the lights scoped away from model `id` and adds the ambient of the
/// ones it is inside.
fn scope_uniform(
    u: &mut ModelUniform,
    scene: &Scene,
    id: NodeId,
    scoped: &[(NodeId, u32, [f32; 4])],
) {
    for &(scope, bit, ambient) in scoped {
        if inside(scene, id, scope) {
            for (sum, c) in u.ambient.iter_mut().zip(ambient) {
                *sum += c;
            }
        } else {
            u.flags[0] &= !bit;
        }
    }
}

/// Whether node `id` is `scope` or below it.
fn inside(scene: &Scene, id: NodeId, scope: NodeId) -> bool {
    let mut at = Some(id);
    while let Some(n) = at {
        if n == scope {
            return true;
        }
        at = scene.node(n).and_then(Node::parent);
    }
    false
}

/// Whether any of the `count` lights reaches model `id`: one that lights
/// the whole scene, or one scoped to a node it is inside.
fn lit(scene: &Scene, id: NodeId, count: usize, scoped: &[(NodeId, u32, [f32; 4])]) -> bool {
    count > scoped.len() || scoped.iter().any(|&(scope, ..)| inside(scene, id, scope))
}

/// The lit shader, with the tone mapping it shares with the sky box.
const LIT_WGSL: &str = concat!(
    include_str!("shaders/tone.wgsl"),
    include_str!("shaders/lit.wgsl")
);
const SHADOW_WGSL: &str = include_str!("shaders/shadow.wgsl");
const SKY_WGSL: &str = concat!(
    include_str!("shaders/tone.wgsl"),
    include_str!("shaders/sky.wgsl")
);

/// Bytes a [`Renderer`]'s textures take on its device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextureBytes {
    /// The materials' maps, mipmaps included.
    pub maps: u64,
    /// The light probes' prefiltered radiance and irradiance.
    pub probes: u64,
}

/// What is all round the scene, as the frame tells the shaders of it: a
/// light probe, or a sky drawn by a SkyMaterial.
struct Around {
    exposure: f32,
    horizon: f32,
    orientation: Vec3,
    skybox_blur: f32,
}

impl Around {
    fn probe(probe: &LightProbe) -> Self {
        Around {
            exposure: probe.exposure,
            horizon: probe.horizon,
            orientation: probe.orientation,
            skybox_blur: probe.skybox_blur,
        }
    }

    /// A probe's settings are the light probe's alone: a sky is as its
    /// shader draws it.
    fn sky(sky: &crate::custom::Sky) -> Self {
        Around {
            exposure: 1.0,
            horizon: 0.0,
            orientation: Vec3::ZERO,
            skybox_blur: sky.blur,
        }
    }
}

fn environment_uniforms(
    frame: &mut FrameUniform,
    environment: &Environment,
    probe: Option<Around>,
    bound: Bound,
    (last_level, rough_level): (f32, f32),
) {
    let mode = match environment.tonemap {
        Tonemap::None => 0.0,
        Tonemap::Linear => 1.0,
        Tonemap::Aces => 2.0,
        Tonemap::HejlDawson => 3.0,
        Tonemap::Filmic => 4.0,
    };
    // Without tone mapping the light is written as it is: no exposure,
    // the probe's included.
    frame.tone = [
        mode,
        environment.exposure.max(0.0),
        environment.white_point,
        0.0,
    ];
    frame.probe_rot = Mat4::IDENTITY.0;
    let Some(probe) = probe else {
        return;
    };
    let exposure = if environment.tonemap == Tonemap::None {
        1.0
    } else {
        probe.exposure.max(0.0)
    };
    frame.env = [
        exposure,
        probe.horizon.clamp(0.0, 1.0),
        last_level,
        f32::from(u8::from(bound != Bound::None)),
    ];
    // A sky blurred wholly is the first level that is wholly rough, and one
    // blurred by half is halfway to it.
    frame.tone[3] = probe.skybox_blur.clamp(0.0, 1.0) * rough_level;
    frame.ambient[3] = rough_level;
    let turn = Mat4::from_trs(
        Vec3::ZERO,
        Quat::from_euler_degrees(probe.orientation),
        Vec3::ONE,
    );
    // The way looked along is turned by it, not back: as Qt reads a probe.
    frame.probe_rot = turn.0;
}

impl Renderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let frame_layout = shadow::frame_layout(device);
        let layer_layout = uniform_layout(device, "ljos_3d shadow layer", true);
        let model_layout = gpu_extra::model_layout(device, false);
        let edge_model_layout = gpu_extra::model_layout(device, true);
        let maps = Maps::new(device);
        let ibl = Ibl::new(device);
        let unbaked_edges = texture_units(device).is_some_and(|units| edge_textures(true) > units);
        let shader = crate::counted::create_shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("ljos_3d lit"),
                source: wgpu::ShaderSource::Wgsl(LIT_WGSL.into()),
            },
        );
        let sky_shader = crate::counted::create_shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("ljos_3d sky"),
                source: wgpu::ShaderSource::Wgsl(SKY_WGSL.into()),
            },
        );
        // The sky box shares the layout, so that switching to it and back
        // keeps every group bound.
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ljos_3d lit"),
            bind_group_layouts: &[
                Some(&frame_layout),
                Some(&model_layout),
                Some(&maps.layout),
                Some(&ibl.layout),
            ],
            immediate_size: 0,
        });
        let edge_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ljos_3d lit edges"),
            bind_group_layouts: &[
                Some(&frame_layout),
                Some(&edge_model_layout),
                Some(if unbaked_edges {
                    &maps.unbaked_layout
                } else {
                    &maps.layout
                }),
                Some(&ibl.layout),
            ],
            immediate_size: 0,
        });
        let align = u64::from(device.limits().min_uniform_buffer_offset_alignment);
        let size = std::mem::size_of::<ModelUniform>() as u64;
        let model_stride = size.div_ceil(align) * align;
        let size = std::mem::size_of::<ShadowLayer>() as u64;
        let layer_stride = size.div_ceil(align) * align;
        let shadow_shader = crate::counted::create_shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("ljos_3d shadow"),
                source: wgpu::ShaderSource::Wgsl(SHADOW_WGSL.into()),
            },
        );
        let shadow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ljos_3d shadow"),
            bind_group_layouts: &[Some(&layer_layout), Some(&model_layout)],
            immediate_size: 0,
        });
        let blit_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ljos_3d blit"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        // The picture is drawn at the view's size in device pixels, so it
        // lands one texel per pixel; linear only matters for a view placed
        // off the pixel grid.
        let blit_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ljos_3d blit"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Renderer {
            shader,
            pipeline_layout,
            edge_pipeline_layout,
            pipelines: HashMap::new(),
            frame_layout,
            model_layout,
            edge_model_layout,
            unbaked_edges,
            model_stride,
            meshes: HashMap::new(),
            custom: HashMap::new(),
            custom_uploads: 0,
            blit_layout,
            blit_sampler,
            blits: HashMap::new(),
            maps,
            ibl,
            sky_shader,
            skies: HashMap::new(),
            programs: Programs::new(device),
            post: Pipes::new(device),
            // Half floats, where they turn out to be there, on the first frame.
            screen: crate::screen::Pipes::new(device, false),
            // WebGPU has half floats to draw into and filter; a host on
            // another backend says whether it has with
            // `use_adapter_formats`.
            probes: true,
            batching: true,
            polygon_lines: true,
            settings: 0,
            lists: Lists::default(),
            mirrors: HashMap::new(),
            // What WebGPU promises every device for these formats.
            sample_counts: vec![1, 4],
            shadow_shader,
            shadow_layout,
            layer_layout,
            layer_stride,
            shadow_pipelines: HashMap::new(),
            surfaces: gbuffer::Surfaces::default(),
            shadow_sampler: shadow::sampler(device),
            no_shadows: shadow::maps(device, 1, shadow::layer_count(0)),
            no_corners: gpu_extra::no_corners(device),
        }
    }

    /// Takes the sample counts `adapter` has for the picture's and the
    /// depth's formats, beyond the 1 and 4 every device has. Counts other
    /// than those need the device to have been asked for
    /// `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES`; without it, nothing
    /// changes.
    pub fn use_adapter_sample_counts(&mut self, adapter: &wgpu::Adapter, device: &wgpu::Device) {
        if !device
            .features()
            .contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES)
        {
            return;
        }
        let takes = |format: wgpu::TextureFormat, n: u32| {
            let f = adapter.get_texture_format_features(format);
            f.flags.sample_count_supported(n)
                && (n == 1
                    || format.has_depth_aspect()
                    || f.flags
                        .contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE))
        };
        self.sample_counts = [1, 2, 4, 8, 16]
            .into_iter()
            .filter(|&n| n == 1 || (takes(COLOR_FORMAT, n) && takes(DEPTH_FORMAT, n)))
            .collect();
    }

    /// Takes whether `adapter` renders into and filters the half floats a
    /// light probe's maps are made of. WebGPU always does; WebGL2 only
    /// with `EXT_color_buffer_float`. Without them a light probe neither
    /// lights the scene nor shows as its sky box. Returns whether probes
    /// are drawn, for the host to say so where they are not.
    pub fn use_adapter_formats(&mut self, adapter: &wgpu::Adapter) -> bool {
        let f = adapter.get_texture_format_features(ibl::FORMAT);
        self.probes = f.allowed_usages.contains(
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        ) && f
            .flags
            .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE);
        self.probes
    }

    /// Whether a light probe lights the scene and post-processing runs on
    /// this device: what [`Renderer::use_adapter_formats`] found.
    pub fn draws_probes(&self) -> bool {
        self.probes
    }

    /// Whether models that differ only in where they are and their colour
    /// are drawn as one, the copies of one instanced draw: on unless turned
    /// off, which draws each on its own, as to compare the two.
    pub fn set_batching(&mut self, on: bool) {
        if self.batching != on {
            self.batching = on;
            self.settings += 1;
        }
    }

    /// Whether a wireframe is drawn as its triangles outlined, where the
    /// device can (`POLYGON_MODE_LINE`): on unless turned off, which draws
    /// the edges as lines, as a device that cannot does, as to compare the
    /// two.
    pub fn set_polygon_lines(&mut self, on: bool) {
        if self.polygon_lines != on {
            self.polygon_lines = on;
            self.settings += 1;
        }
    }

    /// Bytes the renderer's textures take on the device: the materials'
    /// maps and the light probes'.
    pub fn texture_bytes(&self) -> TextureBytes {
        TextureBytes {
            maps: self.maps.bytes(),
            probes: self.ibl.bytes(),
        }
    }

    /// The samples a pixel gets for a scene that asks for `wanted`: the
    /// most the device has up to it, or, where it has none between 1 and
    /// it, the fewest above 1, so that asking for antialiasing never draws
    /// without it on a device that can.
    pub fn samples_for(&self, wanted: u32) -> u32 {
        pick_samples(&self.sample_counts, wanted)
    }

    fn pipeline(&mut self, device: &wgpu::Device, key: PipelineKey) {
        let shader = &self.shader;
        let layout = if key.wire != Wire::Off {
            &self.edge_pipeline_layout
        } else {
            &self.pipeline_layout
        };
        let edges = if self.unbaked_edges {
            "fs_edges_unbaked"
        } else {
            "fs_edges"
        };
        self.pipelines.entry(key).or_insert_with(|| {
            crate::counted::create_render_pipeline(
                device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("ljos_3d lit"),
                    layout: Some(layout),
                    vertex: wgpu::VertexState {
                        module: shader,
                        entry_point: Some(match (key.extra, key.wire != Wire::Off) {
                            (false, false) => "vs_main",
                            (true, false) => "vs_extra",
                            (false, true) => "vs_edges",
                            (true, true) => "vs_extra_edges",
                        }),
                        compilation_options: Default::default(),
                        buffers: &[
                            Some(vertex_layout()),
                            Some(gpu_extra::instance_layout()),
                            key.extra.then(gpu_extra::extra_layout),
                            (key.wire != Wire::Off).then(gpu_extra::edge_layout),
                        ],
                    },
                    primitive: wire::primitive(
                        key.topology,
                        key.wire,
                        key.cull,
                        if key.upside_down {
                            wgpu::FrontFace::Cw
                        } else {
                            wgpu::FrontFace::Ccw
                        },
                    ),
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(key.depth_write && key.depth_test),
                        depth_compare: Some(if key.depth_test {
                            wgpu::CompareFunction::LessEqual
                        } else {
                            wgpu::CompareFunction::Always
                        }),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState {
                        count: key.samples,
                        ..Default::default()
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: shader,
                        entry_point: Some(if key.wire != Wire::Off {
                            edges
                        } else {
                            "fs_main"
                        }),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: key.format,
                            blend: Some(blend_state(key.blend)),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                },
            )
        });
    }

    /// The depth pass of casters culled `cull`: the faces the picture
    /// shows are the ones the maps hold, so a surface's own depth is in
    /// them, and its slope and the bias are what keep it from shadowing itself.
    fn shadow_pipeline(&mut self, device: &wgpu::Device, cull: CullMode, extra: bool) {
        let (shader, layout) = (&self.shadow_shader, &self.shadow_layout);
        self.shadow_pipelines
            .entry((cull, extra))
            .or_insert_with(|| {
                crate::counted::create_render_pipeline(
                    device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("ljos_3d shadow"),
                        layout: Some(layout),
                        vertex: wgpu::VertexState {
                            module: shader,
                            entry_point: Some(if extra { "vs_extra" } else { "vs_main" }),
                            compilation_options: Default::default(),
                            buffers: &[
                                Some(wgpu::VertexBufferLayout {
                                    array_stride: std::mem::size_of::<Vertex>() as u64,
                                    step_mode: wgpu::VertexStepMode::Vertex,
                                    attributes: &wgpu::vertex_attr_array![0 => Float32x3],
                                }),
                                Some(gpu_extra::instance_layout()),
                                extra.then(gpu_extra::extra_layout),
                            ],
                        },
                        primitive: wgpu::PrimitiveState {
                            front_face: wgpu::FrontFace::Ccw,
                            cull_mode: match cull {
                                CullMode::Back => Some(wgpu::Face::Back),
                                CullMode::Front => Some(wgpu::Face::Front),
                                CullMode::None => None,
                            },
                            ..Default::default()
                        },
                        depth_stencil: Some(wgpu::DepthStencilState {
                            format: shadow::FORMAT,
                            depth_write_enabled: Some(true),
                            depth_compare: Some(wgpu::CompareFunction::LessEqual),
                            stencil: Default::default(),
                            // A surface turned from the light covers more depth per texel of
                            // the map than any fixed bias clears, the flatter the more.
                            bias: wgpu::DepthBiasState {
                                constant: 0,
                                slope_scale: 1.5,
                                clamp: 0.0,
                            },
                        }),
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: shader,
                            entry_point: Some("fs_main"),
                            compilation_options: Default::default(),
                            targets: &[],
                        }),
                        multiview_mask: None,
                        cache: None,
                    },
                )
            });
    }

    /// Primitives are triangles; a custom geometry says. Only called for
    /// geometries `custom_mesh` found drawable.
    fn topology_of(&self, key: MeshKey) -> Topology {
        match key {
            MeshKey::Primitive(_) => Topology::Triangles,
            MeshKey::Custom(id) => self.gpu_mesh(MeshKey::Custom(id)).topology,
        }
    }

    fn gpu_mesh(&self, key: MeshKey) -> &GpuMesh {
        match key {
            MeshKey::Primitive(p) => &self.meshes[&p],
            MeshKey::Custom(id) => self.custom[&id]
                .mesh
                .as_ref()
                .expect("only drawable geometries are drawn"),
        }
    }

    /// The maps of `sky`, made if what it draws changed.
    fn prepare_sky(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        sky: &crate::custom::Sky,
    ) -> Bound {
        let textures: Vec<_> = sky
            .textures
            .iter()
            .map(|t| {
                t.as_ref()
                    .and_then(|t| self.maps.single(device, queue, t))
                    .unwrap_or_else(|| {
                        (
                            self.programs.black(device, queue),
                            self.programs.sampler().clone(),
                        )
                    })
            })
            .collect();
        self.ibl
            .prepare_sky(device, queue, encoder, &mut self.programs, sky, &textures)
    }

    fn sky(
        &mut self,
        device: &wgpu::Device,
        samples: u32,
        format: wgpu::TextureFormat,
        face: SkyFace,
    ) {
        let (shader, layout) = (&self.sky_shader, &self.pipeline_layout);
        self.skies
            .entry((samples, format, face))
            .or_insert_with(|| {
                crate::counted::create_render_pipeline(
                    device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("ljos_3d sky"),
                        layout: Some(layout),
                        vertex: wgpu::VertexState {
                            module: shader,
                            entry_point: Some("vs_main"),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: Default::default(),
                        // Behind everything, as it is drawn first and leaves the
                        // depth as it was cleared.
                        depth_stencil: Some(wgpu::DepthStencilState {
                            format: DEPTH_FORMAT,
                            depth_write_enabled: Some(false),
                            depth_compare: Some(wgpu::CompareFunction::Always),
                            stencil: Default::default(),
                            bias: Default::default(),
                        }),
                        multisample: wgpu::MultisampleState {
                            count: samples,
                            ..Default::default()
                        },
                        fragment: Some(wgpu::FragmentState {
                            module: shader,
                            entry_point: Some(match face {
                                SkyFace::Probe => "fs_main",
                                SkyFace::Cube => "fs_cube",
                            }),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: None,
                    },
                )
            });
    }

    /// Makes what `key`'s wireframe is drawn with `wire`, once: from the
    /// primitive made again, or the geometry decoded again, as the
    /// triangles uploaded are not kept on this side.
    fn wire_mesh(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, key: MeshKey, wire: Wire) {
        let unmade = |m: &&mut GpuMesh| m.wire(wire).is_none();
        let (mesh, source) = match key {
            MeshKey::Primitive(p) => match self.meshes.get_mut(&p).filter(unmade) {
                Some(m) => (m, Mesh::primitive(p)),
                None => return,
            },
            MeshKey::Custom(id) => {
                let Some(c) = self.custom.get_mut(&id) else {
                    return;
                };
                let source = c.source.upgrade();
                let Some(m) = c.mesh.as_mut().filter(unmade) else {
                    return;
                };
                let Some(decoded) = source.and_then(|g| g.to_mesh().ok()) else {
                    return;
                };
                (m, decoded)
            }
        };
        if let Some(slot) = mesh.wire_mut(wire) {
            *slot = Some(upload_wire(device, queue, &source, wire));
        }
    }

    fn mesh(&mut self, device: &wgpu::Device, p: Primitive) -> &GpuMesh {
        self.meshes
            .entry(p)
            .or_insert_with(|| upload(device, &Mesh::primitive(p)))
    }

    /// Uploads `geometry` unless this revision of it is there already.
    /// Whether it can be drawn.
    fn custom_mesh(&mut self, device: &wgpu::Device, geometry: &Arc<CustomGeometry>) -> bool {
        let id = geometry.id();
        match self.custom.get(&id) {
            Some(c) if c.revision == geometry.revision() => return c.mesh.is_some(),
            _ => {}
        }
        self.custom_uploads += 1;
        // Nothing to draw is as good as a geometry that fails.
        let mesh = geometry
            .to_mesh()
            .ok()
            .filter(|m| !m.indices.is_empty())
            .map(|m| upload(device, &m));
        let drawable = mesh.is_some();
        self.custom.insert(
            id,
            CustomMesh {
                revision: geometry.revision(),
                source: Arc::downgrade(geometry),
                mesh,
            },
        );
        drawable
    }

    /// The mesh the passes that do not run `model`'s program draw: `key`,
    /// or where the program goes towards its targets itself, the shape
    /// they take it to, made on the CPU.
    fn morphed_shape(&mut self, device: &wgpu::Device, model: &Model, key: MeshKey) -> MeshKey {
        match morphs_of(model) {
            Some(morphs) => self.shape_of(device, morphs, key),
            None => key,
        }
    }

    fn shape_of(
        &mut self,
        device: &wgpu::Device,
        morphs: &crate::custom::Morphs,
        key: MeshKey,
    ) -> MeshKey {
        let shape = morphs.shape();
        if self.custom_mesh(device, shape) {
            MeshKey::Custom(shape.id())
        } else {
            key
        }
    }

    /// How many custom geometries are held.
    pub fn custom_meshes(&self) -> usize {
        self.custom.len()
    }

    /// How many times a custom geometry was decoded and uploaded.
    pub fn custom_uploads(&self) -> u64 {
        self.custom_uploads
    }
}

const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Float32x3,
    2 => Float32x2,
    3 => Float32x4,
];

impl Topology {
    pub(crate) fn wgpu(self) -> wgpu::PrimitiveTopology {
        match self {
            Topology::Triangles => wgpu::PrimitiveTopology::TriangleList,
            Topology::Lines => wgpu::PrimitiveTopology::LineList,
            Topology::Points => wgpu::PrimitiveTopology::PointList,
        }
    }
}

/// Whether a model drawn has a custom material, whose program reads the
/// picture by where on the screen it is.
fn walked_custom(walked: &[(NodeId, &Node, Mat4)]) -> bool {
    walked.iter().any(|(_, node, _)| {
        matches!(&node.kind, NodeKind::Model(model) if matches!(model.material, Material::Custom(_)))
    })
}

/// Whether a material's program reads the picture behind it, and with its
/// mipmaps or not: only a custom material's does.
fn material_screen(material: &Material) -> Screen {
    match material {
        Material::Custom(m) => m.program.screen(),
        _ => Screen::None,
    }
}

fn surface_key(draw: &Draw) -> (Option<wgpu::Face>, bool, bool) {
    let cull = match draw.key.cull {
        CullMode::Back => Some(wgpu::Face::Back),
        CullMode::Front => Some(wgpu::Face::Front),
        CullMode::None => None,
    };
    (cull, draw.key.extra, draw.custom.is_some())
}

/// The targets of a model whose program goes towards them itself.
fn morphs_of(model: &Model) -> Option<&crate::custom::Morphs> {
    match &model.material {
        Material::Custom(m) => m.morphs.as_ref(),
        _ => None,
    }
}

/// The sphere that holds a model's shape in model space, wherever a program
/// that goes towards its targets itself takes it.
fn shape_sphere(model: &Model) -> (Vec3, f32) {
    morphs_of(model).map_or_else(
        || model.mesh.bounds(),
        |m| m.bounding_sphere(model.mesh.bounding_box()),
    )
}

/// The box [`shape_sphere`] is round.
fn shape_box(model: &Model) -> (Vec3, Vec3) {
    let own = model.mesh.bounding_box();
    morphs_of(model).map_or(own, |m| m.bounding_box(own))
}

/// Whether a draw is in the depth the post-processing passes read: the
/// depth pass draws triangles, and segments and points have no surface.
fn writes_camera_depth(draw: &Draw) -> bool {
    draw.key.depth_write && draw.key.topology == Topology::Triangles
}

/// The vertices the lit shader and the authors' programs read.
fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &VERTEX_ATTRIBUTES,
    }
}

fn upload(device: &wgpu::Device, mesh: &Mesh) -> GpuMesh {
    let tangents = mesh.tangents();
    let vertices: Vec<Vertex> = mesh
        .positions
        .iter()
        .zip(&mesh.normals)
        .zip(&tangents)
        .enumerate()
        .map(|(i, ((position, normal), tangent))| Vertex {
            position: *position,
            normal: *normal,
            uv: mesh.uvs.get(i).copied().unwrap_or_default(),
            tangent: *tangent,
        })
        .collect();
    GpuMesh {
        vertices: crate::counted::create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor {
                label: Some("ljos_3d vertices"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            },
        ),
        extra: gpu_extra::upload_extra(device, mesh),
        has_joints: !mesh.joints.is_empty(),
        indices: crate::counted::create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor {
                label: Some("ljos_3d indices"),
                contents: bytemuck::cast_slice(&mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            },
        ),
        count: mesh.indices.len() as u32,
        topology: mesh.topology,
        outline: None,
        edges: None,
    }
}

/// What `mesh`'s wireframe is drawn with `wire` ([`Wire::ends`]). Its
/// tangents are found over its triangles, as the filled mesh's are, before
/// they are taken apart.
fn upload_wire(device: &wgpu::Device, queue: &wgpu::Queue, mesh: &Mesh, wire: Wire) -> WireMesh {
    static WIRES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let ends = wire.ends(&mesh.indices);
    let tangents = mesh.tangents();
    let at = |v: &[[f32; 3]], i: u32| v.get(i as usize).copied().unwrap_or_default();
    let vertices: Vec<Vertex> = ends
        .iter()
        .map(|e| {
            let i = e.vertex as usize;
            Vertex {
                position: at(&mesh.positions, e.vertex),
                normal: at(&mesh.normals, e.vertex),
                uv: mesh.uvs.get(i).copied().unwrap_or_default(),
                tangent: tangents.get(i).copied().unwrap_or_default(),
            }
        })
        .collect();
    let corners: Vec<gpu_extra::EdgeCorners> = ends
        .iter()
        .map(|e| gpu_extra::EdgeCorners {
            next: e.next,
            after: e.after,
            source: e.vertex,
        })
        .collect();
    // Only what the second buffer is made from (gpu_extra::upload_extra),
    // taken apart as the ends are: one it leaves out, a lightmapped mesh's
    // place in its map, left the edges drawing with the mesh's own buffer.
    fn pick<T: Copy + Default>(v: &[T], ends: &[wire::End]) -> Vec<T> {
        if v.is_empty() {
            return Vec::new();
        }
        ends.iter()
            .map(|e| v.get(e.vertex as usize).copied().unwrap_or_default())
            .collect()
    }
    let apart = Mesh {
        positions: pick(&mesh.positions, &ends),
        uvs: pick(&mesh.uvs, &ends),
        uv1: pick(&mesh.uv1, &ends),
        joints: pick(&mesh.joints, &ends),
        weights: pick(&mesh.weights, &ends),
        colors: pick(&mesh.colors, &ends),
        lightmap_uvs: pick(&mesh.lightmap_uvs, &ends),
        ..Mesh::default()
    };
    let buffer = |label, contents: &[u8]| {
        crate::counted::create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage: wgpu::BufferUsages::VERTEX,
            },
        )
    };
    WireMesh {
        vertices: buffer(
            "ljos_3d wireframe vertices",
            bytemuck::cast_slice(&vertices),
        ),
        extra: gpu_extra::upload_extra(device, &apart),
        corners: buffer("ljos_3d wireframe ends", bytemuck::cast_slice(&corners)),
        texels: upload_corners(device, queue, mesh, &tangents),
        count: ends.len() as u32,
        id: WIRES.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
    }
}

/// `mesh`'s vertices as a wireframe's vertex stage reads its corners
/// ([`gpu_extra::corner_texels`]).
fn upload_corners(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    mesh: &Mesh,
    tangents: &[[f32; 4]],
) -> Option<wgpu::TextureView> {
    let limit = device.limits().max_texture_dimension_2d;
    let [width, rows] = gpu_extra::corner_size(mesh.positions.len(), limit)?;
    let texels = gpu_extra::corner_texels(mesh, tangents, width);
    let texture = gpu_extra::corner_texture(device, [width, rows]);
    let texel = std::mem::size_of::<[u32; 4]>() as u32;
    crate::counted::write_texture(
        queue,
        texture.as_image_copy(),
        bytemuck::cast_slice(&texels),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * texel),
            rows_per_image: Some(rows),
        },
        wgpu::Extent3d {
            width,
            height: rows,
            depth_or_array_layers: 1,
        },
    );
    Some(texture.create_view(&wgpu::TextureViewDescriptor::default()))
}

/// Binds a mesh's buffers and the rows of its copies.
fn bind_mesh(pass: &mut wgpu::RenderPass<'_>, mesh: &GpuMesh, rows: &wgpu::Buffer, copies: Copies) {
    let row = std::mem::size_of::<InstanceRow>() as u64;
    pass.set_vertex_buffer(0, mesh.vertices.slice(..));
    pass.set_vertex_buffer(1, rows.slice(u64::from(copies.first) * row..));
    if let Some(extra) = &mesh.extra {
        pass.set_vertex_buffer(2, extra.slice(..));
    }
    pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
}

/// The way each side of a cube is looked through, and which way is up on
/// it, in the order of the cube's layers.
const CUBE_LOOKS: [([f32; 3], [f32; 3]); 6] = [
    ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    ([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    ([0.0, 1.0, 0.0], [0.0, 0.0, -1.0]),
    ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
    ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
];

impl Renderer {
    /// Begins a frame of this renderer's uploads: what it uploads is kept
    /// for other renderers from when the frame ends, and what it lacks is
    /// not let go before. A host that does more with the frame after
    /// [`Renderer::render`], such as reading it back, holds it that long.
    pub(crate) fn frame(&self) -> crate::uploads::Frame {
        crate::uploads::Frame::begin([self.maps.reader(), self.ibl.reader()])
    }

    /// Draws what is round each reflection probe that something mirrors by,
    /// and says which that is of each model: of those whose box its own
    /// meets, the one whose middle is nearest.
    fn reflections(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        scene: &Scene,
        walked: &[(NodeId, &Node, Mat4)],
    ) -> HashMap<NodeId, Mirror> {
        let mut found: Vec<(Mirror, ReflectionProbe)> = Vec::new();
        for (id, node, world) in walked {
            let NodeKind::ReflectionProbe(probe) = &node.kind else {
                continue;
            };
            let at = world.translation();
            let middle = at + probe.box_offset;
            let half = probe.box_size * 0.5;
            found.push((
                Mirror {
                    key: slotmap::Key::data(id).as_ffi(),
                    at,
                    min: middle - half,
                    max: middle + half,
                    parallax: probe.parallax,
                },
                *probe,
            ));
        }
        let mut chosen = HashMap::new();
        if found.is_empty() {
            self.forget_mirrors(&[]);
            return chosen;
        }
        for (id, node, world) in walked {
            let NodeKind::Model(model) = &node.kind else {
                continue;
            };
            if !node.receives_reflections {
                continue;
            }
            let (centre, radius) = shape_sphere(model);
            let centre = transform_point(world, centre);
            let radius = radius * largest_scale(world);
            let reach = Vec3::new(radius, radius, radius);
            let least = centre - reach;
            let most = centre + reach;
            let mut nearest = f32::INFINITY;
            for (mirror, _) in &found {
                let apart = mirror.min.x > most.x
                    || least.x > mirror.max.x
                    || mirror.min.y > most.y
                    || least.y > mirror.max.y
                    || mirror.min.z > most.z
                    || least.z > mirror.max.z;
                if apart {
                    continue;
                }
                let middle = (mirror.min + mirror.max) * 0.5;
                let d = (centre - middle).length();
                if d < nearest {
                    nearest = d;
                    chosen.insert(*id, *mirror);
                }
            }
        }
        let used: Vec<u64> = chosen.values().map(|m| m.key).collect();
        self.forget_mirrors(&used);
        let mut drawing: Vec<u64> = used;
        drawing.sort_unstable();
        drawing.dedup();
        let mut held = std::mem::take(&mut self.mirrors);
        for key in drawing {
            let Some((mirror, probe)) = found.iter().find(|(m, _)| m.key == key) else {
                continue;
            };
            if held.get(&key).is_some_and(|h| h.across != probe.across) {
                held.remove(&key);
                self.ibl.forget_mirror(key);
            }
            let across = probe.across;
            let renderer = &*self;
            let entry = held.entry(key).or_insert_with(|| HeldMirror {
                across,
                targets: (0..6)
                    .map(|_| Target::new(device, renderer, [across, across]))
                    .collect(),
                there: None,
            });
            let models = walked
                .iter()
                .filter(|(_, n, _)| n.casts_reflections && matches!(n.kind, NodeKind::Model(_)))
                .count();
            let sky = matches!(
                scene.environment().background,
                Background::SkyBox | Background::SkyMaterial
            );
            let there = (probe.turn, sky, models);
            if probe.once && entry.there == Some(there) {
                continue;
            }
            entry.there = Some(there);
            let sides = self.ibl.mirror(device, queue, key, across).sides.clone();
            let mut seen = scene.mirrored(probe.clear);
            for (side, (target, (way, up))) in entry.targets.iter_mut().zip(CUBE_LOOKS).enumerate()
            {
                let way = Vec3::new(way[0], way[1], way[2]);
                let up = Vec3::new(up[0], up[1], up[2]);
                let right = way.cross(up);
                let at = mirror.at;
                seen.look(
                    Camera::Perspective {
                        fov_degrees: 90.0,
                        fov_horizontal: false,
                        clip_near: 1.0,
                        clip_far: 10000.0,
                        frustum_culling: false,
                    },
                    Mat4([
                        [right.x, right.y, right.z, 0.0],
                        [up.x, up.y, up.z, 0.0],
                        [-way.x, -way.y, -way.z, 0.0],
                        [at.x, at.y, at.z, 1.0],
                    ]),
                );
                target.capture = Some(sides[side].clone());
                target.drawn = None;
                self.render(device, queue, encoder, &seen, target);
            }
            self.ibl.finish_mirror(encoder, key);
        }
        self.mirrors = held;
        chosen
    }

    fn forget_mirrors(&mut self, used: &[u64]) {
        let used: HashSet<u64> = used.iter().copied().collect();
        let gone: Vec<u64> = self
            .mirrors
            .keys()
            .filter(|k| !used.contains(*k))
            .copied()
            .collect();
        for key in gone {
            self.mirrors.remove(&key);
            self.ibl.forget_mirror(key);
        }
    }

    /// Records the 3D pass of `scene` into `encoder`, unless `target`
    /// already shows this revision. Returns whether it drew.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        scene: &Scene,
        target: &mut Target,
    ) -> bool {
        if target.drawn == Some((scene.revision(), self.settings)) {
            return false;
        }
        let mut clock = crate::stats::Stopwatch::start();
        if let Some(timer) = &mut target.timer {
            timer.begin(queue);
        }
        let [w, h] = target.size;
        let walked = scene.walk();
        let environment = scene.environment();
        let samples = self.samples_for(environment.msaa_samples);
        // Post-processing works on the light as it is, kept in half
        // floats; a device without them draws the scene plain.
        let captured = environment.capture.is_some();
        let processed = (environment.post_processed() || captured) && self.probes;
        let format = if processed { post::HDR } else { COLOR_FORMAT };
        target.multisample(device, samples, format);
        target.frames += 1;
        if !processed {
            target.post.clear();
        }
        // What this frame uploads is kept for other renderers from when it ends.
        let _frame = self.frame();
        self.maps.sweep();
        // After the sweep, so a resource listed again since is uploaded.
        for resident in scene.resident() {
            for texture in &resident.textures {
                self.maps.keep(device, queue, texture);
            }
            for mesh in &resident.meshes {
                self.custom_mesh(device, mesh);
            }
        }
        self.programs.sweep();
        self.ibl.sweep();
        self.ibl.ready(device, queue);
        let probe = environment.light_probe.as_ref();
        // A light probe lights the scene in a sky's place, and hides it.
        let drawn_sky = environment
            .sky
            .as_ref()
            .filter(|_| probe.is_none() && self.probes);
        let sky_bound = match drawn_sky {
            Some(s) => self.prepare_sky(device, queue, encoder, s),
            None => Bound::None,
        };
        let bound = match probe {
            Some(p) if self.probes => self.ibl.prepare(device, queue, encoder, p),
            _ if drawn_sky.is_some_and(|s| s.lights) => sky_bound,
            _ => Bound::None,
        };
        // A cube map's faces go up as a baked cube of one level, the way a
        // probe's do, so the sky reads them as it reads a probe.
        let cube_sky = match &environment.sky_box_cube_map {
            Some(t) if self.probes && environment.background == Background::SkyBoxCubeMap => {
                self.ibl.prepare_texture(device, queue, encoder, t)
            }
            _ => Bound::None,
        };

        let mirrored = if captured || !self.probes {
            HashMap::new()
        } else {
            self.reflections(device, queue, encoder, scene, &walked)
        };

        // What reads the picture of what is behind it reads light as it is,
        // as Qt has it: what is opaque is drawn for it apart from what the
        // view shows, with the view's own tone mapping left out.
        let screen = if environment.behind {
            Screen::None
        } else {
            walked
                .iter()
                .filter_map(|(_, node, _)| match &node.kind {
                    NodeKind::Model(model) => Some(material_screen(&model.material)),
                    _ => None,
                })
                .max()
                .unwrap_or(Screen::None)
        };
        if screen != Screen::None && self.screen.hdr() != self.probes {
            self.screen = crate::screen::Pipes::new(device, self.probes);
        }
        self.screen.fit(device, &mut target.screen, [w, h], screen);
        if let Some(texture) = &target.screen {
            let mut held = target.behind.take().filter(|b| b.size == [w, h]);
            let behind = held.get_or_insert_with(|| Box::new(Target::new(device, self, [w, h])));
            behind.capture = Some(texture.first_level().clone());
            behind.drawn = None;
            self.render(device, queue, encoder, &scene.behind(), behind);
            self.screen.make_levels(encoder, texture);
            target.behind = held;
        } else {
            target.behind = None;
        }

        // Only a picture nothing reads by where on the screen it is: post-
        // processing and the programs of custom materials count rows from
        // the top, a program's FRAGCOORD and its SCREEN_TEXTURE and
        // DEPTH_TEXTURE reads alike (only a custom material reads the
        // screen). A captured target is one of the renderer's own, a
        // probe's side or the picture behind, none of which is drawn
        // bottom up.
        debug_assert!(screen == Screen::None || walked_custom(&walked));
        debug_assert!(!(target.bottom_up && target.capture.is_some()));
        let upside_down = target.bottom_up && !processed && !walked_custom(&walked);
        target.upside_down = upside_down;
        let camera = scene.active_camera();
        let (view, proj, view_proj, sky) = match camera {
            Some((camera, world)) => {
                let view = world.inverse().unwrap_or(Mat4::IDENTITY);
                let mut proj = camera.projection(w as f32, h as f32);
                if upside_down {
                    for column in &mut proj.0 {
                        column[1] = -column[1];
                    }
                }
                let sky = sky_unprojection(&proj, &view);
                (view, proj, proj * view, sky)
            }
            None => (
                Mat4::IDENTITY,
                Mat4::IDENTITY,
                Mat4::IDENTITY,
                Mat4::IDENTITY,
            ),
        };
        let mut frame = FrameUniform::zeroed();
        frame.view_proj = view_proj.0;
        frame.sky = sky.0;
        // A sky that lights nothing is still blurred by its own levels.
        let leveled = if bound == Bound::None {
            sky_bound
        } else {
            bound
        };
        let levels = (self.ibl.last_level(leveled), self.ibl.rough_level(leveled));
        let around = match (probe, drawn_sky) {
            (Some(p), _) => Some(Around::probe(p)),
            (None, Some(s)) => Some(Around::sky(s)),
            (None, None) => None,
        };
        environment_uniforms(&mut frame, environment, around, bound, levels);
        let clip_far = camera.map_or(1.0, |(c, _)| finite_far(c.clip_planes().1));
        fog_uniforms(&mut frame, environment, clip_far);
        frame.debug[0] = environment.debug.material_override as u32 as f32;
        // The flip the pipeline keys' front face takes (`PipelineKey::upside_down`),
        // for edges that cannot ask the rasterizer which side they show.
        frame.debug[1] = if upside_down { 1.0 } else { 0.0 };
        if processed && (!captured || environment.behind) {
            // Tone mapping is the last pass's.
            frame.tone[0] = 5.0;
        }
        if let Some((camera, world)) = camera {
            let p = world.translation();
            let d = world.forward();
            let ortho = camera.is_orthographic();
            frame.camera = [p.x, p.y, p.z, f32::from(u8::from(ortho))];
            frame.camera_dir = [d.x, d.y, d.z, 0.0];
            let r = ortho.then(|| parallel_rays(&proj, &world)).flatten();
            let r = r.unwrap_or(d);
            frame.rays = [r.x, r.y, r.z, 0.0];
        }
        let mut ambient = [0.0f32; 3];
        let mut count = 0;
        // The lights casting shadows, and where each is among the lights.
        let mut shadowing = Vec::new();
        // The lights that light only what is inside a node: the node, the
        // light's bit and its ambient.
        let mut scoped = Vec::new();
        // The lights a bake took whole, which a lightmapped model has in
        // its map and is not lit by again.
        let mut baked_whole = 0u32;
        for (_, node, world) in &walked {
            let NodeKind::Light(light) = &node.kind else {
                continue;
            };
            if count == MAX_LIGHTS {
                break;
            }
            let a = light.common().2.to_linear();
            if let Some(scope) = node.scope {
                scoped.push((scope, 1u32 << count, a));
            } else {
                for (sum, c) in ambient.iter_mut().zip(a) {
                    *sum += c;
                }
            }
            frame.lights[count] = light_uniform(light, world);
            if node.bake_mode == BakeMode::All {
                baked_whole |= 1 << count;
            }
            if let Some(shadow) = &node.shadow
                && shadowing.len() < shadow::MAX_SHADOW_LIGHTS
            {
                shadowing.push((count, light, world, shadow));
            }
            count += 1;
        }
        frame.ambient[..3].copy_from_slice(&ambient);
        frame.counts[0] = count as u32;

        // The lists are made in the room the last frame's left. A view
        // drawn for this one is drawn before, so it has them back by now.
        let mut lists = std::mem::take(&mut self.lists);
        lists.clear();
        // Models the camera leaves out still cast shadows into what it
        // sees, so every model's uniforms are kept, drawn or not, by slot.
        let Lists {
            mut listed,
            mut keys,
            mut draws,
            mut uniforms,
            mut casters,
            mut bounds,
            mut rows,
            mut joint_slots,
            mut batch,
        } = lists;
        // The custom materials drawn, which the draws say where in.
        let mut customs: Vec<&CustomMaterial> = Vec::new();
        target.model_slots.begin();
        target.copies.begin();
        let shadows = !shadowing.is_empty();
        // Row 0 and joint slot 0 are what a plain model reads.
        rows.push(InstanceRow::IDENTITY);
        joint_slots.push(gpu_extra::joint_slot(&[]));
        if let Some((camera, _)) = camera {
            let planes = camera.frustum_culling().then(|| frustum(&view_proj));
            let faded = scene.faded();
            for (id, node, world) in &walked {
                let NodeKind::Model(model) = &node.kind else {
                    continue;
                };
                let opacity = faded
                    .as_ref()
                    .map_or(1.0, |f| f.get(*id).copied().unwrap_or(1.0));
                if opacity <= 0.0 || model.material.is_clear() {
                    continue;
                }
                let key = match &model.mesh {
                    MeshSource::Primitive(p) => MeshKey::Primitive(*p),
                    MeshSource::Custom(g) => {
                        if !self.custom_mesh(device, g) {
                            continue;
                        }
                        MeshKey::Custom(g.id())
                    }
                };
                let (extra, has_joints) = match key {
                    MeshKey::Primitive(_) => (false, false),
                    MeshKey::Custom(_) => {
                        let mesh = self.gpu_mesh(key);
                        (mesh.extra.is_some(), mesh.has_joints)
                    }
                };
                // A skinned mesh is placed by its joints alone: their
                // matrices take it into the scene.
                let palette = node
                    .skin
                    .as_ref()
                    .filter(|_| has_joints)
                    .map(|s| s.palette(scene));
                let placed = if palette.is_some() {
                    Mat4::IDENTITY
                } else {
                    *world
                };
                // A program that goes towards its targets itself takes the
                // shape out of the mesh's bounds, by no more than the
                // weighed targets reach.
                let (local_centre, local_radius) = shape_sphere(model);
                let sphere = |m: &Mat4| {
                    (
                        transform_point(m, local_centre),
                        local_radius * largest_scale(m),
                    )
                };
                // Each vertex is a blend of its joints' places, so it is
                // within the spheres the joints carry the mesh's to.
                let one: [(Vec3, f32); 1];
                let joints: Vec<(Vec3, f32)>;
                let spheres: &[(Vec3, f32)] = match &palette {
                    Some(p) if !p.is_empty() => {
                        joints = p.iter().map(sphere).collect();
                        &joints
                    }
                    _ => {
                        one = [sphere(&placed)];
                        &one
                    }
                };
                // Of the shapes, all but the rectangle are closed round
                // what their box holds, and show only their outside where
                // their back faces are culled. Culling front faces or none
                // shows the inside, as a mirroring place does by turning
                // the winding, and an inside face on the box's face is seen
                // with what touches it there.
                let solid = matches!(model.mesh, MeshSource::Primitive(p) if p != Primitive::Rectangle)
                    && model.material.cull_mode() == CullMode::Back
                    && crate::pick::determinant3(&placed) > 0.0;
                let reach = match &palette {
                    Some(p) if !p.is_empty() => batch::Reach::round(spheres.iter().copied()),
                    _ => batch::Reach::placed(&placed, shape_box(model), solid),
                };
                let mut copies = Copies::ONE;
                let mut places = (Mat4::IDENTITY, Mat4::IDENTITY);
                // A custom material's shader writes its own alpha, so it has
                // no share of the node's to take.
                let mut transparent =
                    opacity < 1.0 && !matches!(model.material, Material::Custom(_));
                let (centre, radius) = match &node.instancing {
                    None => gpu_extra::union(spheres.iter().copied()).unwrap_or_default(),
                    Some(instancing) => {
                        let first = rows.len();
                        transparent |= instancing.transparent;
                        let opaque = !(transparent || model.material.blends());
                        let global = instancing.global(scene, *id, world);
                        let local = instancing.local(scene, *id, world, &global);
                        // The spheres in the table's space: the mesh's
                        // placed there as the node has it, to the bit while
                        // only what is above moves, or the joints' taken
                        // out of the scene.
                        let in_table: Vec<(Vec3, f32)> = match &palette {
                            Some(p) if !p.is_empty() => {
                                let back = global.inverse().unwrap_or(Mat4::IDENTITY);
                                let scale = largest_scale(&back);
                                spheres
                                    .iter()
                                    .map(|&(c, r)| (transform_point(&back, c), r * scale))
                                    .collect()
                            }
                            _ => vec![sphere(&local)],
                        };
                        let held = target.copies.push(
                            &copies::Model {
                                id: *id,
                                instancing,
                                global,
                                spheres: &in_table,
                                origin: local.translation(),
                                opaque,
                                depth_decides: opaque
                                    && model.material.depth_draw().writes(false)
                                    && environment.depth_test,
                                view: instancing.depth_sort.then_some(&view),
                            },
                            &mut rows,
                        );
                        let Some(held) = held else {
                            continue;
                        };
                        copies.first = first as u32;
                        copies.count = (rows.len() - first) as u32;
                        places = (held.global, held.back);
                        held.sphere
                    }
                };
                let mut uniform = model_uniform(&model.material, &placed);
                uniform.copies_global = places.0.0;
                uniform.copies_back = places.1.0;
                uniform.params2[3] = f32::from(u8::from(node.receives_shadows));
                uniform.map_params[2] = opacity;
                // Lit by its own shader, a copy's colour is part of its surface.
                if node.instancing.is_some() && matches!(model.material, Material::Custom(_)) {
                    uniform.map_params[3] = 1.0;
                }
                if !scoped.is_empty() {
                    scope_uniform(&mut uniform, scene, *id, &scoped);
                }
                let polygon_lines = self.polygon_lines
                    && device
                        .features()
                        .contains(wgpu::Features::POLYGON_MODE_LINE);
                let wire = Wire::of(
                    environment.debug.wireframe,
                    self.topology_of(key),
                    polygon_lines,
                );
                // A custom shader binds its own textures and adds no baked
                // light, so its lights stay live until it can read a map.
                // Nor is there room for the map beside a wireframe's corners
                // on GL (Renderer::unbaked_edges): its edges are lit live, as
                // the model is with no map.
                let lightmap = node
                    .baked
                    .as_ref()
                    .and_then(|b| b.lightmap.as_ref())
                    .filter(|_| !matches!(model.material, Material::Custom(_)))
                    .filter(|_| !(self.unbaked_edges && wire != Wire::Off));
                if lightmap.is_some() {
                    uniform.maps[0] |= 1 << maps::LIGHTMAP;
                    uniform.flags[0] &= !baked_whole;
                }
                let own_probe = match &model.material {
                    Material::Principled(m) if self.probes => {
                        m.maps.surface.light_probe.as_ref().map(|texture| {
                            self.ibl.prepare_texture(device, queue, encoder, texture)
                        })
                    }
                    _ => None,
                }
                .filter(|b| *b != Bound::None);
                if let Some(own) = own_probe {
                    uniform.probe = [self.ibl.last_level(own), 1.0, frame.tone[1].signum(), 0.0];
                }
                let mirror = mirrored.get(id);
                if let Some(mirror) = mirror {
                    uniform.probe = [
                        self.ibl.last_level(Bound::Mirror(mirror.key)),
                        2.0,
                        0.0,
                        0.0,
                    ];
                    uniform.mirror_at = [
                        mirror.at.x,
                        mirror.at.y,
                        mirror.at.z,
                        f32::from(u8::from(mirror.parallax)),
                    ];
                    uniform.mirror_min = [mirror.min.x, mirror.min.y, mirror.min.z, 0.0];
                    uniform.mirror_max = [mirror.max.x, mirror.max.y, mirror.max.z, 0.0];
                }
                let own_probe = mirror.map(|m| Bound::Mirror(m.key)).or(own_probe);
                if let Some(palette) = &palette {
                    copies.joints = joint_slots.len() as u32;
                    joint_slots.push(gpu_extra::joint_slot(palette));
                    uniform.maps[3] = 1;
                }
                let slot = target.model_slots.slot(UniformKey::Model(*id));
                let at = uniforms.len() as u32;
                uniforms.push((slot, uniform));
                // A segment or a point has no volume to shadow with.
                let casts = node.casts_shadows && self.topology_of(key) == Topology::Triangles;
                // What the passes that do not run the material's program
                // draw: one that goes towards its targets itself has the
                // shape made on the CPU for them, only where one draws it.
                let mut shape = key;
                if shadows && casts {
                    shape = self.morphed_shape(device, model, key);
                    casters.push(Caster {
                        mesh: shape,
                        cull: model.material.cull_mode(),
                        copies,
                        places,
                        extra,
                        world: placed,
                        centre,
                        radius,
                        slot,
                    });
                }
                if shadows && (node.casts_shadows || node.receives_shadows) {
                    bounds.push((centre, radius));
                }
                if let Some(planes) = &planes
                    && outside(planes, centre, radius)
                {
                    crate::stats::count(|c| c.models_culled += 1);
                    continue;
                }
                // Qt 6.11: a program that does not compile once a light
                // reaches its model leaves the model out of the picture,
                // though not out of the shadow maps.
                if let Material::Custom(m) = &model.material
                    && m.program.lit_failure().is_some()
                    && lit(scene, *id, count, &scoped)
                {
                    continue;
                }
                let blends = model.material.blends() || transparent;
                let reads = material_screen(&model.material) != Screen::None;
                if environment.behind && (blends || reads) {
                    continue;
                }
                let custom = match &model.material {
                    Material::Custom(m) => Some(Custom {
                        material: customs.len() as u32,
                        reads_depth: m.program.reads_depth(),
                        key: MaterialKey {
                            program: m.program.id(),
                            cull: m.cull_mode,
                            // What reads hides as what is opaque does, blended or not.
                            depth_write: m.depth_draw.writes(blends && !reads),
                            samples,
                            format,
                            blend: blends.then_some(programs::Blending {
                                source: m.source_blend,
                                destination: m.destination_blend,
                                source_alpha: m.source_alpha_blend,
                                destination_alpha: m.destination_alpha_blend,
                            }),
                            topology: self.topology_of(key),
                            extra,
                            wire,
                        },
                    }),
                    _ => None,
                };
                if let Material::Custom(m) = &model.material {
                    customs.push(m);
                }
                let maps = self.maps.prepare(device, queue, &model.material, lightmap);
                let draw = Draw {
                    mesh: key,
                    shape,
                    custom,
                    maps,
                    lit_maps: if self.unbaked_edges && wire != Wire::Off {
                        self.maps.unbaked(device, maps)
                    } else {
                        maps
                    },
                    key: PipelineKey {
                        cull: model.material.cull_mode(),
                        depth_write: custom
                            .map_or(model.material.depth_draw().writes(blends), |c| {
                                c.key.depth_write
                            }),
                        samples,
                        extra,
                        format,
                        topology: self.topology_of(key),
                        blend: model.material.blend_mode(),
                        depth_test: environment.depth_test,
                        upside_down,
                        wire,
                    },
                    uniform: at,
                    slot,
                    copies,
                    // Qt counts a bias times itself, and below nothing as nearer.
                    depth: -transform_point(&view, centre).z
                        + node.depth_bias.signum() * node.depth_bias * node.depth_bias,
                    reach,
                    probe: own_probe,
                    biased: node.depth_bias != 0.0,
                    order: listed.len() as u32,
                    node: *id,
                    models: 1,
                };
                keys.push(draw_key(Pass::of(blends, reads), draw.depth, draw.order));
                listed.push(draw);
            }
        }

        let lights: Vec<shadow::Caster> = shadowing
            .iter()
            .map(|&(_, light, world, shadow)| shadow::Caster {
                light,
                world,
                shadow,
            })
            .collect();
        let plan = if shadows {
            Plan::new(
                &lights,
                &bounds,
                camera.as_ref().map(|(camera, _)| shadow::View {
                    camera,
                    view: &view,
                    view_proj: &view_proj,
                }),
                device.limits().max_texture_dimension_2d,
            )
        } else {
            Plan::default()
        };
        for (&(i, _, _, s), &(first, n)) in shadowing.iter().zip(&plan.lights) {
            frame.lights[i].shadow = [
                first as f32,
                n as f32,
                s.factor.clamp(0.0, 1.0),
                s.bias.max(0.0),
            ];
            frame.lights[i].shadow2 = [
                s.pcf_radius.max(0.0),
                s.samples.clamp(1, 16) as f32,
                s.cascades.blend.clamp(0.0, 1.0),
                0.0,
            ];
        }
        frame.shadow_layers[..plan.layers.len()].copy_from_slice(&plan.layers);
        target.shadows(device, self, &plan);
        if target.frame_written != Some(frame) {
            crate::counted::write_buffer(
                queue,
                &target.frame_buffer,
                0,
                bytemuck::bytes_of(&frame),
            );
            target.frame_written = Some(frame);
        }

        // The draws go where their keys say, in their runs ([`Pass`]), and
        // those nothing is seen through may then be drawn as one.
        keys.sort_unstable();
        let opaque = keys.partition_point(|&k| opaque_key(k));
        draws.extend(keys[..opaque].iter().map(|&k| listed[key_index(k)]));
        // The shadow casters read the rows before the batches': a batched
        // model's colour is no reason to draw a shadow map again.
        let cast_rows = rows.len();
        if self.batching {
            batched(
                &mut draws,
                &mut rows,
                &mut target.model_slots,
                &mut uniforms,
                &mut batch,
            );
        }
        draws.extend(keys[opaque..].iter().map(|&k| listed[key_index(k)]));

        target.copies.end();
        target.instances.write(device, queue, &rows);
        if target.joints.write(device, queue, &joint_slots) {
            target.model_group = model_group(
                device,
                &self.model_layout,
                &target.model_buffer,
                &target.joints.buffer,
                None,
            );
            target.wire_groups.clear();
        }
        let slots = target.model_slots.len();
        if slots as u64 > target.model_capacity {
            target.model_capacity = (slots as u64).next_power_of_two();
            (target.model_buffer, target.model_group) = model_slots(
                device,
                &self.model_layout,
                target.model_capacity,
                self.model_stride,
                &target.joints.buffer,
                None,
            );
            target.wire_groups.clear();
            // A new buffer holds nothing yet.
            target.slots_written.clear();
        }
        // A slot no model has this frame keeps what it holds.
        let next = &mut target.slots_next;
        let kept = slots.min(target.slots_written.len());
        next.clear();
        next.extend_from_slice(&target.slots_written[..kept]);
        next.resize(slots, ModelUniform::zeroed());
        for &(slot, uniform) in &uniforms {
            next[slot as usize] = uniform;
        }
        write_slots(queue, target, self.model_stride);
        let (near, far) = camera.map_or((0.0, 1.0), |(c, _)| {
            let (near, far) = c.clip_planes();
            (near, finite_far(far))
        });
        let inverse_projection = unprojection(&proj);
        // Materials read it while they draw, so it is drawn before the scene;
        // the post passes' own is drawn after, and only when they ask.
        let material_depth = draws
            .iter()
            .any(|d| d.custom.is_some_and(|c| c.reads_depth))
            .then(|| {
                target
                    .material_depth
                    .view(device, post::DEPTH_KEY, [w, h], post::DEPTH)
            });
        if material_depth.is_none() {
            target.material_depth.clear();
        }
        // A view changes only with its size, as it is kept otherwise.
        let depth_generation = (u64::from(w) << 32) | u64::from(h);
        if material_depth.is_some() {
            for draw in draws.iter().filter(|d| writes_camera_depth(d)) {
                self.shadow_pipeline(device, draw.key.cull, draw.key.extra);
            }
        }
        let mut slot = 0;
        // A set: the prune below asks it once for each wireframe kept.
        let mut wired = HashSet::new();
        for draw in &draws {
            if let MeshKey::Primitive(p) = draw.mesh {
                self.mesh(device, p);
            }
            match draw.custom {
                Some(custom) => {
                    let material = customs[custom.material as usize];
                    self.programs.material_pipeline(
                        device,
                        &material.program,
                        custom.key,
                        [
                            &self.frame_layout,
                            if custom.key.wire != Wire::Off {
                                &self.edge_model_layout
                            } else {
                                &self.model_layout
                            },
                            &self.ibl.layout,
                        ],
                        vertex_layout(),
                        DEPTH_FORMAT,
                    );
                    let placed = &uniforms[draw.uniform as usize].1;
                    let header = Header {
                        model: placed.world,
                        normal: placed.normal,
                        view: view.0,
                        projection: proj.0,
                        inverse_projection: inverse_projection.0,
                        view_projection: view_proj.0,
                        camera: frame.camera,
                        direction: frame.camera_dir,
                        clip: [near, far, target.frames as f32, 0.0],
                        sizes: [w as f32, h as f32, w as f32, h as f32],
                        morph_by: [[0.0; 4]; 2],
                        morphs: [0.0; 4],
                    }
                    .morphing(material.morphs.as_ref());
                    self.programs.bind_material(
                        device,
                        queue,
                        &mut self.maps,
                        &mut target.custom_slots,
                        slot,
                        material,
                        &header,
                        (material.program.screen() != Screen::None)
                            .then_some(target.screen.as_ref())
                            .flatten()
                            .map(|s| (&s.view, s.generation)),
                        material_depth
                            .as_ref()
                            .filter(|_| material.program.reads_depth())
                            .map(|d| (d, depth_generation)),
                    );
                    slot += 1;
                }
                None => self.pipeline(device, draw.key),
            }
            if draw.key.wire != Wire::Off {
                self.wire_mesh(device, queue, draw.mesh, draw.key.wire);
                let lines = self.gpu_mesh(draw.mesh).wire(draw.key.wire);
                if let Some(lines) = lines {
                    wired.insert(lines.id);
                    target.wire_groups.entry(lines.id).or_insert_with(|| {
                        model_group(
                            device,
                            &self.edge_model_layout,
                            &target.model_buffer,
                            &target.joints.buffer,
                            Some(lines.texels.as_ref().unwrap_or(&self.no_corners)),
                        )
                    });
                }
            }
        }
        target.wire_groups.retain(|id, _| wired.contains(id));
        target.custom_slots.truncate(slot);
        // What is before this is preparing the frame, what is after it
        // recording its passes; the pipelines the passes need are made
        // here too, so they are part of preparing.
        let surface_pass =
            processed && post::needs_surfaces(environment) && self.surfaces.available(device);
        let depth_pass = processed && !surface_pass && post::needs_depth(environment);
        if material_depth.is_some() || depth_pass || surface_pass {
            for draw in draws.iter_mut().filter(|d| writes_camera_depth(d)) {
                let Some(c) = draw.custom else {
                    continue;
                };
                if let Some(morphs) = &customs[c.material as usize].morphs {
                    draw.shape = self.shape_of(device, morphs, draw.mesh);
                }
            }
        }
        if depth_pass {
            for draw in draws.iter().filter(|d| writes_camera_depth(d)) {
                self.shadow_pipeline(device, draw.key.cull, draw.key.extra);
            }
        }
        if surface_pass {
            for draw in draws.iter().filter(|d| writes_camera_depth(d)) {
                self.surfaces.prepare(
                    device,
                    &self.shader,
                    &self.pipeline_layout,
                    &[
                        Some(vertex_layout()),
                        Some(gpu_extra::instance_layout()),
                        draw.key.extra.then(gpu_extra::extra_layout),
                    ],
                    surface_key(draw),
                );
            }
        }
        for caster in &casters {
            if let MeshKey::Primitive(p) = caster.mesh {
                self.mesh(device, p);
            }
            self.shadow_pipeline(device, caster.cull, caster.extra);
        }
        let prepared = clock.lap();
        let passes = target.shadow_passes;
        self.draw_shadows(
            queue,
            encoder,
            target,
            &plan,
            &casters,
            (&rows[..cast_rows], &joint_slots),
        );
        let shadows_drawn = target.shadow_passes != passes;
        // A geometry no scene holds is dropped with its buffers.
        self.custom.retain(|_, c| c.source.strong_count() > 0);

        let plain_maps = self.maps.plain(device, queue);
        // The sky box is the probe seen through the camera: a view with no
        // camera has none, and the 2D scene shows through it.
        let backdrop = match environment.background {
            Background::SkyMaterial => sky_bound,
            _ => bound,
        };
        let sky = matches!(
            environment.background,
            Background::SkyBox | Background::SkyMaterial
        ) && backdrop != Bound::None
            && camera.is_some();
        if sky {
            self.sky(device, samples, format, SkyFace::Probe);
        }
        let cube_sky = (cube_sky != Bound::None).then_some(cube_sky);
        if cube_sky.is_some() {
            self.sky(device, samples, format, SkyFace::Cube);
        }
        let clear = match environment.background {
            _ if captured => {
                let c = environment.capture.unwrap_or_default();
                wgpu::Color {
                    r: f64::from(c[0] * c[3]),
                    g: f64::from(c[1] * c[3]),
                    b: f64::from(c[2] * c[3]),
                    a: f64::from(c[3]),
                }
            }
            Background::Transparent
            | Background::SkyBox
            | Background::SkyMaterial
            | Background::SkyBoxCubeMap => wgpu::Color::TRANSPARENT,
            // Drawn for the tonemapper, the colour is light, as the
            // models' are.
            Background::Color(c) if processed => {
                let l = c.to_linear();
                wgpu::Color {
                    r: f64::from(l[0] * c.a),
                    g: f64::from(l[1] * c.a),
                    b: f64::from(l[2] * c.a),
                    a: f64::from(c.a),
                }
            }
            // A colour of the screen's, brought to linear light and back as
            // everything drawn is, which is not where it started: a
            // SceneEnvironment shows #101010 as 11.
            Background::Color(c) => {
                let [r, g, b, _] = c.to_linear();
                let l = environment.tonemap.shown([r, g, b]);
                wgpu::Color {
                    r: f64::from(l[0] * c.a),
                    g: f64::from(l[1] * c.a),
                    b: f64::from(l[2] * c.a),
                    a: f64::from(c.a),
                }
            }
        };
        let scene_view = target.capture.clone().or_else(|| {
            processed.then(|| target.post.view(device, post::SCENE, [w, h], post::HDR))
        });
        // Multisampled, the picture is drawn into the samples and resolved
        // into the target's texture, which is all the blit and a read back
        // ever see. Post-processed, it is drawn into half floats the
        // passes read.
        let picture = scene_view.as_ref().unwrap_or(&target.color_view);
        if let Some(depth) = &material_depth {
            let layer = self.camera_depth(device, queue, &mut target.camera_depth, view_proj);
            self.draw_depth(encoder, target, &draws, &layer, depth, false);
        }
        let mut slot = 0;
        {
            let (view, resolve, depth) = match &target.multisample {
                Some(m) => (&m.color, Some(picture), &m.depth),
                None => (picture, None, &target.depth_view),
            };
            let mut pass = crate::counted::Pass::begin(
                encoder,
                &wgpu::RenderPassDescriptor {
                    label: Some("ljos_3d scene"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: resolve,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(clear),
                            store: if resolve.is_none() {
                                wgpu::StoreOp::Store
                            } else {
                                wgpu::StoreOp::Discard
                            },
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Discard,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: target.timer.as_ref().and_then(|t| t.scene_part(true, true)),
                    ..Default::default()
                },
            );
            pass.set_bind_group(0, &target.frame_group, &[]);
            pass.set_bind_group(3, self.ibl.group(backdrop), &[]);
            if sky {
                // Its layout is the materials', so every group is bound
                // for it, though it reads only the frame and the probe.
                pass.set_pipeline(&self.skies[&(samples, format, SkyFace::Probe)]);
                pass.set_bind_group(1, &target.model_group, &[0, 0]);
                pass.set_bind_group(2, self.maps.group(plain_maps), &[]);
                pass.draw(0..3, 0..1);
            }
            if let Some(cube) = cube_sky {
                pass.set_pipeline(&self.skies[&(samples, format, SkyFace::Cube)]);
                pass.set_bind_group(1, &target.model_group, &[0, 0]);
                pass.set_bind_group(2, self.maps.group(plain_maps), &[]);
                pass.set_bind_group(3, self.ibl.group(cube), &[]);
                pass.draw(0..3, 0..1);
                pass.set_bind_group(3, self.ibl.group(backdrop), &[]);
            }
            let scene_probe = bound;
            let mut bound_probe = backdrop;
            let mut bound = None;
            let mut bound_maps = None;
            // Models alike that are not drawn as one still share a mesh, and
            // plain ones the instance buffer's first row.
            let mut bound_model = None;
            let mut bound_mesh = None;
            for draw in &draws {
                let probe = draw.probe.unwrap_or(scene_probe);
                if probe != bound_probe {
                    pass.set_bind_group(3, self.ibl.group(probe), &[]);
                    bound_probe = probe;
                }
                if let Some(Custom { key, .. }) = draw.custom {
                    // A program's pipeline and block are its own, so the
                    // next lit draw binds its own again.
                    pass.set_pipeline(&self.programs.material(&key)[0]);
                    pass.set_bind_group(2, &target.custom_slots[slot].group, &[]);
                    slot += 1;
                    bound = None;
                    bound_maps = None;
                } else {
                    if bound != Some(draw.key) {
                        pass.set_pipeline(&self.pipelines[&draw.key]);
                        bound = Some(draw.key);
                    }
                    if bound_maps != Some(draw.lit_maps) {
                        pass.set_bind_group(2, self.maps.group(draw.lit_maps), &[]);
                        bound_maps = Some(draw.lit_maps);
                    }
                }
                let mesh = self.gpu_mesh(draw.mesh);
                let offset = (u64::from(draw.slot) * self.model_stride) as u32;
                let joints = (u64::from(draw.copies.joints) * JOINT_SLOT) as u32;
                if bound_model != Some((offset, joints)) {
                    pass.set_bind_group(1, &target.model_group, &[offset, joints]);
                    bound_model = Some((offset, joints));
                }
                if bound_mesh != Some((draw.mesh, draw.copies.first)) {
                    bind_mesh(&mut pass, mesh, &target.instances.buffer, draw.copies);
                    bound_mesh = Some((draw.mesh, draw.copies.first));
                }
                let ends = mesh.wire(draw.key.wire).map(|lines| (lines, lines.count));
                match draw.key.wire.drawn(ends) {
                    Some(wire::Drawn::Ends(lines)) => {
                        // Made for each wireframe drawn while preparing.
                        if let Some(group) = target.wire_groups.get(&lines.id) {
                            pass.set_bind_group(1, group, &[offset, joints]);
                        }
                        pass.set_vertex_buffer(0, lines.vertices.slice(..));
                        if let Some(extra) = &lines.extra {
                            pass.set_vertex_buffer(2, extra.slice(..));
                        }
                        pass.set_vertex_buffer(3, lines.corners.slice(..));
                        pass.draw(0..lines.count, 0..draw.copies.count);
                        // A custom material's back, drawn by a pipeline of
                        // its own (`Programs::material`).
                        if let Some(Custom { key, .. }) = draw.custom {
                            for sided in &self.programs.material(&key)[1..] {
                                pass.set_pipeline(sided);
                                pass.draw(0..lines.count, 0..draw.copies.count);
                            }
                        }
                        // The next mesh bound is bound whole again, and
                        // the model group without these corners.
                        bound_mesh = None;
                        bound_model = None;
                    }
                    Some(wire::Drawn::Triangles) => {
                        pass.draw_indexed(0..mesh.count, 0, 0..draw.copies.count);
                    }
                    // A wireframe that could not be made, as the geometry
                    // is gone or no longer decodes.
                    None => {}
                }
            }
        }
        if processed && !environment.behind {
            if depth_pass {
                let depth = target
                    .post
                    .view(device, post::DEPTH_KEY, [w, h], post::DEPTH);
                let layer = self.camera_depth(device, queue, &mut target.camera_depth, view_proj);
                self.draw_depth(encoder, target, &draws, &layer, &depth, true);
            }
            if surface_pass {
                self.draw_surfaces(device, encoder, target, &draws, bound, plain_maps);
            }
            Chain {
                device,
                queue,
                encoder,
                pipes: &mut self.post,
                programs: &mut self.programs,
                maps: &mut self.maps,
                buffers: &mut target.post,
                environment,
                view: post::View {
                    view: view.0,
                    projection: proj.0,
                    inverse_projection: inverse_projection.0,
                    view_projection: view_proj.0,
                    camera: frame.camera,
                    direction: frame.camera_dir,
                    near,
                    far,
                },
                size: [w, h],
                output: &target.color_view,
                output_format: COLOR_FORMAT,
                frame: target.frames as f32,
                timer: target.timer.as_ref(),
                started: depth_pass || surface_pass,
                surfaces: surface_pass,
            }
            .run();
        }
        if let Some(timer) = &mut target.timer {
            timer.end(encoder, shadows_drawn, processed);
        }
        let models: usize = draws.iter().map(|d| d.models as usize).sum();
        target.drawn_models = models;
        let encoded = clock.lap();
        crate::stats::count(|c| {
            c.models_drawn += models as u64;
            c.prepare_seconds += prepared;
            c.encode_seconds += encoded;
        });
        crate::stats::record_render(
            (draws.len() + usize::from(sky)) as u32,
            target.shadow_passes,
        );
        self.lists = Lists {
            listed,
            keys,
            draws,
            uniforms,
            casters,
            bounds,
            rows,
            joint_slots,
            batch,
        };
        target.drawn = Some((scene.revision(), self.settings));
        true
    }

    /// The group the depth passes draw the camera's view with. Both passes
    /// of a frame see one camera, so one buffer a target, written before
    /// the submission, holds what each of them reads.
    fn camera_depth(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        kept: &mut Option<(wgpu::Buffer, wgpu::BindGroup, ShadowLayer)>,
        view_proj: Mat4,
    ) -> wgpu::BindGroup {
        let layer = ShadowLayer {
            view_proj: view_proj.0,
            params: [0.0; 4],
        };
        if let Some((buffer, group, written)) = kept {
            if *written != layer {
                crate::counted::write_buffer(queue, buffer, 0, bytemuck::bytes_of(&layer));
                *written = layer;
            }
            return group.clone();
        }
        let buffer = crate::counted::create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor {
                label: Some("ljos_3d camera depth"),
                contents: bytemuck::bytes_of(&layer),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            },
        );
        let group = crate::counted::create_bind_group(
            device,
            &wgpu::BindGroupDescriptor {
                label: Some("ljos_3d camera depth"),
                layout: &self.layer_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &buffer,
                        offset: 0,
                        size: wgpu::BufferSize::new(std::mem::size_of::<ShadowLayer>() as u64),
                    }),
                }],
            },
        );
        *kept = Some((buffer, group.clone(), layer));
        group
    }

    /// Draws the depth the post-processing passes read: what writes depth
    /// in the picture, seen from the camera.
    fn draw_depth(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &Target,
        draws: &[Draw],
        group: &wgpu::BindGroup,
        depth: &wgpu::TextureView,
        timed: bool,
    ) {
        let mut pass = crate::counted::Pass::begin(
            encoder,
            &wgpu::RenderPassDescriptor {
                label: Some("ljos_3d camera depth"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                // The post passes' time starts here, as they read this depth.
                timestamp_writes: target
                    .timer
                    .as_ref()
                    .filter(|_| timed)
                    .and_then(|t| t.post_pass(true, false)),
                ..Default::default()
            },
        );
        pass.set_bind_group(0, group, &[0]);
        let mut bound = None;
        for draw in draws {
            if !writes_camera_depth(draw) {
                continue;
            }
            let pipeline = (draw.key.cull, draw.key.extra);
            if bound != Some(pipeline) {
                pass.set_pipeline(&self.shadow_pipelines[&pipeline]);
                bound = Some(pipeline);
            }
            let mesh = self.gpu_mesh(draw.shape);
            let offset = (u64::from(draw.slot) * self.model_stride) as u32;
            let joints = (u64::from(draw.copies.joints) * JOINT_SLOT) as u32;
            pass.set_bind_group(1, &target.model_group, &[offset, joints]);
            bind_mesh(&mut pass, mesh, &target.instances.buffer, draw.copies);
            pass.draw_indexed(0..mesh.count, 0, 0..draw.copies.count);
        }
    }

    /// Draws the depth with each surface's normal and material, for the
    /// passes that read all three.
    fn draw_surfaces(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        target: &mut Target,
        draws: &[Draw],
        bound: Bound,
        plain_maps: GroupId,
    ) {
        let size = target.size;
        let depth = target.post.view(device, post::DEPTH_KEY, size, post::DEPTH);
        let normal = target
            .post
            .view(device, post::NORMAL_KEY, size, gbuffer::NORMAL);
        let material = target
            .post
            .view(device, post::MATERIAL_KEY, size, gbuffer::MATERIAL);
        let attachment = |view, clear| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        let mut pass = crate::counted::Pass::begin(
            encoder,
            &wgpu::RenderPassDescriptor {
                label: Some("ljos_3d surfaces"),
                color_attachments: &[
                    attachment(&normal, gbuffer::EMPTY),
                    attachment(&material, wgpu::Color::TRANSPARENT),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                // The post passes' time starts here, as they read these.
                timestamp_writes: target.timer.as_ref().and_then(|t| t.post_pass(true, false)),
                ..Default::default()
            },
        );
        pass.set_bind_group(0, &target.frame_group, &[]);
        pass.set_bind_group(3, self.ibl.group(bound), &[]);
        for draw in draws {
            if !writes_camera_depth(draw) {
                continue;
            }
            pass.set_pipeline(self.surfaces.pipeline(surface_key(draw)));
            let maps = if draw.custom.is_some() {
                plain_maps
            } else {
                draw.maps
            };
            pass.set_bind_group(2, self.maps.group(maps), &[]);
            let mesh = self.gpu_mesh(draw.shape);
            let offset = (u64::from(draw.slot) * self.model_stride) as u32;
            let joints = (u64::from(draw.copies.joints) * JOINT_SLOT) as u32;
            pass.set_bind_group(1, &target.model_group, &[offset, joints]);
            bind_mesh(&mut pass, mesh, &target.instances.buffer, draw.copies);
            pass.draw_indexed(0..mesh.count, 0, 0..draw.copies.count);
        }
    }

    /// Draws the shadow maps, unless they already show what the plan
    /// and the casters would draw into them.
    fn draw_shadows(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &mut Target,
        plan: &Plan,
        casters: &[Caster],
        (instances, joints): (&[InstanceRow], &[JointSlot]),
    ) {
        let Some(shadows) = target.shadows.as_mut() else {
            return;
        };
        let caster = |c: &Caster| -> CasterKey {
            let revision = match c.mesh {
                MeshKey::Primitive(_) => 0,
                MeshKey::Custom(id) => self.custom[&id].revision,
            };
            (
                c.mesh,
                revision,
                c.world.0,
                c.cull,
                c.copies,
                [c.places.0.0, c.places.1.0],
            )
        };
        // Compared where they are, the rows and joints as the bytes the
        // GPU is given: a frame whose shadows stay copies none of it,
        // which an unskinned scene's 16 KB joint slot made costly.
        let bytes = |a: &[u8], b: &[u8]| a == b;
        let same = shadows.drawn.as_ref().is_some_and(|k| {
            bytes(
                bytemuck::cast_slice(&k.layers),
                bytemuck::cast_slice(&plan.layers),
            ) && k.casters.len() == casters.len()
                && k.casters.iter().zip(casters).all(|(k, c)| *k == caster(c))
                && bytes(
                    bytemuck::cast_slice(&k.instances),
                    bytemuck::cast_slice(instances),
                )
                && bytes(
                    bytemuck::cast_slice(&k.joints),
                    bytemuck::cast_slice(joints),
                )
        });
        if same {
            return;
        }
        let stride = self.layer_stride as usize;
        let size = std::mem::size_of::<ShadowLayer>();
        let mut bytes = vec![0u8; (plan.layers.len() - 1) * stride + size];
        for (i, layer) in plan.layers.iter().enumerate() {
            bytes[i * stride..i * stride + size].copy_from_slice(bytemuck::bytes_of(layer));
        }
        crate::counted::write_buffer(queue, &shadows.layer_buffer, 0, &bytes);
        let n = plan.layers.len();
        for (i, layer) in plan.layers.iter().enumerate() {
            let planes = frustum(&Mat4(layer.view_proj));
            let mut pass = crate::counted::Pass::begin(
                encoder,
                &wgpu::RenderPassDescriptor {
                    label: Some("ljos_3d shadow"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &shadows.maps.views[i],
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: target.timer.as_ref().and_then(|t| t.shadow_pass(i, n)),
                    ..Default::default()
                },
            );
            let offset = (i as u64 * self.layer_stride) as u32;
            pass.set_bind_group(0, &shadows.layer_group, &[offset]);
            let mut bound = None;
            for c in casters {
                if outside(&planes, c.centre, c.radius) {
                    continue;
                }
                if bound != Some((c.cull, c.extra)) {
                    pass.set_pipeline(&self.shadow_pipelines[&(c.cull, c.extra)]);
                    bound = Some((c.cull, c.extra));
                }
                let mesh = self.gpu_mesh(c.mesh);
                let offset = (u64::from(c.slot) * self.model_stride) as u32;
                let joints = (u64::from(c.copies.joints) * JOINT_SLOT) as u32;
                pass.set_bind_group(1, &target.model_group, &[offset, joints]);
                bind_mesh(&mut pass, mesh, &target.instances.buffer, c.copies);
                pass.draw_indexed(0..mesh.count, 0, 0..c.copies.count);
            }
            target.shadow_passes += 1;
        }
        // The key's lists are filled again in place.
        let mut key = shadows.drawn.take().unwrap_or_default();
        key.layers.clone_from(&plan.layers);
        key.casters.clear();
        key.casters.extend(casters.iter().map(caster));
        key.instances.clear();
        key.instances.extend_from_slice(instances);
        key.joints.clear();
        key.joints.extend_from_slice(joints);
        shadows.drawn = Some(key);
    }

    /// Makes the pipeline that draws pictures into a pass of `format`;
    /// needed once per format before [`Renderer::blit`].
    pub fn prepare_blit(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        let layout = &self.blit_layout;
        for upside_down in [false, true] {
            self.blits.entry((format, upside_down)).or_insert_with(|| {
                let shader = crate::counted::create_shader_module(
                    device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("ljos_3d blit"),
                        source: wgpu::ShaderSource::Wgsl(include_str!("shaders/blit.wgsl").into()),
                    },
                );
                let pipeline_layout =
                    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("ljos_3d blit"),
                        bind_group_layouts: &[Some(layout)],
                        immediate_size: 0,
                    });
                crate::counted::create_render_pipeline(
                    device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("ljos_3d blit"),
                        layout: Some(&pipeline_layout),
                        vertex: wgpu::VertexState {
                            module: &shader,
                            entry_point: Some(if upside_down { "vs_turned" } else { "vs_main" }),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: Default::default(),
                        depth_stencil: None,
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: &shader,
                            entry_point: Some("fs_main"),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format,
                                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: None,
                    },
                )
            });
        }
    }

    /// Draws `target`'s picture over the pass's viewport, which the host
    /// has set to the view's rect. Draws nothing for a format
    /// [`Renderer::prepare_blit`] was not given.
    pub fn blit(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        format: wgpu::TextureFormat,
        target: &Target,
    ) {
        let Some(pipeline) = self.blits.get(&(format, target.upside_down)) else {
            return;
        };
        // The pass is the host's, so what is set and drawn on it is
        // counted here.
        crate::counted::set_on_host_pass(1, 1);
        crate::counted::drawn(3, 1);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &target.blit_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What each pipeline layout binds, in units, summed over its groups.
    fn sum(groups: &[&[wgpu::BindGroupLayoutEntry]]) -> (u32, u32) {
        groups
            .iter()
            .map(|g| units(g))
            .fold((0, 0), |(t, s), (gt, gs)| (t + gt, s + gs))
    }

    #[test]
    fn every_lit_layout_binds_no_more_than_gl_has_units() {
        // #1464: wgpu-hal's GL backend panicked making the lit layout,
        // which bound 17 textures with a wireframe's corners in it.
        let frame = shadow::frame_entries();
        let probe = ibl::probe_entries();
        let (plain, corners) = (
            gpu_extra::model_entries(false),
            gpu_extra::model_entries(true),
        );
        let (baked, unbaked) = (maps::layout_entries(true), maps::layout_entries(false));
        for (name, layout) in [
            (
                "lit, sky and surfaces",
                sum(&[&frame, &plain, &baked, &probe]),
            ),
            ("edges on GL", sum(&[&frame, &corners, &unbaked, &probe])),
            ("shadow casters", sum(&[&plain])),
        ] {
            assert!(
                layout.0 <= GL_TEXTURE_UNITS && layout.1 <= GL_TEXTURE_UNITS,
                "{name} binds {} textures and {} samplers",
                layout.0,
                layout.1
            );
        }
        assert!(
            edge_textures(true) > GL_TEXTURE_UNITS,
            "edges with the lightmap fit after all: GL can draw them baked"
        );
        assert_eq!(
            edge_textures(false),
            sum(&[&frame, &corners, &unbaked, &probe]).0
        );
    }

    #[cfg(feature = "snippets")]
    #[test]
    fn a_custom_materials_layout_binds_no_more_than_gl_has_units() {
        // The program's group in the most it holds: its textures, the
        // depth, its morphs and the screen, each with a sampler.
        let program = crate::snippet::MAX_TEXTURES as u32 + 3;
        let (t, s) = sum(&[
            &shadow::frame_entries(),
            &gpu_extra::model_entries(true),
            &ibl::probe_entries(),
        ]);
        assert!(t + program <= GL_TEXTURE_UNITS, "{} textures", t + program);
        assert!(s + program <= GL_TEXTURE_UNITS, "{} samplers", s + program);
    }

    #[test]
    fn a_sample_count_is_brought_to_one_the_device_has() {
        let webgpu = [1, 4];
        assert_eq!(pick_samples(&webgpu, 1), 1);
        assert_eq!(pick_samples(&webgpu, 2), 4, "up, not off");
        assert_eq!(pick_samples(&webgpu, 4), 4);
        assert_eq!(pick_samples(&webgpu, 8), 4, "down to the most there is");
        assert_eq!(pick_samples(&[1, 2, 4, 8], 2), 2);
        assert_eq!(pick_samples(&[1], 8), 1, "none without multisampling");
    }

    #[test]
    fn a_sheared_orthographic_projection_casts_its_rays_slanted() {
        // x on screen moves with depth: the rays lean to +x as they go in.
        let proj = Mat4([
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [1.0, 0.0, -0.1, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]);
        let r = parallel_rays(&proj, &Mat4::IDENTITY).unwrap();
        let h = std::f32::consts::FRAC_1_SQRT_2;
        assert!(
            (r.x - h).abs() < 1e-5 && r.y.abs() < 1e-5 && (r.z + h).abs() < 1e-5,
            "{r:?}"
        );
        let turned = Mat4::from_trs(
            Vec3::ZERO,
            Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), std::f32::consts::FRAC_PI_2),
            Vec3::ONE,
        );
        let straight = Camera::Orthographic {
            clip_near: 10.0,
            clip_far: 1000.0,
            horizontal_magnification: 1.0,
            vertical_magnification: 1.0,
            frustum_culling: false,
        }
        .projection(200.0, 100.0);
        let r = parallel_rays(&straight, &turned).unwrap();
        let d = turned.forward();
        assert!(
            (r - d).length() < 1e-5,
            "an unsheared one looks ahead: {r:?} {d:?}"
        );
    }

    /// `proj` multiplied through by 2^-35, which draws the same picture.
    fn shrunk(proj: &Mat4) -> Mat4 {
        Mat4(proj.0.map(|c| c.map(|v| v * 2f32.powi(-35))))
    }

    fn sheared_frustum() -> Mat4 {
        // Qt's rows (1,0,0.5,0; 0,2,0,0; 0,0,-11/9,-2000/9; 0,0,-1,0).
        Mat4([
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 2.0, 0.0, 0.0],
            [0.5, 0.0, -11.0 / 9.0, -1.0],
            [0.0, 0.0, -2000.0 / 9.0, 0.0],
        ])
    }

    fn near_enough(a: &Mat4, b: &Mat4) -> bool {
        a.0.iter()
            .flatten()
            .zip(b.0.iter().flatten())
            .all(|(x, y)| (x - y).abs() <= 1e-5 * x.abs().max(y.abs()).max(1.0))
    }

    #[test]
    fn a_projection_scaled_down_casts_its_rays_the_same_way() {
        let proj = Mat4([
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [1.0, 0.0, -0.1, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]);
        let want = parallel_rays(&proj, &Mat4::IDENTITY).unwrap();
        let got = parallel_rays(&shrunk(&proj), &Mat4::IDENTITY);
        assert!(
            got.is_some_and(|r| (r - want).length() < 1e-5),
            "{got:?} {want:?}"
        );
    }

    #[test]
    fn a_projection_scaled_down_unprojects_exactly_up_to_its_scale() {
        let proj = sheared_frustum();
        let want = unprojection(&proj);
        let got = unprojection(&shrunk(&proj));
        let back = Mat4(got.0.map(|c| c.map(|v| v * 2f32.powi(-35))));
        assert!(near_enough(&back, &want), "{:?} {:?}", got.0, want.0);
    }

    #[test]
    fn a_projection_scaled_down_shows_the_same_sky() {
        let proj = sheared_frustum();
        let view = Mat4::from_trs(
            Vec3::new(5.0, -2.0, 300.0),
            Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), 0.7),
            Vec3::ONE,
        )
        .inverse()
        .unwrap();
        let want = sky_unprojection(&proj, &view);
        let got = sky_unprojection(&shrunk(&proj), &view);
        for p in [
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(-1.0, 1.0, 1.0),
            Vec3::new(1.0, -1.0, 0.5),
        ] {
            let [x, y, z, w] = want.project(p);
            let a = Vec3::new(x, y, z) * (1.0 / w);
            let [x, y, z, w] = got.project(p);
            let b = Vec3::new(x, y, z) * (1.0 / w);
            assert!(
                (a.normalized() - b.normalized()).length() < 1e-5,
                "{p:?}: {a:?} {b:?}"
            );
        }
    }

    #[test]
    fn a_far_plane_at_infinity_reaches_the_gpu_as_the_largest_float() {
        assert_eq!(finite_far(f32::INFINITY), f32::MAX);
        assert_eq!(finite_far(1000.0), 1000.0);
    }

    #[test]
    fn the_frame_fits_webgl2s_smallest_uniform_block() {
        assert!(std::mem::size_of::<FrameUniform>() <= 16384);
    }

    #[test]
    fn a_frustum_keeps_what_it_sees_and_drops_what_it_does_not() {
        let proj = Camera::PERSPECTIVE.projection(200.0, 100.0);
        let view = Mat4::from_trs(
            Vec3::new(0.0, 0.0, 300.0),
            crate::math::Quat::IDENTITY,
            Vec3::ONE,
        )
        .inverse()
        .unwrap();
        let planes = frustum(&(proj * view));
        assert!(!outside(&planes, Vec3::ZERO, 50.0));
        assert!(outside(&planes, Vec3::new(2000.0, 0.0, 0.0), 50.0));
        assert!(outside(&planes, Vec3::new(0.0, 0.0, 400.0), 50.0), "behind");
        assert!(
            outside(&planes, Vec3::new(0.0, 0.0, -20000.0), 50.0),
            "past far"
        );
        // Partly in is in.
        assert!(!outside(&planes, Vec3::new(0.0, 0.0, 320.0), 50.0));
    }

    /// The order draws that blend or not and read the picture or not, at
    /// those depths, were put in by stable sorts before there were keys.
    fn sorted_as_before(draws: &[(bool, bool, f32)]) -> Vec<usize> {
        let of = |blends: bool, reads: bool| {
            (0..draws.len())
                .filter(move |&i| draws[i].0 == blends && draws[i].1 == reads)
                .collect::<Vec<_>>()
        };
        let depth = |i: &usize| draws[*i].2;
        let mut opaque = of(false, false);
        let mut reading = of(false, true);
        reading.extend(of(true, true));
        let mut blended = of(true, false);
        opaque.sort_by(|a, b| depth(a).total_cmp(&depth(b)));
        reading.sort_by(|a, b| depth(b).total_cmp(&depth(a)));
        blended.sort_by(|a, b| depth(b).total_cmp(&depth(a)));
        opaque.into_iter().chain(reading).chain(blended).collect()
    }

    #[test]
    fn sorted_keys_put_the_draws_where_stable_sorts_by_depth_did() {
        // Few depths, so many draws are as far as another, and the ends of
        // a float's order among them.
        let depths = [
            0.0,
            -0.0,
            1.0,
            -1.0,
            2.5,
            1e30,
            -1e30,
            f32::MIN_POSITIVE,
            -f32::MIN_POSITIVE,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
            -f32::NAN,
        ];
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize
        };
        for n in [0, 1, 2, 7, 64, 1000] {
            let draws: Vec<(bool, bool, f32)> = (0..n)
                .map(|_| {
                    (
                        next() % 2 == 0,
                        next() % 3 == 0,
                        depths[next() % depths.len()],
                    )
                })
                .collect();
            let mut keys: Vec<u128> = draws
                .iter()
                .enumerate()
                .map(|(i, &(blends, reads, depth))| {
                    draw_key(Pass::of(blends, reads), depth, i as u32)
                })
                .collect();
            keys.sort_unstable();
            let order: Vec<usize> = keys.iter().map(|&k| key_index(k)).collect();
            assert_eq!(order, sorted_as_before(&draws), "{n} draws");
            let opaque = draws.iter().filter(|d| !d.0 && !d.1).count();
            assert_eq!(keys.partition_point(|&k| opaque_key(k)), opaque);
        }
    }

    #[test]
    fn a_draw_is_small_beside_a_models_uniforms() {
        // A draw is copied once into its place each frame and the keys are
        // what is sorted; a model's uniforms are where the frame keeps them.
        let (draw, uniforms) = (size_of::<Draw>(), size_of::<ModelUniform>());
        assert!(
            draw * 2 <= uniforms,
            "a draw is {draw} bytes, uniforms {uniforms}"
        );
    }
}
