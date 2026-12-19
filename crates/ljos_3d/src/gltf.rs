//! glTF 2.0 files read into what a [`Scene`] draws: QtQuick3D's
//! `RuntimeLoader`.
//!
//! Reading is two steps so that a host can fetch a file's other files its
//! own way between them: [`parse`] reads the JSON (or the GLB container)
//! and says which external files the document names; [`Document::build`]
//! is given those files' bytes and makes an [`Asset`]: the file's nodes,
//! their meshes as [`CustomGeometry`] and their materials. Both are plain
//! work on bytes, meant for a background thread, and neither touches a
//! file, the network or a GPU.
//!
//! Every range a file gives (a buffer view in a buffer, an accessor in a
//! view, an index into the vertices) is checked here before it is read, so
//! a broken or hostile file is an error or a warning, never a panic.

use std::collections::HashMap;
use std::sync::Arc;

use crate::budget::{Budget, LeftOut};
use crate::fetch::{Fetch, fetch_all};
use crate::geometry::{ComponentType, CustomGeometry, PrimitiveType, Semantic};
use crate::instancing::{MAX_JOINTS, Skin};
use crate::math::{Mat4, Quat, Vec3};
use crate::scene::{
    AlphaMode, Color, CullMode, Lighting, Material, MeshSource, Model, Node, NodeId, NodeKind,
    PrincipledMaps, PrincipledMaterial, Scene, SpecularGlossy, Surface, Transform,
};
use crate::texture::{self, Channel, PixelEncoding, Sampling, Texture, TexturePixels, Tiling};

/// The widest or tallest picture a file's texture may be: a 8192 by 8192
/// RGBA texture is 256 MiB, which is already more than a phone gives one.
pub const MAX_IMAGE_SIDE: u32 = 8192;

/// How many warnings a file's reading keeps. A mesh that nodes weigh each
/// their own way is read again for each weighing, and with it every
/// warning its primitives give: past this many, warnings are counted
/// rather than kept, and their number is told after the rest.
pub const MAX_WARNINGS: usize = 100;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LoadError {
    /// The bytes are not glTF: JSON that does not parse, a GLB container
    /// that is cut short, or a document that refers to what it lacks.
    #[error("not a glTF 2.0 file: {0}")]
    Parse(String),
    /// A buffer's bytes could not be had or are fewer than it says.
    #[error("buffer {index} ({uri}): {reason}")]
    Buffer {
        index: usize,
        uri: String,
        reason: String,
    },
    /// The file names no node that can be drawn.
    #[error("the file has no nodes")]
    Empty,
    /// The file itself could not be had.
    #[error("{0}")]
    File(String),
    /// The bytes are not a Wavefront OBJ file (`crate::obj`).
    #[error("not an OBJ file: {0}")]
    Obj(String),
}

/// A parsed glTF file whose external files have not been read yet.
pub struct Document {
    document: ::gltf::Document,
    blob: Option<Vec<u8>>,
    /// The file's own bytes, the GLB's chunk and data URIs among them:
    /// part of what its budget is measured against.
    size: usize,
}

impl std::fmt::Debug for Document {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Document")
            .field("nodes", &self.document.nodes().len())
            .field("blob", &self.blob.as_ref().map(Vec::len))
            .finish_non_exhaustive()
    }
}

/// Reads a `.gltf` (JSON) or `.glb` (binary) file.
pub fn parse(bytes: &[u8]) -> Result<Document, LoadError> {
    let gltf = ::gltf::Gltf::from_slice_without_validation(bytes)
        .map_err(|e| LoadError::Parse(describe(&e)))?;
    let mut json = gltf.document.into_json();
    check_what_validation_skips(&mut json)?;
    let document = ::gltf::Document::from_json(json).map_err(|e| LoadError::Parse(describe(&e)))?;
    Ok(Document {
        document,
        blob: gltf.blob,
        size: bytes.len(),
    })
}

// gltf-json's validation leaves some of what the gltf crate then unwraps
// unchecked, so a file that breaks those rules would panic the reader:
// - a primitive's POSITION accessor is looked up before its index is
//   checked;
// - an image needs a URI or a buffer view, and one in a buffer view a MIME
//   type. Images are told apart by their bytes here, so a missing MIME
//   type is filled in rather than refused.
fn check_what_validation_skips(json: &mut ::gltf::json::Root) -> Result<(), LoadError> {
    use ::gltf::json::validation::Checked;
    for (m, mesh) in json.meshes.iter().enumerate() {
        for (p, primitive) in mesh.primitives.iter().enumerate() {
            let position = primitive
                .attributes
                .get(&Checked::Valid(::gltf::json::mesh::Semantic::Positions));
            if position.is_some_and(|a| a.value() >= json.accessors.len()) {
                return Err(LoadError::Parse(format!(
                    "meshes[{m}].primitives[{p}].attributes.POSITION: Index out of range"
                )));
            }
        }
    }
    for (i, image) in json.images.iter_mut().enumerate() {
        match (&image.buffer_view, &image.uri) {
            (None, None) => {
                return Err(LoadError::Parse(format!(
                    "images[{i}]: neither a uri nor a bufferView"
                )));
            }
            (Some(_), _) if image.mime_type.is_none() => {
                image.mime_type = Some(::gltf::json::image::MimeType("image/png".to_owned()));
            }
            _ => {}
        }
    }
    Ok(())
}

// The crate's validation error is a list of JSON paths; the first one is
// what a person fixing the file needs to look at.
fn describe(e: &::gltf::Error) -> String {
    match e {
        ::gltf::Error::Validation(errors) => match errors.first() {
            Some((path, error)) if errors.len() == 1 => format!("{path}: {error}"),
            Some((path, error)) => {
                format!("{path}: {error} (and {} more)", errors.len() - 1)
            }
            None => e.to_string(),
        },
        _ => e.to_string(),
    }
}

impl Document {
    /// The files the document names beside itself, buffers and images, as
    /// they are written in it (relative URIs, still percent-encoded). Data
    /// URIs and the GLB's own chunk are not among them.
    pub fn external_uris(&self) -> Vec<String> {
        let buffers = self.document.buffers().filter_map(|b| match b.source() {
            ::gltf::buffer::Source::Uri(uri) => Some(uri),
            ::gltf::buffer::Source::Bin => None,
        });
        let images = self.document.images().filter_map(|i| match i.source() {
            ::gltf::image::Source::Uri { uri, .. } => Some(uri),
            ::gltf::image::Source::View { .. } => None,
        });
        let mut out: Vec<String> = Vec::new();
        for uri in buffers.chain(images) {
            if !uri.starts_with("data:") && !out.iter().any(|u| u == uri) {
                out.push(uri.to_owned());
            }
        }
        out
    }

    /// Makes the asset, asking `fetch` for each of
    /// [`external_uris`](Self::external_uris). A buffer that cannot be had
    /// is an error; an image that cannot be had or decoded is a warning
    /// and its material keeps its factors.
    ///
    /// Primitives that read the same accessors share one geometry, skins
    /// that read the same accessor one set of matrices, and images that
    /// name the same bytes one picture. What the file grows to past that
    /// is held to a budget measured against the file and its buffers
    /// (`crate::budget`): a primitive, a skin's matrices or the models a
    /// node places that would pass it are left out with a warning, and the
    /// rest still loads. Pictures are held to a budget of their own.
    pub fn build(
        &self,
        fetch: &mut dyn FnMut(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Asset, LoadError> {
        let doc = &self.document;
        let mut buffers = Vec::with_capacity(doc.buffers().len());
        let mut input = self.size;
        for b in doc.buffers() {
            let (uri, bytes) = match b.source() {
                ::gltf::buffer::Source::Bin => ("the GLB chunk".to_owned(), self.blob.clone()),
                ::gltf::buffer::Source::Uri(uri) => {
                    let got = if uri.starts_with("data:") {
                        data_uri(uri)
                    } else {
                        fetch(uri).inspect(|b| input = input.saturating_add(b.len()))
                    };
                    let bytes = got.map_err(|reason| LoadError::Buffer {
                        index: b.index(),
                        uri: shorten(uri),
                        reason,
                    })?;
                    (shorten(uri), Some(bytes))
                }
            };
            let Some(bytes) = bytes else {
                return Err(LoadError::Buffer {
                    index: b.index(),
                    uri,
                    reason: "the file has no binary chunk".to_owned(),
                });
            };
            if bytes.len() < b.length() {
                return Err(LoadError::Buffer {
                    index: b.index(),
                    uri,
                    reason: format!("{} bytes, but it says {}", bytes.len(), b.length()),
                });
            }
            buffers.push(bytes);
        }
        let mut builder = Builder {
            doc,
            buffers: &buffers,
            fetch,
            images: HashMap::new(),
            geometries: HashMap::new(),
            morphed: HashMap::new(),
            inverse_binds: HashMap::new(),
            budget: Budget::for_input(input),
            placing: Budget::for_input(input),
            over: LeftOut::default(),
            pixels: Budget::for_pixels(input),
            pixels_over: LeftOut::default(),
            warnings: Vec::new(),
            untold: 0,
        };
        builder.asset()
    }
}

/// Reads the file at `url` and the files it names beside itself through
/// `fetch`, and calls `done` with the asset. For a host whose files and
/// work are on one thread, such as a web page; one with a pool to parse on
/// fetches with [`fetch_all`](crate::fetch::fetch_all) and calls
/// [`parse`] and [`Document::build`] there, which is this in steps.
pub fn load<F>(
    fetch: &F,
    cx: &F::Cx,
    url: &str,
    done: impl FnOnce(&F::Cx, Result<Asset, LoadError>) + 'static,
) where
    F: Fetch + Clone + 'static,
{
    let (others, base) = (fetch.clone(), url.to_owned());
    fetch.fetch(
        cx,
        url,
        Box::new(move |cx, got| {
            let doc = match got.map_err(LoadError::File).and_then(|b| parse(&b)) {
                Ok(doc) => doc,
                Err(err) => return done(cx, Err(err)),
            };
            let uris = doc.external_uris();
            fetch_all(&others, cx, &base, uris, move |cx, mut files| {
                done(cx, doc.build(&mut |uri| files.take(uri)));
            });
        }),
    );
}

// A data URI can be megabytes; an error message needs only its start.
fn shorten(uri: &str) -> String {
    if uri.starts_with("data:") {
        let head: String = uri.chars().take(40).collect();
        format!("{head}…")
    } else {
        uri.to_owned()
    }
}

/// The bytes of a `data:` URI.
fn data_uri(uri: &str) -> Result<Vec<u8>, String> {
    let (header, payload) = uri
        .strip_prefix("data:")
        .and_then(|rest| rest.split_once(','))
        .ok_or_else(|| "a data URI without a comma".to_owned())?;
    if !header.ends_with(";base64") {
        return Err("a data URI that is not base64".to_owned());
    }
    base64(payload).ok_or_else(|| "a data URI whose base64 is broken".to_owned())
}

/// Standard base64, padding optional. glTF writers use nothing else, and
/// the decoder is twenty lines against a dependency.
fn base64(text: &str) -> Option<Vec<u8>> {
    fn value(c: u8) -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    }
    let text = text.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 2);
    for chunk in text.chunks(4) {
        if chunk.len() == 1 {
            return None;
        }
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= value(*c)? << (18 - 6 * i);
        }
        let bytes = n.to_be_bytes();
        out.extend_from_slice(&bytes[1..chunk.len()]);
    }
    Some(out)
}

/// A glTF file made into scene data: what a `RuntimeLoader` shows.
#[derive(Debug, Default)]
pub struct Asset {
    pub nodes: Vec<AssetNode>,
    /// The nodes the file's scene starts from.
    pub roots: Vec<usize>,
    pub meshes: Vec<AssetMesh>,
    pub materials: Vec<AssetMaterial>,
    pub skins: Vec<AssetSkin>,
    /// The box the drawn meshes fill, in the space the roots are placed
    /// in; None when nothing is drawn.
    pub bounds: Option<(Vec3, Vec3)>,
    /// What was left out and why: a primitive of points, an image that
    /// would not decode.
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub struct AssetNode {
    pub name: Option<String>,
    pub transform: Transform,
    pub mesh: Option<usize>,
    /// Into [`Asset::skins`]: the joints that bend the node's mesh.
    pub skin: Option<usize>,
    pub children: Vec<usize>,
}

/// A skin as the file gives it: its joints, as indices into
/// [`Asset::nodes`], and their inverse bind matrices, shared by every
/// skin that reads them from the same accessor and every model placed with
/// them.
#[derive(Debug)]
pub struct AssetSkin {
    pub joints: Vec<usize>,
    pub inverse_bind: Arc<[Mat4]>,
}

impl Default for AssetSkin {
    fn default() -> Self {
        AssetSkin {
            joints: Vec::new(),
            inverse_bind: Arc::from([]),
        }
    }
}

/// Where [`Asset::add_to`] put the file's nodes in a scene.
#[derive(Debug, Default)]
pub struct Placed {
    /// Each of the asset's nodes, where it was added.
    pub nodes: Vec<Option<NodeId>>,
    /// Each model added, a primitive each, with the asset node it is under.
    pub models: Vec<(usize, NodeId)>,
}

#[derive(Debug, Default)]
pub struct AssetMesh {
    pub primitives: Vec<AssetPrimitive>,
}

#[derive(Debug)]
pub struct AssetPrimitive {
    pub geometry: Arc<CustomGeometry>,
    /// Into [`Asset::materials`].
    pub material: usize,
}

/// A material as the file gives it: the factors, drawn today, and the
/// textures, decoded for a renderer that binds them.
#[derive(Clone, Debug, PartialEq)]
pub struct AssetMaterial {
    pub name: Option<String>,
    pub material: PrincipledMaterial,
    pub textures: MaterialTextures,
}

/// The textures of a glTF metal-roughness material. Each is the image
/// decoded to RGBA with the UV set and the sampler the file asks for.
/// Whether a texture's numbers are sRGB (base colour, emissive) or linear
/// (the rest) is the glTF rule the renderer applies when it uploads them.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialTextures {
    pub base_color: Option<TextureRef>,
    /// Roughness in green, metalness in blue.
    pub metallic_roughness: Option<TextureRef>,
    /// A tangent-space normal map.
    pub normal: Option<TextureRef>,
    pub normal_scale: f32,
    /// Ambient occlusion in red.
    pub occlusion: Option<TextureRef>,
    pub occlusion_strength: f32,
    pub emissive: Option<TextureRef>,
    /// What an OBJ material's `map_d` says; glTF's opacity is in the base
    /// colour's alpha.
    pub opacity: Option<TextureRef>,
    pub opacity_channel: Channel,
    /// A specular-glossiness material's (KHR_materials_pbrSpecularGlossiness)
    /// specular colour, drawn as a `SpecularGlossyMaterial` is; `None` for
    /// a metal-roughness one.
    pub specular_glossy: Option<SpecularGlossy>,
    /// Its specular colour in sRGB red, green and blue, glossiness in alpha.
    pub specular_glossiness: Option<TextureRef>,
}

impl Default for MaterialTextures {
    fn default() -> Self {
        MaterialTextures {
            base_color: None,
            metallic_roughness: None,
            normal: None,
            normal_scale: 1.0,
            occlusion: None,
            occlusion_strength: 1.0,
            emissive: None,
            opacity: None,
            opacity_channel: Channel::A,
            specular_glossy: None,
            specular_glossiness: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextureRef {
    /// Shared by every material that uses the same image.
    pub image: Arc<TextureImage>,
    /// Which `TEXCOORD_n` the texture is looked up with.
    pub uv_set: u32,
    pub sampler: Sampler,
}

/// A decoded picture: `width` × `height` RGBA, 8 bits a channel, rows top
/// first, not premultiplied.
#[derive(Clone, PartialEq, Eq)]
pub struct TextureImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// What the renderer shares its upload by, for as long as the model
    /// holds the picture.
    id: u64,
}

impl TextureImage {
    fn new(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        TextureImage {
            width,
            height,
            rgba,
            id: texture::fresh_pixels_id(),
        }
    }
}

/// The pixels stay after they are uploaded: the model is drawn again from
/// them by any view or renderer that shows it later, and reading the file
/// again is what the loader is there to spare.
impl TexturePixels for TextureImage {
    fn id(&self) -> u64 {
        self.id
    }

    fn size(&self) -> [u32; 2] {
        [self.width, self.height]
    }

    fn encoding(&self) -> PixelEncoding {
        PixelEncoding::Srgb8Straight
    }

    fn opaque(&self) -> bool {
        self.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255)
    }

    fn with_pixels(&self, f: &mut dyn FnMut(&[u8])) {
        f(&self.rgba);
    }
}

impl std::fmt::Debug for TextureImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TextureImage({}×{})", self.width, self.height)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Nearest,
    Linear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    Repeat,
    ClampToEdge,
    MirroredRepeat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sampler {
    pub mag: Filter,
    pub min: Filter,
    /// None when the texture has no mipmaps to blend.
    pub mipmap: Option<Filter>,
    pub wrap_s: Wrap,
    pub wrap_t: Wrap,
}

impl Default for Sampler {
    /// glTF leaves an unset filter to the viewer: trilinear, as most do.
    fn default() -> Self {
        Sampler {
            mag: Filter::Linear,
            min: Filter::Linear,
            mipmap: Some(Filter::Linear),
            wrap_s: Wrap::Repeat,
            wrap_t: Wrap::Repeat,
        }
    }
}

impl Asset {
    /// Adds the file's nodes under `parent`, each mesh primitive a model
    /// of its own beneath its node, and says where they went.
    ///
    /// What one placing adds is held to the file's budget when the file is
    /// read ([`Document::build`]), so placing it costs no more than the
    /// file can account for; the models of a skin share its matrices.
    pub fn add_to(&self, scene: &mut Scene, parent: NodeId) -> Placed {
        let mut placed = Placed {
            nodes: vec![None; self.nodes.len()],
            models: Vec::new(),
        };
        // Depth first, as the file lists children, by a stack of its own:
        // a chain of nodes as long as a file can name is no deeper a call.
        let mut stack: Vec<(NodeId, usize)> =
            self.roots.iter().rev().map(|&r| (parent, r)).collect();
        while let Some((under, index)) = stack.pop() {
            let Some(id) = self.add_node(scene, under, index, &mut placed) else {
                continue;
            };
            let children = &self.nodes[index].children;
            stack.extend(children.iter().rev().map(|&c| (id, c)));
        }
        // Joints may come after the meshes they bend, so skins are given
        // once every node has its place. A joint the scene leaves out
        // stays where the loader is.
        let mut joints: Vec<Option<Vec<NodeId>>> = vec![None; self.skins.len()];
        for &(index, model) in &placed.models {
            let Some(s) = self.nodes[index].skin.filter(|s| *s < self.skins.len()) else {
                continue;
            };
            let skin = &self.skins[s];
            let joints = joints[s].get_or_insert_with(|| {
                skin.joints
                    .iter()
                    .map(|j| placed.nodes.get(*j).copied().flatten().unwrap_or(parent))
                    .collect()
            });
            if let Some(node) = scene.node_mut(model) {
                node.skin = Some(Skin {
                    joints: joints.clone(),
                    inverse_bind: skin.inverse_bind.clone(),
                });
            }
        }
        placed
    }

    /// Places node `index` and its models under `parent`, if it has not
    /// been placed yet; its children are `add_to`'s to place.
    fn add_node(
        &self,
        scene: &mut Scene,
        parent: NodeId,
        index: usize,
        placed: &mut Placed,
    ) -> Option<NodeId> {
        // A node is in the tree once; `build` has already refused cycles,
        // and this keeps a hand-made Asset from looping too.
        let node = self.nodes.get(index)?;
        if placed.nodes[index].is_some() {
            return None;
        }
        let id = scene.add(
            Some(parent),
            Node::new(NodeKind::Group).with_transform(node.transform),
        );
        placed.nodes[index] = Some(id);
        if let Some(mesh) = node.mesh.and_then(|m| self.meshes.get(m)) {
            for p in &mesh.primitives {
                let material = self
                    .materials
                    .get(p.material)
                    .map_or_else(|| Material::Principled(gltf_default()), scene_material);
                let model = scene.add(
                    Some(id),
                    Node::new(NodeKind::Model(Model {
                        mesh: MeshSource::Custom(p.geometry.clone()),
                        material,
                    })),
                );
                placed.models.push((index, model));
            }
        }
        Some(id)
    }
}

/// The scene material a loaded material draws with: its factors, and its
/// textures as the material's maps.
///
/// glTF multiplies each factor by its texture, as QtQuick3D's maps do,
/// keeps roughness in green and metalness in blue, which are the maps'
/// default channels, and lays UVs out with the image's top at v = 0, as
/// the built-in meshes do. Each texture reads the UV set it names; past
/// the second, the second.
pub fn scene_material(m: &AssetMaterial) -> Material {
    let mut material = m.material.clone();
    let t = &m.textures;
    let map = |r: &Option<TextureRef>| r.as_ref().map(TextureRef::texture);
    let metal_rough = map(&t.metallic_roughness);
    material.maps = Box::new(PrincipledMaps {
        base_color: map(&t.base_color),
        metalness: metal_rough.clone(),
        metalness_channel: Channel::B,
        roughness: metal_rough,
        roughness_channel: Channel::G,
        normal: map(&t.normal),
        normal_strength: t.normal_scale,
        emissive: map(&t.emissive),
        occlusion: map(&t.occlusion),
        occlusion_channel: Channel::R,
        occlusion_amount: t.occlusion_strength,
        opacity: map(&t.opacity),
        opacity_channel: t.opacity_channel,
        ..PrincipledMaps::default()
    });
    if let Some(sg) = t.specular_glossy {
        // As a SpecularGlossyMaterial: the specular map in the metalness
        // map's place and the glossiness in the roughness's.
        let gloss = map(&t.specular_glossiness);
        material.maps.metalness = gloss.clone();
        material.maps.roughness = gloss;
        material.maps.roughness_channel = Channel::A;
        material.maps.surface = Surface {
            specular_glossy: Some(sg),
            ..Surface::default()
        };
    }
    Material::Principled(material)
}

impl TextureRef {
    /// The texture a material's map reads: the same picture, so one upload
    /// serves every material that uses it.
    fn texture(&self) -> Texture {
        let tiling = |w| match w {
            Wrap::Repeat => Tiling::Repeat,
            Wrap::ClampToEdge => Tiling::ClampToEdge,
            Wrap::MirroredRepeat => Tiling::MirroredRepeat,
        };
        let filter = |f| match f {
            Filter::Nearest => texture::Filter::Nearest,
            Filter::Linear => texture::Filter::Linear,
        };
        let s = &self.sampler;
        Texture {
            image: texture::TextureImage(self.image.clone()),
            sampling: Sampling {
                min: filter(s.min),
                mag: filter(s.mag),
                mip: s.mipmap.map_or(texture::Filter::None, filter),
                tiling_u: tiling(s.wrap_s),
                tiling_v: tiling(s.wrap_t),
                generate_mipmaps: s.mipmap.is_some(),
            },
            uv: texture::UvTransform::default(),
            uv_set: self.uv_set.min(1),
        }
    }
}

/// The material glTF gives a primitive that names none.
fn gltf_default() -> PrincipledMaterial {
    PrincipledMaterial {
        metalness: 1.0,
        roughness: 1.0,
        ..PrincipledMaterial::default()
    }
}

/// glTF's factors are linear; a scene's colour is sRGB, as QML's is.
pub(crate) fn to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    // The curve's float arithmetic gives 0.99999994 for 1, which would
    // make a pure colour from a file one step short of pure.
    if c == 1.0 {
        1.0
    } else if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// What one node a placing adds to the scene holds: the node, the shared
/// pointer the scene keeps it behind and its place among its parent's
/// children.
const PLACED_NODE: usize = size_of::<Node>() + 2 * size_of::<usize>() + size_of::<NodeId>();

/// What one model a placing adds holds: a node, with its material's maps
/// boxed beside it. Each joint of a skin that bends it is a node id more.
const PLACED_MODEL: usize = PLACED_NODE + size_of::<PrincipledMaps>();

struct Builder<'a> {
    doc: &'a ::gltf::Document,
    buffers: &'a [Vec<u8>],
    fetch: &'a mut dyn FnMut(&str) -> Result<Vec<u8>, String>,
    /// Each picture decoded, by where its bytes are: images that name the
    /// same bytes, however many, share one, as primitives share an
    /// accessor.
    images: HashMap<ImageSource<'a>, Option<Arc<TextureImage>>>,
    /// Each primitive built, by what it reads: one that reads the same as
    /// another, in any mesh, shares its geometry instead of costing again.
    /// Each entry is counted against the budget with its geometry.
    geometries: HashMap<PrimitiveKey, Result<Arc<CustomGeometry>, String>>,
    /// The meshes made for nodes that weigh a mesh's morph targets their
    /// own way, by mesh and weights, as indices into the asset's meshes.
    /// Each entry is counted against the budget with its mesh.
    morphed: HashMap<MorphedKey, usize>,
    /// Each skin's matrices read, by the accessor they are read from.
    inverse_binds: HashMap<usize, Arc<[Mat4]>>,
    budget: Budget,
    /// What one placing of the asset adds to a scene, counted apart from
    /// what is read so that a file whose geometry fills its budget still
    /// places what it read.
    placing: Budget,
    /// What `budget` and `placing` left out, told as one warning when the
    /// file is read.
    over: LeftOut,
    /// What the pictures decode to, which ordinary files grow far past
    /// their bytes.
    pixels: Budget,
    pixels_over: LeftOut,
    /// At most [`MAX_WARNINGS`]; `untold` counts those past it.
    warnings: Vec<String>,
    untold: usize,
}

type MorphedKey = (usize, Vec<u32>);

/// A target's position, normal and tangent accessors, with the bits of the
/// weight it is added by.
type TargetKey = ([Option<usize>; 3], u32);

/// What an entry in a growing table or list holds, counted twice: either
/// may keep as many spare slots again as it fills.
const fn slot<T>() -> usize {
    2 * size_of::<T>()
}

/// Where an image's bytes are. Two images with the same source are the
/// same picture. A URI is borrowed from the document rather than copied,
/// so that a data URI's bytes are not held twice to find it again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ImageSource<'a> {
    /// The bytes themselves, by buffer, offset and length: buffer views
    /// that cover the same bytes are one source.
    View(usize, usize, usize),
    /// A data URI, or the file a URI names, as the file writes it: a file
    /// named by many images is fetched once.
    Uri(&'a str),
}

impl<'a> ImageSource<'a> {
    fn of(image: &::gltf::Image<'a>) -> Self {
        match image.source() {
            ::gltf::image::Source::View { view, .. } => {
                ImageSource::View(view.buffer().index(), view.offset(), view.length())
            }
            ::gltf::image::Source::Uri { uri, .. } => ImageSource::Uri(uri),
        }
    }
}

/// What a primitive's geometry is made from: its mode, the accessors it
/// reads and the weights its morph targets are added by. Two primitives
/// with the same key make the same geometry.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct PrimitiveKey {
    mode: u32,
    /// The accessors [`Builder::primitive`] reads, in its order: position,
    /// normal, the two UV sets, tangent, weights and joints.
    attributes: [Option<usize>; 7],
    indices: Option<usize>,
    /// The targets weighed other than zero. One weighed zero adds nothing
    /// (`Builder::morph` skips it), so it is left out of the key: weighings
    /// that differ only in such targets share a geometry, and the key holds
    /// no more targets than its geometry was counted for.
    targets: Box<[TargetKey]>,
}

impl PrimitiveKey {
    fn of(p: &::gltf::Primitive, weights: &[f32]) -> Self {
        use ::gltf::mesh::Semantic as S;
        let index = |s: S| p.get(&s).map(|a| a.index());
        PrimitiveKey {
            mode: p.mode().as_gl_enum(),
            attributes: [
                index(S::Positions),
                index(S::Normals),
                index(S::TexCoords(0)),
                index(S::TexCoords(1)),
                index(S::Tangents),
                index(S::Weights(0)),
                index(S::Joints(0)),
            ],
            indices: p.indices().map(|a| a.index()),
            targets: p
                .morph_targets()
                .zip(weights)
                .filter(|(_, w)| **w != 0.0)
                .map(|(t, w)| {
                    let index = |a: Option<::gltf::Accessor>| a.map(|a| a.index());
                    (
                        [
                            index(t.positions()),
                            index(t.normals()),
                            index(t.tangents()),
                        ],
                        w.to_bits(),
                    )
                })
                .collect(),
        }
    }

    /// What the key holds as an entry of `Builder::geometries`, its targets
    /// with it; the geometry it finds is counted on its own.
    fn held(&self) -> usize {
        slot::<(PrimitiveKey, Result<Arc<CustomGeometry>, String>)>()
            .saturating_add(self.targets.len().saturating_mul(size_of::<TargetKey>()))
    }
}

impl<'a> Builder<'a> {
    fn asset(&mut self) -> Result<Asset, LoadError> {
        let doc = self.doc;
        let materials = doc.materials().map(|m| self.material(&m)).collect();
        let mut meshes: Vec<AssetMesh> = doc
            .meshes()
            .map(|mesh| self.mesh(&mesh, mesh.weights().unwrap_or(&[])))
            .collect();
        let mut nodes = Vec::with_capacity(doc.nodes().len());
        for n in doc.nodes() {
            let mut mesh = n.mesh().map(|m| m.index());
            // A node may weigh its mesh's morph targets its own way: it
            // gets a mesh of its own, morphed so.
            // Nodes that weigh it alike share that mesh.
            if let (Some(m), Some(weights)) = (n.mesh(), n.weights())
                && m.primitives().any(|p| p.morph_targets().len() > 0)
                && m.weights() != Some(weights)
            {
                let key: MorphedKey = (m.index(), weights.iter().map(|w| w.to_bits()).collect());
                // The mesh's place in the asset and the key that finds it
                // again are counted here; its primitives count themselves.
                let held = slot::<(MorphedKey, usize)>()
                    .saturating_add(slot::<AssetMesh>())
                    .saturating_add(key.1.len().saturating_mul(size_of::<u32>()));
                mesh = match self.morphed.get(&key) {
                    Some(&made) => Some(made),
                    None if self.budget.take(held) => {
                        meshes.push(self.mesh(&m, weights));
                        self.morphed.insert(key, meshes.len() - 1);
                        Some(meshes.len() - 1)
                    }
                    None => {
                        self.over_budget(format!("node {}'s mesh", n.index()));
                        None
                    }
                };
            }
            nodes.push(AssetNode {
                name: n.name().map(str::to_owned),
                transform: transform(n.transform()),
                mesh,
                skin: n.skin().map(|s| s.index()),
                children: n.children().map(|c| c.index()).collect(),
            });
        }
        let skins = doc.skins().map(|s| self.skin(&s)).collect();
        let mut asset = Asset {
            nodes,
            roots: self.roots(),
            meshes,
            materials,
            skins,
            bounds: None,
            warnings: Vec::new(),
        };
        asset.materials.push(AssetMaterial {
            name: None,
            material: gltf_default(),
            textures: MaterialTextures::default(),
        });
        if asset.nodes.is_empty() {
            return Err(LoadError::Empty);
        }
        self.refuse_cycles(&asset)?;
        self.hold_placing(&mut asset);
        asset.bounds = bounds(&asset);
        // Told past the cap, as the budget's warning is: one line each.
        match self.untold {
            0 => {}
            1 => self.warnings.push("1 more warning is not told".to_owned()),
            n => self
                .warnings
                .push(format!("{n} more warnings are not told")),
        }
        let why = format!(
            "the file would grow past its budget of {} bytes ({} times its own size, and never \
             under {} MiB)",
            self.budget.limit(),
            crate::budget::FACTOR,
            crate::budget::FLOOR >> 20,
        );
        self.warnings.extend(self.over.warning(&why));
        let why = format!(
            "its pictures would decode past their budget of {} bytes ({} times the file's size, \
             and never under {} MiB)",
            self.pixels.limit(),
            crate::budget::PIXEL_FACTOR,
            crate::budget::PIXEL_FLOOR >> 20,
        );
        self.warnings.extend(self.pixels_over.warning(&why));
        asset.warnings = std::mem::take(&mut self.warnings);
        Ok(asset)
    }

    /// Counts what [`Asset::add_to`] will add, node by node in the order
    /// it adds them, against the placing budget. A node past it is left
    /// out with all it holds; a node whose models are past it keeps its
    /// place without them. Nodes and primitives are both counted by the
    /// file, so a few kilobytes naming one mesh from many nodes would
    /// otherwise place millions of models.
    fn hold_placing(&mut self, asset: &mut Asset) {
        let mut seen = vec![false; asset.nodes.len()];
        let mut left_out = vec![false; asset.nodes.len()];
        let mut any_left_out = false;
        let mut stack: Vec<usize> = asset.roots.iter().rev().copied().collect();
        while let Some(i) = stack.pop() {
            let Some(node) = asset.nodes.get(i) else {
                continue;
            };
            // `add_to` places a node once, where it is first reached.
            if std::mem::replace(&mut seen[i], true) {
                continue;
            }
            if !self.placing.take(PLACED_NODE) {
                self.over.add(format!("node {i}"));
                left_out[i] = true;
                any_left_out = true;
                continue;
            }
            let models = node
                .mesh
                .and_then(|m| asset.meshes.get(m))
                .map_or(0, |m| m.primitives.len());
            let joints = node
                .skin
                .and_then(|s| asset.skins.get(s))
                .map_or(0, |s| s.joints.len());
            let model = PLACED_MODEL.saturating_add(joints.saturating_mul(size_of::<NodeId>()));
            if models > 0 && !self.placing.take(models.saturating_mul(model)) {
                self.over.add(format!("node {i}'s {models} models"));
                asset.nodes[i].mesh = None;
            }
            stack.extend(asset.nodes[i].children.iter().rev());
        }
        if any_left_out {
            asset.roots.retain(|r| !left_out[*r]);
            for node in &mut asset.nodes {
                node.children.retain(|c| !left_out[*c]);
            }
        }
    }

    /// A mesh's primitives, their morph targets weighed by `weights`.
    fn mesh(&mut self, mesh: &::gltf::Mesh, weights: &[f32]) -> AssetMesh {
        let mut out = AssetMesh {
            primitives: Vec::with_capacity(mesh.primitives().len()),
        };
        for p in mesh.primitives() {
            let what = format!("mesh {} primitive {}", mesh.index(), p.index());
            match self.shared_primitive(&p, weights) {
                Some(Ok(geometry)) => out.primitives.push(AssetPrimitive {
                    geometry,
                    // The last slot is the default material, added by
                    // `asset`.
                    material: p.material().index().unwrap_or(self.doc.materials().len()),
                }),
                Some(Err(why)) => self.warn(format!("{what} is left out: {why}")),
                None => self.over_budget(what),
            }
        }
        out
    }

    /// The primitive's geometry: one built before from the same accessors,
    /// else built now if the budget has room for it. None when it has not.
    /// Its entry in the mesh is counted too, shared or not: a mesh copied
    /// for each of many weighings holds one per copy.
    fn shared_primitive(
        &mut self,
        p: &::gltf::Primitive,
        weights: &[f32],
    ) -> Option<Result<Arc<CustomGeometry>, String>> {
        // What the file alone says cannot be drawn costs nothing and is not
        // kept: a run of points or lines leaves the budget to the triangles
        // after it.
        if let Err(why) = drawn_as(p) {
            return Some(Err(why));
        }
        let entry = size_of::<AssetPrimitive>();
        let key = PrimitiveKey::of(p, weights);
        if let Some(built) = self.geometries.get(&key) {
            return match built.clone() {
                Ok(_) if !self.budget.take(entry) => None,
                built => Some(built),
            };
        }
        // Counted before it is built, so a primitive that fails half way
        // has still cost its reading, and is not read again.
        let cost = primitive_cost(p, weights)
            .saturating_add(key.held())
            .saturating_add(entry);
        if !self.budget.take(cost) {
            return None;
        }
        let built = self.primitive(p, weights).map(Arc::new);
        // Why it failed is kept only if that fits too; else it is read
        // again, and counted again, by the next primitive that names it.
        if built
            .as_ref()
            .err()
            .is_none_or(|why| self.budget.take(why.len()))
        {
            self.geometries.insert(key, built.clone());
        }
        Some(built)
    }

    fn warn(&mut self, warning: String) {
        if self.warnings.len() < MAX_WARNINGS {
            self.warnings.push(warning);
        } else {
            self.untold += 1;
        }
    }

    fn over_budget(&mut self, what: String) {
        self.over.add(what);
    }

    fn skin(&mut self, skin: &::gltf::Skin) -> AssetSkin {
        let joints: Vec<usize> = skin.joints().map(|j| j.index()).collect();
        if joints.len() > MAX_JOINTS {
            self.warn(format!(
                "skin {} has {} joints; those past the first {MAX_JOINTS} do not move its mesh",
                skin.index(),
                joints.len()
            ));
        }
        let inverse_bind = match skin.inverse_bind_matrices() {
            None => Arc::from([]),
            Some(a) => self.inverse_bind(&a, skin.index()),
        };
        AssetSkin {
            joints,
            inverse_bind,
        }
    }

    /// The inverse bind matrices accessor `a` holds, read once however many
    /// skins name it, as primitives share an accessor. They are counted
    /// with the entry that finds them again before they are read; past the
    /// budget they are empty and not kept, so the next skin that names
    /// them is counted, and told, again.
    fn inverse_bind(&mut self, a: &::gltf::Accessor, skin: usize) -> Arc<[Mat4]> {
        if let Some(read) = self.inverse_binds.get(&a.index()) {
            return read.clone();
        }
        // Accessors of their own over the same bytes are each a copy.
        let cost = a
            .count()
            .saturating_mul(size_of::<Mat4>())
            .saturating_add(slot::<(usize, Arc<[Mat4]>)>());
        if !self.budget.take(cost) {
            self.over_budget(format!("skin {skin}'s inverse bind matrices"));
            return Arc::from([]);
        }
        let read: Arc<[Mat4]> = match self.floats(a, 16) {
            Ok(f) => f
                .as_chunks::<16>()
                .0
                .iter()
                .map(|m| {
                    Mat4(std::array::from_fn(|c| {
                        std::array::from_fn(|r| m[c * 4 + r])
                    }))
                })
                .collect(),
            Err(why) => {
                self.warn(format!(
                    "skin {skin}'s inverse bind matrices are left out: {why}"
                ));
                Arc::from([])
            }
        };
        self.inverse_binds.insert(a.index(), read.clone());
        read
    }

    /// The default scene's nodes, else the first scene's, else every node
    /// no other node holds: a file may name no scene at all.
    fn roots(&self) -> Vec<usize> {
        let doc = self.doc;
        if let Some(scene) = doc.default_scene().or_else(|| doc.scenes().next()) {
            return scene.nodes().map(|n| n.index()).collect();
        }
        let mut held = vec![false; doc.nodes().len()];
        for n in doc.nodes() {
            for c in n.children() {
                held[c.index()] = true;
            }
        }
        (0..held.len()).filter(|i| !held[*i]).collect()
    }

    // glTF requires the nodes to be a forest; a file that loops would make
    // the scene recurse forever.
    fn refuse_cycles(&self, asset: &Asset) -> Result<(), LoadError> {
        let mut parent = vec![None; asset.nodes.len()];
        for (i, n) in asset.nodes.iter().enumerate() {
            for &c in &n.children {
                if parent[c].replace(i).is_some() {
                    return Err(LoadError::Parse(format!(
                        "node {c} is the child of more than one node"
                    )));
                }
            }
        }
        // With one parent each, the nodes are a forest and at most some
        // loops. A walk up from each node stops at the first node an earlier
        // walk stepped on, so every node is stepped on once however long the
        // chains are (#1493). A walk that comes back to a node of its own
        // has closed a loop, and only that walk goes round it.
        let mut walked: Vec<Option<usize>> = vec![None; asset.nodes.len()];
        let mut looped: Option<usize> = None;
        for start in 0..asset.nodes.len() {
            let mut at = Some(start);
            while let Some(i) = at
                && walked[i].is_none()
            {
                walked[i] = Some(start);
                at = parent[i];
            }
            if let Some(i) = at
                && walked[i] == Some(start)
            {
                // The lowest node of any loop is named, whichever loop is
                // found first, so the message does not depend on the walk.
                let mut lowest = i;
                let mut on = parent[i];
                while let Some(j) = on
                    && j != i
                {
                    lowest = lowest.min(j);
                    on = parent[j];
                }
                looped = Some(looped.map_or(lowest, |l| l.min(lowest)));
            }
        }
        match looped {
            Some(node) => Err(LoadError::Parse(format!("node {node} is its own ancestor"))),
            None => Ok(()),
        }
    }

    fn material(&mut self, m: &::gltf::Material<'a>) -> AssetMaterial {
        let pbr = m.pbr_metallic_roughness();
        let sg = m.pbr_specular_glossiness();
        let [r, g, b, a] = sg
            .as_ref()
            .map_or_else(|| pbr.base_color_factor(), |sg| sg.diffuse_factor());
        let [er, eg, eb] = m.emissive_factor();
        let material = PrincipledMaterial {
            base_color: Color {
                r: to_srgb(r),
                g: to_srgb(g),
                b: to_srgb(b),
                a: a.clamp(0.0, 1.0),
            },
            metalness: if sg.is_some() {
                0.0
            } else {
                pbr.metallic_factor().clamp(0.0, 1.0)
            },
            // A specular-glossiness material keeps its glossiness here.
            roughness: sg
                .as_ref()
                .map_or_else(|| pbr.roughness_factor(), |sg| sg.glossiness_factor())
                .clamp(0.0, 1.0),
            emissive: [er, eg, eb].map(|c| c.max(0.0)),
            opacity: 1.0,
            alpha_mode: match m.alpha_mode() {
                ::gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
                ::gltf::material::AlphaMode::Mask => AlphaMode::Mask,
                ::gltf::material::AlphaMode::Blend => AlphaMode::Blend,
            },
            alpha_cutoff: m.alpha_cutoff().unwrap_or(0.5),
            cull_mode: if m.double_sided() {
                CullMode::None
            } else {
                CullMode::Back
            },
            lighting: if m.unlit() {
                Lighting::None
            } else {
                Lighting::Fragment
            },
            // The textures are kept beside the material, and made its maps
            // by `scene_material`.
            maps: Box::default(),
        };
        let normal = m.normal_texture();
        let occlusion = m.occlusion_texture();
        let base_color = match &sg {
            Some(sg) => sg.diffuse_texture(),
            None => pbr.base_color_texture(),
        };
        let textures = MaterialTextures {
            base_color: base_color.and_then(|t| self.texture(&t.texture(), t.tex_coord())),
            specular_glossiness: sg
                .as_ref()
                .and_then(|sg| sg.specular_glossiness_texture())
                .and_then(|t| self.texture(&t.texture(), t.tex_coord())),
            specular_glossy: sg.as_ref().map(|sg| SpecularGlossy {
                // glTF's factors are linear already.
                specular: sg.specular_factor().map(|c| c.max(0.0)),
                albedo_channel: None,
                specular_channel: None,
                emissive_channel: None,
                masks: [0; 4],
            }),
            metallic_roughness: pbr
                .metallic_roughness_texture()
                .and_then(|t| self.texture(&t.texture(), t.tex_coord())),
            normal_scale: normal.as_ref().map_or(1.0, |n| n.scale()),
            normal: normal.and_then(|t| self.texture(&t.texture(), t.tex_coord())),
            occlusion_strength: occlusion.as_ref().map_or(1.0, |o| o.strength()),
            occlusion: occlusion.and_then(|t| self.texture(&t.texture(), t.tex_coord())),
            emissive: m
                .emissive_texture()
                .and_then(|t| self.texture(&t.texture(), t.tex_coord())),
            ..MaterialTextures::default()
        };
        AssetMaterial {
            name: m.name().map(str::to_owned),
            material,
            textures,
        }
    }

    fn texture(&mut self, t: &::gltf::Texture<'a>, uv_set: u32) -> Option<TextureRef> {
        let image = self.image(&t.source())?;
        if uv_set > 1 {
            self.warn(format!(
                "texture {} reads TEXCOORD_{uv_set}; it is drawn with TEXCOORD_1, the last set read",
                t.index()
            ));
        }
        let s = t.sampler();
        use ::gltf::texture::{MagFilter, MinFilter, WrappingMode};
        let wrap = |w| match w {
            WrappingMode::ClampToEdge => Wrap::ClampToEdge,
            WrappingMode::MirroredRepeat => Wrap::MirroredRepeat,
            WrappingMode::Repeat => Wrap::Repeat,
        };
        let (min, mipmap) = match s.min_filter() {
            None => (Filter::Linear, Some(Filter::Linear)),
            Some(MinFilter::Nearest) => (Filter::Nearest, None),
            Some(MinFilter::Linear) => (Filter::Linear, None),
            Some(MinFilter::NearestMipmapNearest) => (Filter::Nearest, Some(Filter::Nearest)),
            Some(MinFilter::LinearMipmapNearest) => (Filter::Linear, Some(Filter::Nearest)),
            Some(MinFilter::NearestMipmapLinear) => (Filter::Nearest, Some(Filter::Linear)),
            Some(MinFilter::LinearMipmapLinear) => (Filter::Linear, Some(Filter::Linear)),
        };
        Some(TextureRef {
            image,
            uv_set,
            sampler: Sampler {
                mag: match s.mag_filter() {
                    Some(MagFilter::Nearest) => Filter::Nearest,
                    Some(MagFilter::Linear) | None => Filter::Linear,
                },
                min,
                mipmap,
                wrap_s: wrap(s.wrap_s()),
                wrap_t: wrap(s.wrap_t()),
            },
        })
    }

    /// The image decoded, once however many images and textures name its
    /// bytes, if its pixels fit their budget. A file may name one picture
    /// from many images, and each decoded on its own would hold the whole
    /// picture again.
    fn image(&mut self, image: &::gltf::Image<'a>) -> Option<Arc<TextureImage>> {
        let source = ImageSource::of(image);
        if let Some(done) = self.images.get(&source) {
            return done.clone();
        }
        let decoded = self
            .image_bytes(image)
            .and_then(|b| decode_within(&b, &mut self.pixels));
        let out = match decoded {
            Ok(Some(i)) => Some(Arc::new(i)),
            Ok(None) => {
                self.pixels_over.add(format!("image {}", image.index()));
                None
            }
            Err(why) => {
                self.warn(format!("image {} is left out: {why}", image.index()));
                None
            }
        };
        self.images.insert(source, out.clone());
        out
    }

    fn image_bytes(&mut self, image: &::gltf::Image) -> Result<Vec<u8>, String> {
        match image.source() {
            ::gltf::image::Source::View { view, .. } => self.view(&view).map(<[u8]>::to_vec),
            ::gltf::image::Source::Uri { uri, .. } if uri.starts_with("data:") => data_uri(uri),
            ::gltf::image::Source::Uri { uri, .. } => {
                let bytes = (self.fetch)(uri)?;
                self.pixels.widen(bytes.len());
                Ok(bytes)
            }
        }
    }

    /// A buffer view's bytes, checked to lie inside its buffer.
    fn view(&self, view: &::gltf::buffer::View) -> Result<&[u8], String> {
        let buffer = &self.buffers[view.buffer().index()];
        view.offset()
            .checked_add(view.length())
            .and_then(|end| buffer.get(view.offset()..end))
            .ok_or_else(|| format!("buffer view {} lies outside its buffer", view.index()))
    }

    fn primitive(&self, p: &::gltf::Primitive, weights: &[f32]) -> Result<CustomGeometry, String> {
        use ::gltf::mesh::Semantic as S;
        let primitive = drawn_as(p)?;
        let positions = p.get(&S::Positions).ok_or("it has no positions")?;
        let count = positions.count();
        let mut columns: Vec<(Semantic, usize, Vec<f32>)> =
            vec![(Semantic::Position, 3, self.floats(&positions, 3)?)];
        for (semantic, glt, width) in [
            (Semantic::Normal, S::Normals, 3),
            (Semantic::TexCoord0, S::TexCoords(0), 2),
            (Semantic::TexCoord1, S::TexCoords(1), 2),
            (Semantic::Tangent, S::Tangents, 4),
            (Semantic::Weight, S::Weights(0), 4),
        ] {
            if let Some(a) = p.get(&glt) {
                if a.count() != count {
                    return Err(format!("its {glt:?} and positions differ in number"));
                }
                columns.push((semantic, width, self.floats(&a, width)?));
            }
        }
        if let Some(a) = p.get(&S::Joints(0)) {
            if a.count() != count {
                return Err("its joints and positions differ in number".to_owned());
            }
            columns.push((Semantic::Joint, 4, self.joint_indices(&a)?));
        }
        let morphed = self.morph(p, weights, count, &mut columns)?;
        let stride_floats: usize = columns.iter().map(|c| c.1).sum();
        let mut vertices = Vec::with_capacity(count * stride_floats * 4);
        for v in 0..count {
            for (semantic, width, data) in &columns {
                for (n, f) in data[v * width..(v + 1) * width].iter().enumerate() {
                    // A geometry's v runs up the picture and glTF's down it.
                    let uv = matches!(semantic, Semantic::TexCoord0 | Semantic::TexCoord1);
                    let f = if uv && n == 1 { 1.0 - f } else { *f };
                    vertices.extend_from_slice(&f.to_le_bytes());
                }
            }
        }
        let mut g = CustomGeometry::new();
        g.set_vertex_data(vertices);
        g.set_stride(stride_floats * 4);
        let mut offset = 0;
        for (semantic, width, _) in &columns {
            g.add_attribute(*semantic, offset, ComponentType::F32);
            offset += width * 4;
        }
        if let Some(a) = p.indices() {
            let indices = self.indices(&a)?;
            if let Some(bad) = indices.iter().find(|i| **i as usize >= count) {
                return Err(format!("index {bad} is past its {count} vertices"));
            }
            g.set_index_data(indices.iter().flat_map(|i| i.to_le_bytes()).collect());
            g.add_attribute(Semantic::Index, 0, ComponentType::U32);
        }
        g.set_primitive_type(primitive);
        // Morphed, the file's box is the base shape's: the moved positions
        // are measured instead.
        let bounds = if morphed {
            position_box(&columns[0].2)
        } else {
            accessor_box(&positions)
        };
        if let Some((min, max)) = bounds {
            g.set_bounds(min, max);
        }
        g.update();
        Ok(g)
    }

    /// An accessor's elements as `width` floats each: 32-bit floats, or
    /// normalised unsigned integers (quantised texture coordinates).
    fn floats(&self, a: &::gltf::Accessor, width: usize) -> Result<Vec<f32>, String> {
        use ::gltf::accessor::DataType;
        if a.dimensions().multiplicity() != width {
            return Err(format!(
                "accessor {} has {} components, not {width}",
                a.index(),
                a.dimensions().multiplicity()
            ));
        }
        let (size, read): (usize, fn(&[u8]) -> f32) = match (a.data_type(), a.normalized()) {
            (DataType::F32, _) => (4, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
            (DataType::U8, true) => (1, |b| f32::from(b[0]) / 255.0),
            (DataType::U16, true) => (2, |b| f32::from(u16::from_le_bytes([b[0], b[1]])) / 65535.0),
            (DataType::I8, true) => (1, |b| (f32::from(b[0] as i8) / 127.0).max(-1.0)),
            (DataType::I16, true) => (2, |b| {
                (f32::from(i16::from_le_bytes([b[0], b[1]])) / 32767.0).max(-1.0)
            }),
            (t, n) => {
                return Err(format!(
                    "accessor {} is {t:?}{}, which is not read yet",
                    a.index(),
                    if n { " normalised" } else { "" }
                ));
            }
        };
        let elements = self.elements(a, size * width)?;
        let mut out = Vec::with_capacity(a.count() * width);
        for e in elements {
            for c in 0..width {
                out.push(read(&e[c * size..]));
            }
        }
        Ok(out)
    }

    /// Adds each morph target's displacements, times its weight, to the
    /// columns they displace. Whether anything moved.
    fn morph(
        &self,
        p: &::gltf::Primitive,
        weights: &[f32],
        count: usize,
        columns: &mut [(Semantic, usize, Vec<f32>)],
    ) -> Result<bool, String> {
        let mut moved = false;
        for (target, &weight) in p.morph_targets().zip(weights) {
            if weight == 0.0 {
                continue;
            }
            for (semantic, accessor) in [
                (Semantic::Position, target.positions()),
                (Semantic::Normal, target.normals()),
                (Semantic::Tangent, target.tangents()),
            ] {
                let (Some(a), Some(column)) =
                    (accessor, columns.iter_mut().find(|c| c.0 == semantic))
                else {
                    continue;
                };
                if a.count() != count {
                    return Err("a morph target and the positions differ in number".to_owned());
                }
                // A tangent's target moves xyz; its w, the handedness,
                // stays.
                let deltas = self.floats(&a, 3)?;
                let width = column.1;
                for (v, d) in deltas.as_chunks::<3>().0.iter().enumerate() {
                    for (to, d) in column.2[v * width..][..3].iter_mut().zip(d) {
                        *to += weight * d;
                    }
                }
                moved |= semantic == Semantic::Position;
            }
        }
        if moved && let Some(normals) = columns.iter_mut().find(|c| c.0 == Semantic::Normal) {
            for n in normals.2.as_chunks_mut::<3>().0 {
                let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                if l > 0.0 {
                    n.iter_mut().for_each(|c| *c /= l);
                }
            }
        }
        Ok(moved)
    }

    /// A JOINTS_0 accessor's indices, unsigned bytes or shorts, as whole
    /// floats, which a geometry's joint attribute takes.
    fn joint_indices(&self, a: &::gltf::Accessor) -> Result<Vec<f32>, String> {
        use ::gltf::accessor::DataType;
        if a.dimensions().multiplicity() != 4 {
            return Err(format!("joint accessor {} is not VEC4", a.index()));
        }
        let (size, read): (usize, fn(&[u8]) -> f32) = match a.data_type() {
            DataType::U8 => (1, |b| f32::from(b[0])),
            DataType::U16 => (2, |b| f32::from(u16::from_le_bytes([b[0], b[1]]))),
            t => return Err(format!("joint accessor {} is {t:?}", a.index())),
        };
        let mut out = Vec::with_capacity(a.count() * 4);
        for e in self.elements(a, size * 4)? {
            for c in 0..4 {
                out.push(read(&e[c * size..]));
            }
        }
        Ok(out)
    }

    fn indices(&self, a: &::gltf::Accessor) -> Result<Vec<u32>, String> {
        use ::gltf::accessor::DataType;
        if a.dimensions().multiplicity() != 1 {
            return Err(format!("index accessor {} is not scalar", a.index()));
        }
        let (size, read): (usize, fn(&[u8]) -> u32) = match a.data_type() {
            DataType::U8 => (1, |b| u32::from(b[0])),
            DataType::U16 => (2, |b| u32::from(u16::from_le_bytes([b[0], b[1]]))),
            DataType::U32 => (4, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
            t => return Err(format!("index accessor {} is {t:?}", a.index())),
        };
        Ok(self.elements(a, size)?.map(read).collect())
    }

    /// Each element's bytes, `size` of them, wherever the view's stride
    /// puts them; every element checked to lie inside the view first.
    fn elements<'b>(
        &'b self,
        a: &::gltf::Accessor,
        size: usize,
    ) -> Result<impl Iterator<Item = &'b [u8]> + 'b, String> {
        if a.sparse().is_some() {
            return Err(format!(
                "accessor {} is sparse, which is not read yet",
                a.index()
            ));
        }
        let view = a
            .view()
            .ok_or_else(|| format!("accessor {} has no buffer view", a.index()))?;
        let bytes = self.view(&view)?;
        let stride = view.stride().unwrap_or(size);
        if stride < size {
            return Err(format!(
                "buffer view {} has a stride under its element",
                view.index()
            ));
        }
        let count = a.count();
        let offset = a.offset();
        let end = count
            .checked_sub(1)
            .map_or(Some(offset), |last| {
                last.checked_mul(stride)
                    .and_then(|s| s.checked_add(offset))
                    .and_then(|s| s.checked_add(size))
            })
            .ok_or_else(|| format!("accessor {} is too large", a.index()))?;
        if end > bytes.len() {
            return Err(format!("accessor {} runs past its buffer view", a.index()));
        }
        Ok((0..count).map(move |i| &bytes[offset + i * stride..offset + i * stride + size]))
    }
}

/// What `p` is drawn as, or why it cannot be, from what the file states
/// before any of it is read: its mode, and whether it has positions. A
/// primitive refused here costs the budget nothing, so a file of points or
/// lines leaves the whole budget to the triangles after them.
fn drawn_as(p: &::gltf::Primitive) -> Result<PrimitiveType, String> {
    use ::gltf::mesh::{Mode, Semantic as S};
    let primitive = match p.mode() {
        Mode::Triangles => PrimitiveType::Triangles,
        Mode::TriangleStrip => PrimitiveType::TriangleStrip,
        Mode::TriangleFan => PrimitiveType::TriangleFan,
        other => return Err(format!("{other:?} are not drawn")),
    };
    p.get(&S::Positions).ok_or("it has no positions")?;
    Ok(primitive)
}

/// The bytes [`Builder::primitive`] makes for `p`, worked out from the
/// counts the file states before any of it is read: the interleaved
/// vertices and the indices it keeps, and the displacements of each morph
/// target it adds. A count a buffer cannot hold makes the cost large
/// rather than wrapping, and the primitive is then left out for it.
fn primitive_cost(p: &::gltf::Primitive, weights: &[f32]) -> usize {
    use ::gltf::mesh::Semantic as S;
    let Some(positions) = p.get(&S::Positions) else {
        return 0;
    };
    let count = positions.count();
    let floats: usize = [
        (S::Normals, 3),
        (S::TexCoords(0), 2),
        (S::TexCoords(1), 2),
        (S::Tangents, 4),
        (S::Weights(0), 4),
        (S::Joints(0), 4),
    ]
    .into_iter()
    .filter(|(s, _)| p.get(s).is_some())
    .map(|(_, w)| w)
    .sum::<usize>()
        + 3;
    let targets: usize = p
        .morph_targets()
        .zip(weights)
        .filter(|(_, w)| **w != 0.0)
        .map(|(t, _)| {
            [t.positions(), t.normals(), t.tangents()]
                .iter()
                .flatten()
                .count()
                * 3
        })
        .fold(0, usize::saturating_add);
    let indices = p.indices().map_or(0, |a| a.count());
    count
        .saturating_mul(floats.saturating_add(targets))
        .saturating_add(indices)
        .saturating_mul(size_of::<f32>())
}

/// The node's own transform. A matrix becomes translation, rotation and
/// scale, as a Node keeps them; a shear in it is lost.
fn transform(t: ::gltf::scene::Transform) -> Transform {
    let ([tx, ty, tz], [x, y, z, w], [sx, sy, sz]) = t.decomposed();
    let rotation = Quat { x, y, z, w };
    let ok = |v: f32| v.is_finite();
    Transform {
        position: Vec3::new(tx, ty, tz),
        rotation: if [x, y, z, w].into_iter().all(ok) {
            rotation
        } else {
            Quat::IDENTITY
        },
        scale: if [sx, sy, sz].into_iter().all(ok) {
            Vec3::new(sx, sy, sz)
        } else {
            Vec3::ZERO
        },
    }
}

/// The box positions, three floats each, lie in.
pub(crate) fn position_box(positions: &[f32]) -> Option<(Vec3, Vec3)> {
    let mut points = positions
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| Vec3::new(p[0], p[1], p[2]));
    let first = points.next()?;
    Some(points.fold((first, first), |(min, max), p| {
        (
            Vec3::new(min.x.min(p.x), min.y.min(p.y), min.z.min(p.z)),
            Vec3::new(max.x.max(p.x), max.y.max(p.y), max.z.max(p.z)),
        )
    }))
}

/// The box glTF requires a position accessor to state.
fn accessor_box(a: &::gltf::Accessor) -> Option<(Vec3, Vec3)> {
    let v = |j: ::gltf::json::Value| -> Option<Vec3> {
        let n = j.as_array()?;
        let f = |i: usize| n.get(i)?.as_f64().map(|f| f as f32);
        Some(Vec3::new(f(0)?, f(1)?, f(2)?))
    };
    Some((v(a.min()?)?, v(a.max()?)?))
}

/// The box every drawn primitive fills, through the node transforms from
/// the roots down.
pub(crate) fn bounds(asset: &Asset) -> Option<(Vec3, Vec3)> {
    let mut out: Option<(Vec3, Vec3)> = None;
    let mut stack: Vec<(usize, Mat4)> = asset.roots.iter().map(|r| (*r, Mat4::IDENTITY)).collect();
    let mut seen = vec![false; asset.nodes.len()];
    while let Some((i, parent)) = stack.pop() {
        let Some(node) = asset.nodes.get(i) else {
            continue;
        };
        if std::mem::replace(&mut seen[i], true) {
            continue;
        }
        let world = parent * node.transform.matrix();
        for p in node
            .mesh
            .and_then(|m| asset.meshes.get(m))
            .map_or(&[][..], |m| &m.primitives)
        {
            let Some((min, max)) = p.geometry.bounds() else {
                continue;
            };
            for k in 0..8 {
                let corner = Vec3::new(
                    if k & 1 == 0 { min.x } else { max.x },
                    if k & 2 == 0 { min.y } else { max.y },
                    if k & 4 == 0 { min.z } else { max.z },
                );
                let c = world.transform_point(corner);
                let (lo, hi) = out.unwrap_or((c, c));
                out = Some((
                    Vec3::new(lo.x.min(c.x), lo.y.min(c.y), lo.z.min(c.z)),
                    Vec3::new(hi.x.max(c.x), hi.y.max(c.y), hi.z.max(c.z)),
                ));
            }
        }
        stack.extend(node.children.iter().map(|c| (*c, world)));
    }
    out
}

/// A PNG or a JPEG, told apart by their first bytes rather than by a MIME
/// type files often get wrong, if its pixels fit `budget`, which they are
/// counted against once its header has given its size and before any of
/// it is decoded. `Ok(None)` when they do not fit.
pub(crate) fn decode_within(
    bytes: &[u8],
    budget: &mut Budget,
) -> Result<Option<TextureImage>, String> {
    let mut fits = |w: u32, h: u32| budget.take((w as usize).saturating_mul(h as usize) * 4);
    if bytes.starts_with(b"\x89PNG") {
        decode_png(bytes, &mut fits)
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        decode_jpeg(bytes, &mut fits)
    } else {
        Err("it is neither a PNG nor a JPEG".to_owned())
    }
}

fn too_large(w: u32, h: u32) -> Option<String> {
    (w == 0 || h == 0 || w > MAX_IMAGE_SIDE || h > MAX_IMAGE_SIDE)
        .then(|| format!("{w}×{h} is outside 1 to {MAX_IMAGE_SIDE} a side"))
}

fn decode_png(
    bytes: &[u8],
    fits: &mut dyn FnMut(u32, u32) -> bool,
) -> Result<Option<TextureImage>, String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    // Palettes become RGB and 16 bits become 8: four layouts are left.
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let (w, h) = (reader.info().width, reader.info().height);
    if let Some(why) = too_large(w, h) {
        return Err(why);
    }
    if !fits(w, h) {
        return Ok(None);
    }
    let size = reader.output_buffer_size().ok_or("the PNG is too large")?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        other => return Err(format!("unexpected PNG colour type {other:?}")),
    };
    Ok(Some(TextureImage::new(info.width, info.height, rgba)))
}

fn decode_jpeg(
    bytes: &[u8],
    fits: &mut dyn FnMut(u32, u32) -> bool,
) -> Result<Option<TextureImage>, String> {
    use zune_jpeg::zune_core::{
        bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions,
    };
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut dec = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    dec.decode_headers().map_err(|e| e.to_string())?;
    let info = dec.info().ok_or("the JPEG has no header")?;
    let (w, h) = (u32::from(info.width), u32::from(info.height));
    if let Some(why) = too_large(w, h) {
        return Err(why);
    }
    if !fits(w, h) {
        return Ok(None);
    }
    let rgba = dec.decode().map_err(|e| e.to_string())?;
    if rgba.len() != w as usize * h as usize * 4 {
        return Err("the JPEG decoded to the wrong size".to_owned());
    }
    Ok(Some(TextureImage::new(w, h, rgba)))
}

#[cfg(test)]
mod tests;
