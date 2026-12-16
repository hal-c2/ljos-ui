//! Baked lightmaps: `BakedLightmap` and `Lightmapper`, the file a scene
//! draws its baked light from, and the bake that writes it.
//!
//! As in Qt, an application started with `--bake-lightmaps` (or with
//! `QT_QUICK3D_BAKE_LIGHTMAPS` set to anything but `0`) bakes the first
//! scene a view shows, writes the file its environment's `Lightmapper`
//! names and quits; `--denoise-lightmaps` only denoises the maps the last
//! bake left beside it. Otherwise each model used in baked lighting is
//! drawn from that file: the mesh laid out for its map, and the map.
//!
//! While a bake runs, `LightmapperOutputWindow` shows its stage, how far
//! it is and its messages as they come; its cancel, or closing it, stops
//! the bake, which writes nothing and quits.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ljos::item;
use ljos::item::ljos_3d::fetch::Fetch;
use ljos::item::ljos_3d::lightmap::{self as baking, Loaded};
use ljos::item::ljos_3d::qml::defaults as d;
use ljos::item::ljos_3d::{Lightmapper as Settings, Scene};
use ljos::ljos_engine::LogLevel;
use ljos::prelude::*;

use crate::fetch::EngineFetch;
use crate::{SceneEnvironment, View3D};

/// The category the bake logs under.
const CATEGORY: &str = "qt.quick3d.lightmapper";

/// `BakedLightmap`: names a model's map in the lightmap file.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick3D", name = "BakedLightmap", extends = QtObject)]
pub struct BakedLightmap {
    #[ljos(base)]
    pub object: QtObject,
    /// Off, the model is drawn without its map, and is not baked.
    #[ljos(notify)]
    pub enabled: bool,
    /// The model's map in the file: unique in the scene.
    #[ljos(notify)]
    pub key: String,
    /// Kept, and changes nothing: the file is the `Lightmapper`'s
    /// `source` (docs/quick3d.md).
    // Qt 6.11: `loadPrefix` is deprecated since 6.10 and has no effect;
    // before, it was put before `key` to find a map's file.
    #[ljos(notify)]
    pub load_prefix: String,
}

impl Default for BakedLightmap {
    fn default() -> Self {
        use d::baked_lightmap as b;
        BakedLightmap {
            object: QtObject::default(),
            enabled: b::ENABLED,
            key: b::KEY.to_owned(),
            load_prefix: b::LOAD_PREFIX.to_owned(),
        }
    }
}

/// `Lightmapper`: how a scene's lightmaps are baked, and the file they
/// are written to and read from (`SceneEnvironment.lightmapper`).
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick3D", name = "Lightmapper", extends = QtObject)]
pub struct Lightmapper {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub opacity_threshold: f64,
    #[ljos(notify)]
    pub bias: f64,
    #[ljos(notify)]
    pub adaptive_bias_enabled: bool,
    #[ljos(notify)]
    pub indirect_light_enabled: bool,
    #[ljos(notify)]
    pub samples: i32,
    #[ljos(notify)]
    pub indirect_light_workgroup_size: i32,
    #[ljos(notify)]
    pub bounces: i32,
    #[ljos(notify)]
    pub indirect_light_factor: f64,
    /// A relative `file:` URL is in the working directory, as in Qt.
    #[ljos(notify)]
    pub source: Url,
    #[ljos(notify)]
    pub denoise_sigma: f64,
    #[ljos(notify)]
    pub texels_per_unit: f64,
}

impl Default for Lightmapper {
    fn default() -> Self {
        use d::lightmapper as l;
        Lightmapper {
            object: QtObject::default(),
            opacity_threshold: l::OPACITY_THRESHOLD,
            bias: l::BIAS,
            adaptive_bias_enabled: l::ADAPTIVE_BIAS_ENABLED,
            indirect_light_enabled: l::INDIRECT_LIGHT_ENABLED,
            samples: l::SAMPLES,
            indirect_light_workgroup_size: l::INDIRECT_LIGHT_WORKGROUP_SIZE,
            bounces: l::BOUNCES,
            indirect_light_factor: l::INDIRECT_LIGHT_FACTOR,
            source: Url(Atom::from(l::SOURCE)),
            denoise_sigma: l::DENOISE_SIGMA,
            texels_per_unit: l::TEXELS_PER_UNIT,
        }
    }
}

/// The lightmap file `url` names, as far as it has come.
#[derive(Debug)]
enum File {
    Reading,
    Ready(Arc<Loaded>),
    /// None there, or none to read: models draw without their maps.
    Missing,
}

/// The engine's lightmap files, by URL, and who waits on them.
#[derive(Default)]
struct Files {
    files: RefCell<HashMap<String, File>>,
    /// A model and the view to paint again.
    waiting: RefCell<HashMap<String, Vec<(ObjectId, ObjectId)>>>,
    warned: RefCell<HashSet<String>>,
}

/// The URL of the file `view`'s scene draws its baked light from: its
/// environment's `Lightmapper`'s `source`, `lightmaps.bin` without one.
fn source_of(e: &Engine, view: ObjectId) -> String {
    let env = item::prop(e, view, View3D::ENVIRONMENT);
    let mapper = env.and_then(|env| e.get_if(env, SceneEnvironment::LIGHTMAPPER).flatten());
    mapper
        .and_then(|m| e.get_if(m, Lightmapper::SOURCE))
        .map(|u| u.0.as_str().to_owned())
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| d::lightmapper::SOURCE.to_owned())
}

/// The lightmap file of `view`'s scene, read for the model `model` if it
/// is not yet: `None` until it is, when `view` is painted again. Tracked.
pub(crate) fn loaded(e: &Engine, view: ObjectId, model: ObjectId) -> Option<Arc<Loaded>> {
    // A bake lays out the meshes the scene has now, not the ones the last
    // bake wrote.
    if asked(e) == Asked::Bake {
        return None;
    }
    let url = source_of(e, view);
    crate::arrival::wait(e, view, model);
    let files = e.extension::<Files>();
    let first = {
        let mut known = files.files.borrow_mut();
        match known.get(&url) {
            Some(File::Ready(loaded)) => return Some(loaded.clone()),
            Some(File::Missing) => return None,
            Some(File::Reading) => false,
            None => {
                known.insert(url.clone(), File::Reading);
                true
            }
        }
    };
    {
        let mut waiting = files.waiting.borrow_mut();
        let list = waiting.entry(url.clone()).or_default();
        if !list.contains(&(model, view)) {
            list.push((model, view));
        }
    }
    if first {
        read(e, url);
    }
    None
}

fn read(e: &Engine, url: String) {
    let wanted = url.clone();
    EngineFetch::unowned().fetch(
        e,
        &url,
        Box::new(move |e, got| match got {
            Ok(bytes) => parse(e, wanted, bytes),
            Err(why) if why == crate::fetch::BUSY => refused(e, &wanted),
            // Not baked yet: the scene is drawn without its maps, as Qt's.
            Err(_) => arrived(e, &wanted, None),
        }),
    );
}

/// On the pool, as the maps of a large scene take a while to unpack.
fn parse(e: &Engine, url: String, bytes: Vec<u8>) {
    let answer = std::rc::Rc::new(url);
    let wanted = answer.clone();
    let spawned = ljos::task::spawn_for(
        e,
        format!("lightmaps {answer}"),
        None,
        move || {
            baking::read(&bytes)
                .map(|maps| Loaded::new(&maps))
                .map_err(|err| err.to_string())
        },
        move |e, got| {
            let got = got.unwrap_or_else(|_| Err("reading the file failed".to_owned()));
            let loaded = match got {
                Ok(loaded) => Some(Arc::new(loaded)),
                Err(why) => {
                    if e.extension::<Files>()
                        .warned
                        .borrow_mut()
                        .insert(wanted.to_string())
                    {
                        e.warn(format!("Lightmapper: {wanted}: {why}"));
                    }
                    None
                }
            };
            arrived(e, &wanted, loaded);
        },
    );
    if spawned.is_err() {
        refused(e, &answer);
    }
}

/// The pool had no room to read `url`: said once, and read again once a
/// task has ended and freed a place. Neither the models nor the views
/// are told, as a repaint would only ask again of a pool still full.
fn refused(e: &Engine, url: &str) {
    let files = e.extension::<Files>();
    if files.warned.borrow_mut().insert(format!("{url} busy")) {
        e.warn(format!("Lightmapper: {url}: {}", crate::fetch::BUSY));
    }
    let url = url.to_owned();
    ljos::task::when_room(e, move |e| {
        // Still wanted: the models that waited have not gone.
        if e.extension::<Files>().waiting.borrow().contains_key(&url) {
            read(e, url);
        }
    });
}

fn arrived(e: &Engine, url: &str, loaded: Option<Arc<Loaded>>) {
    let files = e.extension::<Files>();
    files.files.borrow_mut().insert(
        url.to_owned(),
        match loaded {
            Some(loaded) => File::Ready(loaded),
            None => File::Missing,
        },
    );
    told(e, url);
}

/// The models and views waiting on `url` told it has come, or gone.
fn told(e: &Engine, url: &str) {
    let files = e.extension::<Files>();
    let waiting = files.waiting.borrow_mut().remove(url).unwrap_or_default();
    // Told together, as a view reads again only the models it is told of.
    e.batch(|| {
        for (model, view) in waiting {
            if e.is_alive(model) {
                crate::arrival::tell(e, model);
            }
            if e.is_alive(view) {
                item::repaint(e, view);
            }
        }
    });
    if !reading(e) {
        came(e);
    }
}

/// Whether a lightmap file is still being read.
pub(crate) fn reading(e: &Engine) -> bool {
    !e.extension::<Files>().waiting.borrow().is_empty()
}

/// What the application was started to do with its lightmaps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Nothing,
    Bake,
    Denoise,
}

/// The engine's bake: what was asked, and whether it has begun.
#[derive(Default)]
struct Bake {
    asked: Cell<Option<Asked>>,
    begun: Cell<bool>,
    /// The views whose last paint found something still on its way.
    held: RefCell<Vec<ObjectId>>,
    /// The bake's `LightmapperOutputWindow`, once it is open.
    window: Cell<Option<ObjectId>>,
}

/// The window of the bake this application was started for, if it has
/// one.
#[cfg(test)]
pub(crate) fn bake_window(e: &Engine) -> Option<ObjectId> {
    e.extension::<Bake>().window.get()
}

fn asked(e: &Engine) -> Asked {
    let bake = e.extension::<Bake>();
    if let Some(asked) = bake.asked.get() {
        return asked;
    }
    let arguments = e.untrack(|| {
        e.singleton::<Application>()
            .ok()
            .map(|app| e.read(app, Application::ARGUMENTS.index))
    });
    let has = |flag: &str| match &arguments {
        Some(Value::List(list)) => list.iter().any(|a| a.to_js_string().as_str() == flag),
        _ => false,
    };
    let from_env = bakes_by_env(std::env::var("QT_QUICK3D_BAKE_LIGHTMAPS").ok().as_deref());
    let asked = if has("--denoise-lightmaps") {
        Asked::Denoise
    } else if has("--bake-lightmaps") || from_env {
        Asked::Bake
    } else {
        Asked::Nothing
    };
    bake.asked.set(Some(asked));
    asked
}

/// The last of what a bake waits on came: the views it held back paint
/// again, as nothing else may ask them to.
pub(crate) fn came(e: &Engine) {
    let bake = e.extension::<Bake>();
    if bake.begun.get() {
        return;
    }
    let held = std::mem::take(&mut *bake.held.borrow_mut());
    for view in held {
        if e.is_alive(view) {
            item::repaint(e, view);
        }
    }
}

/// Whether `QT_QUICK3D_BAKE_LIGHTMAPS`, set to `value`, asks for a bake:
/// set to anything but 0.
pub(crate) fn bakes_by_env(value: Option<&str>) -> bool {
    value.is_some_and(|v| !v.is_empty() && v.trim().parse::<i64>() != Ok(0))
}

/// After `view` painted `scene`: bakes it, when the application was
/// started to and nothing the scene is made of is still on its way.
pub(crate) fn painted(e: &Engine, view: ObjectId, scene: &Arc<Scene>) {
    let asked = asked(e);
    if asked == Asked::Nothing {
        return;
    }
    let bake = e.extension::<Bake>();
    if bake.begun.get() {
        return;
    }
    // A mesh or a picture still on its way would be baked as missing.
    let settled = !crate::view::unsettled(e, view)
        && !crate::mesh_source::reading(e)
        && !crate::texture::reading(e)
        && !reading(e);
    if !settled {
        let mut held = bake.held.borrow_mut();
        if !held.contains(&view) {
            held.push(view);
        }
        return;
    }
    // What a Loader3D makes is still to come: looked at again the next
    // frame, which runs while anything is being made.
    if ljos::incubating(e) {
        item::repaint(e, view);
        return;
    }
    bake.begun.set(true);
    let settings = scene.environment().lightmapper.clone().unwrap_or_default();
    match asked {
        Asked::Bake => start_bake(e, scene.clone(), settings),
        Asked::Denoise => start_denoise(e, settings),
        Asked::Nothing => {}
    }
}

fn start_bake(e: &Engine, scene: Arc<Scene>, settings: Settings) {
    e.log(LogLevel::Info, CATEGORY, "Baking lightmaps...");
    let live = Arc::new(Live::default());
    let window = open_window(e, &live);
    e.extension::<Bake>().window.set(window);
    let post = Platform::of(e).poster();
    let working = Arc::clone(&live);
    let spawned = ljos::task::spawn_for(
        e,
        "bake lightmaps",
        None,
        move || {
            let mut said = Vec::new();
            let baked = baking::bake(&scene, &working.cancel, &mut |p| {
                if let Some(message) = &p.message {
                    said.push(message.clone());
                }
                working.tell(&post, window, p);
            });
            (
                baked.map(|b| (baking::write(&b.lightmaps), baking::write(&b.raw))),
                said,
            )
        },
        move |e, got| {
            let (baked, said) = match got {
                Ok(got) => got,
                Err(_) => {
                    ended(e, window, baking::Stage::Failed);
                    return finish(e, Err("the bake failed".to_owned()));
                }
            };
            for line in said {
                e.log(LogLevel::Info, CATEGORY, line);
            }
            // A cancel the bake took after its last look still stops it:
            // the window promised that nothing is written.
            let baked = match baked {
                Ok(_) if live.cancel.load(Ordering::Relaxed) => Err(baking::BakeError::Cancelled),
                baked => baked,
            };
            match baked {
                Ok((maps, raw)) => {
                    // From here the files are being written, which a cancel
                    // would leave half done: the window takes no more.
                    writing(e, window);
                    write_both(e, &settings.source, maps, raw, window);
                }
                Err(err) => {
                    let stage = match err {
                        baking::BakeError::Cancelled => baking::Stage::Cancelled,
                        _ => baking::Stage::Failed,
                    };
                    ended(e, window, stage);
                    finish(e, Err(err.to_string()));
                }
            }
        },
    );
    if spawned.is_err() {
        ended(e, window, baking::Stage::Failed);
        finish(e, Err("too much work is waiting".to_owned()));
    }
}

/// A running bake's news for its window, shared with the work on the
/// pool, and the window's cancel.
#[derive(Default)]
pub(crate) struct Live {
    news: Mutex<News>,
    /// Whether a delivery of `news` is in the inbox: one at most, which
    /// takes whatever came before it runs.
    posted: AtomicBool,
    pub(crate) cancel: AtomicBool,
}

#[derive(Default)]
struct News {
    stage: Option<baking::Stage>,
    fraction: f32,
    lines: Vec<String>,
}

impl Live {
    /// On the pool: keeps `p` for the window, and asks the Engine thread
    /// to show it unless it is asked already.
    pub(crate) fn tell(
        self: &Arc<Self>,
        post: &Post,
        window: Option<ObjectId>,
        p: &baking::Progress,
    ) {
        let Some(window) = window else {
            return;
        };
        {
            let mut news = self.news.lock().unwrap_or_else(|e| e.into_inner());
            news.stage = Some(p.stage);
            news.fraction = p.fraction;
            news.lines.extend(p.message.clone());
        }
        if !self.posted.swap(true, Ordering::AcqRel) {
            let live = Arc::clone(self);
            post.send(move |e| live.show(e, window));
        }
    }

    /// On the Engine thread: what came since the last, in the window.
    pub(crate) fn show(&self, e: &Engine, window: ObjectId) {
        self.posted.store(false, Ordering::Release);
        let news = std::mem::take(&mut *self.news.lock().unwrap_or_else(|e| e.into_inner()));
        // News that comes after the end is older than it.
        if !e.is_alive(window) || !e.read_by_name(window, "running").to_boolean() {
            return;
        }
        // Every `tell` names a stage: news without one is a delivery that
        // found what came before it already shown, and changes nothing.
        let Some(stage) = news.stage else {
            return;
        };
        let _ = e.write_by_name(window, "stage", Value::from(stage.label()));
        let _ = e.write_by_name(window, "progress", Value::from(f64::from(news.fraction)));
        if !news.lines.is_empty() {
            let mut log = e.read_by_name(window, "log").to_js_string().to_string();
            for line in news.lines {
                if !log.is_empty() {
                    log.push('\n');
                }
                log.push_str(&line);
            }
            let _ = e.write_by_name(window, "log", Value::from(log.as_str()));
        }
    }
}

/// Opens the bake's window, whose cancel sets `live`'s. A window that
/// cannot be made is said, and the bake runs without it.
pub(crate) fn open_window(e: &Engine, live: &Arc<Live>) -> Option<ObjectId> {
    let made = e
        .qml_type_file("QtQuick3D", "LightmapperOutputWindow")
        .ok_or_else(|| "LightmapperOutputWindow is not registered".to_owned())
        .and_then(|file| {
            e.untrack(|| e.create_from_url(&file, None, Vec::new()))
                .map_err(|why| why.to_string())
        });
    let window = match made {
        Ok(window) => window,
        Err(why) => {
            e.log(
                LogLevel::Warning,
                CATEGORY,
                format!("Lightmapper: the bake's window: {why}"),
            );
            return None;
        }
    };
    let cancel = Arc::clone(live);
    let watched = e
        .property_index(window, "cancelRequested")
        .and_then(|prop| {
            e.watch(window, prop, move |_, v| {
                if v.to_boolean() {
                    cancel.cancel.store(true, Ordering::Relaxed);
                }
            })
        });
    if let Err(why) = watched {
        e.log(
            LogLevel::Warning,
            CATEGORY,
            format!("Lightmapper: the bake's window has no cancel: {why}"),
        );
    }
    Some(window)
}

/// The bake is done and its files are being written: the window's cancel
/// is no longer taken.
fn writing(e: &Engine, window: Option<ObjectId>) {
    if let Some(window) = window.filter(|w| e.is_alive(*w)) {
        let _ = e.write_by_name(window, "running", Value::from(false));
    }
}

/// The bake ended at `stage`: its window says so, and cancels no more.
pub(crate) fn ended(e: &Engine, window: Option<ObjectId>, stage: baking::Stage) {
    let Some(window) = window.filter(|w| e.is_alive(*w)) else {
        return;
    };
    let _ = e.write_by_name(window, "stage", Value::from(stage.label()));
    if stage == baking::Stage::Done {
        let _ = e.write_by_name(window, "progress", Value::from(1.0));
    }
    let _ = e.write_by_name(window, "running", Value::from(false));
}

fn start_denoise(e: &Engine, settings: Settings) {
    e.log(LogLevel::Info, CATEGORY, "Denoising lightmaps...");
    let raw_url = raw_url(&settings.source);
    let source = settings.source.clone();
    let sigma = settings.denoise_sigma;
    let at = raw_url.clone();
    EngineFetch::unowned().fetch(
        e,
        &at,
        Box::new(move |e, got| {
            let bytes = match got {
                Ok(bytes) => bytes,
                Err(why) => return finish(e, Err(format!("{raw_url}: {why}"))),
            };
            let spawned = ljos::task::spawn_for(
                e,
                "denoise lightmaps",
                None,
                move || {
                    baking::read(&bytes)
                        .map(|raw| baking::write(&baking::denoise(&raw, sigma)))
                        .map_err(|err| err.to_string())
                },
                move |e, got| match got {
                    Ok(Ok(maps)) => write(e, &source, maps, finish),
                    Ok(Err(why)) => finish(e, Err(why)),
                    Err(_) => finish(e, Err("the denoise failed".to_owned())),
                },
            );
            if spawned.is_err() {
                finish(e, Err("too much work is waiting".to_owned()));
            }
        }),
    );
}

/// Where the maps before denoising are kept: beside the file.
fn raw_url(source: &str) -> String {
    format!("{source}.raw")
}

fn write_both(
    e: &Engine,
    source: &Arc<str>,
    maps: Vec<u8>,
    raw: Vec<u8>,
    window: Option<ObjectId>,
) {
    let raw_at = raw_url(source);
    // The window says Done once both files are written, Failed otherwise.
    let written = move |e: &Engine, done: Result<(), String>| {
        let stage = match done {
            Ok(()) => baking::Stage::Done,
            Err(_) => baking::Stage::Failed,
        };
        ended(e, window, stage);
        finish(e, done);
    };
    write(e, source, maps, move |e, done| match done {
        Ok(()) => write(e, &raw_at, raw, written),
        Err(why) => written(e, Err(why)),
    });
}

/// Writes `bytes` to `url` where the application may write
/// (`--allow-write`), then calls `then`.
fn write(
    e: &Engine,
    url: &str,
    bytes: Vec<u8>,
    then: impl FnOnce(&Engine, Result<(), String>) + 'static,
) {
    let at = url.to_owned();
    let request = Request::new(Method::Put, url.to_owned()).body(bytes);
    // Called once: by the answer, or here when the request is refused.
    let then = std::rc::Rc::new(Cell::new(Some(then)));
    let answer = std::rc::Rc::clone(&then);
    let answered = move |e: &Engine, reply: Result<Response, FetchError>| {
        let done = match reply {
            Ok(response) if response.ok() => Ok(()),
            Ok(response) => Err(format!("{at}: status {}", response.status)),
            // The error names the file itself.
            Err(err) => Err(err.to_string()),
        };
        if let Some(then) = answer.take() {
            then(e, done);
        }
    };
    if let Err(request) = Platform::of(e).request_file(request, answered) {
        // Only a local file is written: a bake does not upload.
        if let Some(then) = then.take() {
            then(
                e,
                Err(format!("{}: only a file: URL is written", request.url)),
            );
        }
    }
}

fn finish(e: &Engine, done: Result<(), String>) {
    match done {
        Ok(()) => e.log(LogLevel::Info, CATEGORY, "Done"),
        Err(why) => e.warn(format!("Lightmapper: {why}")),
    }
    finish_quit(e);
}

/// The application quits once its lightmaps are done, as Qt's does.
fn finish_quit(e: &Engine) {
    e.request_quit();
}
