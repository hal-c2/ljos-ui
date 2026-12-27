//! `Ljos.Ui`'s `ShaderItem` and `Capture` (docs/DIALECT.md §4.14, issue
//! #1259).
//!
//! A `ShaderItem` is not written by hand: a file names one by importing a
//! shader (`import "ripple.wgsl" as Ripple`), and the compiler makes the
//! type, whose properties are the shader's uniforms and textures. What
//! every such type has is here: the shader, where its program got to
//! (`state`, a union a file reads with `match`), the cells a vertex stage
//! bends (`grid`), `blending` and `cullMode`. A WGSL file's stages are
//! `@vertex fn vertex`, which it may leave out, and `@fragment fn
//! fragment`; what the item gives every shader (its matrix, opacity and
//! size) is `ljos`, in `@group(0)`, and the file's own uniforms and
//! textures are in `@group(1)`.
//!
//! A `Capture` is the picture a shader reads of an item: Qt's
//! `ShaderEffectSource` under Ljós's names, less `recursive` and `format`.
//! A texture bound to an item that is no picture of its own is taken as a
//! `Capture` of the item would take it.

use std::sync::Arc;

use ljos_engine::{
    Atom, Cx, Engine, EngineError, LjosObject, ObjectId, Rect, Size, Url, Value, ljos_impl,
};
use ljos_reactive::NodeId;
use ljos_render::Cull;
use ljos_shader::Program;

use super::{Host, SourcePaint, Texture, mesh_resolution, prepare, status};
use crate::item::{Item, write_computed};

const COMPILING: &str = "compiling";
const READY: &str = "ready";
const FAILED: &str = "failed";

/// `{status: "compiling"}`, `{status: "ready"}` or `{status: "failed",
/// log}`.
fn state(status: &str, log: &str) -> Value {
    let mut fields = vec![("status", Value::from(status))];
    if status == FAILED {
        fields.push(("log", Value::String(Atom::from(log))));
    }
    Value::map(fields)
}

/// What every type a shader file is has.
#[derive(Debug, LjosObject)]
#[ljos(module = "Ljos.Ui", name = "ShaderItem", extends = Item)]
pub struct ShaderItem {
    #[ljos(base)]
    pub item: Item,
    /// The shader file: what the type a shader is sets, never a file.
    #[ljos(notify)]
    pub shader: Url,
    /// `{status: "compiling"}`, `{status: "ready"}` or `{status:
    /// "failed", log}`.
    #[ljos(notify, readonly)]
    pub state: Value,
    /// The columns and rows a vertex stage bends the item's rectangle in.
    #[ljos(notify)]
    pub grid: Size,
    #[ljos(notify)]
    pub blending: bool,
    /// `"none"`, `"back"` or `"front"`.
    #[ljos(notify)]
    pub cull_mode: String,
    #[ljos(skip)]
    program: Option<Arc<Program>>,
    /// Counts the preparations, so the answer to one that was overtaken
    /// is dropped.
    #[ljos(skip)]
    generation: u64,
}

impl Default for ShaderItem {
    fn default() -> Self {
        Self {
            item: Item::default(),
            shader: Url::default(),
            state: state(COMPILING, ""),
            grid: Size {
                width: 1.0,
                height: 1.0,
            },
            blending: true,
            cull_mode: "none".into(),
            program: None,
            generation: 0,
        }
    }
}

#[ljos_impl]
impl ShaderItem {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        prepare::<ShaderItem>(e, me);
        e.watch(me, ShaderItem::SHADER.index, move |e, _| {
            prepare::<ShaderItem>(e, me);
        })?;
        Ok(())
    }
}

impl Host for ShaderItem {
    const NAME: &'static str = "ShaderItem";
    const VERTEX_OPTIONAL: bool = true;

    /// A GLSL file's vertex stage is the `.vert` of its stem beside it, if
    /// there is one.
    fn urls(e: &Engine, me: ObjectId) -> [String; 2] {
        let shader = e.untrack(|| e.read(me, ShaderItem::SHADER.index).to_js_string());
        // A WGSL file holds both stages; a GLSL `.frag` may have a `.vert`
        // beside it.
        let vertex = if ljos_shader::is_wgsl(&shader) {
            shader.to_string()
        } else {
            shader
                .strip_suffix(".frag")
                .map(|stem| format!("{stem}.vert"))
                .unwrap_or_default()
        };
        [vertex, shader.to_string()]
    }

    fn generation(&mut self) -> &mut u64 {
        &mut self.generation
    }

    fn program(&mut self) -> &mut Option<Arc<Program>> {
        &mut self.program
    }

    fn set_status(e: &Engine, me: ObjectId, at: i32, log: &str) {
        let status = match at {
            status::COMPILED => READY,
            status::ERROR => FAILED,
            _ => COMPILING,
        };
        let _ = write_computed(e, me, ShaderItem::STATE.index, state(status, log));
    }
}

/// How a `ShaderItem` is drawn, read under tracking: whether its program
/// is ready, `blending`, `cullMode`, `grid` and the program.
pub(super) fn read(
    e: &Engine,
    obj: ObjectId,
) -> (bool, bool, Cull, (u32, u32), Option<Arc<Program>>) {
    let ready = matches!(
        e.read(obj, ShaderItem::STATE.index).get("status"),
        Some(Value::String(s)) if s.as_str() == READY
    );
    let blending = e.read(obj, ShaderItem::BLENDING.index).to_boolean();
    let cull = match e
        .read(obj, ShaderItem::CULL_MODE.index)
        .to_js_string()
        .as_str()
    {
        "back" => Cull::Back,
        "front" => Cull::Front,
        _ => Cull::None,
    };
    let grid = mesh_resolution(e, &e.read(obj, ShaderItem::GRID.index));
    let program = e
        .with::<ShaderItem, _>(obj, |s| s.program.clone())
        .ok()
        .flatten();
    (ready, blending, cull, grid, program)
}

/// What a texture property of a `ShaderItem` gives: what a
/// `ShaderEffect`'s does, and of any other item the picture a `Capture`
/// of it takes.
pub(super) fn texture(e: &Engine, v: &Value) -> Texture {
    match super::texture(e, v) {
        Texture::None => match v {
            Value::Object(o) if crate::item::is_item(e, *o) => {
                Texture::Layer(*o, Box::new(of_item(e, *o)))
            }
            _ => Texture::None,
        },
        found => found,
    }
}

/// How an item a texture is bound to is taken: whole, live, at its own
/// size, and shown where it is too.
fn of_item(e: &Engine, item: ObjectId) -> SourcePaint {
    SourcePaint {
        source: Some(item),
        hide: false,
        live: true,
        update: 0,
        rect: None,
        texture_size: None,
        smooth: e.read(item, Item::SMOOTH.index).to_boolean(),
        mipmap: false,
        wrap: [false; 2],
        // What reads the right way up, as Qt's default mirroring does.
        flip: [false, false],
        image: None,
        sampled: None,
    }
}

/// `Capture`: a picture of `item`, which a shader reads as a texture.
#[derive(Debug, LjosObject)]
#[ljos(module = "Ljos.Ui", name = "Capture", extends = Item)]
pub struct Capture {
    #[ljos(base)]
    pub item: Item,
    /// The item taken.
    #[ljos(notify, rename = "item", object = "Item")]
    pub source: Option<ObjectId>,
    /// The part of the item taken, in its coordinates; the whole item when
    /// empty.
    #[ljos(notify)]
    pub area: Rect,
    /// The size of the picture, in pixels; the item's when empty.
    #[ljos(notify)]
    pub size: Size,
    /// Whether the picture follows the item; when false, it is taken again
    /// on `capture()`.
    #[ljos(notify)]
    pub live: bool,
    /// Whether the item itself is not shown, only the picture.
    #[ljos(notify)]
    pub hide_item: bool,
    #[ljos(notify)]
    pub mipmap: bool,
    /// `"clamp"` or `"repeat"`.
    #[ljos(notify)]
    pub wrap: String,
    /// Changed by `capture()`, so a picture that is not live is taken
    /// again.
    #[ljos(skip)]
    update_node: Option<NodeId>,
}

impl Default for Capture {
    fn default() -> Self {
        Self {
            item: Item::default(),
            source: None,
            area: Rect::default(),
            size: Size::default(),
            live: true,
            hide_item: false,
            mipmap: false,
            wrap: "clamp".into(),
            update_node: None,
        }
    }
}

#[ljos_impl]
impl Capture {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        if let Some(scope) = e.object_scope(me) {
            let node = e.graph().property(scope, Value::Int(0))?;
            let _ = e.with_mut::<Capture, _>(me, |s| s.update_node = Some(node));
        }
        Ok(())
    }

    /// `capture()`: take the picture again in the coming frame, which is
    /// what a `Capture` that is not `live` shows from then on.
    #[ljos(invokable)]
    fn capture(cx: &Cx) {
        let (e, me) = (cx.engine, cx.this);
        if let Ok(Some(node)) = e.with::<Capture, _>(me, |s| s.update_node) {
            let next = match e.graph().get_untracked(node) {
                Value::Int(n) => n.wrapping_add(1),
                _ => 1,
            };
            e.graph().set(node, Value::Int(next));
        }
    }
}

/// What a `Capture` shows, read under tracking.
pub(super) fn read_capture(e: &Engine, obj: ObjectId) -> SourcePaint {
    let source = e
        .read(obj, Capture::SOURCE.index)
        .as_object()
        .filter(|s| crate::item::is_item(e, *s));
    let rect = match e.read(obj, Capture::AREA.index) {
        Value::Rect(r) if r.width > 0.0 && r.height > 0.0 => Some(*r),
        _ => None,
    };
    let texture_size = match e.read(obj, Capture::SIZE.index) {
        Value::Size(s) if s.width >= 1.0 && s.height >= 1.0 => {
            Some((s.width.round() as u32, s.height.round() as u32))
        }
        _ => None,
    };
    let update = e
        .with::<Capture, _>(obj, |s| s.update_node)
        .ok()
        .flatten()
        .map_or(0, |n| match e.graph().get(n) {
            Value::Int(n) => n,
            _ => 0,
        });
    let repeat = e.read(obj, Capture::WRAP.index).to_js_string().as_str() == "repeat";
    SourcePaint {
        source,
        hide: e.read(obj, Capture::HIDE_ITEM.index).to_boolean(),
        live: e.read(obj, Capture::LIVE.index).to_boolean(),
        update,
        rect,
        texture_size,
        smooth: e.read(obj, Item::SMOOTH.index).to_boolean(),
        mipmap: e.read(obj, Capture::MIPMAP.index).to_boolean(),
        wrap: [repeat; 2],
        // Always the way up Qt's default mirroring reads; Ljós has no
        // `textureMirroring`.
        flip: [false, false],
        image: None,
        sampled: None,
    }
}
