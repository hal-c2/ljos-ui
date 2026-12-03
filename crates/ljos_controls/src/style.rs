//! The built-in styles (`Basic`, `Material`, `Fusion`, `Universal`, `macOS`): QML files
//! of this crate (`qml/`), compiled to IR by the build script and embedded
//! here, plus the native style types `Material`, `Fusion` and `Universal`.
//! Nothing parses QML at run time.
//!
//! Fusion draws its buttons, check boxes, switches, sliders and text fields
//! with parts of its own (`QtQuick.Controls.Fusion.impl`), fitted to what
//! qml6 shows; the rest of Fusion, and `Material` and `Universal`, draw with
//! Basic-derived QML components under their own documented metrics,
//! palettes and attached style properties.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use ljos_a11y::ColorScheme;
use ljos_engine::{
    Color, ComponentSource, Cx, Engine, EngineError, LjosObject, LjosType, LjosValue, MetaRef,
    NodeId, ObjectId, PropIndex, Provenance, Reset, Value, Version, ljos_singleton,
};
use ljos_ir::CompiledFile;
use ljos_quick::Item;

/// What `build.rs` packed: a count, then per file its key and its IR, each
/// behind a little-endian `u32` length.
static PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/style.bin"));

/// Where the style's files say they are, in messages and to
/// [`is_style_url`].
const URL_PREFIX: &str = "ljos-controls:/";

/// Where the files of `ljos_styles`' pack say they are: a crate of its
/// own, so a message names which crate a style file came from.
pub const STYLES_URL_PREFIX: &str = "ljos-styles:/";

/// The directory of the Basic style in the pack.
pub const BASIC: &str = "QtQuick/Controls/Basic";
/// The directory of the Material style in the pack.
pub const MATERIAL: &str = "QtQuick/Controls/Material";
/// The directory of the Fusion style in the pack.
pub const FUSION: &str = "QtQuick/Controls/Fusion";
/// The directory of the Universal style in the pack.
pub const UNIVERSAL: &str = "QtQuick/Controls/Universal";
/// The directory of the macOS style in the pack. Qt ships this style
/// only on macOS, drawn with native frameworks; Ljós compiles it on
/// every platform, drawing what it can (Button) and falling back to
/// Basic for the rest, where Qt falls back to Fusion for the controls
/// its macOS style does not support yet.
pub const MACOS: &str = "QtQuick/Controls/macOS";

/// The library directory of the style `obj` is drawn by: that of the
/// first type of it, or of a type it is built on, that a style has, and
/// Basic's when there is none.
pub(crate) fn style_of(e: &Engine, obj: ObjectId) -> String {
    let mut cur = e.meta_of(obj);
    while let Some(meta) = cur {
        if let Some(key) = e.library_key_of(&meta)
            && let Some((dir, _)) = key.as_str().rsplit_once('/')
            && (dir.starts_with("QtQuick/Controls/") || is_dialect_style(dir))
        {
            return dir.to_string();
        }
        cur = meta.base.clone();
    }
    BASIC.to_string()
}

/// Whether `dir` is Ljós's own style or one of the dialect modules of
/// `ljos_styles` (`Ljos/Controls/Material`), whose files a control's
/// parts (a context menu, a shared tool tip) are made from. The parts'
/// own directories are not styles, and `Ljos/Controls/Basic` holds only
/// the twins of Basic's controls, whose other parts are Basic's.
fn is_dialect_style(dir: &str) -> bool {
    dir == crate::ljos_style::DIRECTORY
        || dir
            .strip_prefix("Ljos/Controls/")
            .is_some_and(|name| !name.contains('/') && name != "impl" && name != "Basic")
}

/// Whether an object declared at `location` (as
/// [`ljos_engine::Engine::declared_at`] gives it) was declared by a style
/// file, not by an application.
pub fn is_style_url(location: &str) -> bool {
    location.starts_with(URL_PREFIX) || location.starts_with(STYLES_URL_PREFIX)
}

/// The embedded files of one directory of a pack, a component library
/// of the engine. Public for a crate of further styles (`ljos_styles`),
/// whose build packs its files as this crate's build script does.
#[derive(Debug)]
pub struct StyleLibrary {
    directory: String,
    url_prefix: &'static str,
    files: HashMap<String, StyleFile>,
}

/// A file of the pack, decoded when it is first loaded: a program draws
/// with a few of the controls of one style, and decoding all of them was
/// most of what registering the controls cost.
#[derive(Debug)]
struct StyleFile {
    bytes: &'static [u8],
    decoded: OnceCell<Result<Arc<CompiledFile>, String>>,
}

impl StyleFile {
    fn decoded(&self) -> &Result<Arc<CompiledFile>, String> {
        self.decoded.get_or_init(|| {
            CompiledFile::from_bytes(self.bytes)
                .map(Arc::new)
                .map_err(|e| e.to_string())
        })
    }
}

impl StyleLibrary {
    /// Reads the pack's table of files. A key that names no style is left
    /// out and named in the result; a file that does not decode (the IR
    /// version moved on without a rebuild) is named when it is loaded.
    pub(crate) fn embedded() -> (BTreeMap<String, Self>, Vec<String>) {
        Self::from_pack(PACK, URL_PREFIX)
    }

    /// The libraries of a pack written as `build.rs` writes this crate's
    /// (a count, then per file its key and its IR, each behind a
    /// little-endian `u32` length), one per directory, whose files say
    /// they are at `url_prefix` and their key. As [`Self::embedded`]:
    /// what does not fit is named in the second result.
    pub fn from_pack(
        pack: &'static [u8],
        url_prefix: &'static str,
    ) -> (BTreeMap<String, Self>, Vec<String>) {
        let mut libraries: BTreeMap<String, Self> = BTreeMap::new();
        let mut bad = Vec::new();
        for (key, bytes) in entries(pack) {
            let Some((directory, _)) = key.rsplit_once('/') else {
                bad.push(format!("invalid style key {key}"));
                continue;
            };
            let library = libraries
                .entry(directory.to_owned())
                .or_insert_with(|| Self {
                    directory: directory.to_owned(),
                    url_prefix,
                    files: HashMap::new(),
                });
            library.files.insert(
                key.to_owned(),
                StyleFile {
                    bytes,
                    decoded: OnceCell::new(),
                },
            );
        }
        (libraries, bad)
    }

    /// The type names this style has files for, sorted.
    pub fn type_names(&self) -> Vec<String> {
        let prefix = format!("{}/", self.directory);
        let mut names: Vec<String> = self
            .files
            .keys()
            .filter_map(|k| k.strip_prefix(&prefix))
            .filter(|n| !n.contains('/'))
            .map(str::to_owned)
            .collect();
        names.sort();
        names
    }

    /// The directory the library's files are in (`QtQuick/Controls/Basic`).
    pub fn directory(&self) -> &str {
        &self.directory
    }

    /// The files that do not decode, each as `key: why`: what a test of
    /// a pack asks after the IR version moved on.
    pub fn undecodable(&self) -> Vec<String> {
        self.files
            .iter()
            .filter_map(|(key, f)| f.decoded().as_ref().err().map(|e| format!("{key}: {e}")))
            .collect()
    }
}

impl ComponentSource for StyleLibrary {
    fn load(&self, key: &str) -> Option<Arc<CompiledFile>> {
        self.files.get(key)?.decoded().as_ref().ok().cloned()
    }

    fn contains(&self, key: &str) -> bool {
        self.files.contains_key(key)
    }

    fn failure(&self, key: &str) -> Option<String> {
        self.files.get(key)?.decoded().as_ref().err().cloned()
    }

    fn url(&self, key: &str) -> String {
        format!("{}{key}.qml", self.url_prefix)
    }

    fn key(&self, url: &str) -> String {
        let s = url.strip_prefix(self.url_prefix).unwrap_or(url);
        s.strip_suffix(".qml").unwrap_or(s).to_owned()
    }

    /// A library's files name only one another: a step up is resolved as any address.
    fn refuse_step_up(&self, _base: &str, _rel: &str) -> Option<String> {
        None
    }
}

/// The `(key, IR)` pairs of a pack; stops at the first entry that does not
/// fit, which only a truncated file has.
fn entries(pack: &[u8]) -> Vec<(&str, &[u8])> {
    fn take<'a>(rest: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        if rest.len() < n {
            return None;
        }
        let (head, tail) = rest.split_at(n);
        *rest = tail;
        Some(head)
    }
    fn len(rest: &mut &[u8]) -> Option<usize> {
        let b = take(rest, 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }
    let mut rest = pack;
    let mut out = Vec::new();
    let Some(count) = len(&mut rest) else {
        return out;
    };
    for _ in 0..count {
        let entry = (|| {
            let n = len(&mut rest)?;
            let key = std::str::from_utf8(take(&mut rest, n)?).ok()?;
            let n = len(&mut rest)?;
            Some((key, take(&mut rest, n)?))
        })();
        match entry {
            Some(e) => out.push(e),
            None => break,
        }
    }
    out
}

// ============================================================================
// Shared attached-style inheritance helpers
// ============================================================================

#[derive(Default)]
struct StyleEpoch(Cell<Option<NodeId>>);

fn style_epoch(engine: &Engine) -> Option<NodeId> {
    let slot = engine.extension::<StyleEpoch>();
    if slot.0.get().is_none() {
        let g = engine.graph();
        slot.0.set(g.property(g.root(), Value::Int(0)).ok());
    }
    slot.0.get()
}

/// The items a walk for an inherited value went past while they had no
/// attached style object. The walk saw nothing there to depend on: a
/// value given there later must make it look again, and nothing else
/// must. Dead items are let go when the set has doubled.
#[derive(Default)]
struct PassedBare {
    items: RefCell<HashSet<ObjectId>>,
    prune_at: Cell<usize>,
}

fn passed_bare(engine: &Engine, item: ObjectId) {
    let passed = engine.extension::<PassedBare>();
    let mut items = passed.items.borrow_mut();
    if items.insert(item) && items.len() > passed.prune_at.get().max(64) {
        items.retain(|i| engine.is_alive(*i));
        passed.prune_at.set(items.len() * 2);
    }
}

/// An author gave `att` a value: the walks that went past its item
/// before it had `att` look again. Walks since then read `att` itself.
fn given_where_passed(engine: &Engine, att: ObjectId) {
    let passed = engine.extension::<PassedBare>();
    let was = engine
        .owner(att)
        .is_some_and(|item| passed.items.borrow_mut().remove(&item));
    if was {
        bump_style_epoch(engine);
    }
}

fn bump_style_epoch(engine: &Engine) {
    if let Some(node) = style_epoch(engine) {
        let g = engine.graph();
        let n = g.get_untracked(node).to_number() as i32;
        g.set(node, Value::Int(n.wrapping_add(1)));
    }
}

/// What an author's `System` theme became: the theme stands in the
/// property, so that it reads Light or Dark as qml6's does, and this
/// remembers that it was `System` so that it follows the scheme.
#[derive(Debug, Default)]
struct SystemTheme {
    system: Cell<bool>,
    shown: Cell<i32>,
}

/// The `Theme` enum's `System`.
const SYSTEM_THEME: i32 = 2;

/// Light (0) or Dark (1): what an author's theme `v` is, `System` being
/// the theme of the colour scheme in effect. Tracked, so that what reads
/// `System` follows the scheme.
fn theme_of(engine: &Engine, v: i32) -> i32 {
    match v {
        1 => 1,
        SYSTEM_THEME => i32::from(ljos_quick::color_scheme(engine) == ColorScheme::Dark),
        _ => 0,
    }
}

/// The theme an author gave an attached object, and whether it is
/// `System`. The theme [`show_system_theme`] wrote over `System` is still
/// `System`. The state is read and written apart from resolving the
/// scheme, which may make objects while the attached one is borrowed.
fn own_theme<T: LjosType>(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
    state: impl Fn(&T) -> &SystemTheme,
) -> (i32, bool) {
    let v = engine.read(att, prop).to_number() as i32;
    let was = engine
        .with::<T, _>(att, |a| {
            let st = state(a);
            st.system.get() && st.shown.get() == v
        })
        .unwrap_or(false);
    let system = v == SYSTEM_THEME || was;
    let theme = theme_of(engine, if system { SYSTEM_THEME } else { v });
    let _ = engine.with::<T, _>(att, |a| state(a).system.set(system));
    (theme, system)
}

/// Writes the theme an author's `System` is over it, and remembers it as
/// `System`'s.
fn show_system_theme<T: LjosType>(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
    theme: i32,
    state: impl Fn(&T) -> &SystemTheme,
) {
    let _ = engine.with::<T, _>(att, |a| state(a).shown.set(theme));
    write_if_changed(engine, att, prop, Value::Int(theme));
}

fn material_own_theme(engine: &Engine, att: ObjectId) -> (i32, bool) {
    own_theme::<MaterialAttached>(engine, att, MaterialAttached::THEME.index, |m| {
        &m.system_theme
    })
}

fn universal_own_theme(engine: &Engine, att: ObjectId) -> (i32, bool) {
    own_theme::<UniversalAttached>(engine, att, UniversalAttached::THEME.index, |u| {
        &u.system_theme
    })
}

fn author_set(engine: &Engine, obj: ObjectId, prop: PropIndex) -> bool {
    match engine.provenance_tracked(obj, prop) {
        Some(Provenance::Assigned | Provenance::Bound) => true,
        Some(Provenance::Animated | Provenance::Host) => {
            // Resolving an enum to a color, or `System` to a theme, uses a
            // derived write. Keep the author's raw choice until a reset
            // explicitly clears it.
            engine
                .with::<MaterialAttached, _>(obj, |m| {
                    if prop == MaterialAttached::THEME.index {
                        return m.system_theme.system.get();
                    }
                    let raw = if prop == MaterialAttached::PRIMARY.index {
                        m.raw_primary.get()
                    } else if prop == MaterialAttached::ACCENT.index {
                        m.raw_accent.get()
                    } else if prop == MaterialAttached::FOREGROUND.index {
                        m.raw_foreground.get()
                    } else if prop == MaterialAttached::BACKGROUND.index {
                        m.raw_background.get()
                    } else {
                        RawColor::Unset
                    };
                    raw != RawColor::Unset
                })
                .unwrap_or(false)
                || engine
                    .with::<UniversalAttached, _>(obj, |u| {
                        if prop == UniversalAttached::THEME.index {
                            return u.system_theme.system.get();
                        }
                        let raw = if prop == UniversalAttached::ACCENT.index {
                            u.raw_accent.get()
                        } else if prop == UniversalAttached::FOREGROUND.index {
                            u.raw_foreground.get()
                        } else if prop == UniversalAttached::BACKGROUND.index {
                            u.raw_background.get()
                        } else {
                            RawColor::Unset
                        };
                        raw != RawColor::Unset
                    })
                    .unwrap_or(false)
        }
        _ => false,
    }
}

fn above(engine: &Engine, obj: ObjectId) -> Option<ObjectId> {
    if is_a::<Item>(engine, obj) {
        let _ = engine.read(obj, Item::PARENT.index);
    }
    if let Some(popup) = crate::popup::popup_of(engine, obj)
        && let Value::Object(p) = engine.read(popup, crate::popup::Popup::PARENT.index)
        && engine.is_alive(p)
    {
        return Some(p);
    }
    engine
        .visual_parent(obj)
        .or_else(|| engine.owner(obj))
        .or_else(|| ljos_quick::layer_host(engine, obj))
}

fn is_a<T: LjosType>(engine: &Engine, obj: ObjectId) -> bool {
    engine.is::<T>(obj)
}

fn write_if_changed(engine: &Engine, obj: ObjectId, prop: PropIndex, val: Value) {
    let _ = crate::util::set_derived(engine, obj, prop, val);
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum RawColor {
    Unset,
    Enum(i32),
    Direct(Color),
}

// ============================================================================
// Material style (`QtQuick.Controls.Material`)
// ============================================================================

fn material_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![
        ("Theme", vec![("Light", 0), ("Dark", 1), ("System", 2)]),
        ("Variant", vec![("Normal", 0), ("Dense", 1)]),
        (
            "Color",
            vec![
                ("Red", 0),
                ("Pink", 1),
                ("Purple", 2),
                ("DeepPurple", 3),
                ("Indigo", 4),
                ("Blue", 5),
                ("LightBlue", 6),
                ("Cyan", 7),
                ("Teal", 8),
                ("Green", 9),
                ("LightGreen", 10),
                ("Lime", 11),
                ("Yellow", 12),
                ("Amber", 13),
                ("Orange", 14),
                ("DeepOrange", 15),
                ("Brown", 16),
                ("Grey", 17),
                ("BlueGrey", 18),
            ],
        ),
        (
            "Shade",
            vec![
                ("Shade50", 0),
                ("Shade100", 1),
                ("Shade200", 2),
                ("Shade300", 3),
                ("Shade400", 4),
                ("Shade500", 5),
                ("Shade600", 6),
                ("Shade700", 7),
                ("Shade800", 8),
                ("Shade900", 9),
                ("ShadeA100", 10),
                ("ShadeA200", 11),
                ("ShadeA400", 12),
                ("ShadeA700", 13),
            ],
        ),
        (
            "RoundedScale",
            vec![
                ("NotRounded", 0),
                ("ExtraSmallScale", 4),
                ("SmallScale", 8),
                ("MediumScale", 12),
                ("LargeScale", 16),
                ("ExtraLargeScale", 28),
                ("FullScale", 255),
            ],
        ),
        ("ContainerStyle", vec![("Filled", 0), ("Outlined", 1)]),
    ]
}

const fn rgb(hex: u32) -> Color {
    Color::from_rgba8(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
        0xff,
    )
}

const fn argb(hex: u32) -> Color {
    Color::from_rgba8(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
        ((hex >> 24) & 0xff) as u8,
    )
}

const MATERIAL_SHADES: [[u32; 14]; 19] = [
    // 0: Red
    [
        0xffebee, 0xffcdd2, 0xef9a9a, 0xe57373, 0xef5350, 0xf44336, 0xe53935, 0xd32f2f, 0xc62828,
        0xb71c1c, 0xff8a80, 0xff5252, 0xff1744, 0xd50000,
    ],
    // 1: Pink
    [
        0xfce4ec, 0xf8bbd0, 0xf48fb1, 0xf06292, 0xec407a, 0xe91e63, 0xd81b60, 0xc2185b, 0xad1457,
        0x880e4f, 0xff80ab, 0xff4081, 0xf50057, 0xc51162,
    ],
    // 2: Purple
    [
        0xf3e5f5, 0xe1bee7, 0xce93d8, 0xba68c8, 0xab47bc, 0x9c27b0, 0x8e24aa, 0x7b1fa2, 0x6a1b9a,
        0x4a148c, 0xea80fc, 0xe040fb, 0xd500f9, 0xaa00ff,
    ],
    // 3: DeepPurple
    [
        0xede7f6, 0xd1c4e9, 0xb39ddb, 0x9575cd, 0x7e57c2, 0x673ab7, 0x5e35b1, 0x512da8, 0x4527a0,
        0x311b92, 0xb388ff, 0x7c4dff, 0x651fff, 0x6200ea,
    ],
    // 4: Indigo
    [
        0xe8eaf6, 0xc5cae9, 0x9fa8da, 0x7986cb, 0x5c6bc0, 0x3f51b5, 0x3949ab, 0x303f9f, 0x283593,
        0x1a237e, 0x8c9eff, 0x536dfe, 0x3d5afe, 0x304ffe,
    ],
    // 5: Blue
    [
        0xe3f2fd, 0xbbdefb, 0x90caf9, 0x64b5f6, 0x42a5f5, 0x2196f3, 0x1e88e5, 0x1976d2, 0x1565c0,
        0x0d47a1, 0x82b1ff, 0x448aff, 0x2979ff, 0x2962ff,
    ],
    // 6: LightBlue
    [
        0xe1f5fe, 0xb3e5fc, 0x81d4fa, 0x4fc3f7, 0x29b6f6, 0x03a9f4, 0x039be5, 0x0288d1, 0x0277bd,
        0x01579b, 0x80d8ff, 0x40c4ff, 0x00b0ff, 0x0091ea,
    ],
    // 7: Cyan
    [
        0xe0f7fa, 0xb2ebf2, 0x80deea, 0x4dd0e1, 0x26c6da, 0x00bcd4, 0x00acc1, 0x0097a7, 0x00838f,
        0x006064, 0x84ffff, 0x18ffff, 0x00e5ff, 0x00b8d4,
    ],
    // 8: Teal
    [
        0xe0f2f1, 0xb2dfdb, 0x80cbc4, 0x4db6ac, 0x26a69a, 0x009688, 0x00897b, 0x00796b, 0x00695c,
        0x004d40, 0xa7ffeb, 0x64ffda, 0x1de9b6, 0x00bfa5,
    ],
    // 9: Green
    [
        0xe8f5e9, 0xc8e6c9, 0xa5d6a7, 0x81c784, 0x66bb6a, 0x4caf50, 0x43a047, 0x388e3c, 0x2e7d32,
        0x1b5e20, 0xb9f6ca, 0x69f0ae, 0x00e676, 0x00c853,
    ],
    // 10: LightGreen
    [
        0xf1f8e9, 0xdcedc8, 0xc5e1a5, 0xaed581, 0x9ccc65, 0x8bc34a, 0x7cb342, 0x689f38, 0x558b2f,
        0x33691e, 0xccff90, 0xb2ff59, 0x76ff03, 0x64dd17,
    ],
    // 11: Lime
    [
        0xf9fbe7, 0xf0f4c3, 0xe6ee9c, 0xdce775, 0xd4e157, 0xcddc39, 0xc0ca33, 0xafb42b, 0x9e9d24,
        0x827717, 0xf4ff81, 0xeeff41, 0xc6ff00, 0xaeea00,
    ],
    // 12: Yellow
    [
        0xfffde7, 0xfff9c4, 0xfff59d, 0xfff176, 0xffee58, 0xffeb3b, 0xfdd835, 0xfbc02d, 0xf9a825,
        0xf57f17, 0xffff8d, 0xffff00, 0xffea00, 0xffd600,
    ],
    // 13: Amber
    [
        0xfff8e1, 0xffecb3, 0xffe082, 0xffd54f, 0xffca28, 0xffc107, 0xffb300, 0xffa000, 0xff8f00,
        0xff6f00, 0xffe57f, 0xffd740, 0xffc400, 0xffab00,
    ],
    // 14: Orange
    [
        0xfff3e0, 0xffe0b2, 0xffcc80, 0xffb74d, 0xffa726, 0xff9800, 0xfb8c00, 0xf57c00, 0xef6c00,
        0xe65100, 0xffd180, 0xffab40, 0xff9100, 0xff6d00,
    ],
    // 15: DeepOrange
    [
        0xfbe9e7, 0xffccbc, 0xffab91, 0xff8a65, 0xff7043, 0xff5722, 0xf4511e, 0xe64a19, 0xd84315,
        0xbf360c, 0xff9e80, 0xff6e40, 0xff3d00, 0xdd2c00,
    ],
    // 16: Brown
    [
        0xefebe9, 0xd7ccc8, 0xbcaaa4, 0xa1887f, 0x8d6e63, 0x795548, 0x6d4c41, 0x5d4037, 0x4e342e,
        0x3e2723, 0xd7ccc8, 0xbcaaa4, 0x8d6e63, 0x5d4037,
    ],
    // 17: Grey
    [
        0xfafafa, 0xf5f5f5, 0xeeeeee, 0xe0e0e0, 0xbdbdbd, 0x9e9e9e, 0x757575, 0x616161, 0x424242,
        0x212121, 0xf5f5f5, 0xeeeeee, 0xbdbdbd, 0x616161,
    ],
    // 18: BlueGrey
    [
        0xeceff1, 0xcfd8dc, 0xb0bec5, 0x90a4ae, 0x78909c, 0x607d8b, 0x546e7a, 0x455a64, 0x37474f,
        0x263238, 0xcfd8dc, 0xb0bec5, 0x78909c, 0x455a64,
    ],
];

fn material_color(color: i32, shade: i32) -> Color {
    let Ok(c) = usize::try_from(color) else {
        return Color::TRANSPARENT;
    };
    let Ok(s) = usize::try_from(shade) else {
        return Color::TRANSPARENT;
    };
    match MATERIAL_SHADES.get(c).and_then(|row| row.get(s)) {
        Some(&hex) => rgb(hex),
        None => Color::TRANSPARENT,
    }
}

/// `Material` (`QtQuick.Controls.Material`): attaches [`MaterialAttached`] and
/// exposes the Material theme, color, shade, scale and container enums.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick.Controls.Material",
    name = "Material",
    attached = MaterialAttached,
    enums = material_enums,
    uncreatable
)]
pub struct Material {}

/// What `Material.` attaches to an object.
#[derive(Debug, LjosObject)]
#[ljos(name = "MaterialAttached", enums = material_enums)]
pub struct MaterialAttached {
    #[ljos(notify, enumeration = "Theme", reset = MATERIAL_THEME_RESET)]
    pub theme: i32,
    #[ljos(notify, reset = MATERIAL_PRIMARY_RESET)]
    pub primary: Value,
    #[ljos(notify, reset = MATERIAL_ACCENT_RESET)]
    pub accent: Value,
    #[ljos(notify, reset = MATERIAL_FOREGROUND_RESET)]
    pub foreground: Value,
    #[ljos(notify, reset = MATERIAL_BACKGROUND_RESET)]
    pub background: Value,
    #[ljos(notify, reset)]
    pub elevation: i32,
    #[ljos(notify, enumeration = "RoundedScale", reset)]
    pub rounded_scale: i32,
    #[ljos(notify, enumeration = "ContainerStyle", reset)]
    pub container_style: i32,

    #[ljos(readonly, notify)]
    pub primary_color: Color,
    #[ljos(readonly, notify)]
    pub accent_color: Color,
    #[ljos(readonly, notify)]
    pub background_color: Color,
    #[ljos(readonly, notify)]
    pub primary_text_color: Color,
    #[ljos(readonly, notify)]
    pub secondary_text_color: Color,
    #[ljos(readonly, notify)]
    pub hint_text_color: Color,
    #[ljos(readonly, notify)]
    pub divider_color: Color,
    #[ljos(readonly, notify)]
    pub frame_color: Color,
    #[ljos(readonly, notify)]
    pub dialog_color: Color,
    #[ljos(readonly, notify)]
    pub tool_bar_color: Color,

    #[ljos(readonly, constant)]
    pub touch_target: i32,
    #[ljos(readonly, constant)]
    pub button_height: i32,
    #[ljos(readonly, constant)]
    pub delegate_height: i32,
    #[ljos(readonly, constant)]
    pub text_field_height: i32,

    #[ljos(skip)]
    system_theme: SystemTheme,
    #[ljos(skip)]
    raw_primary: Cell<RawColor>,
    #[ljos(skip)]
    last_primary: Cell<Option<Color>>,
    #[ljos(skip)]
    raw_accent: Cell<RawColor>,
    #[ljos(skip)]
    last_accent: Cell<Option<Color>>,
    #[ljos(skip)]
    raw_foreground: Cell<RawColor>,
    #[ljos(skip)]
    last_foreground: Cell<Option<Color>>,
    #[ljos(skip)]
    raw_background: Cell<RawColor>,
    #[ljos(skip)]
    last_background: Cell<Option<Color>>,
}

impl Default for MaterialAttached {
    fn default() -> Self {
        let primary = rgb(0x3f51b5);
        let accent = rgb(0xe91e63);
        let fg = argb(0xdd000000);
        let bg = rgb(0xfffbfe);
        Self {
            theme: 0,
            primary: Value::Color(primary),
            accent: Value::Color(accent),
            foreground: Value::Color(fg),
            background: Value::Color(bg),
            elevation: 0,
            rounded_scale: 0,
            container_style: 0,
            primary_color: primary,
            accent_color: accent,
            background_color: bg,
            primary_text_color: fg,
            secondary_text_color: argb(0x89000000),
            hint_text_color: argb(0x60000000),
            divider_color: argb(0x1e000000),
            frame_color: argb(0x60000000),
            dialog_color: rgb(0xffffff),
            tool_bar_color: primary,
            touch_target: 48,
            button_height: 40,
            delegate_height: 48,
            text_field_height: 56,
            system_theme: SystemTheme::default(),
            raw_primary: Cell::new(RawColor::Unset),
            last_primary: Cell::new(None),
            raw_accent: Cell::new(RawColor::Unset),
            last_accent: Cell::new(None),
            raw_foreground: Cell::new(RawColor::Unset),
            last_foreground: Cell::new(None),
            raw_background: Cell::new(RawColor::Unset),
            last_background: Cell::new(None),
        }
    }
}

#[ljos_engine::ljos_impl]
impl MaterialAttached {
    #[ljos(invokable)]
    pub fn color(&self, color: i32, shade: Value) -> Color {
        let s = i32::from_value(&shade).unwrap_or(5);
        material_color(color, s)
    }

    #[allow(clippy::too_many_arguments)]
    #[ljos(invokable)]
    pub fn button_color(
        &self,
        theme: i32,
        background: Value,
        accent: Value,
        _enabled: bool,
        flat: bool,
        highlighted: bool,
        checked: bool,
    ) -> Color {
        let bg = Color::from_value(&background).unwrap_or(Color::TRANSPARENT);
        let acc = Color::from_value(&accent).unwrap_or(self.accent_color);
        let default_bg = if theme == 1 {
            rgb(0x1c1b1f)
        } else {
            rgb(0xfffbfe)
        };
        if self.raw_background.get() != RawColor::Unset || bg != default_bg {
            return bg;
        }
        if flat && !highlighted && !checked {
            return Color::TRANSPARENT;
        }
        if highlighted {
            return acc;
        }
        if theme == 1 {
            argb(0x3fcccccc)
        } else {
            rgb(0xd6d7d7)
        }
    }
}

fn material_attacher() -> MetaRef {
    MetaRef::Static(Material::static_meta())
}

const MATERIAL_THEME_RESET: Reset = Reset::Custom {
    apply: reset_material_theme,
    value: material_theme_value,
};
const MATERIAL_PRIMARY_RESET: Reset = Reset::Custom {
    apply: reset_material_primary,
    value: material_primary_value,
};
const MATERIAL_ACCENT_RESET: Reset = Reset::Custom {
    apply: reset_material_accent,
    value: material_accent_value,
};
const MATERIAL_FOREGROUND_RESET: Reset = Reset::Custom {
    apply: reset_material_foreground,
    value: material_foreground_value,
};
const MATERIAL_BACKGROUND_RESET: Reset = Reset::Custom {
    apply: reset_material_background,
    value: material_background_value,
};

fn material_theme_value(engine: &Engine, att: ObjectId, _prop: PropIndex) -> Value {
    Value::Int(inherited_material_theme(engine, att))
}

fn reset_material_theme(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
) -> Result<(), EngineError> {
    let _ = engine.with::<MaterialAttached, _>(att, |a| a.system_theme.system.set(false));
    let v = engine.untrack(|| material_theme_value(engine, att, prop));
    engine.reset_to(att, prop, v)?;
    sync_material(engine, att);
    bump_style_epoch(engine);
    Ok(())
}

fn material_primary_value(engine: &Engine, att: ObjectId, _prop: PropIndex) -> Value {
    let theme = effective_material_theme(engine, att);
    Value::Color(inherited_material_color(
        engine,
        att,
        MaterialAttached::PRIMARY.index,
        theme,
        |m| m.raw_primary.get(),
        |_| rgb(0x3f51b5),
        false,
    ))
}

fn reset_material_primary(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
) -> Result<(), EngineError> {
    let _ = engine.with::<MaterialAttached, _>(att, |m| {
        m.raw_primary.set(RawColor::Unset);
        m.last_primary.set(None);
    });
    let v = engine.untrack(|| material_primary_value(engine, att, prop));
    engine.reset_to(att, prop, v)?;
    sync_material(engine, att);
    bump_style_epoch(engine);
    Ok(())
}

fn material_accent_value(engine: &Engine, att: ObjectId, _prop: PropIndex) -> Value {
    let theme = effective_material_theme(engine, att);
    Value::Color(inherited_material_color(
        engine,
        att,
        MaterialAttached::ACCENT.index,
        theme,
        |m| m.raw_accent.get(),
        |t| {
            if t == 1 {
                material_color(1, 2)
            } else {
                rgb(0xe91e63)
            }
        },
        true,
    ))
}

fn reset_material_accent(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
) -> Result<(), EngineError> {
    let _ = engine.with::<MaterialAttached, _>(att, |m| {
        m.raw_accent.set(RawColor::Unset);
        m.last_accent.set(None);
    });
    let v = engine.untrack(|| material_accent_value(engine, att, prop));
    engine.reset_to(att, prop, v)?;
    sync_material(engine, att);
    bump_style_epoch(engine);
    Ok(())
}

fn material_foreground_value(engine: &Engine, att: ObjectId, _prop: PropIndex) -> Value {
    let theme = effective_material_theme(engine, att);
    Value::Color(inherited_material_color(
        engine,
        att,
        MaterialAttached::FOREGROUND.index,
        theme,
        |m| m.raw_foreground.get(),
        |t| {
            if t == 1 {
                rgb(0xffffff)
            } else {
                argb(0xdd000000)
            }
        },
        false,
    ))
}

fn reset_material_foreground(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
) -> Result<(), EngineError> {
    let _ = engine.with::<MaterialAttached, _>(att, |m| {
        m.raw_foreground.set(RawColor::Unset);
        m.last_foreground.set(None);
    });
    let v = engine.untrack(|| material_foreground_value(engine, att, prop));
    engine.reset_to(att, prop, v)?;
    sync_material(engine, att);
    bump_style_epoch(engine);
    Ok(())
}

fn material_background_value(engine: &Engine, att: ObjectId, _prop: PropIndex) -> Value {
    let theme = effective_material_theme(engine, att);
    Value::Color(inherited_material_color(
        engine,
        att,
        MaterialAttached::BACKGROUND.index,
        theme,
        |m| m.raw_background.get(),
        |t| {
            if t == 1 { rgb(0x1c1b1f) } else { rgb(0xfffbfe) }
        },
        true,
    ))
}

fn reset_material_background(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
) -> Result<(), EngineError> {
    let _ = engine.with::<MaterialAttached, _>(att, |m| {
        m.raw_background.set(RawColor::Unset);
        m.last_background.set(None);
    });
    let v = engine.untrack(|| material_background_value(engine, att, prop));
    engine.reset_to(att, prop, v)?;
    sync_material(engine, att);
    bump_style_epoch(engine);
    Ok(())
}

/// The Material theme and colours an application starts with: what an
/// item has that neither it nor an item it is in sets. Qt reads them from
/// the `QT_QUICK_CONTROLS_MATERIAL_` variables and the `[Material]` group
/// of the file `QT_QUICK_CONTROLS_CONF` names, a variable first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialDefaults {
    theme: Option<i32>,
    primary: RawColor,
    accent: RawColor,
    foreground: RawColor,
    background: RawColor,
}

impl Default for MaterialDefaults {
    fn default() -> Self {
        Self {
            theme: None,
            primary: RawColor::Unset,
            accent: RawColor::Unset,
            foreground: RawColor::Unset,
            background: RawColor::Unset,
        }
    }
}

impl MaterialDefaults {
    /// The defaults of a program started with the variables `var` gives;
    /// `read` reads the configuration file.
    pub fn from_vars(
        var: impl Fn(&str) -> Option<String>,
        read: impl Fn(&str) -> Option<String>,
    ) -> Self {
        let conf = var("QT_QUICK_CONTROLS_CONF").and_then(|path| read(&path));
        let setting = |key: &str| {
            var(&format!(
                "QT_QUICK_CONTROLS_MATERIAL_{}",
                key.to_ascii_uppercase()
            ))
            .or_else(|| {
                conf.as_deref()
                    .and_then(|text| material_ini_value(text, key))
            })
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
        };
        let color = |key: &str| setting(key).map_or(RawColor::Unset, |v| parse_material_color(&v));
        Self {
            theme: setting("Theme").and_then(|v| enum_value("Theme", &v)),
            primary: color("Primary"),
            accent: color("Accent"),
            foreground: color("Foreground"),
            background: color("Background"),
        }
    }

    /// The defaults of this process's environment.
    pub fn from_environment() -> Self {
        Self::from_vars(
            |name| std::env::var(name).ok(),
            |path| std::fs::read_to_string(path).ok(),
        )
    }

    fn color(&self, prop: PropIndex) -> RawColor {
        if prop == MaterialAttached::PRIMARY.index {
            self.primary
        } else if prop == MaterialAttached::ACCENT.index {
            self.accent
        } else if prop == MaterialAttached::FOREGROUND.index {
            self.foreground
        } else if prop == MaterialAttached::BACKGROUND.index {
            self.background
        } else {
            RawColor::Unset
        }
    }
}

#[derive(Default)]
struct MaterialStart(Cell<Option<MaterialDefaults>>);

fn material_defaults(engine: &Engine) -> MaterialDefaults {
    engine
        .extension::<MaterialStart>()
        .0
        .get()
        .unwrap_or_default()
}

/// Gives the application these Material defaults, before its root is
/// built.
pub fn set_material_defaults(engine: &Engine, defaults: MaterialDefaults) {
    engine.extension::<MaterialStart>().0.set(Some(defaults));
    bump_style_epoch(engine);
}

/// A Material colour enum's name (`Green`) or a colour (`#123456`, `red`).
fn parse_material_color(text: &str) -> RawColor {
    match enum_value("Color", text) {
        Some(c) => RawColor::Enum(c),
        None => Color::parse(text).map_or(RawColor::Unset, RawColor::Direct),
    }
}

fn enum_value(enumeration: &str, key: &str) -> Option<i32> {
    material_enums()
        .into_iter()
        .find(|(name, _)| *name == enumeration)?
        .1
        .into_iter()
        .find(|(k, _)| *k == key)
        .and_then(|(_, v)| i32::try_from(v).ok())
}

/// `key` in the `[Material]` group of an INI text.
fn material_ini_value(text: &str, key: &str) -> Option<String> {
    let mut in_group = false;
    for line in text.lines().map(str::trim) {
        if let Some(group) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            in_group = group.trim() == "Material";
        } else if in_group
            && let Some((k, v)) = line.split_once('=')
            && k.trim() == key
        {
            return Some(v.trim().trim_matches('"').to_owned());
        }
    }
    None
}

fn inherited_material_theme(engine: &Engine, att: ObjectId) -> i32 {
    let meta = material_attacher();
    let mut cur = engine.owner(att).and_then(|o| above(engine, o));
    for _ in 0..crate::util::DEPTH {
        let Some(p) = cur.filter(|p| engine.is_alive(*p)) else {
            break;
        };
        let attached = engine.existing_attached_object(p, &meta);
        if attached.is_none() {
            passed_bare(engine, p);
        }
        if let Some(a) = attached
            && author_set(engine, a, MaterialAttached::THEME.index)
        {
            return material_own_theme(engine, a).0;
        }
        cur = above(engine, p);
    }
    theme_of(engine, material_defaults(engine).theme.unwrap_or(0))
}

fn effective_material_theme(engine: &Engine, att: ObjectId) -> i32 {
    if author_set(engine, att, MaterialAttached::THEME.index) {
        material_own_theme(engine, att).0
    } else {
        inherited_material_theme(engine, att)
    }
}

fn resolve_raw_material_color(raw: RawColor, theme: i32, dark_shade200: bool) -> Option<Color> {
    match raw {
        RawColor::Unset => None,
        RawColor::Enum(c) => {
            let shade = if dark_shade200 && theme == 1 { 2 } else { 5 };
            Some(material_color(c, shade))
        }
        RawColor::Direct(c) => Some(c),
    }
}

fn inherited_material_color(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
    theme: i32,
    get_raw: impl Fn(&MaterialAttached) -> RawColor,
    default_for_theme: impl Fn(i32) -> Color,
    dark_shade200: bool,
) -> Color {
    let meta = material_attacher();
    let mut cur = engine.owner(att).and_then(|o| above(engine, o));
    for _ in 0..crate::util::DEPTH {
        let Some(p) = cur.filter(|p| engine.is_alive(*p)) else {
            break;
        };
        let attached = engine.existing_attached_object(p, &meta);
        if attached.is_none() {
            passed_bare(engine, p);
        }
        if let Some(a) = attached {
            let value = engine.read(a, prop);
            if author_set(engine, a, prop) {
                // An ancestor's effect may not have resolved this assignment yet.
                let raw = match value {
                    Value::Int(n) => RawColor::Enum(n),
                    Value::Real(n) => RawColor::Enum(n as i32),
                    _ => engine
                        .with::<MaterialAttached, _>(a, &get_raw)
                        .unwrap_or(RawColor::Unset),
                };
                if let Some(c) = resolve_raw_material_color(raw, theme, dark_shade200) {
                    return c;
                }
            }
        }
        cur = above(engine, p);
    }
    let given = material_defaults(engine).color(prop);
    resolve_raw_material_color(given, theme, dark_shade200)
        .unwrap_or_else(|| default_for_theme(theme))
}

fn parse_assigned_material_color(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
    theme: i32,
    dark_shade200: bool,
    get_state: impl Fn(&MaterialAttached) -> (RawColor, Option<Color>),
    set_state: impl Fn(&MaterialAttached, RawColor, Option<Color>),
) -> Option<Color> {
    let v = engine.read(att, prop);
    if !author_set(engine, att, prop) {
        let _ = engine.with::<MaterialAttached, _>(att, |m| {
            set_state(m, RawColor::Unset, None);
        });
        return None;
    }
    let (prev_raw, prev_derived) = engine
        .with::<MaterialAttached, _>(att, &get_state)
        .unwrap_or((RawColor::Unset, None));
    let raw = match &v {
        Value::Int(n) => RawColor::Enum(*n),
        Value::Real(f) => RawColor::Enum(*f as i32),
        Value::Color(c) => {
            if prev_derived == Some(*c) && matches!(prev_raw, RawColor::Enum(_)) {
                prev_raw
            } else {
                RawColor::Direct(*c)
            }
        }
        other => {
            let c = Color::from_value(other).unwrap_or(Color::TRANSPARENT);
            RawColor::Direct(c)
        }
    };
    let resolved = resolve_raw_material_color(raw, theme, dark_shade200)?;
    let _ = engine.with::<MaterialAttached, _>(att, |m| {
        set_state(m, raw, Some(resolved));
    });
    Some(resolved)
}

fn sync_material(engine: &Engine, att: ObjectId) {
    if let Some(node) = style_epoch(engine) {
        engine.graph().get(node);
    }
    let theme = effective_material_theme(engine, att);
    if !author_set(engine, att, MaterialAttached::THEME.index) {
        write_if_changed(
            engine,
            att,
            MaterialAttached::THEME.index,
            Value::Int(theme),
        );
    } else if material_own_theme(engine, att).1 {
        // The author's `System` reads as the theme it is, and a binding
        // that gave it stays.
        show_system_theme::<MaterialAttached>(
            engine,
            att,
            MaterialAttached::THEME.index,
            theme,
            |a| &a.system_theme,
        );
    }

    let primary = parse_assigned_material_color(
        engine,
        att,
        MaterialAttached::PRIMARY.index,
        theme,
        false,
        |m| (m.raw_primary.get(), m.last_primary.get()),
        |m, r, d| {
            m.raw_primary.set(r);
            m.last_primary.set(d);
        },
    )
    .unwrap_or_else(|| {
        inherited_material_color(
            engine,
            att,
            MaterialAttached::PRIMARY.index,
            theme,
            |m| m.raw_primary.get(),
            |_| rgb(0x3f51b5),
            false,
        )
    });
    write_if_changed(
        engine,
        att,
        MaterialAttached::PRIMARY.index,
        Value::Color(primary),
    );
    write_if_changed(
        engine,
        att,
        MaterialAttached::PRIMARY_COLOR.index,
        Value::Color(primary),
    );
    write_if_changed(
        engine,
        att,
        MaterialAttached::TOOL_BAR_COLOR.index,
        Value::Color(primary),
    );

    let accent = parse_assigned_material_color(
        engine,
        att,
        MaterialAttached::ACCENT.index,
        theme,
        true,
        |m| (m.raw_accent.get(), m.last_accent.get()),
        |m, r, d| {
            m.raw_accent.set(r);
            m.last_accent.set(d);
        },
    )
    .unwrap_or_else(|| {
        inherited_material_color(
            engine,
            att,
            MaterialAttached::ACCENT.index,
            theme,
            |m| m.raw_accent.get(),
            |t| {
                if t == 1 {
                    material_color(1, 2)
                } else {
                    rgb(0xe91e63)
                }
            },
            true,
        )
    });
    write_if_changed(
        engine,
        att,
        MaterialAttached::ACCENT.index,
        Value::Color(accent),
    );
    write_if_changed(
        engine,
        att,
        MaterialAttached::ACCENT_COLOR.index,
        Value::Color(accent),
    );

    let fg = parse_assigned_material_color(
        engine,
        att,
        MaterialAttached::FOREGROUND.index,
        theme,
        false,
        |m| (m.raw_foreground.get(), m.last_foreground.get()),
        |m, r, d| {
            m.raw_foreground.set(r);
            m.last_foreground.set(d);
        },
    )
    .unwrap_or_else(|| {
        inherited_material_color(
            engine,
            att,
            MaterialAttached::FOREGROUND.index,
            theme,
            |m| m.raw_foreground.get(),
            |t| {
                if t == 1 {
                    rgb(0xffffff)
                } else {
                    argb(0xdd000000)
                }
            },
            false,
        )
    });
    write_if_changed(
        engine,
        att,
        MaterialAttached::FOREGROUND.index,
        Value::Color(fg),
    );
    write_if_changed(
        engine,
        att,
        MaterialAttached::PRIMARY_TEXT_COLOR.index,
        Value::Color(fg),
    );

    let bg = parse_assigned_material_color(
        engine,
        att,
        MaterialAttached::BACKGROUND.index,
        theme,
        true,
        |m| (m.raw_background.get(), m.last_background.get()),
        |m, r, d| {
            m.raw_background.set(r);
            m.last_background.set(d);
        },
    )
    .unwrap_or_else(|| {
        inherited_material_color(
            engine,
            att,
            MaterialAttached::BACKGROUND.index,
            theme,
            |m| m.raw_background.get(),
            |t| {
                if t == 1 { rgb(0x1c1b1f) } else { rgb(0xfffbfe) }
            },
            true,
        )
    });
    write_if_changed(
        engine,
        att,
        MaterialAttached::BACKGROUND.index,
        Value::Color(bg),
    );
    write_if_changed(
        engine,
        att,
        MaterialAttached::BACKGROUND_COLOR.index,
        Value::Color(bg),
    );

    let (sec_text, hint_text, divider, dialog) = if theme == 1 {
        (
            argb(0xb2ffffff),
            argb(0x4cffffff),
            argb(0x1effffff),
            rgb(0x424242),
        )
    } else {
        (
            argb(0x89000000),
            argb(0x60000000),
            argb(0x1e000000),
            rgb(0xffffff),
        )
    };
    write_if_changed(
        engine,
        att,
        MaterialAttached::SECONDARY_TEXT_COLOR.index,
        Value::Color(sec_text),
    );
    write_if_changed(
        engine,
        att,
        MaterialAttached::HINT_TEXT_COLOR.index,
        Value::Color(hint_text),
    );
    write_if_changed(
        engine,
        att,
        MaterialAttached::DIVIDER_COLOR.index,
        Value::Color(divider),
    );
    write_if_changed(
        engine,
        att,
        MaterialAttached::FRAME_COLOR.index,
        Value::Color(hint_text),
    );
    write_if_changed(
        engine,
        att,
        MaterialAttached::DIALOG_COLOR.index,
        Value::Color(dialog),
    );
}

// ============================================================================
// Fusion style (`QtQuick.Controls.Fusion`)
// ============================================================================

/// `Fusion` (`QtQuick.Controls.Fusion`): singleton style helper.
#[derive(Debug, LjosObject)]
#[ljos_singleton]
#[ljos(module = "QtQuick.Controls.Fusion", name = "Fusion")]
pub struct Fusion {
    #[ljos(readonly, constant)]
    pub high_contrast: bool,
    #[ljos(readonly, constant)]
    pub light_shade: Color,
    #[ljos(readonly, constant)]
    pub dark_shade: Color,
    #[ljos(readonly, constant)]
    pub top_shadow: Color,
    #[ljos(readonly, constant)]
    pub inner_contrast_line: Color,
}

impl Default for Fusion {
    fn default() -> Self {
        Self {
            high_contrast: false,
            light_shade: argb(0x5affffff),
            dark_shade: argb(0x3c000000),
            top_shadow: argb(0x12000000),
            inner_contrast_line: argb(0x1effffff),
        }
    }
}

/// Fusion's shades of a palette, which its controls draw with. The maths
/// is fitted to what qml6 gives for sampled palettes (fusion-shades.feature),
/// and exact for every one of 1500 random button and highlight colours.
#[ljos_engine::ljos_impl]
impl Fusion {
    #[ljos(invokable)]
    fn highlight(cx: &Cx, palette: Value) -> Color {
        role(cx, &palette, "highlight")
    }

    #[ljos(invokable, name = "highlightedText")]
    fn highlighted_text(cx: &Cx, palette: Value) -> Color {
        role(cx, &palette, "highlightedText")
    }

    #[ljos(invokable)]
    fn outline(cx: &Cx, palette: Value) -> Color {
        role(cx, &palette, "window").darker(140.0)
    }

    #[ljos(invokable, name = "highlightedOutline")]
    fn highlighted_outline(cx: &Cx, palette: Value) -> Color {
        highlighted_outline(role(cx, &palette, "highlight"))
    }

    #[ljos(invokable, name = "tabFrameColor")]
    fn tab_frame_color(cx: &Cx, palette: Value) -> Color {
        let [h, s, v] = button_hsv(role(cx, &palette, "button"));
        Color::WHITE.with_hsv16(h, s, v).lighter(104.0)
    }

    #[ljos(invokable, name = "buttonColor")]
    fn button_color(
        cx: &Cx,
        palette: Value,
        highlighted: Value,
        down: Value,
        hovered: Value,
    ) -> Color {
        let button = role(cx, &palette, "button");
        let (down, hovered) = (down.to_boolean(), hovered.to_boolean());
        if highlighted.to_boolean() {
            let mut c = highlighted_button(button, role(cx, &palette, "highlight"));
            if down {
                c = c.darker(110.0);
            }
            if hovered {
                c = c.lighter(104.0);
            }
            return c;
        }
        let [h, s, mut v] = button_hsv(button);
        if down {
            v = (v * 100.0 / 110.0).trunc();
        }
        if hovered {
            v = (v * 1.04).round().min(65535.0);
        }
        Color::WHITE.with_hsv16(h, s, v)
    }

    #[ljos(invokable, name = "buttonOutline")]
    fn button_outline(cx: &Cx, palette: Value, highlighted: Value, enabled: Value) -> Color {
        let enabled = matches!(enabled, Value::Undefined) || enabled.to_boolean();
        if !enabled {
            role(cx, &palette, "window").darker(122.0)
        } else if highlighted.to_boolean() {
            highlighted_outline(role(cx, &palette, "highlight"))
        } else {
            role(cx, &palette, "window").darker(140.0)
        }
    }

    #[ljos(invokable, name = "gradientStart")]
    fn gradient_start(color: Value) -> Color {
        Color::from_value(&color)
            .unwrap_or(Color::INVALID)
            .lighter(124.0)
    }

    #[ljos(invokable, name = "gradientStop")]
    fn gradient_stop(color: Value) -> Color {
        Color::from_value(&color)
            .unwrap_or(Color::INVALID)
            .lighter(102.0)
    }

    #[ljos(invokable, name = "mergedColors")]
    fn merged_colors(a: Value, b: Value, factor: Value) -> Color {
        let a = Color::from_value(&a).unwrap_or(Color::INVALID);
        let b = Color::from_value(&b).unwrap_or(Color::INVALID);
        let factor = match factor {
            Value::Undefined => 50,
            f => f.to_number() as i32,
        };
        merged(a, b, factor)
    }

    #[ljos(invokable, name = "grooveColor")]
    fn groove_color(cx: &Cx, palette: Value) -> Color {
        let [h, s, v] = button_hsv(role(cx, &palette, "button"));
        let v = (f64::from(to8(v)) * 0.9).trunc() * 257.0;
        Color::WHITE.with_hsv16(h, f64::from(to8(s)) * 257.0, v)
    }
}

/// A colour role of a palette as a script hands it over: a colour group,
/// or a `Palette` object.
fn role(cx: &Cx, palette: &Value, name: &str) -> Color {
    let v = match palette {
        Value::Object(id) => cx.engine.read_by_name(*id, name),
        v => cx.engine.js_member(v, name).unwrap_or(Value::Undefined),
    };
    Color::from_value(&v).unwrap_or(Color::INVALID)
}

/// A 16-bit channel to 8 bits, rounded.
fn to8(x: f64) -> u32 {
    (x as u32 * 255 + 32767) / 65535
}

/// The opaque button colour lightened by more the darker it is, as
/// [`Color::hsv16`] has it.
fn lit_button(button: Color) -> [f64; 3] {
    let [r, g, b, _] = button.to_rgba8().map(i32::from);
    let gray = (r * 11 + g * 16 + b * 5) / 32;
    let by = ((180 - gray) / 6).max(1);
    let opaque = Color::rgba16(button.r, button.g, button.b, 65535);
    opaque.lighter(f64::from(100 + by)).hsv16()
}

/// The hue, saturation and value of a plain Fusion button.
fn button_hsv(button: Color) -> [f64; 3] {
    let [h, s, v] = lit_button(button);
    [
        (h / 100.0).trunc() * 100.0,
        (f64::from(to8(s)) * 0.75).trunc() * 257.0,
        (f64::from(to8(v)) * 257.0 * 100.0 / 104.0).trunc(),
    ]
}

/// A highlighted button: the button, lit as a plain one is, mixed a tenth
/// of the way to the highlighted outline brightened, then darkened.
fn highlighted_button(button: Color, highlight: Color) -> Color {
    let [h, s, v] = lit_button(button);
    let c = Color::WHITE.with_hsv16(
        (h / 100.0).trunc() * 100.0,
        (f64::from(to8(s)) * 0.75).trunc() * 257.0,
        f64::from(to8(v)) * 257.0,
    );
    let [r, g, b, a] = highlighted_outline(highlight).lighter(130.0).to_rgba8();
    let [r, g, b, a] = merged(c, Color::from_rgba8(r, g, b, a), 90).to_rgba8();
    Color::from_rgba8(r, g, b, a).darker(104.0)
}

/// `a` and `b` mixed `factor` hundredths of `a`, in 8-bit channels, with
/// the alpha of `a`. Each part is truncated on its own, as qml6 has it.
fn merged(a: Color, b: Color, factor: i32) -> Color {
    let (a8, b8) = (a.to_rgba8(), b.to_rgba8());
    let mix = |x: u8, y: u8| {
        (i32::from(x) * factor / 100 + i32::from(y) * (100 - factor) / 100).clamp(0, 255) as u8
    };
    Color::from_rgba8(
        mix(a8[0], b8[0]),
        mix(a8[1], b8[1]),
        mix(a8[2], b8[2]),
        a8[3],
    )
}

/// The highlight darkened for an outline; one that would still be lighter
/// than 160 of 255 is instead the HSL colour of that lightness, with the
/// highlight's hue in whole degrees and its 8-bit HSV saturation.
fn highlighted_outline(highlight: Color) -> Color {
    let d = highlight.darker(125.0);
    if to8(d.hsv16()[2]) <= 160 {
        return d;
    }
    let [h, s, _] = highlight.hsv16();
    let h = (h / 100.0).trunc() / 360.0;
    let s = f64::from(to8(s)) / 255.0;
    let l = 160.0 / 255.0;
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let ch = |mut t: f64| {
        t = t.rem_euclid(1.0);
        let x = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        let x = x * 65535.0;
        let floor = x.floor();
        (if x - floor >= 0.5 { floor + 1.0 } else { floor }).clamp(0.0, 65535.0) as u16
    };
    if s == 0.0 {
        let g = ch(0.25);
        return Color::rgba16(g, g, g, highlight.a);
    }
    Color::rgba16(ch(h + 1.0 / 3.0), ch(h), ch(h - 1.0 / 3.0), highlight.a)
}

// ============================================================================
// Universal style (`QtQuick.Controls.Universal`)
// ============================================================================

fn universal_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![
        ("Theme", vec![("Light", 0), ("Dark", 1), ("System", 2)]),
        (
            "Color",
            vec![
                ("Lime", 0),
                ("Green", 1),
                ("Emerald", 2),
                ("Teal", 3),
                ("Cyan", 4),
                ("Cobalt", 5),
                ("Indigo", 6),
                ("Violet", 7),
                ("Pink", 8),
                ("Magenta", 9),
                ("Crimson", 10),
                ("Red", 11),
                ("Orange", 12),
                ("Amber", 13),
                ("Yellow", 14),
                ("Brown", 15),
                ("Olive", 16),
                ("Steel", 17),
                ("Mauve", 18),
                ("Taupe", 19),
            ],
        ),
    ]
}

const UNIVERSAL_COLORS: [u32; 20] = [
    0xa4c400, // 0: Lime
    0x60a917, // 1: Green
    0x008a00, // 2: Emerald
    0x00aba9, // 3: Teal
    0x1ba1e2, // 4: Cyan
    0x3e65ff, // 5: Cobalt
    0x6a00ff, // 6: Indigo
    0xaa00ff, // 7: Violet
    0xf472d0, // 8: Pink
    0xd80073, // 9: Magenta
    0xa20025, // 10: Crimson
    0xe51400, // 11: Red
    0xfa6800, // 12: Orange
    0xf0a30a, // 13: Amber
    0xe3c800, // 14: Yellow
    0x825a2c, // 15: Brown
    0x6d8764, // 16: Olive
    0x647687, // 17: Steel
    0x76608a, // 18: Mauve
    0x87794e, // 19: Taupe
];

fn universal_color(color: i32) -> Color {
    let Ok(idx) = usize::try_from(color) else {
        return Color::TRANSPARENT;
    };
    match UNIVERSAL_COLORS.get(idx) {
        Some(&hex) => rgb(hex),
        None => Color::TRANSPARENT,
    }
}

/// `Universal` (`QtQuick.Controls.Universal`): attaches [`UniversalAttached`]
/// and exposes the Universal `Theme` and `Color` enums.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick.Controls.Universal",
    name = "Universal",
    attached = UniversalAttached,
    enums = universal_enums,
    uncreatable
)]
pub struct Universal {}

/// What `Universal.` attaches to an object.
#[derive(Debug, LjosObject)]
#[ljos(name = "UniversalAttached", enums = universal_enums)]
pub struct UniversalAttached {
    #[ljos(notify, enumeration = "Theme", reset = UNIVERSAL_THEME_RESET)]
    pub theme: i32,
    #[ljos(notify, reset = UNIVERSAL_ACCENT_RESET)]
    pub accent: Value,
    #[ljos(notify, reset = UNIVERSAL_FOREGROUND_RESET)]
    pub foreground: Value,
    #[ljos(notify, reset = UNIVERSAL_BACKGROUND_RESET)]
    pub background: Value,

    #[ljos(readonly, notify)]
    pub alt_high_color: Color,
    #[ljos(readonly, notify)]
    pub alt_low_color: Color,
    #[ljos(readonly, notify)]
    pub alt_medium_color: Color,
    #[ljos(readonly, notify)]
    pub alt_medium_high_color: Color,
    #[ljos(readonly, notify)]
    pub alt_medium_low_color: Color,
    #[ljos(readonly, notify)]
    pub base_high_color: Color,
    #[ljos(readonly, notify)]
    pub base_low_color: Color,
    #[ljos(readonly, notify)]
    pub base_medium_color: Color,
    #[ljos(readonly, notify)]
    pub base_medium_high_color: Color,
    #[ljos(readonly, notify)]
    pub base_medium_low_color: Color,
    #[ljos(readonly, notify)]
    pub chrome_alt_low_color: Color,
    #[ljos(readonly, notify)]
    pub chrome_black_high_color: Color,
    #[ljos(readonly, notify)]
    pub chrome_black_low_color: Color,
    #[ljos(readonly, notify)]
    pub chrome_black_medium_low_color: Color,
    #[ljos(readonly, notify)]
    pub chrome_black_medium_color: Color,
    #[ljos(readonly, notify)]
    pub chrome_disabled_high_color: Color,
    #[ljos(readonly, notify)]
    pub chrome_disabled_low_color: Color,
    #[ljos(readonly, notify)]
    pub chrome_high_color: Color,
    #[ljos(readonly, notify)]
    pub chrome_low_color: Color,
    #[ljos(readonly, notify)]
    pub chrome_medium_color: Color,
    #[ljos(readonly, notify)]
    pub chrome_medium_low_color: Color,
    #[ljos(readonly, notify)]
    pub chrome_white_color: Color,
    #[ljos(readonly, notify)]
    pub list_low_color: Color,
    #[ljos(readonly, notify)]
    pub list_medium_color: Color,

    #[ljos(skip)]
    system_theme: SystemTheme,
    #[ljos(skip)]
    raw_accent: Cell<RawColor>,
    #[ljos(skip)]
    last_accent: Cell<Option<Color>>,
    #[ljos(skip)]
    raw_foreground: Cell<RawColor>,
    #[ljos(skip)]
    last_foreground: Cell<Option<Color>>,
    #[ljos(skip)]
    raw_background: Cell<RawColor>,
    #[ljos(skip)]
    last_background: Cell<Option<Color>>,
}

impl Default for UniversalAttached {
    fn default() -> Self {
        let accent = rgb(0x3e65ff);
        let fg = rgb(0x000000);
        let bg = rgb(0xffffff);
        Self {
            theme: 0,
            accent: Value::Color(accent),
            foreground: Value::Color(fg),
            background: Value::Color(bg),
            alt_high_color: rgb(0xffffff),
            alt_low_color: argb(0x33ffffff),
            alt_medium_color: argb(0x99ffffff),
            alt_medium_high_color: argb(0xccffffff),
            alt_medium_low_color: argb(0x66ffffff),
            base_high_color: rgb(0x000000),
            base_low_color: argb(0x33000000),
            base_medium_color: argb(0x99000000),
            base_medium_high_color: argb(0xcc000000),
            base_medium_low_color: argb(0x66000000),
            chrome_alt_low_color: rgb(0x171717),
            chrome_black_high_color: rgb(0x000000),
            chrome_black_low_color: argb(0x33000000),
            chrome_black_medium_low_color: argb(0x66000000),
            chrome_black_medium_color: argb(0xcc000000),
            chrome_disabled_high_color: rgb(0xcccccc),
            chrome_disabled_low_color: rgb(0x7a7a7a),
            chrome_high_color: rgb(0xcccccc),
            chrome_low_color: rgb(0xf2f2f2),
            chrome_medium_color: rgb(0xe6e6e6),
            chrome_medium_low_color: rgb(0xf2f2f2),
            chrome_white_color: rgb(0xffffff),
            list_low_color: argb(0x19000000),
            list_medium_color: argb(0x33000000),
            system_theme: SystemTheme::default(),
            raw_accent: Cell::new(RawColor::Unset),
            last_accent: Cell::new(None),
            raw_foreground: Cell::new(RawColor::Unset),
            last_foreground: Cell::new(None),
            raw_background: Cell::new(RawColor::Unset),
            last_background: Cell::new(None),
        }
    }
}

#[ljos_engine::ljos_impl]
impl UniversalAttached {
    #[ljos(invokable)]
    pub fn color(&self, color: i32) -> Color {
        universal_color(color)
    }
}

fn universal_attacher() -> MetaRef {
    MetaRef::Static(Universal::static_meta())
}

const UNIVERSAL_THEME_RESET: Reset = Reset::Custom {
    apply: reset_universal_theme,
    value: universal_theme_value,
};
const UNIVERSAL_ACCENT_RESET: Reset = Reset::Custom {
    apply: reset_universal_accent,
    value: universal_accent_value,
};
const UNIVERSAL_FOREGROUND_RESET: Reset = Reset::Custom {
    apply: reset_universal_foreground,
    value: universal_foreground_value,
};
const UNIVERSAL_BACKGROUND_RESET: Reset = Reset::Custom {
    apply: reset_universal_background,
    value: universal_background_value,
};

fn universal_theme_value(engine: &Engine, att: ObjectId, _prop: PropIndex) -> Value {
    Value::Int(inherited_universal_theme(engine, att))
}

fn reset_universal_theme(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
) -> Result<(), EngineError> {
    let _ = engine.with::<UniversalAttached, _>(att, |a| a.system_theme.system.set(false));
    let v = engine.untrack(|| universal_theme_value(engine, att, prop));
    engine.reset_to(att, prop, v)?;
    sync_universal(engine, att);
    bump_style_epoch(engine);
    Ok(())
}

fn universal_accent_value(engine: &Engine, att: ObjectId, _prop: PropIndex) -> Value {
    Value::Color(inherited_universal_color(
        engine,
        att,
        UniversalAttached::ACCENT.index,
        |u| u.raw_accent.get(),
        rgb(0x3e65ff),
    ))
}

fn reset_universal_accent(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
) -> Result<(), EngineError> {
    let _ = engine.with::<UniversalAttached, _>(att, |u| {
        u.raw_accent.set(RawColor::Unset);
        u.last_accent.set(None);
    });
    let v = engine.untrack(|| universal_accent_value(engine, att, prop));
    engine.reset_to(att, prop, v)?;
    sync_universal(engine, att);
    bump_style_epoch(engine);
    Ok(())
}

fn universal_foreground_value(engine: &Engine, att: ObjectId, _prop: PropIndex) -> Value {
    let theme = effective_universal_theme(engine, att);
    let default = if theme == 1 {
        rgb(0xffffff)
    } else {
        rgb(0x000000)
    };
    Value::Color(inherited_universal_color(
        engine,
        att,
        UniversalAttached::FOREGROUND.index,
        |u| u.raw_foreground.get(),
        default,
    ))
}

fn reset_universal_foreground(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
) -> Result<(), EngineError> {
    let _ = engine.with::<UniversalAttached, _>(att, |u| {
        u.raw_foreground.set(RawColor::Unset);
        u.last_foreground.set(None);
    });
    let v = engine.untrack(|| universal_foreground_value(engine, att, prop));
    engine.reset_to(att, prop, v)?;
    sync_universal(engine, att);
    bump_style_epoch(engine);
    Ok(())
}

fn universal_background_value(engine: &Engine, att: ObjectId, _prop: PropIndex) -> Value {
    let theme = effective_universal_theme(engine, att);
    let default = if theme == 1 {
        rgb(0x000000)
    } else {
        rgb(0xffffff)
    };
    Value::Color(inherited_universal_color(
        engine,
        att,
        UniversalAttached::BACKGROUND.index,
        |u| u.raw_background.get(),
        default,
    ))
}

fn reset_universal_background(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
) -> Result<(), EngineError> {
    let _ = engine.with::<UniversalAttached, _>(att, |u| {
        u.raw_background.set(RawColor::Unset);
        u.last_background.set(None);
    });
    let v = engine.untrack(|| universal_background_value(engine, att, prop));
    engine.reset_to(att, prop, v)?;
    sync_universal(engine, att);
    bump_style_epoch(engine);
    Ok(())
}

fn inherited_universal_theme(engine: &Engine, att: ObjectId) -> i32 {
    let meta = universal_attacher();
    let mut cur = engine.owner(att).and_then(|o| above(engine, o));
    for _ in 0..crate::util::DEPTH {
        let Some(p) = cur.filter(|p| engine.is_alive(*p)) else {
            break;
        };
        let attached = engine.existing_attached_object(p, &meta);
        if attached.is_none() {
            passed_bare(engine, p);
        }
        if let Some(a) = attached
            && author_set(engine, a, UniversalAttached::THEME.index)
        {
            return universal_own_theme(engine, a).0;
        }
        cur = above(engine, p);
    }
    0
}

fn effective_universal_theme(engine: &Engine, att: ObjectId) -> i32 {
    if author_set(engine, att, UniversalAttached::THEME.index) {
        universal_own_theme(engine, att).0
    } else {
        inherited_universal_theme(engine, att)
    }
}

fn resolve_raw_universal_color(raw: RawColor) -> Option<Color> {
    match raw {
        RawColor::Unset => None,
        RawColor::Enum(c) => Some(universal_color(c)),
        RawColor::Direct(c) => Some(c),
    }
}

fn inherited_universal_color(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
    get_raw: impl Fn(&UniversalAttached) -> RawColor,
    default: Color,
) -> Color {
    let meta = universal_attacher();
    let mut cur = engine.owner(att).and_then(|o| above(engine, o));
    for _ in 0..crate::util::DEPTH {
        let Some(p) = cur.filter(|p| engine.is_alive(*p)) else {
            break;
        };
        let attached = engine.existing_attached_object(p, &meta);
        if attached.is_none() {
            passed_bare(engine, p);
        }
        if let Some(a) = attached {
            let value = engine.read(a, prop);
            if author_set(engine, a, prop) {
                let raw = match value {
                    Value::Int(n) => RawColor::Enum(n),
                    Value::Real(n) => RawColor::Enum(n as i32),
                    _ => engine
                        .with::<UniversalAttached, _>(a, &get_raw)
                        .unwrap_or(RawColor::Unset),
                };
                if let Some(c) = resolve_raw_universal_color(raw) {
                    return c;
                }
            }
        }
        cur = above(engine, p);
    }
    default
}

fn parse_assigned_universal_color(
    engine: &Engine,
    att: ObjectId,
    prop: PropIndex,
    get_state: impl Fn(&UniversalAttached) -> (RawColor, Option<Color>),
    set_state: impl Fn(&UniversalAttached, RawColor, Option<Color>),
) -> Option<Color> {
    let v = engine.read(att, prop);
    if !author_set(engine, att, prop) {
        let _ = engine.with::<UniversalAttached, _>(att, |u| {
            set_state(u, RawColor::Unset, None);
        });
        return None;
    }
    let (prev_raw, prev_derived) = engine
        .with::<UniversalAttached, _>(att, &get_state)
        .unwrap_or((RawColor::Unset, None));
    let raw = match &v {
        Value::Int(n) => RawColor::Enum(*n),
        Value::Real(f) => RawColor::Enum(*f as i32),
        Value::Color(c) => {
            if prev_derived == Some(*c) && matches!(prev_raw, RawColor::Enum(_)) {
                prev_raw
            } else {
                RawColor::Direct(*c)
            }
        }
        other => {
            let c = Color::from_value(other).unwrap_or(Color::TRANSPARENT);
            RawColor::Direct(c)
        }
    };
    let resolved = resolve_raw_universal_color(raw)?;
    let _ = engine.with::<UniversalAttached, _>(att, |u| {
        set_state(u, raw, Some(resolved));
    });
    Some(resolved)
}

fn sync_universal(engine: &Engine, att: ObjectId) {
    if let Some(node) = style_epoch(engine) {
        engine.graph().get(node);
    }
    let theme = effective_universal_theme(engine, att);
    if !author_set(engine, att, UniversalAttached::THEME.index) {
        write_if_changed(
            engine,
            att,
            UniversalAttached::THEME.index,
            Value::Int(theme),
        );
    } else if universal_own_theme(engine, att).1 {
        // The author's `System` reads as the theme it is, and a binding
        // that gave it stays.
        show_system_theme::<UniversalAttached>(
            engine,
            att,
            UniversalAttached::THEME.index,
            theme,
            |a| &a.system_theme,
        );
    }

    let accent = parse_assigned_universal_color(
        engine,
        att,
        UniversalAttached::ACCENT.index,
        |u| (u.raw_accent.get(), u.last_accent.get()),
        |u, r, d| {
            u.raw_accent.set(r);
            u.last_accent.set(d);
        },
    )
    .unwrap_or_else(|| {
        inherited_universal_color(
            engine,
            att,
            UniversalAttached::ACCENT.index,
            |u| u.raw_accent.get(),
            rgb(0x3e65ff),
        )
    });
    write_if_changed(
        engine,
        att,
        UniversalAttached::ACCENT.index,
        Value::Color(accent),
    );

    let default_fg = if theme == 1 {
        rgb(0xffffff)
    } else {
        rgb(0x000000)
    };
    let fg = parse_assigned_universal_color(
        engine,
        att,
        UniversalAttached::FOREGROUND.index,
        |u| (u.raw_foreground.get(), u.last_foreground.get()),
        |u, r, d| {
            u.raw_foreground.set(r);
            u.last_foreground.set(d);
        },
    )
    .unwrap_or_else(|| {
        inherited_universal_color(
            engine,
            att,
            UniversalAttached::FOREGROUND.index,
            |u| u.raw_foreground.get(),
            default_fg,
        )
    });
    write_if_changed(
        engine,
        att,
        UniversalAttached::FOREGROUND.index,
        Value::Color(fg),
    );

    let default_bg = if theme == 1 {
        rgb(0x000000)
    } else {
        rgb(0xffffff)
    };
    let bg = parse_assigned_universal_color(
        engine,
        att,
        UniversalAttached::BACKGROUND.index,
        |u| (u.raw_background.get(), u.last_background.get()),
        |u, r, d| {
            u.raw_background.set(r);
            u.last_background.set(d);
        },
    )
    .unwrap_or_else(|| {
        inherited_universal_color(
            engine,
            att,
            UniversalAttached::BACKGROUND.index,
            |u| u.raw_background.get(),
            default_bg,
        )
    });
    write_if_changed(
        engine,
        att,
        UniversalAttached::BACKGROUND.index,
        Value::Color(bg),
    );

    for (prop, light, dark) in UNIVERSAL_THEME_COLORS {
        let hex = if theme == 1 { dark } else { light };
        write_if_changed(engine, att, prop, Value::Color(argb(hex)));
    }
}

/// The theme colours of `Universal` as Qt 6.11 reports them (`#aarrggbb`),
/// light then dark.
const UNIVERSAL_THEME_COLORS: [(PropIndex, u32, u32); 24] = [
    (
        UniversalAttached::ALT_HIGH_COLOR.index,
        0xffffffff,
        0xff000000,
    ),
    (
        UniversalAttached::ALT_LOW_COLOR.index,
        0x33ffffff,
        0x33000000,
    ),
    (
        UniversalAttached::ALT_MEDIUM_COLOR.index,
        0x99ffffff,
        0x99000000,
    ),
    (
        UniversalAttached::ALT_MEDIUM_HIGH_COLOR.index,
        0xccffffff,
        0xcc000000,
    ),
    (
        UniversalAttached::ALT_MEDIUM_LOW_COLOR.index,
        0x66ffffff,
        0x66000000,
    ),
    (
        UniversalAttached::BASE_HIGH_COLOR.index,
        0xff000000,
        0xffffffff,
    ),
    (
        UniversalAttached::BASE_LOW_COLOR.index,
        0x33000000,
        0x33ffffff,
    ),
    (
        UniversalAttached::BASE_MEDIUM_COLOR.index,
        0x99000000,
        0x99ffffff,
    ),
    (
        UniversalAttached::BASE_MEDIUM_HIGH_COLOR.index,
        0xcc000000,
        0xccffffff,
    ),
    (
        UniversalAttached::BASE_MEDIUM_LOW_COLOR.index,
        0x66000000,
        0x66ffffff,
    ),
    (
        UniversalAttached::CHROME_ALT_LOW_COLOR.index,
        0xff171717,
        0xfff2f2f2,
    ),
    (
        UniversalAttached::CHROME_BLACK_HIGH_COLOR.index,
        0xff000000,
        0xff000000,
    ),
    (
        UniversalAttached::CHROME_BLACK_LOW_COLOR.index,
        0x33000000,
        0x33000000,
    ),
    (
        UniversalAttached::CHROME_BLACK_MEDIUM_LOW_COLOR.index,
        0x66000000,
        0x66000000,
    ),
    (
        UniversalAttached::CHROME_BLACK_MEDIUM_COLOR.index,
        0xcc000000,
        0xcc000000,
    ),
    (
        UniversalAttached::CHROME_DISABLED_HIGH_COLOR.index,
        0xffcccccc,
        0xff333333,
    ),
    (
        UniversalAttached::CHROME_DISABLED_LOW_COLOR.index,
        0xff7a7a7a,
        0xff858585,
    ),
    (
        UniversalAttached::CHROME_HIGH_COLOR.index,
        0xffcccccc,
        0xff767676,
    ),
    (
        UniversalAttached::CHROME_LOW_COLOR.index,
        0xfff2f2f2,
        0xff171717,
    ),
    (
        UniversalAttached::CHROME_MEDIUM_COLOR.index,
        0xffe6e6e6,
        0xff1f1f1f,
    ),
    (
        UniversalAttached::CHROME_MEDIUM_LOW_COLOR.index,
        0xfff2f2f2,
        0xff2b2b2b,
    ),
    (
        UniversalAttached::CHROME_WHITE_COLOR.index,
        0xffffffff,
        0xffffffff,
    ),
    (
        UniversalAttached::LIST_LOW_COLOR.index,
        0x19000000,
        0x19ffffff,
    ),
    (
        UniversalAttached::LIST_MEDIUM_COLOR.index,
        0x33000000,
        0x33ffffff,
    ),
];

// ============================================================================
// Registration
// ============================================================================

pub(crate) fn register(engine: &Engine) {
    engine.register_type(
        "QtQuick.Controls.Material",
        Version::new(2, 15),
        MetaRef::Static(Material::static_meta()),
    );
    engine.register_singleton::<Fusion>("QtQuick.Controls.Fusion", Version::new(2, 15));
    engine.register_type(
        "QtQuick.Controls.Universal",
        Version::new(2, 15),
        MetaRef::Static(Universal::static_meta()),
    );

    // A new attached object changes what no other one inherits: only
    // what its author gives it does, and the watches below hear that.
    // Bumping here re-ran every other one's sync for each delegate a view
    // or a popup made, which is quadratic in what it makes.
    engine.on_attached_created_of::<MaterialAttached>(|e, _owner, att| {
        for prop in [
            MaterialAttached::THEME.index,
            MaterialAttached::PRIMARY.index,
            MaterialAttached::ACCENT.index,
            MaterialAttached::FOREGROUND.index,
            MaterialAttached::BACKGROUND.index,
        ] {
            let _ = e.watch(att, prop, move |e, _| {
                if matches!(
                    e.provenance(att, prop),
                    Some(Provenance::Assigned | Provenance::Bound)
                ) {
                    given_where_passed(e, att);
                }
            });
        }
        let _ = e.effect_in(att, move |e| {
            sync_material(e, att);
        });
        true
    });
    engine.on_attached_created_of::<UniversalAttached>(|e, _owner, att| {
        for prop in [
            UniversalAttached::THEME.index,
            UniversalAttached::ACCENT.index,
            UniversalAttached::FOREGROUND.index,
            UniversalAttached::BACKGROUND.index,
        ] {
            let _ = e.watch(att, prop, move |e, _| {
                if matches!(
                    e.provenance(att, prop),
                    Some(Provenance::Assigned | Provenance::Bound)
                ) {
                    given_where_passed(e, att);
                }
            });
        }
        let _ = e.effect_in(att, move |e| {
            sync_universal(e, att);
        });
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_material_variable_comes_before_the_file() {
        let conf = "[Controls]\nAccent=Red\n\n[Material]\nTheme=Dark\nAccent=Green\n\
                    Primary=#123456\nForeground=Nonsense\n";
        let vars = |accent: Option<&str>| {
            let accent = accent.map(str::to_owned);
            MaterialDefaults::from_vars(
                move |name| match name {
                    "QT_QUICK_CONTROLS_CONF" => Some("x.conf".to_owned()),
                    "QT_QUICK_CONTROLS_MATERIAL_ACCENT" => accent.clone(),
                    _ => None,
                },
                |_| Some(conf.to_owned()),
            )
        };
        let file = vars(None);
        assert_eq!(file.theme, Some(1));
        assert_eq!(file.accent, RawColor::Enum(9));
        assert_eq!(file.primary, RawColor::Direct(rgb(0x123456)));
        // A value that is no colour leaves the style's own.
        assert_eq!(file.foreground, RawColor::Unset);
        assert_eq!(file.background, RawColor::Unset);
        assert_eq!(vars(Some("Teal")).accent, RawColor::Enum(8));
        // Without a file, nothing is read.
        let none = MaterialDefaults::from_vars(|_| None, |_| Some(conf.to_owned()));
        assert_eq!(none, MaterialDefaults::default());
    }

    #[test]
    fn a_truncated_pack_gives_what_fits() {
        let mut pack = Vec::new();
        pack.extend_from_slice(&2u32.to_le_bytes());
        pack.extend_from_slice(&1u32.to_le_bytes());
        pack.push(b'a');
        pack.extend_from_slice(&2u32.to_le_bytes());
        pack.extend_from_slice(&[7, 8]);
        pack.extend_from_slice(&9u32.to_le_bytes());
        assert_eq!(entries(&pack), vec![("a", &[7u8, 8][..])]);
        assert!(entries(&[]).is_empty());
    }

    #[test]
    fn every_style_only_overrides_basic_controls() {
        let (libraries, mut bad) = StyleLibrary::embedded();
        bad.extend(libraries.values().flat_map(StyleLibrary::undecodable));
        assert!(bad.is_empty(), "{bad:?}");
        let basic = libraries[BASIC].type_names();
        assert_eq!(basic.len(), 61);
        for directory in [MATERIAL, FUSION, UNIVERSAL, MACOS] {
            for name in libraries[directory].type_names() {
                assert!(
                    basic.contains(&name),
                    "{directory}/{name} is not a Basic control"
                );
            }
        }
    }

    #[test]
    fn every_style_control_can_be_created() {
        let (libraries, bad) = StyleLibrary::embedded();
        assert!(bad.is_empty(), "{bad:?}");
        for directory in [MATERIAL, FUSION, UNIVERSAL, MACOS] {
            for name in libraries[directory].type_names() {
                let engine = Engine::new();
                ljos_quick::register(&engine);
                crate::register(&engine);
                let key = format!("{directory}/{name}");
                let root = engine
                    .create_from_url(&key, None, Vec::new())
                    .unwrap_or_else(|error| panic!("{key}: {error}"));
                assert!(engine.is_alive(root), "{key}");
                if ["Button", "CheckBox", "Switch", "Slider", "TextField"].contains(&name.as_str())
                {
                    let mut scene =
                        ljos_quick::QuickScene::new(ljos_render::kurbo::Size::new(400.0, 300.0));
                    scene.set_root(&engine, root).unwrap();
                    for _ in 0..16 {
                        let frame = scene.frame(&engine, ljos_runtime::Time::ZERO);
                        assert_eq!(frame.next_wake, None, "{key}");
                        if !scene.needs_frame() {
                            break;
                        }
                    }
                    assert!(!scene.needs_frame(), "{key} did not settle");
                    assert_eq!(engine.next_timer_deadline(), None, "{key}");
                }
            }
        }
    }

    #[test]
    fn style_urls_are_told_from_application_urls() {
        let (libraries, bad) = StyleLibrary::embedded();
        assert!(bad.is_empty(), "{bad:?}");
        let lib = &libraries[BASIC];
        let url = lib.url("QtQuick/Controls/Basic/Button");
        assert!(is_style_url(&format!("{url}:3:5: ")));
        assert!(!is_style_url("file:///Main.qml:3:5: "));
        assert_eq!(lib.key(&url), "QtQuick/Controls/Basic/Button");
    }
}
