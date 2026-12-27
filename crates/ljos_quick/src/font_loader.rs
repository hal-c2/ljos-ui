//! `FontLoader` (QtQuick) and `Qt.fontFamilies()`.
//!
//! A loaded file's faces go into the text engine's collection, so its
//! family is usable by name in any text from then on. A local file is read
//! on the spot, as Qt does; a remote one is fetched off the Engine thread
//! (`ljos_platform`), and the loader says `Loading` until it arrives.

use std::sync::Arc;

use ljos_engine::{
    Atom, Cx, Engine, EngineError, Font, LjosObject, LogLevel, ObjectId, PropIndex, QtObject, Url,
    Value, ljos_impl,
};
use ljos_platform::{FetchError, Platform, is_remote};

use crate::enums::{EnumTable, loader_status as status};
use crate::item::write_computed;
use crate::text::{font_families, text_engine};

const CATEGORY: &str = "qml";

pub(crate) fn font_loader_enums() -> EnumTable {
    vec![(
        "Status",
        vec![
            ("Null", i64::from(status::NULL)),
            ("Ready", i64::from(status::READY)),
            ("Loading", i64::from(status::LOADING)),
            ("Error", i64::from(status::ERROR)),
        ],
    )]
}

/// `FontLoader` (QtQuick).
///
/// Clearing `source` makes the loader `Null` again; Qt 6.11 says `Loading`
/// then, which nothing documents.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "FontLoader",
    extends = QtObject,
    enums = font_loader_enums
)]
pub struct FontLoader {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, change = source_changed)]
    pub source: Url,
    /// The family of the first face in the file.
    #[ljos(notify, readonly)]
    pub name: Atom,
    /// [`crate::enums::loader_status`].
    #[ljos(notify, readonly, enumeration = "Status")]
    pub status: i32,
    /// The first face: its family at its own weight and slant.
    #[ljos(notify, readonly)]
    pub font: Font,
    /// Bumped by every load, so that an answer to an older one is dropped.
    #[ljos(skip)]
    generation: u64,
}

impl Default for FontLoader {
    fn default() -> Self {
        FontLoader {
            object: QtObject::default(),
            source: Url::default(),
            name: Atom::EMPTY,
            status: status::NULL,
            font: Font::default(),
            generation: 0,
        }
    }
}

#[ljos_impl]
impl FontLoader {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        e.watch(me, FontLoader::SOURCE.index, move |e, _| load(e, me))?;
        let loaded = e.with(me, |f: &FontLoader| f.generation != 0)?;
        if loaded && !e.is_bound(me, FontLoader::SOURCE.index) {
            return Ok(());
        }
        let fonts = || text_engine().borrow().generation();
        let before = fonts();
        load(e, me);
        if fonts() != before {
            crate::text_input::catch_up_beside(e, me)?;
        }
        Ok(())
    }
}

/// A source written in the declaration is loaded there and then, as on Qt:
/// what is declared beside the loader finds the font, also what is complete
/// before the loader is. One that is bound has no value yet.
fn source_changed(cx: &Cx<'_>, source: PropIndex) {
    let (e, me) = (cx.engine, cx.this);
    if !crate::scene::is_completed(e, me) && !e.is_bound(me, source) {
        load(e, me);
    }
}

fn set(e: &Engine, me: ObjectId, p: PropIndex, v: Value) {
    if e.is_alive(me)
        && let Err(err) = write_computed(e, me, p, v)
    {
        e.log(LogLevel::Warning, CATEGORY, format!("{err}"));
    }
}

fn load(e: &Engine, me: ObjectId) {
    let Ok(generation) = e.with_mut(me, |f: &mut FontLoader| {
        f.generation += 1;
        f.generation
    }) else {
        return;
    };
    let source = e.untrack(|| e.read(me, FontLoader::SOURCE.index).to_js_string());
    if source.is_empty() {
        e.batch(|| {
            set(e, me, FontLoader::NAME.index, Value::String(Atom::EMPTY));
            set(
                e,
                me,
                FontLoader::FONT.index,
                Value::Font(Arc::new(Font::default())),
            );
            set(e, me, FontLoader::STATUS.index, Value::Int(status::NULL));
        });
        return;
    }
    let url = e.resolve_url(me, &source);
    let platform = Platform::of(e);
    if let Some(bytes) = platform.resource(&url) {
        loaded(e, me, &url, Ok(bytes.to_vec()));
        return;
    }
    if is_remote(&url) {
        set(e, me, FontLoader::STATUS.index, Value::Int(status::LOADING));
        let asked = url.clone();
        platform.fetch_for(
            Some(me),
            &url,
            move |e, got: Result<Vec<u8>, FetchError>| {
                let current = e
                    .with_mut(me, |f: &mut FontLoader| f.generation == generation)
                    .unwrap_or(false);
                if current {
                    loaded(e, me, &asked, got.map_err(|err| err.to_string()));
                }
            },
        );
        return;
    }
    // A sandboxed run (a test) keeps every file under its root.
    let bytes = match platform.open_file_of(&url) {
        Some(file) => file
            .and_then(|mut file| {
                let mut bytes = Vec::new();
                std::io::Read::read_to_end(&mut file, &mut bytes).map(|_| bytes)
            })
            .map_err(|err| err.to_string()),
        None => Err("not a file".to_owned()),
    };
    loaded(e, me, &url, bytes);
}

/// Registers what was read, or says why there is nothing.
fn loaded(e: &Engine, me: ObjectId, url: &str, bytes: Result<Vec<u8>, String>) {
    // A file that registers has a face: the engine refuses one with none.
    let face = bytes.and_then(|b| {
        let faces = text_engine().borrow_mut().register_font_faces(b);
        Ok(faces.map_err(|err| err.to_string())?.swap_remove(0))
    });
    let face = match face {
        Ok(face) => face,
        Err(reason) => {
            // Qt's line, then why: a packed font that is corrupt and a file
            // that is not there read the same in Qt's words alone.
            e.log(
                LogLevel::Warning,
                CATEGORY,
                format!(
                    "QML FontLoader: Cannot load font: \"{}\": {reason}",
                    ljos_engine::diagnostic_url(url)
                ),
            );
            e.batch(|| {
                set(e, me, FontLoader::NAME.index, Value::String(Atom::EMPTY));
                set(e, me, FontLoader::STATUS.index, Value::Int(status::ERROR));
            });
            return;
        }
    };
    let family = Atom::from(face.family.as_str());
    let font = Font {
        family: family.clone(),
        weight: face.weight.round() as i32,
        italic: face.italic,
        ..Font::default()
    };
    // The set of fonts, then name and font, then status: a handler of
    // `status` sees them all, and what a family resolves to (`FontInfo`)
    // is the face this loaded, not one worked out before it.
    e.batch(|| {
        crate::font_set::fonts_changed();
        set(e, me, FontLoader::NAME.index, Value::String(family));
        set(e, me, FontLoader::FONT.index, Value::Font(Arc::new(font)));
        set(e, me, FontLoader::STATUS.index, Value::Int(status::READY));
    });
    e.request_wake();
}

/// What `Qt.fontFamilies()` asks; one per engine, made when scripts start.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "FontFamilies", uncreatable)]
pub struct FontFamilies {}

#[ljos_impl]
impl FontFamilies {
    #[ljos(invokable, name = "families")]
    fn families(_cx: &Cx) -> Value {
        let names = font_families();
        Value::List(
            names
                .into_iter()
                .map(|n| Value::String(Atom::from(n.as_str())))
                .collect::<Vec<_>>()
                .into(),
        )
    }
}

const INSTALL: &str = r#"(function (helper) {
  Object.defineProperty(Qt, "fontFamilies", {
    value: function () { return Array.from(helper.families()); },
    enumerable: true,
  });
})"#;

pub(crate) fn register(engine: &Engine) {
    engine.on_js_started(|e| {
        let installed = e
            .create_native_incomplete(FontFamilies {}, None)
            .map_err(|err| err.to_string())
            .and_then(|helper| {
                let install = e.eval_js(INSTALL).map_err(|err| err.to_string())?;
                e.call_js(&install, &[Value::Object(helper)]);
                Ok(())
            });
        if let Err(err) = installed {
            e.log(
                LogLevel::Warning,
                crate::scene::SCENE_CATEGORY,
                format!("Qt.fontFamilies is not available: {err}"),
            );
        }
    });
}
