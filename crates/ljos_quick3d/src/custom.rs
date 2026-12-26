//! `CustomMaterial`, `Effect` and the objects they are made of: shader
//! snippets an author writes, read into the programs `ljos_3d` draws.
//!
//! An object's own properties (those its QML declares) are the snippets'
//! uniforms, in the order they are declared; a `TextureInput` property is
//! a sampler. The snippets are read and translated when a view first draws
//! with them and again only when a file name or that list changes, so a
//! property animating its value costs a block of numbers, not a compile.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

use ljos::item;
use ljos::item::ljos_3d::{
    self, Blend, BufferFormat, CullMode, DepthDraw, EffectBuffer, Filter, PassTexture, Program,
    Tiling, UniformKind, UniformValue, snippet,
};
use ljos::ljos_engine::TypeTag;
use ljos::prelude::*;

use crate::node::{Material, cull};
use crate::scene::{color, list};
use crate::{Object3D, texture};

pub(crate) mod shading {
    pub const UNSHADED: i32 = 0;
    pub const SHADED: i32 = 1;
}

fn custom_material_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![
        (
            "ShadingMode",
            vec![
                ("Unshaded", i64::from(shading::UNSHADED)),
                ("Shaded", i64::from(shading::SHADED)),
            ],
        ),
        (
            "BlendMode",
            [
                "NoBlend",
                "Zero",
                "One",
                "SrcColor",
                "OneMinusSrcColor",
                "DstColor",
                "OneMinusDstColor",
                "SrcAlpha",
                "OneMinusSrcAlpha",
                "DstAlpha",
                "OneMinusDstAlpha",
                "ConstantColor",
                "OneMinusConstantColor",
                "ConstantAlpha",
                "OneMinusConstantAlpha",
                "SrcAlphaSaturate",
            ]
            .into_iter()
            .zip(0..)
            .collect(),
        ),
    ]
}

/// `CustomMaterial`: a model drawn with the author's snippets.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick3D",
    name = "CustomMaterial",
    extends = Material,
    enums = custom_material_enums
)]
pub struct CustomMaterial {
    #[ljos(base)]
    pub material: Material,
    #[ljos(notify, enumeration = "ShadingMode")]
    pub shading_mode: i32,
    #[ljos(notify)]
    pub vertex_shader: Url,
    #[ljos(notify)]
    pub fragment_shader: Url,
    #[ljos(notify, enumeration = "BlendMode")]
    pub source_blend: i32,
    #[ljos(notify, enumeration = "BlendMode")]
    pub destination_blend: i32,
    #[ljos(notify, enumeration = "BlendMode")]
    pub source_alpha_blend: i32,
    #[ljos(notify, enumeration = "BlendMode")]
    pub destination_alpha_blend: i32,
    /// Kept: a view draws again when a value it read changes, and a
    /// snippet's time comes from a property an animation drives.
    #[ljos(notify)]
    pub always_dirty: bool,
    /// Kept: lines are not drawn.
    #[ljos(notify)]
    pub line_width: f64,
    /// A snippet's text, for a material that writes it from its properties;
    /// when there is any, it is the snippet in place of `vertexShader`'s file.
    #[ljos(notify, rename = "__vertexShaderCode")]
    pub vertex_shader_code: String,
    /// As `__vertexShaderCode`, in place of `fragmentShader`'s file.
    #[ljos(notify, rename = "__fragmentShaderCode")]
    pub fragment_shader_code: String,
    #[ljos(skip)]
    program: Cache,
}

impl Default for CustomMaterial {
    fn default() -> Self {
        CustomMaterial {
            material: Material::default(),
            shading_mode: shading::SHADED,
            vertex_shader: Url::default(),
            fragment_shader: Url::default(),
            source_blend: 0,
            destination_blend: 0,
            source_alpha_blend: 0,
            destination_alpha_blend: 0,
            always_dirty: false,
            line_width: 1.0,
            vertex_shader_code: String::new(),
            fragment_shader_code: String::new(),
            program: Cache::default(),
        }
    }
}

/// `TextureInput`: a texture a snippet samples by the property's name.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick3D", name = "TextureInput", extends = Object3D)]
pub struct TextureInput {
    #[ljos(base)]
    pub object3d: Object3D,
    #[ljos(notify, object = "Texture")]
    pub texture: Option<ObjectId>,
    /// Off, the sampler reads opaque black.
    #[ljos(notify)]
    pub enabled: bool,
}

impl Default for TextureInput {
    fn default() -> Self {
        TextureInput {
            object3d: Object3D::default(),
            texture: None,
            enabled: true,
        }
    }
}

/// `Effect`: passes run over the picture once the scene is drawn.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick3D", name = "Effect", extends = Object3D)]
pub struct Effect {
    #[ljos(base)]
    pub object3d: Object3D,
    #[ljos(notify, list, holds = "Pass")]
    pub passes: LjosList,
}

/// `Pass`: one run of a fragment snippet over the whole output.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick3D", name = "Pass", extends = Object3D)]
pub struct Pass {
    #[ljos(base)]
    pub object3d: Object3D,
    /// `BufferInput`s and `SetUniformValue`s.
    #[ljos(notify, list, holds = "Command")]
    pub commands: LjosList,
    /// Where it writes; without one, the effect's output.
    #[ljos(notify, object = "Buffer")]
    pub output: Option<ObjectId>,
    #[ljos(notify, list, holds = "Shader")]
    pub shaders: LjosList,
    #[ljos(skip)]
    program: Cache,
}

pub(crate) mod stage {
    pub const VERTEX: i32 = 0;
    pub const FRAGMENT: i32 = 1;
}

fn shader_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![(
        "Stage",
        vec![
            ("Vertex", i64::from(stage::VERTEX)),
            ("Fragment", i64::from(stage::FRAGMENT)),
        ],
    )]
}

/// `Shader`: a pass's snippet for one stage.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick3D", name = "Shader", extends = Object3D, enums = shader_enums)]
pub struct Shader {
    #[ljos(base)]
    pub object3d: Object3D,
    #[ljos(notify)]
    pub shader: Url,
    #[ljos(notify, enumeration = "Stage")]
    pub stage: i32,
}

impl Default for Shader {
    fn default() -> Self {
        Shader {
            object3d: Object3D::default(),
            shader: Url::default(),
            stage: stage::FRAGMENT,
        }
    }
}

fn buffer_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![
        (
            "TextureFormat",
            ["RGBA8", "RGBA16F", "RGBA32F", "R8", "R16", "R16F", "R32F"]
                .into_iter()
                .zip(0..)
                .collect(),
        ),
        (
            "TextureFilterOperation",
            vec![("Nearest", 0), ("Linear", 1)],
        ),
        (
            "TextureCoordOperation",
            vec![("ClampToEdge", 0), ("Repeat", 1), ("MirroredRepeat", 2)],
        ),
        (
            "AllocateBufferFlagValues",
            vec![("None", 0), ("SceneLifetime", 1)],
        ),
    ]
}

/// `Buffer`: a picture an effect's passes write and read.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick3D", name = "Buffer", extends = Object3D, enums = buffer_enums)]
pub struct Buffer {
    #[ljos(base)]
    pub object3d: Object3D,
    #[ljos(notify)]
    pub name: String,
    /// RGBA32F is kept as RGBA16F, and R16 and R32F as R16F: the
    /// formats every target can draw into and filter.
    #[ljos(notify, enumeration = "TextureFormat")]
    pub format: i32,
    #[ljos(notify)]
    pub size_multiplier: f64,
    #[ljos(notify, enumeration = "TextureFilterOperation")]
    pub texture_filter_operation: i32,
    #[ljos(notify, enumeration = "TextureCoordOperation")]
    pub texture_coord_operation: i32,
    /// Kept: a buffer starts each frame empty.
    #[ljos(notify, enumeration = "AllocateBufferFlagValues")]
    pub buffer_flags: i32,
}

impl Default for Buffer {
    fn default() -> Self {
        Buffer {
            object3d: Object3D::default(),
            name: String::new(),
            format: 0,
            size_multiplier: 1.0,
            texture_filter_operation: 1,
            texture_coord_operation: 0,
            buffer_flags: 0,
        }
    }
}

/// `Command`: what a pass does besides running its snippets.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick3D", name = "Command", extends = Object3D, uncreatable)]
pub struct Command {
    #[ljos(base)]
    pub object3d: Object3D,
}

/// `BufferInput`: a buffer a pass reads, as INPUT or by `sampler`.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick3D", name = "BufferInput", extends = Command)]
pub struct BufferInput {
    #[ljos(base)]
    pub command: Command,
    #[ljos(notify, object = "Buffer")]
    pub buffer: Option<ObjectId>,
    #[ljos(notify)]
    pub sampler: String,
}

/// `SetUniformValue`: a uniform's value for its pass alone.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick3D", name = "SetUniformValue", extends = Command)]
pub struct SetUniformValue {
    #[ljos(base)]
    pub command: Command,
    #[ljos(notify)]
    pub target: String,
    #[ljos(notify)]
    pub value: Value,
}

pub(crate) mod skybox {
    pub const CUBEMAP: i32 = 0;
    pub const SCREEN_SPACE_FULL: i32 = 1;
    pub const SCREEN_SPACE_HALF: i32 = 2;
    pub const SCREEN_SPACE_QUARTER: i32 = 3;
}

fn sky_material_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![(
        "SkyboxMode",
        vec![
            ("Cubemap", i64::from(skybox::CUBEMAP)),
            ("ScreenSpaceFull", i64::from(skybox::SCREEN_SPACE_FULL)),
            ("ScreenSpaceHalf", i64::from(skybox::SCREEN_SPACE_HALF)),
            (
                "ScreenSpaceQuarter",
                i64::from(skybox::SCREEN_SPACE_QUARTER),
            ),
        ],
    )]
}

/// `SkyMaterial`: the sky drawn by the author's snippet, which writes
/// FRAGCOLOR for the way `qt_eyeDir` looks along. Its own properties are
/// the snippet's uniforms, as a CustomMaterial's are.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick3D", name = "SkyMaterial", extends = Object3D, enums = sky_material_enums)]
pub struct SkyMaterial {
    #[ljos(base)]
    pub object3d: Object3D,
    /// The side of the cube the sky is drawn into: a power of two from 8
    /// to 2048, a value between taken down to one.
    #[ljos(notify)]
    pub radiance_map_size: i32,
    #[ljos(notify)]
    pub fragment_shader: Url,
    /// When there is any, the snippet in place of `fragmentShader`'s file.
    #[ljos(notify)]
    pub fragment_shader_code: String,
    /// Whether the sky lights the scene.
    #[ljos(notify, rename = "enableIBL")]
    pub enable_ibl: bool,
    /// Kept: the sky's light is filtered as a light probe's is, which is
    /// the picture Qt draws whatever the count.
    #[ljos(notify, rename = "iblSampleCount")]
    pub ibl_sample_count: i32,
    /// Kept: the light is filtered whole in the frame the sky changes.
    #[ljos(notify, rename = "iblRenderFrames")]
    pub ibl_render_frames: i32,
    /// Kept: every mode draws the background from the cube, which is the
    /// picture the screen-space modes draw for a sky of the way looked
    /// along.
    #[ljos(notify, enumeration = "SkyboxMode")]
    pub skybox_mode: i32,
    #[ljos(skip)]
    program: Cache,
    /// What its cube is kept by in the renderer, its own however many
    /// materials share its program.
    #[ljos(skip)]
    id: ljos_3d::SkyId,
}

impl Default for SkyMaterial {
    fn default() -> Self {
        SkyMaterial {
            object3d: Object3D::default(),
            radiance_map_size: 512,
            fragment_shader: Url::default(),
            fragment_shader_code: String::new(),
            enable_ibl: true,
            ibl_sample_count: 32,
            ibl_render_frames: 0,
            skybox_mode: skybox::CUBEMAP,
            program: Cache::default(),
            id: ljos_3d::SkyId::new(),
        }
    }
}

/// What a program was made from: it is made again only when this
/// changes.
#[derive(Debug, Clone, PartialEq)]
struct Key {
    vertex: String,
    fragment: String,
    /// Text written in QML, which takes the place of the file above it.
    vertex_code: String,
    fragment_code: String,
    shaded: bool,
    uniforms: Vec<(String, UniformKind)>,
    textures: Vec<String>,
    /// Those of the textures that hold a cube map.
    cubes: Vec<String>,
}

/// The program last made for an object; an error when its snippets did
/// not make one, so a broken file is reported once. The error holds the
/// failure others of the same text share, when its text was read.
#[derive(Debug, Default)]
struct Cache(RefCell<Option<(Key, Tried)>>);

/// The program an object's snippets made, or the failure they share.
type Tried = Result<Arc<Program>, Option<Arc<Failed>>>;

impl Cache {
    fn get(&self, key: &Key) -> Option<Option<Arc<Program>>> {
        match &*self.0.borrow() {
            Some((k, p)) if k == key => Some(p.as_ref().ok().cloned()),
            _ => None,
        }
    }
}

/// One of an object's own properties, as a snippet reads it.
pub(crate) enum Input {
    Uniform(String, UniformKind, PropIndex),
    /// A `matrix4x4`, which the engine holds as a script's object.
    Matrix(String, PropIndex),
    Texture(String, PropIndex),
}

/// The properties `obj`'s QML declares beyond the native type's `native`
/// ones, in their order: those a snippet can read. A `var` or a string
/// has no uniform to be.
pub(crate) fn inputs(e: &Engine, obj: ObjectId, native: u32) -> Vec<Input> {
    let Some(meta) = e.meta_of(obj) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (i, p) in meta.properties.iter().enumerate().skip(native as usize) {
        let index = PropIndex(i as u32);
        let name = p.name.to_string();
        let kind = match &p.ty {
            TypeTag::Bool => UniformKind::Bool,
            TypeTag::Int | TypeTag::Enum(_) => UniformKind::Int,
            TypeTag::Real => UniformKind::Float,
            TypeTag::Point | TypeTag::Size | TypeTag::Vector2d => UniformKind::Vec2,
            TypeTag::Vector3d => UniformKind::Vec3,
            TypeTag::Color | TypeTag::Rect | TypeTag::Vector4d | TypeTag::Quaternion => {
                UniformKind::Vec4
            }
            TypeTag::Object(Some(t)) if t.as_str() == "TextureInput" => {
                out.push(Input::Texture(name, index));
                continue;
            }
            TypeTag::Object(Some(t)) if t.as_str() == "matrix4x4" => {
                out.push(Input::Matrix(name, index));
                continue;
            }
            // A material may make the input only once it has a map to
            // sample, and hold it in a `var` until then.
            TypeTag::Var
                if e.read(obj, index)
                    .as_object()
                    .is_some_and(|i| e.is::<TextureInput>(i)) =>
            {
                out.push(Input::Texture(name, index));
                continue;
            }
            _ => continue,
        };
        out.push(Input::Uniform(name, kind, index));
    }
    out
}

/// `v` as a uniform of `kind`. A colour is made linear, as the built-in
/// materials' colours are; a quaternion is (x, y, z, scalar).
fn uniform(v: &Value, kind: UniformKind) -> UniformValue {
    let n = |v: &Value| v.to_number() as f32;
    match (kind, v) {
        (UniformKind::Bool, v) => UniformValue::Bool(v.to_boolean()),
        (UniformKind::Int, v) => UniformValue::Int(v.to_number() as i32),
        (UniformKind::Float, v) => UniformValue::Float(n(v)),
        (UniformKind::Vec2, Value::Vector2d(p)) => UniformValue::Vec2([p.x, p.y]),
        (UniformKind::Vec2, Value::Point(p)) => UniformValue::Vec2([p.x as f32, p.y as f32]),
        (UniformKind::Vec2, Value::Size(s)) => {
            UniformValue::Vec2([s.width as f32, s.height as f32])
        }
        (UniformKind::Vec2, Value::IntSize(s)) => {
            UniformValue::Vec2([s.width as f32, s.height as f32])
        }
        (UniformKind::Vec3, Value::Vector3d(p)) => UniformValue::Vec3([p.x, p.y, p.z]),
        (UniformKind::Vec4, Value::Color(c)) => UniformValue::color(color(*c)),
        (UniformKind::Vec4, Value::Vector4d(p)) => UniformValue::Vec4([p.x, p.y, p.z, p.w]),
        (UniformKind::Vec4, Value::Quaternion(q)) => UniformValue::Vec4([q.x, q.y, q.z, q.scalar]),
        (UniformKind::Vec4, Value::Rect(r)) => {
            UniformValue::Vec4([r.x as f32, r.y as f32, r.width as f32, r.height as f32])
        }
        (kind, _) => UniformValue::zero(kind),
    }
}

/// The texture of the TextureInput `input`: `None` reads opaque black,
/// as a disabled one does.
/// The TextureInputs of `obj` whose texture is a `CubeMapTexture`, which
/// a snippet reads as a `samplerCube`; tracked, so a change makes the
/// program again.
fn cubes(e: &Engine, obj: ObjectId, inputs: &[Input]) -> Vec<String> {
    inputs
        .iter()
        .filter_map(|i| match i {
            Input::Texture(n, p) => {
                let input = e
                    .read(obj, *p)
                    .as_object()
                    .filter(|i| e.is::<TextureInput>(*i))?;
                let t = item::prop(e, input, TextureInput::TEXTURE)?;
                e.is::<texture::CubeMapTexture>(t).then(|| n.clone())
            }
            Input::Uniform(..) | Input::Matrix(..) => None,
        })
        .collect()
}

fn texture_input(e: &Engine, view: ObjectId, input: Option<ObjectId>) -> Option<ljos_3d::Texture> {
    let input = input.filter(|i| e.is::<TextureInput>(*i))?;
    if !item::prop(e, input, TextureInput::ENABLED) {
        return None;
    }
    item::prop(e, input, TextureInput::TEXTURE).and_then(|t| texture::read(e, view, t))
}

/// The text of the snippet at `url`. Read on the spot: a snippet is a
/// few lines, read once per change of its name.
fn read_snippet(e: &Engine, url: &str) -> Result<String, String> {
    let platform = Platform::of(e);
    let bytes = if let Some(bytes) = platform.resource(url) {
        bytes.to_vec()
    } else if is_remote(url) {
        return Err("a snippet on the network is not read".to_owned());
    } else if let Some(open) = platform.mounted_opener(url) {
        crate::fetch::read_all(&open).map_err(|err| err.to_string())?
    } else {
        let path = url_path(url).ok_or_else(|| "no such file".to_owned())?;
        let path = platform.env().real(&path).map_err(|err| err.to_string())?;
        std::fs::read(path).map_err(|err| err.to_string())?
    };
    String::from_utf8(bytes).map_err(|_| "not UTF-8 text".to_owned())
}

/// What a program is made of once its files are read. Objects alike in
/// it draw with one program, which is translated, and compiled on the
/// device, once: a map's tiles are as many materials of the same two
/// files. The text is the key, not the file's name, so an edited file
/// makes a program of its own.
#[derive(PartialEq, Eq, Hash)]
struct Made {
    who: &'static str,
    vertex: Option<String>,
    fragment: Option<String>,
    shaded: bool,
    uniforms: Vec<(String, UniformKind)>,
    textures: Vec<String>,
}

/// Text that makes no program, and why. The objects that tried it hold
/// it, so the next object of the same text is not translated again, and
/// an engine told of it once is not told again ([`Told`]): a map's tiles
/// of one broken file warn once, not once a tile.
#[derive(Debug)]
struct Failed(snippet::SnippetError);

/// The failures an engine has warned of, and the programs that do not
/// compile where a light reaches their model. Both are the thread's,
/// shared by its engines, but each engine has its own warnings to tell.
/// A weak reference keeps an address from being reused while it is
/// listed, so the address names what it is.
#[derive(Default)]
struct Told {
    failed: RefCell<Vec<Weak<Failed>>>,
    lit: RefCell<Vec<Weak<Program>>>,
}

impl Told {
    /// Whether `failed` is new to this engine, which is told of it now.
    fn first(&self, failed: &Arc<Failed>) -> bool {
        first_of(&self.failed, failed)
    }

    /// Whether this engine is yet to be told that `program` does not
    /// compile where lit, which it is now.
    fn first_lit(&self, program: &Arc<Program>) -> bool {
        first_of(&self.lit, program)
    }
}

fn first_of<T>(told: &RefCell<Vec<Weak<T>>>, it: &Arc<T>) -> bool {
    let mut told = told.borrow_mut();
    if told.iter().any(|t| t.as_ptr() == Arc::as_ptr(it)) {
        return false;
    }
    told.retain(|t| t.strong_count() > 0);
    told.push(Arc::downgrade(it));
    true
}

/// What became of a program's text, while some object holds it.
enum Shared {
    Program(Weak<Program>),
    Failed(Weak<Failed>),
}

impl Shared {
    fn held(&self) -> bool {
        match self {
            Self::Program(p) => p.strong_count() > 0,
            Self::Failed(f) => f.strong_count() > 0,
        }
    }
}

thread_local! {
    /// What some object draws with, or failed to make, by what it was
    /// made of. A program is pure data, so the engines of a thread share
    /// them.
    static MADE: RefCell<HashMap<Made, Shared>> = RefCell::new(HashMap::new());
}

/// The program `made` describes: one an object draws with already, or
/// one `make` makes of its text. Text that makes none gives the failure
/// to hold.
fn made_of(
    made: Made,
    make: impl FnOnce(Option<&str>, Option<&str>) -> Result<Program, snippet::SnippetError>,
) -> Result<Arc<Program>, Arc<Failed>> {
    let had = MADE.with_borrow(|m| match m.get(&made) {
        Some(Shared::Program(p)) => p.upgrade().map(Ok),
        Some(Shared::Failed(f)) => f.upgrade().map(Err),
        None => None,
    });
    if let Some(had) = had {
        return had;
    }
    #[cfg(test)]
    counts::TRANSLATED.with(|n| n.set(n.get() + 1));
    let (now, shared) = match make(made.vertex.as_deref(), made.fragment.as_deref()) {
        Ok(p) => {
            let p = Arc::new(p);
            let shared = Shared::Program(Arc::downgrade(&p));
            (Ok(p), shared)
        }
        Err(err) => {
            let f = Arc::new(Failed(err));
            let shared = Shared::Failed(Arc::downgrade(&f));
            (Err(f), shared)
        }
    };
    MADE.with_borrow_mut(|m| {
        // Only a miss gets here, which costs a translation: going over the
        // rest to let go of what no object holds costs little beside it.
        m.retain(|_, s| s.held());
        m.insert(made, shared);
    });
    now
}

/// The program `key` names, made with `make` from the snippets' text the
/// first time; a failure is warned of once an engine, naming the file,
/// and remembered.
fn program<T: LjosType>(
    e: &Engine,
    obj: ObjectId,
    who: &'static str,
    cache: fn(&T) -> &Cache,
    key: Key,
    make: impl FnOnce(Option<&str>, Option<&str>) -> Result<Program, snippet::SnippetError>,
) -> Option<Arc<Program>> {
    if let Some(had) = e.with(obj, |t: &T| cache(t).get(&key)).ok().flatten() {
        return had;
    }
    let text = |code: &str, url: &str| {
        if code.is_empty() {
            (!url.is_empty()).then(|| read_snippet(e, url)).transpose()
        } else {
            Ok(Some(code.to_owned()))
        }
    };
    let made = match (
        text(&key.vertex_code, &key.vertex),
        text(&key.fragment_code, &key.fragment),
    ) {
        (Err(err), _) => Err((None, Some(format!("{}: {err}", key.vertex)))),
        (_, Err(err)) => Err((None, Some(format!("{}: {err}", key.fragment)))),
        (Ok(v), Ok(f)) => made_of(
            Made {
                who,
                vertex: v,
                fragment: f,
                shaded: key.shaded,
                uniforms: key.uniforms.clone(),
                textures: key.textures.clone(),
            },
            make,
        )
        .map_err(|failed| {
            let first = e.extension::<Told>().first(&failed);
            let why = first.then(|| {
                let err = &failed.0;
                let file = match err {
                    snippet::SnippetError::Compile { stage, .. }
                    | snippet::SnippetError::Unsupported { stage, .. } => match *stage {
                        "vertex" if !key.vertex_code.is_empty() => "__vertexShaderCode".to_owned(),
                        "vertex" => key.vertex.clone(),
                        _ => fragment_file(&key),
                    },
                    snippet::SnippetError::Program(_) => {
                        format!("{} and {}", key.vertex, key.fragment)
                    }
                };
                format!("{file}: {err}")
            });
            (Some(failed), why)
        }),
    };
    let made = made.map_err(|(failed, why)| {
        if let Some(why) = why {
            e.warn(format!("QtQuick3D {who}: {why}"));
        }
        failed
    });
    let program = made.as_ref().ok().cloned();
    // Told where the program is first held, as the lights that reach the
    // model come and go.
    if let Some(p) = &program
        && let Some(why) = p.lit_failure()
        && e.extension::<Told>().first_lit(p)
    {
        e.warn(format!("QtQuick3D {who}: {}: {why}", fragment_file(&key)));
    }
    let _ = e.with(obj, |t: &T| {
        *cache(t).0.borrow_mut() = Some((key, made));
    });
    program
}

/// What a warning about the fragment snippet calls it.
fn fragment_file(key: &Key) -> String {
    if key.fragment_code.is_empty() {
        key.fragment.clone()
    } else {
        "__fragmentShaderCode".to_owned()
    }
}

/// `url` resolved against the file that wrote `obj`; empty for none.
fn resolved(e: &Engine, obj: ObjectId, url: &Url) -> String {
    if url.0.as_str().is_empty() {
        return String::new();
    }
    e.resolve_url(obj, url.0.as_str())
}

/// The SkyMaterial `obj` as the view `view` draws it; `None` when its
/// snippet makes no program, which draws no sky.
pub(crate) fn sky(e: &Engine, view: ObjectId, obj: ObjectId) -> Option<ljos_3d::Sky> {
    if !e.is::<SkyMaterial>(obj) {
        return None;
    }
    let inputs = inputs(e, obj, SkyMaterial::PROPERTY_COUNT);
    let (uniforms, textures) = layout(&inputs);
    let key = Key {
        vertex: String::new(),
        fragment: resolved(e, obj, &item::prop(e, obj, SkyMaterial::FRAGMENT_SHADER)),
        vertex_code: String::new(),
        fragment_code: item::prop(e, obj, SkyMaterial::FRAGMENT_SHADER_CODE),
        shaded: false,
        uniforms,
        textures,
        // A sky binds its textures as 2D maps (`snippet::sky`).
        cubes: Vec::new(),
    };
    let (u, t) = (key.uniforms.clone(), key.textures.clone());
    let program = program(
        e,
        obj,
        "SkyMaterial",
        |m: &SkyMaterial| &m.program,
        key,
        |_, f| snippet::sky(f, &u, &t),
    )?;
    let mut sky = ljos_3d::Sky::new(program);
    if let Ok(id) = e.with(obj, |m: &SkyMaterial| m.id.clone()) {
        sky.id = id;
    }
    sky.values = values(e, obj, &inputs);
    sky.textures = inputs
        .iter()
        .filter_map(|i| match i {
            Input::Texture(n, p) if sky.program.textures().contains(n) => {
                Some(texture_input(e, view, e.read(obj, *p).as_object()))
            }
            _ => None,
        })
        .collect();
    sky.lights = item::prop(e, obj, SkyMaterial::ENABLE_IBL);
    sky.side = ljos_3d::Sky::side_of(i64::from(item::prop(
        e,
        obj,
        SkyMaterial::RADIANCE_MAP_SIZE,
    )));
    sky.mode =
        ljos_3d::SkyboxMode::from_index(i64::from(item::prop(e, obj, SkyMaterial::SKYBOX_MODE)));
    Some(sky)
}

/// The CustomMaterial `obj` as the view `view` draws it; `None` when its
/// snippets make no program, which leaves its model out.
pub(crate) fn material(
    e: &Engine,
    view: ObjectId,
    obj: ObjectId,
) -> Option<ljos_3d::CustomMaterial> {
    let inputs = inputs(e, obj, CustomMaterial::PROPERTY_COUNT);
    let (uniforms, textures) = layout(&inputs);
    let shaded = item::prop(e, obj, CustomMaterial::SHADING_MODE) != shading::UNSHADED;
    let key = Key {
        vertex: resolved(e, obj, &item::prop(e, obj, CustomMaterial::VERTEX_SHADER)),
        fragment: resolved(e, obj, &item::prop(e, obj, CustomMaterial::FRAGMENT_SHADER)),
        vertex_code: item::prop(e, obj, CustomMaterial::VERTEX_SHADER_CODE),
        fragment_code: item::prop(e, obj, CustomMaterial::FRAGMENT_SHADER_CODE),
        shaded,
        uniforms,
        textures,
        cubes: cubes(e, obj, &inputs),
    };
    let (u, t, c) = (
        key.uniforms.clone(),
        key.textures.clone(),
        key.cubes.clone(),
    );
    let program = program(
        e,
        obj,
        "CustomMaterial",
        |m: &CustomMaterial| &m.program,
        key,
        |v, f| snippet::material_with_cubes(v, f, shaded, &u, &t, &c),
    )?;
    let mut m = ljos_3d::CustomMaterial::new(program);
    m.values = values(e, obj, &inputs);
    // Those the shader names, which are what the program kept.
    m.textures = inputs
        .iter()
        .filter_map(|i| match i {
            Input::Texture(n, p) if m.program.textures().contains(n) => {
                Some(texture_input(e, view, e.read(obj, *p).as_object()))
            }
            _ => None,
        })
        .collect();
    let blend = |p| Blend::from_index(i64::from(item::prop(e, obj, p)));
    m.source_blend = blend(CustomMaterial::SOURCE_BLEND);
    m.destination_blend = blend(CustomMaterial::DESTINATION_BLEND);
    m.source_alpha_blend = blend(CustomMaterial::SOURCE_ALPHA_BLEND);
    m.destination_alpha_blend = blend(CustomMaterial::DESTINATION_ALPHA_BLEND);
    m.depth_draw = DepthDraw::from_index(i64::from(item::prop(e, obj, Material::DEPTH_DRAW_MODE)));
    m.cull_mode = match item::prop(e, obj, Material::CULL_MODE) {
        cull::FRONT => CullMode::Front,
        cull::NONE => CullMode::None,
        _ => CullMode::Back,
    };
    Some(m)
}

/// The uniforms' names and kinds and the samplers' names, in order.
fn layout(inputs: &[Input]) -> (Vec<(String, UniformKind)>, Vec<String>) {
    let mut uniforms = Vec::new();
    let mut textures = Vec::new();
    for i in inputs {
        match i {
            Input::Uniform(n, k, _) => uniforms.push((n.clone(), *k)),
            Input::Matrix(n, _) => uniforms.push((n.clone(), UniformKind::Mat4)),
            Input::Texture(n, _) => textures.push(n.clone()),
        }
    }
    (uniforms, textures)
}

/// The uniforms' values now; tracked, so a change draws again.
fn values(e: &Engine, obj: ObjectId, inputs: &[Input]) -> Vec<UniformValue> {
    inputs
        .iter()
        .filter_map(|i| match i {
            Input::Uniform(_, k, p) => Some(uniform(&e.read(obj, *p), *k)),
            Input::Matrix(_, p) => Some(UniformValue::Mat4(
                crate::skin::matrix(e, &e.read(obj, *p)).0,
            )),
            Input::Texture(..) => None,
        })
        .collect()
}

/// What a pass without a fragment snippet runs: its input as it is.
const COPY: &str = "void MAIN()\n{\n    FRAGCOLOR = texture(INPUT, INPUT_UV);\n}\n";

/// The Effect `obj` as the view `view` runs it; `None` when a pass's
/// snippets make no program, which leaves the effect out.
pub(crate) fn effect(e: &Engine, view: ObjectId, obj: ObjectId) -> Option<ljos_3d::Effect> {
    if !e.is::<Effect>(obj) {
        return None;
    }
    let inputs = inputs(e, obj, Effect::PROPERTY_COUNT);
    let (uniforms, textures) = layout(&inputs);
    let cube_names = cubes(e, obj, &inputs);
    let values = values(e, obj, &inputs);
    let own_textures: Vec<Option<ljos_3d::Texture>> = inputs
        .iter()
        .filter_map(|i| match i {
            Input::Texture(_, p) => Some(texture_input(e, view, e.read(obj, *p).as_object())),
            Input::Uniform(..) | Input::Matrix(..) => None,
        })
        .collect();
    let mut buffers: Vec<ObjectId> = Vec::new();
    // Two of one name are one.
    let mut index_of = |b: ObjectId| {
        let name = item::prop(e, b, Buffer::NAME);
        buffers
            .iter()
            .position(|x| item::prop(e, *x, Buffer::NAME) == name)
            .unwrap_or_else(|| {
                buffers.push(b);
                buffers.len() - 1
            })
    };
    let mut passes = Vec::new();
    for pass in list(e, obj, Effect::PASSES.index) {
        if !e.is::<Pass>(pass) {
            continue;
        }
        let (mut vertex, mut fragment) = (String::new(), String::new());
        for s in list(e, pass, Pass::SHADERS.index) {
            if !e.is::<Shader>(s) {
                continue;
            }
            let url = resolved(e, s, &item::prop(e, s, Shader::SHADER));
            match item::prop(e, s, Shader::STAGE) {
                stage::VERTEX => vertex = url,
                _ => fragment = url,
            }
        }
        let mut names = textures.clone();
        let mut read: Vec<PassTexture> = own_textures
            .iter()
            .cloned()
            .map(PassTexture::Texture)
            .collect();
        let mut pass_values = values.clone();
        let mut input = None;
        for c in list(e, pass, Pass::COMMANDS.index) {
            if e.is::<BufferInput>(c) {
                let Some(b) = item::prop(e, c, BufferInput::BUFFER).filter(|b| e.is::<Buffer>(*b))
                else {
                    continue;
                };
                // One without a name is the picture the effect was given.
                let named = !item::prop(e, b, Buffer::NAME).is_empty();
                let i = named.then(|| index_of(b));
                let sampler = item::prop(e, c, BufferInput::SAMPLER);
                let reads = i.map_or(PassTexture::Given, PassTexture::Buffer);
                if sampler.is_empty() {
                    input = i;
                } else if let Some(at) = names.iter().position(|n| *n == sampler) {
                    read[at] = reads;
                } else {
                    names.push(sampler);
                    read.push(reads);
                }
            } else if e.is::<SetUniformValue>(c) {
                let target = item::prop(e, c, SetUniformValue::TARGET);
                if let Some(at) = uniforms.iter().position(|(n, _)| *n == target) {
                    let v = e.read(c, SetUniformValue::VALUE.index);
                    pass_values[at] = uniform(&v, uniforms[at].1);
                }
            }
        }
        // One without a name is the picture the effect leaves, and says its kind.
        let drawn = item::prop(e, pass, Pass::OUTPUT).filter(|b| e.is::<Buffer>(*b));
        let (named, unnamed) = match drawn {
            Some(b) if item::prop(e, b, Buffer::NAME).is_empty() => (None, Some(b)),
            other => (other, None),
        };
        let output = named.map(&mut index_of);
        let leaves =
            unnamed.map(|b| BufferFormat::from_index(i64::from(item::prop(e, b, Buffer::FORMAT))));
        let key = Key {
            vertex,
            fragment,
            vertex_code: String::new(),
            fragment_code: String::new(),
            shaded: false,
            uniforms: uniforms.clone(),
            textures: names,
            cubes: cube_names.clone(),
        };
        let (u, t, c) = (
            key.uniforms.clone(),
            key.textures.clone(),
            key.cubes.clone(),
        );
        let program = program(
            e,
            pass,
            "Effect",
            |p: &Pass| &p.program,
            key,
            |v, f| snippet::effect_with_cubes(v, f.unwrap_or(COPY), &u, &t, &c),
        )?;
        passes.push(ljos_3d::Pass {
            program,
            values: pass_values,
            textures: read,
            input,
            output,
            leaves,
        });
    }
    let buffers = buffers.iter().map(|b| buffer(e, *b)).collect();
    Some(ljos_3d::Effect { buffers, passes })
}

fn buffer(e: &Engine, b: ObjectId) -> EffectBuffer {
    EffectBuffer {
        name: item::prop(e, b, Buffer::NAME),
        format: BufferFormat::from_index(i64::from(item::prop(e, b, Buffer::FORMAT))),
        size_multiplier: item::prop(e, b, Buffer::SIZE_MULTIPLIER) as f32,
        filter: match item::prop(e, b, Buffer::TEXTURE_FILTER_OPERATION) {
            0 => Filter::Nearest,
            _ => Filter::Linear,
        },
        tiling: match item::prop(e, b, Buffer::TEXTURE_COORD_OPERATION) {
            1 => Tiling::Repeat,
            2 => Tiling::MirroredRepeat,
            _ => Tiling::ClampToEdge,
        },
    }
}

#[cfg(test)]
pub(crate) mod counts {
    use std::cell::Cell;

    thread_local! {
        /// The programs made of snippets' text on this thread.
        pub(crate) static TRANSLATED: Cell<usize> = const { Cell::new(0) };
    }
}
