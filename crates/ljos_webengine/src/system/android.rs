//! Pages on Android, through the system's WebView: `dev.ljos.LjosWebView`
//! of the template, reached through `ljos_jni`.
//!
//! The WebView is a view of the activity that is never shown on screen:
//! it draws each picture into an image reader, whose pictures come here
//! and become the item's image, so a page is clipped, transformed and
//! stacked as on the desktop. What the WebView says of its page comes as
//! raw callbacks ([`Java_dev_ljos_LjosWebView_nativeEvent`]); the rules
//! that make them the view's events are the parent module's.
//!
//! Every call to the Java side posts to the main thread, where a WebView
//! has to be used, and returns at once.

#![allow(unsafe_code)]

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use ljos_jni::jni::objects::{JByteBuffer, JClass, JString, JValue};
use ljos_jni::jni::{Env, EnvUnowned, jni_sig, jni_str};
use ljos_jni::{JavaError, app_class, with_java};
use ljos_render::{ImageHandle, PixelRect};

use super::{BRIDGE, Loads, console_level, host_function, page_scripts, script_value, wrap_script};
use crate::backend::{Browser, Event, Key, Mouse, MouseKind, Sink, Start};
use crate::host::deliver_script;
use crate::types::Script;

/// One view's page, as the WebView's callbacks find it.
struct Page {
    sink: Sink,
    loads: Mutex<Loads>,
    /// The picture shown last, whose texture the next one reuses.
    shown: Mutex<Option<ImageHandle>>,
}

fn pages() -> MutexGuard<'static, HashMap<i64, Arc<Page>>> {
    static PAGES: OnceLock<Mutex<HashMap<i64, Arc<Page>>>> = OnceLock::new();
    PAGES
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

fn page(handle: i64) -> Option<Arc<Page>> {
    pages().get(&handle).cloned()
}

fn next_handle() -> i64 {
    static NEXT: AtomicI64 = AtomicI64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// What `LjosWebView.call` is asked to do; the Java side's `OP_*`.
mod op {
    pub const NAVIGATE: i32 = 0;
    pub const BACK: i32 = 1;
    pub const FORWARD: i32 = 2;
    pub const RELOAD: i32 = 3;
    pub const STOP: i32 = 4;
    pub const RESIZE: i32 = 5;
    pub const ZOOM: i32 = 6;
    pub const HIDDEN: i32 = 7;
    pub const FOCUS: i32 = 8;
    pub const RUN: i32 = 9;
    pub const SCRIPTS: i32 = 10;
    pub const TOUCH: i32 = 11;
    pub const WHEEL: i32 = 12;
    pub const COMPOSE: i32 = 13;
    pub const COMMIT: i32 = 14;
    pub const REDRAW: i32 = 15;
    pub const CLOSE: i32 = 16;
    pub const AGENT: i32 = 17;
    pub const JAVASCRIPT: i32 = 18;
    pub const BACKGROUND: i32 = 19;
}

/// What `nativeEvent` says happened; the Java side's `EV_*`.
mod ev {
    pub const PAGE_STARTED: i32 = 0;
    pub const PAGE_FINISHED: i32 = 1;
    pub const MAIN_ERROR: i32 = 2;
    pub const HTTP_ERROR: i32 = 3;
    pub const PROGRESS: i32 = 4;
    pub const TITLE: i32 = 5;
    pub const URL: i32 = 6;
    pub const HISTORY: i32 = 7;
    pub const CONSOLE: i32 = 8;
    pub const RENDERER_GONE: i32 = 9;
    pub const CLOSE: i32 = 10;
    pub const MESSAGE: i32 = 11;
}

/// `MotionEvent`'s actions, as a [`Mouse`] becomes a touch.
mod motion {
    pub const DOWN: i32 = 0;
    pub const UP: i32 = 1;
    pub const MOVE: i32 = 2;
    pub const CANCEL: i32 = 3;
    pub const HOVER_MOVE: i32 = 7;
    pub const HOVER_EXIT: i32 = 10;
}

fn class<'local>(
    env: &mut Env<'local>,
    context: &ljos_jni::jni::objects::JObject<'_>,
) -> ljos_jni::jni::errors::Result<JClass<'local>> {
    app_class(env, context, jni_str!("dev.ljos.LjosWebView"))
}

/// Why no page can be shown: the template is not the app's, or the
/// system has no WebView (one being updated, or none installed).
pub(crate) fn unavailable() -> Option<String> {
    let said = with_java(|env, context| {
        let class = class(env, context)?;
        let why = env
            .call_static_method(
                &class,
                jni_str!("unavailable"),
                jni_sig!("(Landroid/content/Context;)Ljava/lang/String;"),
                &[JValue::Object(context)],
            )?
            .l()?;
        if why.is_null() {
            return Ok(None);
        }
        Ok(Some(env.cast_local::<JString>(why)?.try_to_string(env)?))
    });
    match said {
        Ok(why) => why,
        Err(JavaError::NoJava) => {
            Some("this program has no Android activity to show the system's WebView in".to_owned())
        }
        Err(e) => Some(format!("the system's WebView cannot be reached: {e}")),
    }
}

/// Empties the WebView's HTTP cache, which every view of the app shares.
pub(crate) fn clear_http_cache() {
    let cleared = with_java(|env, context| {
        let class = class(env, context)?;
        env.call_static_method(
            &class,
            jni_str!("clearCache"),
            jni_sig!("(Landroid/content/Context;)V"),
            &[JValue::Object(context)],
        )?;
        Ok(())
    });
    if let Err(e) = cleared {
        log::warn!("the WebView's cache was not cleared: {e}");
    }
}

/// A colour as Android's `Color` has it.
fn argb([r, g, b, a]: [u8; 4]) -> u32 {
    u32::from_be_bytes([a, r, g, b])
}

/// What the Java side makes a WebView with.
fn start_json(start: &Start) -> String {
    serde_json::json!({
        "url": start.url,
        "width": start.width,
        "height": start.height,
        "scale": start.scale,
        "zoom": start.zoom,
        "background": argb(start.background),
        "javascript": start.javascript,
        "hidden": start.hidden,
        "userAgent": start.profile.user_agent,
        "scripts": page_scripts(&start.scripts),
        "bridge": BRIDGE,
        "host": host_function(),
    })
    .to_string()
}

/// A WebView for the view `sink` reports to.
pub(crate) fn start(sink: Sink, start: Start) -> Result<Rc<dyn Browser>, String> {
    if let Some(why) = unavailable() {
        return Err(why);
    }
    let handle = next_handle();
    pages().insert(
        handle,
        Arc::new(Page {
            sink,
            loads: Mutex::default(),
            shown: Mutex::default(),
        }),
    );
    let json = start_json(&start);
    let opened = with_java(|env, context| {
        let class = class(env, context)?;
        let json = env.new_string(&json)?;
        env.call_static_method(
            &class,
            jni_str!("open"),
            jni_sig!("(Landroid/content/Context;JLjava/lang/String;)V"),
            &[
                JValue::Object(context),
                JValue::Long(handle),
                JValue::from(&json),
            ],
        )?;
        Ok(())
    });
    match opened {
        Ok(()) => Ok(Rc::new(SystemView {
            handle,
            pressed: AtomicBool::new(false),
        })),
        Err(e) => {
            pages().remove(&handle);
            Err(format!("the system's WebView did not open: {e}"))
        }
    }
}

/// A view's WebView on the Java side, closed when the view lets it go.
struct SystemView {
    handle: i64,
    /// Whether a press is held, so a move is a touch's and not a hover's.
    pressed: AtomicBool,
}

impl SystemView {
    fn call(&self, op: i32, text: &str, a: f64, b: f64, c: f64) {
        let handle = self.handle;
        let called = with_java(|env, context| {
            let class = class(env, context)?;
            let text = env.new_string(text)?;
            env.call_static_method(
                &class,
                jni_str!("call"),
                jni_sig!("(JILjava/lang/String;DDD)V"),
                &[
                    JValue::Long(handle),
                    JValue::Int(op),
                    JValue::from(&text),
                    JValue::Double(a),
                    JValue::Double(b),
                    JValue::Double(c),
                ],
            )?;
            Ok(())
        });
        if let Err(e) = called {
            log::warn!("WebView {handle} was not told {op}: {e}");
        }
    }

    fn page(&self) -> Option<Arc<Page>> {
        page(self.handle)
    }
}

impl Browser for SystemView {
    fn navigate(&self, url: &str) {
        self.call(op::NAVIGATE, url, 0.0, 0.0, 0.0);
    }

    fn go_back(&self) {
        self.call(op::BACK, "", 0.0, 0.0, 0.0);
    }

    fn go_forward(&self) {
        self.call(op::FORWARD, "", 0.0, 0.0, 0.0);
    }

    fn reload(&self) {
        self.call(op::RELOAD, "", 0.0, 0.0, 0.0);
    }

    fn stop(&self) {
        if let Some(page) = self.page() {
            page.loads
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .stopping();
        }
        self.call(op::STOP, "", 0.0, 0.0, 0.0);
    }

    fn resize(&self, width: f64, height: f64, scale: f64) {
        self.call(op::RESIZE, "", width, height, scale);
    }

    fn set_zoom(&self, factor: f64) {
        self.call(op::ZOOM, "", factor, 0.0, 0.0);
    }

    fn set_hidden(&self, hidden: bool) {
        self.call(op::HIDDEN, "", f64::from(u8::from(hidden)), 0.0, 0.0);
    }

    fn set_focus(&self, focus: bool) {
        self.call(op::FOCUS, "", f64::from(u8::from(focus)), 0.0, 0.0);
    }

    // DECISION: Android's WebView asks for pages in the device's
    // languages: it can be told no others.
    fn set_agent(&self, user_agent: &str, _accept_language: &str) {
        self.call(op::AGENT, user_agent, 0.0, 0.0, 0.0);
    }

    fn set_javascript(&self, on: bool) {
        self.call(op::JAVASCRIPT, "", f64::from(u8::from(on)), 0.0, 0.0);
    }

    fn set_background(&self, color: [u8; 4]) {
        self.call(op::BACKGROUND, "", f64::from(argb(color)), 0.0, 0.0);
    }

    // DECISION: Android's WebView has no way to mute a page's sound.
    fn set_muted(&self, _muted: bool) {}

    // DECISION: Android's WebView has no isolated worlds: every script
    // runs in the page's own, whatever `world` it names.
    fn run_script(&self, id: u64, source: &str, _world: i32) {
        // The id goes as a double: ids count up from 1 and stay far below
        // 2^53.
        self.call(op::RUN, &wrap_script(source), id as f64, 0.0, 0.0);
    }

    fn set_scripts(&self, scripts: &[Script]) {
        self.call(op::SCRIPTS, &page_scripts(scripts), 0.0, 0.0, 0.0);
    }

    fn post_message(&self, json: &str) {
        // Id 0: what the page answers comes as a message of its own.
        self.call(op::RUN, &deliver_script(json), 0.0, 0.0, 0.0);
    }

    // A pointer is a finger to a phone's WebView: it scrolls and taps as
    // one does, and hovers where the pointer is a mouse's.
    fn mouse(&self, event: Mouse) {
        let pressed = self.pressed.load(Ordering::Relaxed);
        let action = match event.kind {
            MouseKind::Press => {
                if event.button != 0 {
                    return;
                }
                self.pressed.store(true, Ordering::Relaxed);
                motion::DOWN
            }
            MouseKind::Release => {
                if event.button != 0 || !pressed {
                    return;
                }
                self.pressed.store(false, Ordering::Relaxed);
                motion::UP
            }
            MouseKind::Move if pressed => motion::MOVE,
            MouseKind::Move => motion::HOVER_MOVE,
            MouseKind::Leave if pressed => {
                self.pressed.store(false, Ordering::Relaxed);
                motion::CANCEL
            }
            MouseKind::Leave => motion::HOVER_EXIT,
        };
        self.call(op::TOUCH, "", f64::from(action), event.x, event.y);
    }

    fn wheel(&self, _x: f64, _y: f64, dx: f64, dy: f64, _modifiers: u32) {
        self.call(op::WHEEL, "", dx, dy, 0.0);
    }

    // DECISION: a focused WebView is the window's focused view, so the
    // system gives it keys and the input method itself; a key that comes
    // this way as well would be typed twice.
    fn key(&self, _event: &Key) {}

    fn compose(&self, text: &str, cursor: usize) {
        self.call(op::COMPOSE, text, cursor as f64, 0.0, 0.0);
    }

    fn commit(&self, text: &str) {
        self.call(op::COMMIT, text, 0.0, 0.0, 0.0);
    }

    fn paste(&self, text: &str, _paste: &Key) {
        self.commit(text);
    }

    // DECISION: the system's WebView asks for no permission the view is
    // asked about yet; every request is refused on the Java side.
    fn answer(&self, _id: u64, _allow: bool) {}

    fn forget_permission(&self, _origin: &str, _kind: i32) {}

    fn redraw(&self) {
        self.call(op::REDRAW, "", 0.0, 0.0, 0.0);
    }

    // The system's WebView is inspected from a desktop's Chrome over
    // adb (`chrome://inspect`) in a debuggable app; it serves no URL.
    fn dev_tools_url(&self) -> Option<String> {
        None
    }

    fn close_dev_tools(&self) {}

    fn close(&self) {
        // Taken out first: a callback on its way finds no page.
        let page = pages().remove(&self.handle);
        if let Some(page) = page {
            page.sink.close();
        }
        self.call(op::CLOSE, "", 0.0, 0.0, 0.0);
    }
}

impl Drop for SystemView {
    fn drop(&mut self) {
        if pages().contains_key(&self.handle) {
            self.close();
        }
    }
}

fn text(env: &mut Env<'_>, s: &JString<'_>) -> ljos_jni::jni::errors::Result<String> {
    if s.is_null() {
        Ok(String::new())
    } else {
        s.try_to_string(env)
    }
}

/// What the WebView `handle` said of its page, on the main thread: `kind`
/// is one of [`ev`], and `a`, `b`, `x`, `y` what that kind carries.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ljos_LjosWebView_nativeEvent<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
    kind: i32,
    a: JString<'caller>,
    b: JString<'caller>,
    x: i32,
    y: i32,
) {
    unowned
        .with_env(|env| -> ljos_jni::jni::errors::Result<()> {
            let Some(page) = page(handle) else {
                return Ok(());
            };
            let a = text(env, &a)?;
            let b = text(env, &b)?;
            let loads = || page.loads.lock().unwrap_or_else(PoisonError::into_inner);
            let events = match kind {
                ev::PAGE_STARTED => loads().started(&a),
                ev::PAGE_FINISHED => {
                    let mut events = loads().finished(&a);
                    events.push(Event::Navigation {
                        back: x != 0,
                        forward: y != 0,
                    });
                    events
                }
                ev::MAIN_ERROR => loads().failed(&a, &b, x),
                ev::HTTP_ERROR => {
                    loads().http_failed(x);
                    Vec::new()
                }
                ev::PROGRESS => vec![Event::Progress(f64::from(x.clamp(0, 100)) / 100.0)],
                ev::TITLE => vec![Event::Title(a)],
                ev::URL => vec![Event::Url(a)],
                ev::HISTORY => vec![Event::Navigation {
                    back: x != 0,
                    forward: y != 0,
                }],
                ev::CONSOLE => vec![Event::Console {
                    level: console_level(x),
                    message: a,
                    line: y,
                    source: b,
                }],
                // DECISION: Android says only whether the renderer crashed
                // or the system took it back for memory: a crash is
                // `CrashedTerminationStatus`, a reclaim `KilledTermination
                // Status`, and neither has an exit code.
                ev::RENDERER_GONE => vec![Event::Crashed {
                    status: if x != 0 { 2 } else { 3 },
                    code: 0,
                }],
                ev::CLOSE => vec![Event::CloseRequested],
                ev::MESSAGE => vec![Event::Message(a)],
                _ => Vec::new(),
            };
            for event in events {
                page.sink.send(event);
            }
            Ok(())
        })
        .resolve::<ljos_jni::jni::errors::ThrowRuntimeExAndDefault>()
}

/// What the script `id` gave back, as the JSON `evaluateJavascript` hands
/// over (`null` when there is nothing).
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ljos_LjosWebView_nativeScript<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
    id: i64,
    json: JString<'caller>,
) {
    unowned
        .with_env(|env| -> ljos_jni::jni::errors::Result<()> {
            let Some(page) = page(handle) else {
                return Ok(());
            };
            let json = (!json.is_null())
                .then(|| json.try_to_string(env))
                .transpose()?;
            page.sink.send(Event::ScriptResult {
                id: u64::try_from(id).unwrap_or(0),
                value: script_value(json.as_deref()),
            });
            Ok(())
        })
        .resolve::<ljos_jni::jni::errors::ThrowRuntimeExAndDefault>()
}

/// A picture of the page `handle`: RGBA, premultiplied, `row` bytes from
/// one row to the next, from `LjosWebView`'s reader thread.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ljos_LjosWebView_nativeFrame<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
    width: i32,
    height: i32,
    pixels: JByteBuffer<'caller>,
    row: i32,
) {
    unowned
        .with_env(|env| -> ljos_jni::jni::errors::Result<()> {
            let Some(page) = page(handle) else {
                return Ok(());
            };
            let (Ok(w), Ok(h), Ok(row)) = (
                u32::try_from(width),
                u32::try_from(height),
                usize::try_from(row),
            ) else {
                return Ok(());
            };
            if w == 0 || h == 0 {
                return Ok(());
            }
            let ptr = env.get_direct_buffer_address(&pixels)?;
            let len = env.get_direct_buffer_capacity(&pixels)?;
            let line = w as usize * 4;
            // The last row need not be padded to the stride.
            if row < line || len < row * (h as usize - 1) + line {
                return Ok(());
            }
            // SAFETY: the reader's Image holds the plane until the Java side
            // closes it, after this call returns; the address and capacity
            // are the buffer's.
            let src = unsafe { std::slice::from_raw_parts(ptr, len) };
            let mut data = Vec::with_capacity(line * h as usize);
            for y in 0..h as usize {
                data.extend_from_slice(&src[y * row..y * row + line]);
            }
            let mut shown = page.shown.lock().unwrap_or_else(PoisonError::into_inner);
            let all = [PixelRect {
                x: 0,
                y: 0,
                width: w,
                height: h,
            }];
            // The same size: the picture takes the last one's texture.
            let image = match shown.as_ref() {
                Some(old) if old.width() == w && old.height() == h => {
                    old.successor_with(&all, data).ok()
                }
                _ => ImageHandle::from_premultiplied(w, h, data)
                    .ok()
                    .inspect(|i| i.set_live()),
            };
            let Some(image) = image else {
                return Ok(());
            };
            *shown = Some(image.clone());
            drop(shown);
            page.sink.send(Event::Frame(image));
            Ok(())
        })
        .resolve::<ljos_jni::jni::errors::ThrowRuntimeExAndDefault>()
}
