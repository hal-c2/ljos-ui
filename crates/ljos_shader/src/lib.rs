//! The programs of a `ShaderEffect` (ARCHITECTURE.md section 7.1, "As
//! built: shader effects").
//!
//! Qt 6 names a shader by a `.qsb` file, a container of Qt's own that Ljós
//! does not read. A Qt project has the GLSL 440 source beside it (what it
//! gave `qsb`), so Ljós compiles that source, with naga, into the GLSL its
//! GL painter links: GLSL ES 3.00 and desktop GLSL 3.30. Ljós's own shader
//! files are WGSL (`ripple.wgsl`, both stages in one file), compiled the
//! same way. What comes out is a [`Compiled`] per stage: the two GL texts,
//! the WGSL the wgpu painter and the web draw, the uniform blocks' members
//! at their std140 offsets, and the samplers by the names QML gives their
//! properties. A file's stages serialise as one `.ljsh` file (FORMAT 2),
//! which `ljos shaders` writes at build time, so that a shipped application
//! loads programs without naga (the `compile` feature off).
//!
//! Nothing here names a GPU API: the GL painter in `ljos_shell` links the
//! GL texts, and the wgpu painter the WGSL.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

#[cfg(feature = "compile")]
mod compile;
#[cfg(feature = "compile")]
pub mod reflect;
#[cfg(feature = "compile")]
mod rewrite;

#[cfg(feature = "compile")]
pub use compile::{compile, compile_file, compile_wgsl};
#[cfg(feature = "compile")]
pub use reflect::{Language, PropertyType, Reflected, Uniform, reflect};

/// The suffix of a compiled program beside its source: `X.frag.ljsh`.
pub const ARTIFACT_SUFFIX: &str = "ljsh";

/// What a `.ljsh` file says it holds; any other is refused, and made again.
/// 2: every stage of the file, each with its WGSL.
const FORMAT: u32 = 2;

/// Where a shader's own uniform block (`@group(1)`) starts in the one
/// buffer of its program. GL binds a range of a buffer only at a multiple
/// of `GL_UNIFORM_BUFFER_OFFSET_ALIGNMENT`, and wgpu at one of
/// `min_uniform_buffer_offset_alignment`; 256 is the largest either asks.
pub const OWN_BLOCK_OFFSET: u32 = 256;

/// What each block's range of the buffer starts at a multiple of: the
/// largest `GL_UNIFORM_BUFFER_OFFSET_ALIGNMENT` or
/// `min_uniform_buffer_offset_alignment` a device asks, so one layout
/// binds on every device.
pub const BLOCK_ALIGNMENT: u32 = OWN_BLOCK_OFFSET;

/// The members of a WGSL file's `ljos` block, as the painter fills them:
/// its matrix and opacity under Qt's names, which a GLSL file's block has.
pub const MATRIX_MEMBER: &str = "qt_Matrix";
pub const OPACITY_MEMBER: &str = "qt_Opacity";
/// The item's width and height, a `vec2f`: no property has this name.
pub const SIZE_MEMBER: &str = "ljos.size";

/// Which part of the pipeline a shader is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Stage {
    Vertex,
    Fragment,
}

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Vertex => "vertex",
            Stage::Fragment => "fragment",
        }
    }
}

/// A shader ready to be linked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Compiled {
    pub stage: Stage,
    /// For GLES 3 contexts.
    pub es300: String,
    /// For desktop GL 3.3 and later.
    pub gl330: String,
    /// For wgpu and WebGPU: the whole module, of which [`Self::entry`] is
    /// this stage. Its resources are at the groups and bindings its blocks
    /// and samplers give.
    pub wgsl: String,
    /// The entry point of this stage in `wgsl`.
    pub entry: String,
    /// The uniform blocks: none, Qt's one, or a WGSL file's `ljos` block
    /// and its own.
    pub blocks: Vec<Block>,
    /// The textures the shader samples, in the order of their bindings.
    pub samplers: Vec<Sampler>,
}

/// A uniform block as std140 lays it out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    /// The block's name in the GL text, which differs by stage, so the GL
    /// painter binds each stage's block to the buffer of its group.
    pub gl_name: String,
    /// Its group and binding in the WGSL: group 0 is the item's (Qt's
    /// block, or a WGSL file's `ljos`), and the GL binding point too;
    /// group 1 is a WGSL file's own.
    pub group: u32,
    pub binding: u32,
    /// Where it starts in the program's one buffer: 0 for group 0; group
    /// 1's blocks from [`OWN_BLOCK_OFFSET`], each at a multiple of
    /// [`BLOCK_ALIGNMENT`] past the end of the one before it.
    pub offset: u32,
    /// Bytes, with std140's padding.
    pub size: u32,
    /// At their offsets in the program's buffer, not in the block.
    pub members: Vec<Member>,
}

/// One member of a uniform block.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub name: String,
    /// From the start of the program's buffer.
    pub offset: u32,
    pub ty: Type,
}

/// The type of a uniform, as far as a QML value converts to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Type {
    Float,
    Int,
    Uint,
    /// `vec2` to `vec4`.
    Vec(u8),
    /// `ivec2` to `ivec4`.
    IVec(u8),
    /// A column-major matrix of `columns` columns of `rows` floats; std140
    /// pads each column to four.
    Mat {
        columns: u8,
        rows: u8,
    },
    /// Arrays and structures: left as zeros.
    Other,
}

/// A texture the shader samples.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sampler {
    /// The name in the source, which is the QML property's.
    pub name: String,
    /// The `sampler2D` uniform in the GL text.
    pub gl_name: String,
    /// The texture's group and binding in the WGSL.
    pub texture: (u32, u32),
    /// The sampler's group and binding in the WGSL, which samples it.
    pub sampler: (u32, u32),
}

/// What a `.ljsh` file holds.
#[derive(Serialize)]
struct ArtifactOut<'a> {
    format: u32,
    stages: &'a [Compiled],
}

#[derive(Deserialize)]
struct ArtifactIn {
    format: u32,
    /// Absent in a file of another format, which is refused by its number.
    #[serde(default)]
    stages: Vec<Compiled>,
}

/// Reads a `.ljsh` file's text: its stages.
pub fn read_artifact(text: &str) -> Result<Vec<Compiled>, String> {
    let a: ArtifactIn = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if a.format != FORMAT {
        return Err(format!(
            "made by another version of Ljós (format {}, not {FORMAT}); run `ljos shaders` again",
            a.format
        ));
    }
    Ok(a.stages)
}

/// What a `.ljsh` file of `stages` holds.
pub fn write_artifact(stages: &[Compiled]) -> String {
    let mut s = serde_json::to_string_pretty(&ArtifactOut {
        format: FORMAT,
        stages,
    })
    .unwrap_or_default();
    s.push('\n');
    s
}

impl Compiled {
    /// Reads a `.ljsh` file of one stage, as a GLSL file's is.
    pub fn from_artifact(text: &str) -> Result<Self, String> {
        read_artifact(text)?
            .into_iter()
            .next()
            .ok_or_else(|| "holds no shader".to_owned())
    }

    /// What a `.ljsh` file of this one stage holds.
    pub fn to_artifact(&self) -> String {
        write_artifact(std::slice::from_ref(self))
    }
}

/// Whether the file at `path` (or the `.ljsh` made of it) is WGSL, which
/// holds both stages.
pub fn is_wgsl(path: &str) -> bool {
    let base = path.strip_suffix(".qsb").unwrap_or(path);
    let base = base
        .strip_suffix(ARTIFACT_SUFFIX)
        .and_then(|b| b.strip_suffix('.'))
        .unwrap_or(base);
    base.ends_with(".wgsl")
}

/// Why a shader could not be had. The texts are what `ShaderEffect.log`
/// says.
#[derive(Debug, thiserror::Error, Clone, PartialEq)]
pub enum Error {
    #[error("Failed to find shader \"{0}\"")]
    Missing(String),
    #[error("{qsb} is a .qsb file, which Ljós cannot read; put its GLSL source {glsl} beside it")]
    Qsb { qsb: String, glsl: String },
    #[error("{0}: this build of Ljós compiles no shaders; make {0}.ljsh with `ljos shaders`")]
    NotCompiled(String),
    #[error("{path}: {message}")]
    Read { path: String, message: String },
    #[error("{0}")]
    Compile(String),
    #[error("the vertex and fragment shaders lay out {0} differently in their uniform blocks")]
    Mismatch(String),
    /// A WGSL file without `@vertex fn vertex`: its item draws the default
    /// vertex stage.
    #[error("the file has no `@vertex fn vertex`")]
    NoVertex,
}

/// Where the program for a shader's URL is.
#[derive(Clone, Debug, PartialEq)]
pub enum Located {
    /// A `.ljsh` beside the source: read at once.
    Artifact(PathBuf),
    /// GLSL source, compiled in the background.
    Source(PathBuf),
}

/// Finds the program `path` names. `X.qsb` names `X` (the source) and
/// `X.ljsh`; with the `compile` feature the source wins, so an edit to it
/// is seen without making the artifact again.
pub fn locate(path: &Path) -> Result<Located, Error> {
    let shown = path.display().to_string();
    let base = match path.extension() {
        Some(e) if e == "qsb" => path.with_extension(""),
        _ => path.to_owned(),
    };
    if base.extension().is_some_and(|e| e == ARTIFACT_SUFFIX) {
        return if base.is_file() {
            Ok(Located::Artifact(base))
        } else {
            Err(Error::Missing(shown))
        };
    }
    let artifact = artifact_path(&base);
    if cfg!(feature = "compile") && base.is_file() {
        return Ok(Located::Source(base));
    }
    if artifact.is_file() {
        return Ok(Located::Artifact(artifact));
    }
    if base.is_file() {
        return Err(Error::NotCompiled(base.display().to_string()));
    }
    if path.is_file() {
        return Err(Error::Qsb {
            qsb: shown,
            glsl: base.display().to_string(),
        });
    }
    Err(Error::Missing(shown))
}

/// `X.frag` → `X.frag.ljsh`.
pub fn artifact_path(source: &Path) -> PathBuf {
    let mut s = source.as_os_str().to_owned();
    s.push(".");
    s.push(ARTIFACT_SUFFIX);
    PathBuf::from(s)
}

/// What was loaded from a path, kept while the file stays the same, so the
/// delegates of a view that share a shader have it at once.
type ByPath = HashMap<(PathBuf, Stage), (Option<SystemTime>, u64, Arc<Compiled>)>;

fn by_path() -> &'static Mutex<ByPath> {
    static CACHE: OnceLock<Mutex<ByPath>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

fn stamp(path: &Path) -> Option<(Option<SystemTime>, u64)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok(), m.len()))
}

/// The program loaded from `located` before, if its file has not changed.
pub fn cached(located: &Located, stage: Stage) -> Option<Arc<Compiled>> {
    let path = match located {
        Located::Artifact(p) | Located::Source(p) => p,
    };
    let (time, len) = stamp(path)?;
    let cache = by_path().lock().ok()?;
    let (t, l, c) = cache.get(&(path.clone(), stage))?;
    (*t == time && *l == len).then(|| c.clone())
}

/// Loads the program: reads an artifact, or reads and compiles a source.
/// Compiling takes about 0.4 ms for a small shader in a release build, so
/// a caller on the UI thread sends a [`Located::Source`] elsewhere.
pub fn load(located: &Located, stage: Stage) -> Result<Arc<Compiled>, Error> {
    if let Some(c) = cached(located, stage) {
        return Ok(c);
    }
    let path = match located {
        Located::Artifact(p) | Located::Source(p) => p,
    };
    let before = stamp(path);
    let text = std::fs::read_to_string(path).map_err(|e| Error::Read {
        path: path.display().to_string(),
        message: e.to_string(),
    })?;
    let artifact = matches!(located, Located::Artifact(_));
    let compiled = Arc::new(program(
        &text,
        &path.display().to_string(),
        artifact,
        stage,
    )?);
    if let (Some((t, l)), Ok(mut cache)) = (before, by_path().lock()) {
        cache.insert((path.clone(), stage), (t, l, compiled.clone()));
    }
    Ok(compiled)
}

/// The program `text` holds, which `shown` names.
fn program(text: &str, shown: &str, artifact: bool, stage: Stage) -> Result<Compiled, Error> {
    let unread = |message| Error::Read {
        path: shown.to_owned(),
        message,
    };
    let wgsl = is_wgsl(shown);
    if !artifact {
        return compile_source(text, stage, wgsl);
    }
    let stages = read_artifact(text).map_err(unread)?;
    if let Some(c) = stages.iter().find(|c| c.stage == stage) {
        return Ok(c.clone());
    }
    match stages.first() {
        _ if wgsl && stage == Stage::Vertex => Err(Error::NoVertex),
        Some(other) => Err(unread(format!(
            "is a {} shader, not a {} one",
            other.stage.name(),
            stage.name()
        ))),
        None => Err(unread("holds no shader".to_owned())),
    }
}

/// A shader the program carries, which has a URL and no file.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    url: String,
    bytes: Vec<u8>,
    /// Of `bytes`: what is kept of a URL is the program of these bytes.
    digest: u64,
    artifact: bool,
}

/// What was loaded from a carried shader, by its URL, so the delegates of a
/// view that share one have it at once, as [`by_path`] keeps files. The
/// digest of its bytes tells a URL registered again with others.
type ByUrl = HashMap<(String, Stage), (u64, Arc<Compiled>)>;

fn by_url() -> &'static Mutex<ByUrl> {
    static CACHE: OnceLock<Mutex<ByUrl>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

fn digest(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

impl Kept {
    /// Finds what `url` names among what `get` has, as [`locate`] does
    /// among files. `None`: it has nothing of that name. Only what is
    /// found is copied.
    pub fn find<B: AsRef<[u8]>>(
        url: &str,
        get: impl Fn(&str) -> Option<B>,
    ) -> Option<Result<Self, Error>> {
        let base = url.strip_suffix(".qsb").unwrap_or(url);
        let suffix = format!(".{ARTIFACT_SUFFIX}");
        let kept = |url: String, bytes: B, artifact| {
            let bytes = bytes.as_ref();
            Some(Ok(Self {
                url,
                digest: digest(bytes),
                bytes: bytes.to_vec(),
                artifact,
            }))
        };
        if base.ends_with(&suffix) {
            return kept(base.to_owned(), get(base)?, true);
        }
        let source = get(base);
        if cfg!(feature = "compile")
            && let Some(bytes) = source
        {
            return kept(base.to_owned(), bytes, false);
        }
        let artifact = format!("{base}{suffix}");
        if let Some(bytes) = get(&artifact) {
            return kept(artifact, bytes, true);
        }
        if source.is_some() {
            return Some(Err(Error::NotCompiled(base.to_owned())));
        }
        get(url).map(|_| {
            Err(Error::Qsb {
                qsb: url.to_owned(),
                glsl: base.to_owned(),
            })
        })
    }

    /// Whether it is a `.ljsh`, which is read at once.
    pub fn is_artifact(&self) -> bool {
        self.artifact
    }

    /// The program loaded from these bytes at this URL before.
    pub fn cached(&self, stage: Stage) -> Option<Arc<Compiled>> {
        let cache = by_url().lock().ok()?;
        let (digest, c) = cache.get(&(self.url.clone(), stage))?;
        (*digest == self.digest).then(|| c.clone())
    }

    /// Loads the program, compiling it if it is source (see [`load`]), and
    /// keeps it for the next that finds the same.
    pub fn load(&self, stage: Stage) -> Result<Arc<Compiled>, Error> {
        if let Some(c) = self.cached(stage) {
            return Ok(c);
        }
        let text = std::str::from_utf8(&self.bytes).map_err(|e| Error::Read {
            path: self.url.clone(),
            message: e.to_string(),
        })?;
        let compiled = Arc::new(program(text, &self.url, self.artifact, stage)?);
        if let Ok(mut cache) = by_url().lock() {
            cache.insert((self.url.clone(), stage), (self.digest, compiled.clone()));
        }
        Ok(compiled)
    }
}

#[cfg(feature = "compile")]
fn compile_source(text: &str, stage: Stage, wgsl: bool) -> Result<Compiled, Error> {
    if wgsl {
        compile_wgsl(text, stage)
    } else {
        compile(text, stage)
    }
}

#[cfg(not(feature = "compile"))]
fn compile_source(_text: &str, _stage: Stage, _wgsl: bool) -> Result<Compiled, Error> {
    Err(Error::NotCompiled(String::new()))
}

/// Qt's default vertex shader: the item's rectangle, `qt_TexCoord0` from
/// its top left (0, 0) to its bottom right (1, 1).
pub fn default_vertex() -> Arc<Compiled> {
    static V: OnceLock<Arc<Compiled>> = OnceLock::new();
    V.get_or_init(|| Arc::new(built_in(DEFAULT_VERTEX_ARTIFACT)))
        .clone()
}

/// Qt's default fragment shader: `source` times `qt_Opacity`.
pub fn default_fragment() -> Arc<Compiled> {
    static F: OnceLock<Arc<Compiled>> = OnceLock::new();
    F.get_or_init(|| Arc::new(built_in(DEFAULT_FRAGMENT_ARTIFACT)))
        .clone()
}

fn built_in(text: &str) -> Compiled {
    // Checked by the `defaults` test, which makes these files.
    Compiled::from_artifact(text).expect("a built-in shader artifact reads")
}

/// The sources of the default shaders, and what they compile to.
pub const DEFAULT_VERTEX_SOURCE: &str = include_str!("../defaults/default.vert");
pub const DEFAULT_FRAGMENT_SOURCE: &str = include_str!("../defaults/default.frag");
const DEFAULT_VERTEX_ARTIFACT: &str = include_str!("../defaults/default.vert.ljsh");
const DEFAULT_FRAGMENT_ARTIFACT: &str = include_str!("../defaults/default.frag.ljsh");

/// A vertex and a fragment shader that are drawn together, and the one
/// uniform buffer they share.
#[derive(Debug, PartialEq)]
pub struct Program {
    pub vertex: Arc<Compiled>,
    pub fragment: Arc<Compiled>,
    /// Both stages' members, each once per block it is in.
    pub members: Vec<Member>,
    /// The buffer's size: to the end of its last block.
    pub size: u32,
}

/// The part of a program's buffer a group's blocks read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    /// The block's group and binding in the WGSL.
    pub group: u32,
    pub binding: u32,
    /// Its GL binding point: its place in [`Program::ranges`], so group
    /// 0's block is at 0 and each own block has one of its own.
    pub point: u32,
    pub offset: u32,
    pub size: u32,
}

impl Program {
    /// Pairs two shaders. Qt gives both stages one buffer, so a member both
    /// declare must be at the same place in each; a WGSL file's blocks are
    /// ranges of that buffer, by group and binding.
    ///
    /// The two stages can come from different files, each of which placed
    /// its blocks after the ones it declares, so the program places them
    /// again: every block either stage reads, by group and binding, at the
    /// larger of its two sizes, as [`Compiled`] lays out one file's.
    pub fn new(vertex: Arc<Compiled>, fragment: Arc<Compiled>) -> Result<Self, Error> {
        let mut sizes: Vec<((u32, u32), u32)> = Vec::new();
        for b in vertex.blocks.iter().chain(&fragment.blocks) {
            let at = (b.group, b.binding);
            match sizes.iter_mut().find(|(k, _)| *k == at) {
                Some((_, size)) => *size = (*size).max(b.size),
                None => sizes.push((at, b.size)),
            }
        }
        sizes.sort_by_key(|(at, _)| *at);
        let mut size: u32 = 0;
        let mut places: Vec<((u32, u32), u32)> = Vec::new();
        for ((group, binding), block_size) in sizes {
            let mut offset = size.next_multiple_of(BLOCK_ALIGNMENT);
            if group > 0 {
                offset = offset.max(OWN_BLOCK_OFFSET);
            }
            size = offset + block_size;
            places.push(((group, binding), offset));
        }
        let vertex = placed(vertex, &places);
        let fragment = placed(fragment, &places);

        // A member is one per block: two blocks may share a struct, and so
        // its members' names, each at its own place.
        let mut members: Vec<((u32, u32), Member)> = Vec::new();
        for block in vertex.blocks.iter().chain(&fragment.blocks) {
            let at = (block.group, block.binding);
            for m in &block.members {
                match members.iter().find(|(k, n)| *k == at && n.name == m.name) {
                    Some((_, n)) if n.offset != m.offset || n.ty != m.ty => {
                        return Err(Error::Mismatch(m.name.clone()));
                    }
                    Some(_) => {}
                    None => members.push((at, m.clone())),
                }
            }
        }
        Ok(Self {
            vertex,
            fragment,
            members: members.into_iter().map(|(_, m)| m).collect(),
            size,
        })
    }

    pub fn member(&self, name: &str) -> Option<&Member> {
        self.members.iter().find(|m| m.name == name)
    }

    /// Both stages' blocks.
    pub fn blocks(&self) -> impl Iterator<Item = &Block> {
        self.vertex.blocks.iter().chain(&self.fragment.blocks)
    }

    /// For each block, by group and binding, the part of the buffer it
    /// reads: the larger of the two stages' sizes of it.
    pub fn ranges(&self) -> Vec<Range> {
        let mut ranges: Vec<Range> = Vec::new();
        for b in self.blocks() {
            match ranges
                .iter_mut()
                .find(|r| (r.group, r.binding) == (b.group, b.binding))
            {
                Some(r) => r.size = r.size.max(b.size),
                None => ranges.push(Range {
                    group: b.group,
                    binding: b.binding,
                    point: 0,
                    offset: b.offset,
                    size: b.size,
                }),
            }
        }
        ranges.sort_by_key(|r| (r.group, r.binding));
        for (point, r) in ranges.iter_mut().enumerate() {
            r.point = point as u32;
        }
        ranges
    }

    /// The GL binding point of `block`, one of this program's.
    pub fn point(&self, block: &Block) -> u32 {
        self.ranges()
            .iter()
            .find(|r| (r.group, r.binding) == (block.group, block.binding))
            .map_or(0, |r| r.point)
    }

    /// Every sampler of both stages: the QML name, and where the GL text
    /// has it.
    pub fn samplers(&self) -> impl Iterator<Item = &Sampler> {
        self.vertex.samplers.iter().chain(&self.fragment.samplers)
    }

    /// The textures by QML name, each once, in the order the painter gives
    /// them units.
    pub fn texture_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        for s in self.samplers() {
            if !names.contains(&s.name.as_str()) {
                names.push(&s.name);
            }
        }
        names
    }
}

/// `compiled` with each block at its place in `places`, by group and
/// binding; the same `Arc` when every block is there already.
fn placed(compiled: Arc<Compiled>, places: &[((u32, u32), u32)]) -> Arc<Compiled> {
    let place = |b: &Block| {
        places
            .iter()
            .find(|(at, _)| *at == (b.group, b.binding))
            .map_or(b.offset, |(_, offset)| *offset)
    };
    if compiled.blocks.iter().all(|b| place(b) == b.offset) {
        return compiled;
    }
    let mut moved = (*compiled).clone();
    for b in &mut moved.blocks {
        let offset = place(b);
        for m in &mut b.members {
            m.offset = offset + (m.offset - b.offset);
        }
        b.offset = offset;
    }
    Arc::new(moved)
}

/// Writes `values` (floats or ints, as `ty` wants) into a std140 buffer at
/// `member`'s place. Missing values are zeros.
pub fn write_member(buf: &mut [u8], member: &Member, values: &[f64]) {
    let at = member.offset as usize;
    let put_f = |buf: &mut [u8], i: usize, v: f64| {
        if let Some(d) = buf.get_mut(at + 4 * i..at + 4 * i + 4) {
            d.copy_from_slice(&(v as f32).to_ne_bytes());
        }
    };
    let put_i = |buf: &mut [u8], i: usize, v: f64| {
        if let Some(d) = buf.get_mut(at + 4 * i..at + 4 * i + 4) {
            d.copy_from_slice(&(v as i32).to_ne_bytes());
        }
    };
    let get = |i: usize| values.get(i).copied().unwrap_or(0.0);
    match member.ty {
        Type::Float => put_f(buf, 0, get(0)),
        Type::Int => put_i(buf, 0, get(0)),
        Type::Uint => {
            if let Some(d) = buf.get_mut(at..at + 4) {
                d.copy_from_slice(&(get(0).max(0.0) as u32).to_ne_bytes());
            }
        }
        Type::Vec(n) => (0..n as usize).for_each(|i| put_f(buf, i, get(i))),
        Type::IVec(n) => (0..n as usize).for_each(|i| put_i(buf, i, get(i))),
        Type::Mat { columns, rows } => {
            for c in 0..columns as usize {
                for r in 0..rows as usize {
                    put_f(buf, 4 * c + r, get(c * rows as usize + r));
                }
            }
        }
        Type::Other => {}
    }
}

#[cfg(test)]
mod tests;
