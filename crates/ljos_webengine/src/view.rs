//! `WebEngineView`: a live web page as an item of the scene.
//!
//! The page is a picture in the item's display list, like a video
//! frame's: the backend draws it off screen, hands each new picture
//! through its [`Sink`](crate::backend::Sink), and the view keeps the
//! newest and repaints. So the page is clipped, transformed, faded and
//! stacked as any item is; no window of its own sits over the scene.
//!
//! A view makes its browser when it is first given a URL, not before: a
//! view that never loads costs nothing. While a load is under way the
//! view holds a promise of the platform, so a host that waits for its
//! answers (a test) waits for the page, and its first picture.

use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ljos_engine::{
    Atom, Color, Cx, Engine, EngineError, LjosObject, LjosType, LogLevel, NodeId, ObjectId, Prop,
    PropIndex, Url, Value, ljos_impl,
};
use ljos_platform::{Platform, Reply};
use ljos_quick::{Item, ItemPaint, TextEngine};
use ljos_render::{DisplayListBuilder, DrawOp, ImageHandle, Rgba, kurbo};

use crate::backend::{self, Browser, Event, LoadStatus, Navigation};
use crate::types::{
    IGNORE_REQUEST, ProfileSpec, WebEngine, WebEngineDesktopMediaRequest, WebEngineLoadingInfo,
    WebEngineNavigationRequest, WebEngineNewWindowRequest, WebEnginePermission, WebEngineProfile,
    WebEngineScriptCollection, WebEngineSettings, permission_state, tell,
};

fn view_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![
        (
            "LoadStatus",
            vec![
                ("LoadStartedStatus", 0),
                ("LoadStoppedStatus", 1),
                ("LoadSucceededStatus", 2),
                ("LoadFailedStatus", 3),
            ],
        ),
        (
            "ErrorDomain",
            vec![
                ("NoErrorDomain", 0),
                ("InternalErrorDomain", 1),
                ("ConnectionErrorDomain", 2),
                ("CertificateErrorDomain", 3),
                ("HttpErrorDomain", 4),
                ("FtpErrorDomain", 5),
                ("DnsErrorDomain", 6),
                ("HttpStatusCodeDomain", 7),
            ],
        ),
        (
            "JavaScriptConsoleMessageLevel",
            vec![
                ("InfoMessageLevel", 0),
                ("WarningMessageLevel", 1),
                ("ErrorMessageLevel", 2),
            ],
        ),
        (
            "RenderProcessTerminationStatus",
            vec![
                ("NormalTerminationStatus", 0),
                ("AbnormalTerminationStatus", 1),
                ("CrashedTerminationStatus", 2),
                ("KilledTerminationStatus", 3),
            ],
        ),
        (
            "NewViewDestination",
            vec![
                ("NewViewInWindow", 0),
                ("NewViewInTab", NEW_VIEW_IN_TAB.into()),
                ("NewViewInDialog", 2),
                ("NewViewInBackgroundTab", 3),
            ],
        ),
        (
            "WebAction",
            vec![
                ("NoWebAction", -1),
                ("Back", 0),
                ("Forward", 1),
                ("Stop", 2),
                ("Reload", 3),
                ("ViewSource", WEB_ACTION_VIEW_SOURCE.into()),
            ],
        ),
    ]
}

/// `WebEngineView.ViewSource`.
const WEB_ACTION_VIEW_SOURCE: i32 = 32;
/// `WebEngineView.NewViewInTab`.
const NEW_VIEW_IN_TAB: i32 = 1;

/// The zoom a page can have, as Chromium allows it.
const ZOOM_MIN: f64 = 0.25;
const ZOOM_MAX: f64 = 5.0;

/// `WebEngineView` (QtWebEngine).
#[derive(LjosObject)]
#[ljos(
    module = "QtWebEngine",
    name = "WebEngineView",
    extends = Item,
    default = "data",
    enums = view_enums
)]
pub struct WebEngineView {
    #[ljos(base)]
    pub item: Item,
    /// The address of the page, and where the view is told to go.
    ///
    /// Check an address that comes from outside the program before giving
    /// it to `url`: one that begins with `javascript:` is a script, and it
    /// runs in the page shown, with all that page may do. As on Qt it is no
    /// navigation, so `navigationRequested` is not asked for it and cannot
    /// refuse it.
    #[ljos(notify, write = Self::take_url, given = Self::url_given)]
    pub url: Url,
    #[ljos(notify, readonly)]
    pub title: String,
    #[ljos(notify, readonly)]
    pub icon: Url,
    #[ljos(notify, readonly)]
    pub loading: bool,
    #[ljos(notify, readonly)]
    pub load_progress: i32,
    #[ljos(notify, readonly)]
    pub can_go_back: bool,
    #[ljos(notify, readonly)]
    pub can_go_forward: bool,
    #[ljos(notify, write = Self::take_zoom)]
    pub zoom_factor: f64,
    /// The profile the view's pages are in. A view that shows a page and is
    /// given another profile loads the page again in that one, with nothing
    /// to go back to.
    #[ljos(notify, object = "WebEngineProfile", write = Self::take_profile)]
    pub profile: Option<ObjectId>,
    #[ljos(group)]
    pub settings: WebEngineSettings,
    #[ljos(readonly, constant, object = "WebEngineScriptCollection")]
    pub user_scripts: Option<ObjectId>,
    #[ljos(notify)]
    pub audio_muted: bool,
    #[ljos(notify, readonly)]
    pub recently_audible: bool,
    #[ljos(notify)]
    pub background_color: Color,
    #[ljos(notify, readonly)]
    pub is_full_screen: bool,
    #[ljos(notify)]
    pub active_focus_on_press: bool,
    #[ljos(notify, object = "WebEngineView", write = Self::take_dev_tools_view)]
    pub dev_tools_view: Option<ObjectId>,
    #[ljos(notify, object = "WebEngineView", write = Self::take_inspected_view)]
    pub inspected_view: Option<ObjectId>,
    #[ljos(skip)]
    run: Run,
}

/// What a view holds besides its properties.
#[derive(Default)]
struct Run {
    browser: Option<Rc<dyn Browser>>,
    /// Where the browser keeps what its pages store.
    kept_in: Option<KeptIn>,
    completed: bool,
    frame: Option<ImageHandle>,
    serial: Option<NodeId>,
    /// The load under way, kept until its first picture after it ended.
    load: Option<Reply>,
    awaiting_frame: bool,
    /// Scripts run and not answered yet: their callbacks and promises.
    scripts: HashMap<u64, (Value, Reply)>,
    next_script: u64,
    /// Why there is no browser, said once.
    refused: bool,
    /// The browser says where it is: the next URL written is that news,
    /// not somewhere to go. The write takes it, so one that a handler or a
    /// binding makes on hearing the news goes there, as at any other time.
    reporting: bool,
    /// The URL the program wrote that has not begun to load: what the
    /// browser said of its address before it heard is no longer the view's.
    heading: Option<String>,
    /// The URLs the view was given to go to, counted, and the last of them
    /// it went to or that was dropped: it goes once what wrote the URL is
    /// done.
    asks: u64,
    ran: u64,
    /// A URL written was dropped, and `url` still says it: it is back at
    /// the page shown once what is running now is done.
    dropped: bool,
    /// A URL is being written, and its handlers may not all have heard: a
    /// `stop()` in one of them does not drop it.
    writing: bool,
    /// Where the browser last said it is: a URL whose request is rejected
    /// leaves the view there.
    at: String,
    /// A load failed while error pages are off: the browser's error page
    /// is neither shown nor titled, until the next load starts.
    blank: bool,
    /// The title the browser last gave, and the one shown when the load
    /// under way started: a load that fails with error pages off leaves
    /// the view titled as before it.
    title: String,
    title_before: String,
    /// The permissions and desktop media requests handed out for the page
    /// shown: those answered go when the next page starts loading, those
    /// still asked when they are answered or the view goes.
    asked: Vec<ObjectId>,
    /// The view the browser's DevTools show in.
    tools_shown: Option<ObjectId>,
}

/// Where a view's pages keep what they store: the profile, its
/// `storageName`, and whether it is off the record.
type KeptIn = (Option<ObjectId>, String, bool);

fn kept_in(e: &Engine, me: ObjectId) -> KeptIn {
    let profile = e.untrack(|| e.get(me, WebEngineView::PROFILE));
    let spec = profile_of(e, me);
    (
        profile.ok().flatten(),
        spec.storage_name,
        spec.off_the_record,
    )
}

impl fmt::Debug for WebEngineView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebEngineView")
            .field("url", &self.url)
            .field("title", &self.title)
            .field("browser", &self.run.browser.is_some())
            .finish_non_exhaustive()
    }
}

impl Default for WebEngineView {
    fn default() -> Self {
        WebEngineView {
            item: Item::default(),
            url: Url::default(),
            title: String::new(),
            icon: Url::default(),
            loading: false,
            load_progress: 0,
            can_go_back: false,
            can_go_forward: false,
            zoom_factor: 1.0,
            profile: None,
            settings: WebEngineSettings::default(),
            user_scripts: None,
            audio_muted: false,
            recently_audible: false,
            background_color: Color::from_rgba8(255, 255, 255, 255),
            is_full_screen: false,
            active_focus_on_press: true,
            dev_tools_view: None,
            inspected_view: None,
            run: Run::default(),
        }
    }
}

impl Drop for WebEngineView {
    fn drop(&mut self) {
        if let Some(b) = self.run.browser.take() {
            b.close();
        }
        keep_frame(&mut self.run, None);
    }
}

impl WebEngineView {
    fn take_url(cx: &Cx, url: Url) -> Option<Url> {
        let resolved = if url.0.as_str().is_empty() {
            url
        } else {
            Url(Atom::from(
                cx.engine.resolve_url(cx.this, url.0.as_str()).as_str(),
            ))
        };
        let (completed, reporting) = cx
            .with_mut(|v: &mut Self| (v.run.completed, std::mem::take(&mut v.run.reporting)))
            .unwrap_or((false, false));
        if completed && !reporting && !resolved.0.as_str().is_empty() {
            let e = cx.engine;
            let me = cx.this;
            let target = resolved.0.as_str().to_owned();
            // A script runs in the page there is, and the address it gives
            // that page is news, with no load to say it was heard.
            // Qt 6.11: `url` is the script until the page has another.
            let heading = (!is_script(&target)).then(|| target.clone());
            let _ = cx.with_mut(|v: &mut Self| v.run.heading = heading);
            // After the write, so the browser reads the new URL.
            go_next(e, me, target);
        }
        Some(resolved)
    }

    /// A URL was written, and whoever listens has heard of it, or hears of
    /// it when the batch it was written in ends. One that a binding gives
    /// is not told here: [`go_next`] waits for its listeners.
    fn url_given(cx: &Cx<'_>, _url: PropIndex) {
        let (e, me) = (cx.engine, cx.this);
        if e.graph().batching() {
            e.after_heard(move |e| url_heard(e, me));
        } else {
            url_heard(e, me);
        }
    }

    fn take_profile(cx: &Cx, profile: Option<ObjectId>) -> Option<Option<ObjectId>> {
        let (e, me) = (cx.engine, cx.this);
        let (completed, old) = cx
            .with(|v: &Self| (v.run.completed, v.profile))
            .unwrap_or((false, None));
        if !completed {
            return Some(profile);
        }
        // DECISION: a view always has a profile, so taking its own away
        // gives it the default one; Qt 6.11 crashes.
        let profile = profile.or_else(|| e.untrack(|| WebEngine::default_profile(e)));
        if profile != old {
            leave_page(e, me);
        }
        Some(profile)
    }

    fn take_dev_tools_view(cx: &Cx, tools: Option<ObjectId>) -> Option<Option<ObjectId>> {
        let (e, page) = (cx.engine, cx.this);
        let old = linked_tools(e, page);
        if LINKING.take() || old == tools {
            return Some(tools);
        }
        // The other side of each link changes with this one, as Qt's
        // does: what reads it next sees both.
        if let Some(old) = old
            && linked_page(e, old) == Some(page)
        {
            link(e, old, WebEngineView::INSPECTED_VIEW, None);
        }
        let mut before = None;
        if let Some(tools) = tools.filter(|t| e.is_alive(*t)) {
            before = linked_page(e, tools).filter(|b| *b != page && e.is_alive(*b));
            if let Some(before) = before
                && linked_tools(e, before) == Some(tools)
            {
                link(e, before, WebEngineView::DEV_TOOLS_VIEW, None);
            }
            link(e, tools, WebEngineView::INSPECTED_VIEW, Some(page));
        }
        // The browsers follow once the write is in.
        e.call_at(e.now(), move |e| {
            retool(e, page);
            before.into_iter().for_each(|b| retool(e, b));
        });
        Some(tools)
    }

    fn take_inspected_view(cx: &Cx, page: Option<ObjectId>) -> Option<Option<ObjectId>> {
        let (e, tools) = (cx.engine, cx.this);
        let old = linked_page(e, tools);
        if LINKING.take() || old == page {
            return Some(page);
        }
        let old = old.filter(|o| e.is_alive(*o));
        if let Some(old) = old
            && linked_tools(e, old) == Some(tools)
        {
            link(e, old, WebEngineView::DEV_TOOLS_VIEW, None);
        }
        if let Some(page) = page.filter(|p| e.is_alive(*p)) {
            let before = linked_tools(e, page).filter(|b| *b != tools && e.is_alive(*b));
            if let Some(before) = before
                && linked_page(e, before) == Some(page)
            {
                link(e, before, WebEngineView::INSPECTED_VIEW, None);
            }
            link(e, page, WebEngineView::DEV_TOOLS_VIEW, Some(tools));
        }
        e.call_at(e.now(), move |e| {
            old.into_iter().for_each(|o| retool(e, o));
            page.into_iter().for_each(|p| retool(e, p));
        });
        Some(page)
    }

    fn take_zoom(cx: &Cx, factor: f64) -> Option<f64> {
        if !(ZOOM_MIN..=ZOOM_MAX).contains(&factor) {
            return None;
        }
        if let Some(b) = browser(cx.engine, cx.this) {
            b.set_zoom(factor);
        }
        Some(factor)
    }
}

#[ljos_impl]
impl WebEngineView {
    #[ljos(signal, name = "loadingChanged")]
    fn loading_changed(load_request: Option<ObjectId>);
    #[ljos(signal, name = "javaScriptConsoleMessage")]
    fn java_script_console_message(level: i32, message: Atom, line_number: i32, source_id: Atom);
    #[ljos(signal, name = "newWindowRequested")]
    fn new_window_requested(request: Option<ObjectId>);
    #[ljos(signal, name = "windowCloseRequested")]
    fn window_close_requested();
    #[ljos(signal, name = "renderProcessTerminated")]
    fn render_process_terminated(termination_status: i32, exit_code: i32);
    #[ljos(signal, name = "navigationRequested")]
    fn navigation_requested(request: Option<ObjectId>);
    #[ljos(signal, name = "permissionRequested")]
    fn permission_requested(permission: Option<ObjectId>);
    #[ljos(signal, name = "desktopMediaRequested")]
    fn desktop_media_requested(request: Option<ObjectId>);
    /// Ljós's own: what the page posted with `ljosHost.postMessage`, a
    /// copy made through JSON (ARCHITECTURE.md §7.9, "Messages").
    #[ljos(signal, name = "messageReceived")]
    fn message_received(message: Value);

    #[ljos(invokable, name = "goBack")]
    fn go_back(cx: &Cx) {
        go_back(cx.engine, cx.this);
    }

    #[ljos(invokable, name = "goForward")]
    fn go_forward(cx: &Cx) {
        go_forward(cx.engine, cx.this);
    }

    #[ljos(invokable)]
    fn reload(cx: &Cx) {
        reload(cx.engine, cx.this);
    }

    #[ljos(invokable)]
    fn stop(cx: &Cx) {
        stop(cx.engine, cx.this);
    }

    /// Shows `html` as a page. Not built: `baseUrl` (ARCHITECTURE.md §7.9);
    /// the page is a `data:` URL, so nothing resolves against it.
    #[ljos(invokable, name = "loadHtml")]
    fn load_html(cx: &Cx, html: Value, base_url: Value) {
        let _ = base_url;
        let html = html.to_js_string().to_string();
        let url = format!("data:text/html;charset=utf-8,{}", percent_encode(&html));
        navigate(cx.engine, cx.this, &url);
    }

    /// Runs `script` in the page: `(script)`, `(script, callback)`,
    /// `(script, worldId)` or `(script, worldId, callback)`. The callback
    /// is given what the script's last expression is, or `undefined`.
    #[ljos(invokable, name = "runJavaScript")]
    fn run_java_script(cx: &Cx, script: Value, a: Value, b: Value) {
        let e = cx.engine;
        let (world, callback) = if e.is_callable(&a) {
            (0, a)
        } else {
            let world = if matches!(a, Value::Undefined | Value::Null) {
                0
            } else {
                a.to_number() as i32
            };
            (world, b)
        };
        let source = script.to_js_string().to_string();
        let Some(browser) = browser(e, cx.this) else {
            return;
        };
        let id = if e.is_callable(&callback) {
            let reply = Platform::of(e).expect_for("runJavaScript", Some(cx.this));
            e.with_mut::<Self, _>(cx.this, |v| {
                v.run.next_script += 1;
                let id = v.run.next_script;
                v.run.scripts.insert(id, (callback, reply));
                id
            })
            .unwrap_or(0)
        } else {
            0
        };
        browser.run_script(id, &source, world);
    }

    /// Ljós's own: posts `message` to the page the view shows now, which
    /// gets a copy made through JSON as the `data` of a `message` event on
    /// its `ljosHost`. A value JSON cannot write (`undefined`, a function)
    /// throws here; a view showing no page yet drops it.
    #[ljos(invokable, name = "postMessage")]
    fn post_message(cx: &Cx, message: Value) -> Result<(), EngineError> {
        let e = cx.engine;
        let stringify = e.eval_js("JSON.stringify")?;
        let Some(Value::String(json)) = e.call_js(&stringify, &[message]) else {
            return Err(EngineError::Invoke(
                "TypeError: postMessage: the message cannot be written as JSON".into(),
            ));
        };
        if let Some(b) = browser(e, cx.this) {
            b.post_message(&json);
        }
        Ok(())
    }

    /// What a person could ask of the page: going back or forward,
    /// stopping, reloading, or viewing its source.
    #[ljos(invokable, name = "triggerWebAction")]
    fn trigger_web_action(cx: &Cx, action: i32) {
        let (e, me) = (cx.engine, cx.this);
        if action == WEB_ACTION_VIEW_SOURCE {
            // The source opens where the application opens new pages: it
            // is asked for a tab showing it, as a person asked.
            let Ok(url) = e.get(me, WebEngineView::URL) else {
                return;
            };
            let source = format!("{VIEW_SOURCE}{}", url.0.as_str());
            new_window(
                e,
                me,
                &source,
                NEW_VIEW_IN_TAB,
                (0.0, 0.0, 0.0, 0.0),
                true,
                false,
            );
            return;
        }
        match action {
            0 => go_back(e, me),
            1 => go_forward(e, me),
            2 => stop(e, me),
            3 => reload(e, me),
            _ => {}
        }
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        view_completed(cx.engine, cx.this)
    }
}

/// Makes the collection of the view's scripts, unless there is one.
fn ensure_scripts(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    if e.get(me, WebEngineView::USER_SCRIPTS)?.is_some() {
        return Ok(());
    }
    let scripts = e.create_native(
        WebEngineScriptCollection {
            view: Some(me),
            ..WebEngineScriptCollection::default()
        },
        Some(me),
    )?;
    e.set_internal(me, WebEngineView::USER_SCRIPTS, Some(scripts))
}

fn view_completed(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    ensure_scripts(e, me)?;
    if e.get(me, WebEngineView::PROFILE)?.is_none() {
        tell(e, me, WebEngineView::PROFILE, WebEngine::default_profile(e));
    }
    let scope = e.object_scope(me).unwrap_or_else(|| e.graph().root());
    let serial = e.graph().property(scope, Value::Int(0)).ok();
    // Read before the view is complete: a binding on `url` not yet
    // evaluated writes it now, and a write to a complete view navigates,
    // so the first page was asked for twice and the first load reported
    // as stopped by the second.
    let url = e.get(me, WebEngineView::URL)?;
    e.with_mut::<WebEngineView, _>(me, |v| {
        v.run.serial = serial;
        v.run.completed = true;
    })?;
    // Size, scale and whether it is seen go to the browser as they change.
    e.effect_in(me, move |e| {
        let w = e.get(me, Item::WIDTH).unwrap_or(0.0);
        let h = e.get(me, Item::HEIGHT).unwrap_or(0.0);
        let scale = ljos_controls::device_pixel_ratio(e, me);
        let seen = shown_tracked(e, me);
        if let Some(b) = e.untrack(|| browser(e, me)) {
            b.resize(w, h, scale);
            b.set_hidden(!seen);
        }
    })?;
    e.watch(me, Item::ACTIVE_FOCUS.index, move |e, v| {
        if let Some(b) = browser(e, me) {
            b.set_focus(v.to_boolean());
        }
    })?;
    e.watch(me, WebEngineView::AUDIO_MUTED.index, move |e, v| {
        if let Some(b) = browser(e, me) {
            b.set_muted(v.to_boolean());
        }
    })?;
    e.watch(me, ERROR_PAGE_ENABLED, move |e, v| {
        if let Some(b) = browser(e, me) {
            b.set_error_pages(v.to_boolean());
        }
    })?;
    e.watch(me, JAVASCRIPT_ENABLED, move |e, v| {
        if let Some(b) = browser(e, me) {
            b.set_javascript(v.to_boolean());
        }
    })?;
    e.watch(me, WebEngineView::BACKGROUND_COLOR.index, move |e, _| {
        if let Some(b) = browser(e, me) {
            let color = e.untrack(|| e.get(me, WebEngineView::BACKGROUND_COLOR));
            b.set_background(color.unwrap_or_default().to_rgba8());
        }
    })?;
    // What the profile calls itself goes to the page shown, too.
    e.effect_in(me, move |e| {
        let Ok(Some(profile)) = e.get(me, WebEngineView::PROFILE) else {
            return;
        };
        let agent = e.get(profile, WebEngineProfile::HTTP_USER_AGENT);
        let language = e.get(profile, WebEngineProfile::HTTP_ACCEPT_LANGUAGE);
        if let (Ok(agent), Ok(language), Some(b)) = (agent, language, e.untrack(|| browser(e, me)))
        {
            b.set_agent(&agent, &language);
        }
    })?;
    if !url.0.as_str().is_empty() {
        // Qt 6.11: a view made with a URL goes there although it is told to
        // stop at once.
        go_next(e, me, url.0.as_str().to_owned());
    }
    Ok(())
}

/// A property of the view's `settings` as the view's own: a group's members
/// follow it.
const fn of_settings(member: PropIndex) -> PropIndex {
    PropIndex(WebEngineView::SETTINGS.index.0 + 1 + member.0)
}

const ERROR_PAGE_ENABLED: PropIndex = of_settings(WebEngineSettings::ERROR_PAGE_ENABLED.index);
const JAVASCRIPT_ENABLED: PropIndex = of_settings(WebEngineSettings::JAVASCRIPT_ENABLED.index);

/// The view goes to `url` once what is running now is done, unless it is
/// told otherwise before.
fn go_next(e: &Engine, me: ObjectId, url: String) {
    let ask = e.with_mut::<WebEngineView, _>(me, |v| {
        v.run.writing = true;
        // What was dropped before is not what the view says now.
        v.run.dropped = false;
        v.run.asks += 1;
        v.run.asks
    });
    let Ok(ask) = ask else { return };
    if e.graph().binding_evaluating() {
        e.after_heard(move |e| url_heard(e, me));
    }
    e.call_at(e.now(), move |e| {
        url_heard(e, me);
        let goes = e.with_mut::<WebEngineView, _>(me, |v| {
            let goes = ask > v.run.ran;
            v.run.ran = v.run.ran.max(ask);
            goes
        });
        if goes.unwrap_or(false) {
            navigate(e, me, &url);
        }
    });
}

/// Whoever listens has heard of the URL written: a `stop()` from here on
/// is meant for it.
fn url_heard(e: &Engine, me: ObjectId) {
    let _ = e.with_mut::<WebEngineView, _>(me, |v| v.run.writing = false);
}

/// A URL written and not gone to yet is dropped: the view is where it was.
/// Whether there was one.
fn drop_written(e: &Engine, me: ObjectId) -> bool {
    let dropped = e.with_mut::<WebEngineView, _>(me, |v| {
        let run = &mut v.run;
        let drops = run.asks > run.ran && !run.writing;
        if drops {
            run.ran = run.asks;
            run.heading = None;
            run.dropped = true;
        }
        drops
    });
    let dropped = dropped.unwrap_or(false);
    if dropped {
        // Qt 6.11: what dropped the URL reads it still, and `url` is the
        // page's again before anything else runs.
        // DECISION: so it is when the view goes back or forward too, where
        // Qt says the dropped URL until the page it goes to is in: a view
        // that then stops would be left saying it.
        e.call_at(e.now(), move |e| return_dropped(e, me));
    }
    dropped
}

/// `url` is where the page is again, had the view dropped the one written.
fn return_dropped(e: &Engine, me: ObjectId) {
    let at = e.with_mut::<WebEngineView, _>(me, |v| {
        std::mem::take(&mut v.run.dropped).then(|| v.run.at.clone())
    });
    // Qt 6.11: a view that has shown no page keeps the URL it was given.
    if let Ok(Some(at)) = at
        && !at.is_empty()
    {
        arrived_at(e, me, &at);
    }
}

/// The view's page is left as the view is given another profile, and loaded
/// again in that one once what is running now is done, unless the view is
/// told otherwise before.
// Qt 6.11: `title` is empty and there is nowhere to go back to at once,
// `url` and `loading` say what they said, and nobody hears how a load
// under way ended. A page still on its way is the one loaded.
fn leave_page(e: &Engine, me: ObjectId) {
    let Some(page) = let_go(e, me) else { return };
    let ask = e.with_mut::<WebEngineView, _>(me, |v| {
        // A URL written before is gone to in the new profile as it is.
        (v.run.asks == v.run.ran).then(|| {
            v.run.asks += 1;
            v.run.asks
        })
    });
    let Ok(Some(ask)) = ask else { return };
    e.call_at(e.now(), move |e| {
        let goes = e.with_mut::<WebEngineView, _>(me, |v| {
            // Not with a URL written since.
            let goes = ask > v.run.ran && ask == v.run.asks;
            v.run.ran = v.run.ran.max(ask);
            goes
        });
        // Nor with a page shown in the new profile since.
        if !goes.unwrap_or(false) || browser_for_load(e, me).is_some() {
            return;
        }
        let url = e.untrack(|| e.get(me, WebEngineView::URL));
        let url = url.map(|u| u.0.as_str().to_owned()).unwrap_or_default();
        // A script ran in the page that went; it is no page to load.
        let url = if is_script(&url) { page } else { url };
        if url.is_empty() {
            not_loading(e, me);
        } else {
            navigate(e, me, &url);
        }
    });
}

/// The view's browser goes, with all that is the page's: the picture, the
/// title, the history, what it asked and what it was asked. Where the page
/// was; `None` when there was no browser.
fn let_go(e: &Engine, me: ObjectId) -> Option<String> {
    return_dropped(e, me);
    let gone = e.with_mut::<WebEngineView, _>(me, |v| {
        let run = &mut v.run;
        let browser = run.browser.take()?;
        run.kept_in = None;
        run.awaiting_frame = false;
        run.blank = false;
        run.title.clear();
        run.title_before.clear();
        run.tools_shown = None;
        keep_frame(run, None);
        Some((
            browser,
            std::mem::take(&mut run.at),
            (run.load.take(), std::mem::take(&mut run.scripts)),
            run.asked.clone(),
            run.serial,
        ))
    });
    let (browser, at, unanswered, asked, serial) = gone.ok().flatten()?;
    browser.close();
    // A closed browser answers no more scripts: what was asked of it is let
    // go, so nothing waits on it for ever. Its callbacks are not called; the
    // page they asked of is gone.
    drop(unanswered);
    for o in asked {
        gone_unanswered(e, o);
    }
    bump(e, serial);
    let _ = e.set_internal(me, WebEngineView::TITLE, String::new());
    let _ = e.set_internal(me, WebEngineView::CAN_GO_BACK, false);
    let _ = e.set_internal(me, WebEngineView::CAN_GO_FORWARD, false);
    Some(at)
}

/// The view is loading nothing any more, with no browser to say so.
fn not_loading(e: &Engine, me: ObjectId) {
    if e.untrack(|| e.get(me, WebEngineView::LOADING))
        .unwrap_or(false)
    {
        let _ = e.set_internal(me, WebEngineView::LOAD_PROGRESS, 100);
        let _ = e.set_internal(me, WebEngineView::LOADING, false);
    }
}

fn go_back(e: &Engine, me: ObjectId) {
    // Qt 6.11: with nowhere to go back to, a URL written just before is
    // still gone to.
    if e.untrack(|| e.get(me, WebEngineView::CAN_GO_BACK))
        .unwrap_or(false)
    {
        drop_written(e, me);
    }
    if let Some(b) = browser(e, me) {
        b.go_back();
    }
}

fn go_forward(e: &Engine, me: ObjectId) {
    if e.untrack(|| e.get(me, WebEngineView::CAN_GO_FORWARD))
        .unwrap_or(false)
    {
        drop_written(e, me);
    }
    if let Some(b) = browser(e, me) {
        b.go_forward();
    }
}

fn stop(e: &Engine, me: ObjectId) {
    drop_written(e, me);
    match browser(e, me) {
        Some(b) => b.stop(),
        // The page went with the profile the view had, and the one it was
        // loading does not come again.
        None => not_loading(e, me),
    }
}

fn reload(e: &Engine, me: ObjectId) {
    let dropped = drop_written(e, me);
    let Ok((starts, shown, waits)) = e.with::<WebEngineView, _>(me, |v| {
        let run = &v.run;
        (
            run.browser.is_none(),
            !run.at.is_empty(),
            !run.completed || run.asks > run.ran || run.refused,
        )
    }) else {
        return;
    };
    let reloads = !starts && (shown || !dropped);
    match browser_for_load(e, me).filter(|_| reloads) {
        Some(b) => b.reload(),
        _ if waits => {}
        // Qt 6.11: a view that has shown no page, its first one rejected
        // say, asks for the URL it was given.
        _ => {
            let url = e.untrack(|| e.get(me, WebEngineView::URL));
            if let Ok(url) = url
                && !url.0.as_str().is_empty()
            {
                navigate_as(e, me, url.0.as_str(), RELOAD_NAVIGATION);
            }
        }
    }
}

fn browser(e: &Engine, me: ObjectId) -> Option<Rc<dyn Browser>> {
    e.with::<WebEngineView, _>(me, |v| v.run.browser.clone())
        .ok()
        .flatten()
}

/// The view's browser, about to load a page: it is told what the profile
/// calls itself now, which may have changed as this is asked. `None` when
/// there is none, or when it kept what its pages store elsewhere than the
/// profile does now: that one goes.
// DECISION: the view's history goes with it; Qt 6.11 keeps it, and crashes
// when a profile in use goes on or off the record.
fn browser_for_load(e: &Engine, me: ObjectId) -> Option<Rc<dyn Browser>> {
    let b = browser(e, me)?;
    let now = kept_in(e, me);
    let elsewhere =
        e.with::<WebEngineView, _>(me, |v| v.run.kept_in.as_ref().is_some_and(|k| *k != now));
    if elsewhere.unwrap_or(false) {
        let_go(e, me);
        return None;
    }
    let profile = profile_of(e, me);
    b.set_agent(&profile.user_agent, &profile.accept_language);
    Some(b)
}

fn profile_of(e: &Engine, me: ObjectId) -> ProfileSpec {
    e.untrack(|| e.get(me, WebEngineView::PROFILE))
        .ok()
        .flatten()
        .map(|p| WebEngineProfile::spec(e, p))
        .unwrap_or_default()
}

const VIEW_SOURCE: &str = "view-source:";

/// What the DevTools front end calls itself, before the page it inspects.
const DEV_TOOLS_TITLE: &str = "DevTools - ";

/// The file a `file:` URL names, as the browser must be told it: an
/// application whose files live under a root of their own (a test's
/// sandbox) names them from that root, the browser from the machine's.
fn to_browser_url(e: &Engine, url: &str) -> String {
    // A page's source names the page as the page does.
    if let Some(inner) = url.strip_prefix(VIEW_SOURCE) {
        return format!("{VIEW_SOURCE}{}", to_browser_url(e, inner));
    }
    let env = Platform::of(e).env();
    let Some(rest) = url.strip_prefix("file://") else {
        return url.to_owned();
    };
    let cut = rest.find(['?', '#']).unwrap_or(rest.len());
    let (path, tail) = rest.split_at(cut);
    match env.real(std::path::Path::new(path)) {
        Ok(real) if real.as_os_str() != path => format!("file://{}{tail}", real.display()),
        _ => url.to_owned(),
    }
}

/// The URL the browser names, as the application names it.
fn from_browser_url(e: &Engine, url: &str) -> String {
    if let Some(inner) = url.strip_prefix(VIEW_SOURCE) {
        return format!("{VIEW_SOURCE}{}", from_browser_url(e, inner));
    }
    let env = Platform::of(e).env();
    if let Some(rest) = url.strip_prefix("file://")
        && let Ok(root) = env.real(std::path::Path::new("/"))
        && root.as_os_str() != "/"
        && let Some(inside) = rest.strip_prefix(&*root.to_string_lossy())
        && inside.starts_with('/')
    {
        return format!("file://{inside}");
    }
    url.to_owned()
}

/// Goes to `url`, making the browser if there is none yet, unless the
/// view's handler rejects going there.
fn navigate(e: &Engine, me: ObjectId, url: &str) {
    navigate_as(e, me, url, TYPED_NAVIGATION);
}

/// [`navigate`], as the `kind` of navigation the handler is asked about.
fn navigate_as(e: &Engine, me: ObjectId, url: &str, kind: i32) {
    if !e.is_alive(me) {
        return;
    }
    return_dropped(e, me);
    // Qt 6.11: nobody is asked about a script, and it is no load; a view
    // with no page yet runs it in an empty one, which has no address.
    if is_script(url) {
        if let Some(b) = browser(e, me) {
            b.navigate(url);
        } else if begin(e, me, url, url) {
            arrived_at(e, me, "");
        }
        return;
    }
    let target = to_browser_url(e, url);
    // Qt 6.11: nobody is asked about an address within the page shown.
    if let Some(b) = browser(e, me).filter(|b| b.within(&target)) {
        // There is no load to wait for: what the browser says of its
        // address from here on is the view's, however it writes it.
        let _ = e.with_mut::<WebEngineView, _>(me, |v| v.run.heading.take_if(|h| h == url));
        b.navigate(&target);
        return;
    }
    let nav = Navigation {
        url: url.to_owned(),
        kind,
        main_frame: true,
        form_data: false,
    };
    if !asked_to_go(e, me, nav) {
        stay(e, me, url);
        return;
    }
    if let Some(b) = browser_for_load(e, me) {
        b.navigate(&target);
        return;
    }
    begin(e, me, url, &target);
}

/// Makes the view's browser, which begins with `target`: `url` as the
/// browser names it. Whether it was made; if not, the load of `url` failed,
/// unless it is a script, which is no load.
fn begin(e: &Engine, me: ObjectId, url: &str, target: &str) -> bool {
    let start = start_of(e, me, target);
    let kept = kept_in(e, me);
    match backend::start(e, me, start) {
        Ok(b) => {
            // Its view may have had the focus before it had a page.
            if e.untrack(|| e.get(me, Item::ACTIVE_FOCUS)).unwrap_or(false) {
                b.set_focus(true);
            }
            let _ = e.with_mut::<WebEngineView, _>(me, |v| {
                v.run.browser = Some(b);
                v.run.kept_in = Some(kept);
            });
            // A view given its DevTools view before it had a page.
            retool(e, me);
            true
        }
        Err(why) => {
            say_refused(e, me, url, &why);
            if !is_script(url) {
                fail(e, me, url);
            }
            false
        }
    }
}

/// What a browser made for `view` by someone else (a page opening a new
/// window, another view's DevTools) starts with; `None` when `view` is
/// no view that can show it.
#[cfg_attr(not(web_cef), allow(dead_code))]
pub(crate) fn start_for(e: &Engine, view: ObjectId) -> Option<backend::Start> {
    e.with::<WebEngineView, _>(view, |_| ()).ok()?;
    Some(start_of(e, view, ""))
}

/// `view` shows `browser` from now on, in place of what it showed.
#[cfg_attr(not(web_cef), allow(dead_code))]
pub(crate) fn show_in(e: &Engine, view: ObjectId, browser: Rc<dyn Browser>) {
    if let_go(e, view).is_some() {
        not_loading(e, view);
    }
    let kept = kept_in(e, view);
    let _ = e.with_mut::<WebEngineView, _>(view, |v| {
        v.run.browser = Some(browser);
        v.run.kept_in = Some(kept);
    });
    retool(e, view);
}

fn dev_tools_view(e: &Engine, page: ObjectId) -> Option<ObjectId> {
    e.get(page, WebEngineView::DEV_TOOLS_VIEW).ok().flatten()
}

fn inspected_view(e: &Engine, tools: ObjectId) -> Option<ObjectId> {
    e.get(tools, WebEngineView::INSPECTED_VIEW).ok().flatten()
}

/// The DevTools view `page` is linked to now. Unlike [`dev_tools_view`] it
/// runs no binding, which might be the one that is making a link.
fn linked_tools(e: &Engine, page: ObjectId) -> Option<ObjectId> {
    e.with(page, |v: &WebEngineView| v.dev_tools_view)
        .ok()
        .flatten()
}

/// The page whose DevTools `tools` is linked to now, as [`linked_tools`].
fn linked_page(e: &Engine, tools: ObjectId) -> Option<ObjectId> {
    e.with(tools, |v: &WebEngineView| v.inspected_view)
        .ok()
        .flatten()
}

thread_local! {
    /// The next write of a side of a link between a view and its DevTools
    /// view is the link's own, not a new link. The setter takes it back, so
    /// that what a binding gives within that write is a link to make.
    static LINKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Writes the other side of a link.
fn link(e: &Engine, view: ObjectId, side: Prop<Option<ObjectId>>, to: Option<ObjectId>) {
    LINKING.set(true);
    tell(e, view, side, to);
    // A write that was refused reached no setter.
    LINKING.set(false);
}

/// `page`'s DevTools show in its `devToolsView`, and only there: the
/// front end that showed them before no longer reaches the page, but it
/// stays in its view, as Qt's does.
fn retool(e: &Engine, page: ObjectId) {
    if !e.is_alive(page) {
        return;
    }
    let want = dev_tools_view(e, page).filter(|t| *t != page && e.is_alive(*t));
    let Some((Some(b), shown)) = e
        .with::<WebEngineView, _>(page, |v| (v.run.browser.clone(), v.run.tools_shown))
        .ok()
    else {
        return;
    };
    if shown == want {
        return;
    }
    if shown.is_some() {
        b.close_dev_tools();
    }
    // Shown only once there is a front end to show: one that could not
    // start is tried again the next time the views are linked.
    let shown = want.and_then(|tools| match b.dev_tools_url() {
        Some(url) => {
            // The front end is a page like any other, loaded as one.
            tell(e, tools, WebEngineView::URL, Url(Atom::from(url.as_str())));
            url_heard(e, tools);
            Some(tools)
        }
        None => {
            e.log(
                LogLevel::Warning,
                crate::CATEGORY,
                "WebEngineView cannot show its page's DevTools: they did not start".to_owned(),
            );
            None
        }
    });
    let _ = e.with_mut::<WebEngineView, _>(page, |v| v.run.tools_shown = shown);
}

/// The page of `me` asks for a new window, and waits to hear where it
/// opens: the view the handler of `newWindowRequested` opens it in there
/// and then is given the window itself. One opened later is given its
/// address only. The browser asks with its own URL.
#[cfg_attr(not(web_cef), allow(dead_code))]
pub(crate) fn ask_new_window(
    e: &Engine,
    me: ObjectId,
    url: &str,
    destination: i32,
    geometry: (f64, f64, f64, f64),
    user_initiated: bool,
) -> Option<ObjectId> {
    if !e.is_alive(me) {
        return None;
    }
    let url = from_browser_url(e, url);
    new_window(e, me, &url, destination, geometry, user_initiated, true)
}

/// Whether `me` is on its way out: it, or what owns it, was destroyed,
/// now or for the end of the turn, or is the delegate of a row that left
/// its view's model and goes with the next layout, as a tab a ListView
/// shows does when its row goes. A tab that is still animating out is
/// there until it is out.
#[cfg_attr(not(web_cef), allow(dead_code))]
pub(crate) fn going(e: &Engine, me: ObjectId) -> bool {
    if e.is_going(me) {
        return true;
    }
    let mut at = Some(me);
    while let Some(o) = at {
        if ljos_quick::view_delegate_leaving(e, o) {
            return true;
        }
        at = e.owner(o);
    }
    false
}

/// `view` goes to the address a page asked a window for, as a view the
/// window is opened in later does. The browser names it with its own URL.
#[cfg_attr(not(web_cef), allow(dead_code))]
pub(crate) fn open_address(e: &Engine, view: ObjectId, url: &str) {
    open_request(e, view, &from_browser_url(e, url));
}

/// `WebEngineNavigationRequest.TypedNavigation`: a URL given to the view.
const TYPED_NAVIGATION: i32 = 1;

/// `WebEngineNavigationRequest.ReloadNavigation`.
pub(crate) const RELOAD_NAVIGATION: i32 = 4;

/// Whether the page of `me` may go where `nav` says, as the handler of
/// `navigationRequested` answers there and then; a request nobody
/// rejects is accepted. The browser asks with its own URL.
#[cfg_attr(not(web_cef), allow(dead_code))]
pub(crate) fn ask_navigation(e: &Engine, me: ObjectId, mut nav: Navigation) -> bool {
    if !e.is_alive(me) {
        return true;
    }
    nav.url = from_browser_url(e, &nav.url);
    asked_to_go(e, me, nav)
}

fn asked_to_go(e: &Engine, me: ObjectId, nav: Navigation) -> bool {
    let heard = e
        .signal_index(me, "navigationRequested")
        .is_ok_and(|s| e.signal_connected(me, s));
    if !heard {
        return true;
    }
    let request = WebEngineNavigationRequest {
        url: Url(Atom::from(nav.url.as_str())),
        is_main_frame: nav.main_frame,
        has_form_data: nav.form_data,
        navigation_type: nav.kind,
        action: 0,
    };
    let Ok(request) = e.create_native(request, Some(me)) else {
        return true;
    };
    let _ = e.emit_by_name(me, "navigationRequested", &[Value::Object(request)]);
    let action = e
        .get(request, WebEngineNavigationRequest::ACTION)
        .unwrap_or(0);
    e.destroy_at_turn_end(request);
    action != IGNORE_REQUEST
}

/// Whether `url` is a script for the page shown, not a page to load.
pub(crate) fn is_script(url: &str) -> bool {
    url.trim_start()
        .get(.."javascript:".len())
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("javascript:"))
}

/// A URL given to the view was rejected: the load it would have been
/// stops before it starts, and the view stays where it was.
fn stay(e: &Engine, me: ObjectId, url: &str) {
    let run = e.with_mut::<WebEngineView, _>(me, |v| {
        // The program may have written another URL since.
        v.run.heading.take_if(|h| h == url);
        (v.run.browser.clone(), v.run.at.clone(), v.loading)
    });
    let Ok((browser, at, mut loading)) = run else {
        return;
    };
    if browser.is_none() {
        // The load under way went with the profile the view had.
        not_loading(e, me);
        loading = false;
    }
    if browser.is_some_and(|b| b.turned_down(&to_browser_url(e, url))) {
        return;
    }
    let at = Some(at).filter(|at| !at.is_empty());
    if !loading {
        let url = url.to_owned();
        apply(e, me, Event::Rejected { url, at });
    } else if let Some(at) = at {
        // The load under way goes on: the browser does not say whether its
        // page is in yet.
        arrived_at(e, me, &at);
    }
}

/// A view that cannot show pages says why once.
fn say_refused(e: &Engine, me: ObjectId, url: &str, why: &str) {
    let first = e
        .with_mut::<WebEngineView, _>(me, |v| !std::mem::replace(&mut v.run.refused, true))
        .unwrap_or(false);
    if first {
        e.log(
            LogLevel::Warning,
            crate::CATEGORY,
            format!("WebEngineView cannot show {url}: {why}"),
        );
    }
}

/// The load of `url`, which there is no browser for, fails.
fn fail(e: &Engine, me: ObjectId, url: &str) {
    apply(
        e,
        me,
        Event::LoadStarted {
            url: url.to_owned(),
        },
    );
    apply(
        e,
        me,
        Event::LoadEnded {
            url: url.to_owned(),
            status: LoadStatus::Failed,
            code: -2,
            error: "net::ERR_FAILED".to_owned(),
            domain: 1,
            at: None,
        },
    );
}

fn start_of(e: &Engine, me: ObjectId, url: &str) -> backend::Start {
    let w = e.untrack(|| e.get(me, Item::WIDTH)).unwrap_or(0.0);
    let h = e.untrack(|| e.get(me, Item::HEIGHT)).unwrap_or(0.0);
    let profile = profile_of(e, me);
    let scripts = e
        .get(me, WebEngineView::USER_SCRIPTS)
        .ok()
        .flatten()
        .map(|c| WebEngineScriptCollection::scripts_of(e, c))
        .unwrap_or_default();
    let (zoom, muted, background, javascript, error_pages) = e
        .with::<WebEngineView, _>(me, |v| {
            let c = v.background_color.to_rgba8();
            (
                v.zoom_factor,
                v.audio_muted,
                c,
                v.settings.javascript_enabled,
                v.settings.error_page_enabled,
            )
        })
        .unwrap_or((1.0, false, [255; 4], true, true));
    backend::Start {
        url: url.to_owned(),
        width: w,
        height: h,
        scale: e.untrack(|| ljos_controls::device_pixel_ratio(e, me)),
        zoom,
        background,
        profile,
        scripts,
        javascript,
        muted,
        hidden: !e.untrack(|| shown_tracked(e, me)),
        error_pages,
    }
}

/// The view's scripts changed: the browser runs the new ones from its
/// next page on.
pub(crate) fn scripts_changed(e: &Engine, me: ObjectId) {
    let Some(b) = browser(e, me) else {
        return;
    };
    let scripts = e
        .get(me, WebEngineView::USER_SCRIPTS)
        .ok()
        .flatten()
        .map(|c| WebEngineScriptCollection::scripts_of(e, c))
        .unwrap_or_default();
    b.set_scripts(&scripts);
}

/// A new window a page asked for opens in `view`.
pub(crate) fn open_request(e: &Engine, view: ObjectId, url: &str) {
    if e.with::<WebEngineView, _>(view, |_| ()).is_err() {
        return;
    }
    tell(e, view, WebEngineView::URL, Url(Atom::from(url)));
    url_heard(e, view);
}

/// What `event` says, applied to `me` on the Engine thread.
pub(crate) fn apply(e: &Engine, me: ObjectId, event: Event) {
    if !e.is_alive(me) {
        return;
    }
    let event = match event {
        Event::LoadStarted { url } => Event::LoadStarted {
            url: from_browser_url(e, &url),
        },
        Event::LoadEnded {
            url,
            status,
            code,
            error,
            domain,
            at,
        } => Event::LoadEnded {
            url: from_browser_url(e, &url),
            status,
            code,
            error,
            domain,
            at: at.map(|at| from_browser_url(e, &at)),
        },
        Event::Rejected { url, at } => Event::Rejected {
            url: from_browser_url(e, &url),
            at: at.map(|at| from_browser_url(e, &at)),
        },
        Event::Url(url) => Event::Url(from_browser_url(e, &url)),
        Event::Permission { id, origin, kind } => Event::Permission {
            id,
            origin: from_browser_url(e, &origin),
            kind,
        },
        Event::NewWindow {
            url,
            destination,
            geometry,
            user_initiated,
        } => Event::NewWindow {
            url: from_browser_url(e, &url),
            destination,
            geometry,
            user_initiated,
        },
        other => other,
    };
    match event {
        Event::LoadStarted { url } => {
            let reply = Platform::of(e).expect_for(format!("page {url}"), Some(me));
            let done = e
                .with_mut::<WebEngineView, _>(me, |v| {
                    v.run.heading = None;
                    v.run.load = Some(reply);
                    v.run.awaiting_frame = false;
                    v.run.blank = false;
                    v.run.title_before = v.run.title.clone();
                    std::mem::take(&mut v.run.asked)
                })
                .unwrap_or_default();
            // What the page before asked and was answered goes with it.
            let mut kept = Vec::new();
            for o in done {
                if still_asked(e, o) {
                    kept.push(o);
                } else {
                    e.destroy(o);
                }
            }
            let _ = e.with_mut::<WebEngineView, _>(me, |v| v.run.asked.extend(kept));
            let _ = e.set_internal(me, WebEngineView::LOADING, true);
            let _ = e.set_internal(me, WebEngineView::LOAD_PROGRESS, 0);
            emit_loading(e, me, &url, LoadStatus::Started, 0, String::new(), 0);
        }
        Event::LoadEnded {
            url,
            status,
            code,
            error,
            domain,
            at,
        } => {
            // Qt 6.11: 100 however the load ended.
            let _ = e.set_internal(me, WebEngineView::LOAD_PROGRESS, 100);
            let _ = e.set_internal(me, WebEngineView::LOADING, false);
            // A page that could not be reached shows the browser's error
            // page only while error pages are on. Off, the page before
            // stays (`at`); where there is none, or the browser could not
            // be kept from its error page, the view is left empty, titled as
            // it was before the load.
            let blank = status == LoadStatus::Failed
                && code < 0
                && at.is_none()
                && e.with::<WebEngineView, _>(me, |v| !v.settings.error_page_enabled)
                    .unwrap_or(false);
            if blank {
                let (serial, title) = e
                    .with_mut::<WebEngineView, _>(me, |v| {
                        v.run.blank = true;
                        keep_frame(&mut v.run, None);
                        v.run.title = v.run.title_before.clone();
                        (v.run.serial, v.run.title.clone())
                    })
                    .unwrap_or_default();
                bump(e, serial);
                let _ = e.set_internal(me, WebEngineView::TITLE, title);
            }
            // The load is over for a test once its picture is there, and
            // the browser is asked to draw it: a load that stopped may have
            // nothing new to draw. A view that cannot be seen draws none,
            // and a load that failed may show the browser's error page,
            // which is not always drawn and was waited on for good.
            let seen = status != LoadStatus::Failed && e.untrack(|| shown_tracked(e, me));
            let drawing = e
                .with_mut::<WebEngineView, _>(me, |v| match v.run.browser.clone() {
                    Some(browser) if seen => {
                        v.run.awaiting_frame = true;
                        Some(browser)
                    }
                    _ => {
                        v.run.load = None;
                        None
                    }
                })
                .ok()
                .flatten();
            if let Some(browser) = drawing {
                browser.redraw();
            }
            if let Some(at) = at {
                arrived_at(e, me, &at);
            }
            emit_loading(e, me, &url, status, code, error, domain);
        }
        // Qt 6.11: the view hears that the load started and that it stopped,
        // and `loading` is false throughout.
        Event::Rejected { url, at } => {
            emit_loading(e, me, &url, LoadStatus::Started, 0, String::new(), 0);
            if let Some(at) = at {
                arrived_at(e, me, &at);
            }
            let _ = e.set_internal(me, WebEngineView::LOAD_PROGRESS, 100);
            let (error, domain) = (crate::errors::name(-3), crate::errors::domain(-3));
            emit_loading(e, me, &url, LoadStatus::Stopped, -3, error, domain);
        }
        Event::Url(url) => arrived_at(e, me, &url),
        Event::Title(title) => {
            // DevTools name the page they inspect as the browser does; the
            // view names it as the application does, as its url.
            let title = match title.strip_prefix(DEV_TOOLS_TITLE) {
                Some(page) if inspected_view(e, me).is_some() => {
                    format!("{DEV_TOOLS_TITLE}{}", from_browser_url(e, page))
                }
                _ => title,
            };
            let shown = e
                .with_mut::<WebEngineView, _>(me, |v| {
                    (!v.run.blank).then(|| v.run.title.clone_from(&title))
                })
                .ok()
                .flatten();
            if shown.is_some() {
                let _ = e.set_internal(me, WebEngineView::TITLE, title);
            }
        }
        Event::Progress(p) => {
            let _ = e.set_internal(
                me,
                WebEngineView::LOAD_PROGRESS,
                (p * 100.0).round().clamp(0.0, 100.0) as i32,
            );
        }
        Event::Navigation { back, forward } => {
            let _ = e.set_internal(me, WebEngineView::CAN_GO_BACK, back);
            let _ = e.set_internal(me, WebEngineView::CAN_GO_FORWARD, forward);
        }
        Event::Frame(_)
            if e.with::<WebEngineView, _>(me, |v| v.run.blank)
                .unwrap_or(false) => {}
        Event::Frame(image) => {
            let Ok(serial) = e.with_mut::<WebEngineView, _>(me, |v| {
                keep_frame(&mut v.run, Some(image));
                if v.run.awaiting_frame {
                    v.run.awaiting_frame = false;
                    v.run.load = None;
                }
                v.run.serial
            }) else {
                return;
            };
            bump(e, serial);
        }
        Event::Console {
            level,
            message,
            line,
            source,
        } => {
            let _ = e.emit_by_name(
                me,
                "javaScriptConsoleMessage",
                &[
                    Value::Int(level),
                    Value::String(Atom::from(message.as_str())),
                    Value::Int(line),
                    Value::String(Atom::from(source.as_str())),
                ],
            );
        }
        Event::ScriptResult { id, value } => {
            let Some((callback, reply)) = e
                .with_mut::<WebEngineView, _>(me, |v| v.run.scripts.remove(&id))
                .ok()
                .flatten()
            else {
                return;
            };
            let value = value.as_ref().map_or(Value::Undefined, from_json);
            e.call_js(&callback, &[value]);
            drop(reply);
        }
        Event::NewWindow {
            url,
            destination,
            geometry,
            user_initiated,
        } => {
            new_window(e, me, &url, destination, geometry, user_initiated, false);
        }
        Event::CloseRequested => {
            let _ = e.emit_by_name(me, "windowCloseRequested", &[]);
        }
        Event::Crashed { status, code } => {
            let _ = e.emit_by_name(
                me,
                "renderProcessTerminated",
                &[Value::Int(status), Value::Int(code)],
            );
        }
        Event::Permission { id, origin, kind } => ask_permission(e, me, id, &origin, kind),
        Event::PermissionGone { id } => {
            e.log(LogLevel::Debug, crate::CATEGORY, asked_line(id, Step::Gone));
            let asked = e
                .with::<WebEngineView, _>(me, |v| v.run.asked.clone())
                .unwrap_or_default();
            for o in asked {
                let permission = e.with::<WebEnginePermission, _>(o, |p| p.id == id);
                let media = e.with::<WebEngineDesktopMediaRequest, _>(o, |r| r.id == id);
                if permission.or(media).unwrap_or(false) {
                    gone_unanswered(e, o);
                }
            }
        }
        Event::DesktopMedia { id, audio } => ask_desktop_media(e, me, id, audio),
        Event::Message(json) => {
            // The page's own script wrote it, so it is JSON.
            let message = serde_json::from_str(&json).map_or(Value::Undefined, |v| from_json(&v));
            let _ = e.emit_by_name(me, "messageReceived", &[message]);
        }
        Event::Note(note) => e.log(LogLevel::Info, crate::CATEGORY, note),
    }
}

/// The page that asked `o`, a permission or a desktop media request, went.
fn gone_unanswered(e: &Engine, o: ObjectId) {
    let valid = e.with::<WebEnginePermission, _>(o, |p| p.is_valid);
    if valid.unwrap_or(false) {
        let _ = e.set_internal(o, WebEnginePermission::STATE, permission_state::INVALID);
        let _ = e.set_internal(o, WebEnginePermission::IS_VALID, false);
    }
    // A choice of what to share made after its page went is no choice.
    let _ = e.with_mut::<WebEngineDesktopMediaRequest, _>(o, |r| r.answered = true);
}

/// Whether `o`, a permission or a desktop media request, waits for its
/// answer still.
fn still_asked(e: &Engine, o: ObjectId) -> bool {
    if let Ok((state, valid)) = e.with::<WebEnginePermission, _>(o, |p| (p.state, p.is_valid)) {
        return valid && state == permission_state::ASK;
    }
    e.with::<WebEngineDesktopMediaRequest, _>(o, |r| !r.answered)
        .unwrap_or(false)
}

fn ask_permission(e: &Engine, me: ObjectId, id: u64, origin: &str, kind: i32) {
    let permission = WebEnginePermission {
        origin: Url(Atom::from(origin)),
        permission_type: kind,
        state: permission_state::ASK,
        is_valid: true,
        view: Some(me),
        id,
    };
    let Ok(permission) = e.create_native(permission, Some(me)) else {
        return;
    };
    let _ = e.with_mut::<WebEngineView, _>(me, |v| v.run.asked.push(permission));
    e.log(
        LogLevel::Debug,
        crate::CATEGORY,
        asked_line(id, Step::Asked { origin, kind }),
    );
    // A page nobody answers waits, as it would for a person to.
    let _ = e.emit_by_name(me, "permissionRequested", &[Value::Object(permission)]);
}

/// `permission` is granted or denied: the page that asked hears it.
pub(crate) fn answer_permission(e: &Engine, permission: ObjectId, allow: bool) {
    let Ok((view, id, state, valid)) =
        e.with::<WebEnginePermission, _>(permission, |p| (p.view, p.id, p.state, p.is_valid))
    else {
        return;
    };
    // The page heard the first answer; it is not asked again.
    if !valid || state != permission_state::ASK {
        return;
    }
    let state = if allow {
        permission_state::GRANTED
    } else {
        permission_state::DENIED
    };
    let _ = e.set_internal(permission, WebEnginePermission::STATE, state);
    e.log(
        LogLevel::Debug,
        crate::CATEGORY,
        asked_line(id, Step::Answered { allow }),
    );
    if let Some(b) = view.and_then(|v| browser(e, v)) {
        b.answer(id, allow);
    }
}

/// What happened to a question a page asked its view.
#[derive(Clone, Copy, Debug)]
enum Step<'a> {
    /// It came to the view: `permissionRequested`.
    Asked { origin: &'a str, kind: i32 },
    /// The view answered it.
    Answered { allow: bool },
    /// Its page went before the view answered.
    Gone,
}

/// What the log says, at debug, of a question's way through the view.
/// A page that heard what it should not have is often seen once (#542):
/// with these beside the browser's own notes, the log's last lines say
/// whether the view was asked and what it said, and so whether the page's
/// answer came from the view or from the browser.
fn asked_line(id: u64, what: Step<'_>) -> String {
    match what {
        Step::Asked { origin, kind } => format!(
            "WebEngineView: {origin:?} asked for permission type {kind}, and the view is asked \
             (question {id})"
        ),
        Step::Answered { allow } => format!(
            "WebEngineView: question {id} is {} by the view",
            if allow { "granted" } else { "denied" }
        ),
        Step::Gone => format!("WebEngineView: question {id} went with its page, unanswered"),
    }
}

/// What the profile keeps of `permission`'s answer is forgotten.
pub(crate) fn reset_permission(e: &Engine, permission: ObjectId) {
    let Ok((view, origin, kind, valid)) = e.with::<WebEnginePermission, _>(permission, |p| {
        (p.view, p.origin.clone(), p.permission_type, p.is_valid)
    }) else {
        return;
    };
    if !valid {
        return;
    }
    if let Some(b) = view.and_then(|v| browser(e, v)) {
        b.forget_permission(&to_browser_url(e, origin.0.as_str()), kind);
    }
    let _ = e.set_internal(
        permission,
        WebEnginePermission::STATE,
        permission_state::ASK,
    );
}

/// What a page asking to share the desktop is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    Screen,
    Window,
}

/// `WebEnginePermission.DesktopVideoCapture` and, with the sound,
/// `DesktopAudioVideoCapture`.
const DESKTOP_VIDEO_CAPTURE: i32 = 4;
const DESKTOP_AUDIO_VIDEO_CAPTURE: i32 = 5;

fn ask_desktop_media(e: &Engine, me: ObjectId, id: u64, audio: bool) {
    let heard = e
        .signal_index(me, "desktopMediaRequested")
        .is_ok_and(|s| e.signal_connected(me, s));
    let Some(b) = browser(e, me) else {
        return;
    };
    // Nobody to choose what is shown: the page is refused at once.
    if !heard {
        b.answer(id, false);
        return;
    }
    let made = (|| -> Result<ObjectId, EngineError> {
        let request = e.create_native(
            WebEngineDesktopMediaRequest {
                view: Some(me),
                id,
                audio,
                ..WebEngineDesktopMediaRequest::default()
            },
            Some(me),
        )?;
        // The browser shows the whole desktop: it has one screen to offer
        // and no window of its own to pick.
        let screens = e.create_native(ljos_engine::ListModel::default(), Some(request))?;
        let row = Value::Map(Arc::new(
            [(
                Atom::from("display"),
                Value::String(Atom::from("Entire screen")),
            )]
            .into_iter()
            .collect(),
        ));
        e.invoke_by_name(screens, "append", &[row])?;
        let windows = e.create_native(ljos_engine::ListModel::default(), Some(request))?;
        e.set_internal(
            request,
            WebEngineDesktopMediaRequest::SCREENS_MODEL,
            Some(screens),
        )?;
        e.set_internal(
            request,
            WebEngineDesktopMediaRequest::WINDOWS_MODEL,
            Some(windows),
        )?;
        Ok(request)
    })();
    let Ok(request) = made else {
        b.answer(id, false);
        return;
    };
    let _ = e.with_mut::<WebEngineView, _>(me, |v| v.run.asked.push(request));
    let _ = e.emit_by_name(me, "desktopMediaRequested", &[Value::Object(request)]);
}

/// The desktop media `request` asked for is chosen (`Some`) or refused.
/// A choice is a permission to capture it, asked for as any other, and
/// refused while the view's settings keep screen capture off.
pub(crate) fn choose_desktop_media(e: &Engine, request: ObjectId, shown: Option<Shown>) {
    let Ok((view, id, audio, answered)) =
        e.with_mut::<WebEngineDesktopMediaRequest, _>(request, |r| {
            (
                r.view,
                r.id,
                r.audio,
                std::mem::replace(&mut r.answered, true),
            )
        })
    else {
        return;
    };
    let Some(view) = view.filter(|_| !answered) else {
        return;
    };
    let Some(b) = browser(e, view) else {
        return;
    };
    let capture = e
        .with::<WebEngineView, _>(view, |v| v.settings.screen_capture_enabled)
        .unwrap_or(false);
    // The browser can show the whole desktop and nothing smaller: a window
    // chosen is refused rather than the screen shown in its place.
    if shown != Some(Shown::Screen) || !capture {
        b.answer(id, false);
        return;
    }
    let origin = e
        .with::<WebEngineView, _>(view, |v| v.run.at.clone())
        .map(|at| origin_of(&at))
        .unwrap_or_default();
    let kind = if audio {
        DESKTOP_AUDIO_VIDEO_CAPTURE
    } else {
        DESKTOP_VIDEO_CAPTURE
    };
    ask_permission(e, view, id, &origin, kind);
}

/// The page shown is at `url`, and so is the view, unless it was told to go
/// elsewhere and has not begun to.
fn arrived_at(e: &Engine, me: ObjectId, url: &str) {
    let news = e
        .with_mut::<WebEngineView, _>(me, |v| {
            url.clone_into(&mut v.run.at);
            // There already: an address within the page has no load.
            v.run.heading.take_if(|h| *h == url);
            v.run.reporting = v.run.heading.is_none();
            v.run.reporting
        })
        .unwrap_or(false);
    if !news {
        return;
    }
    tell(e, me, WebEngineView::URL, Url(Atom::from(url)));
    // A URL the view shows already is not written.
    let _ = e.with_mut::<WebEngineView, _>(me, |v| v.run.reporting = false);
}

/// The origin of the page at `url`: its scheme, host and port.
fn origin_of(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    format!("{scheme}://{host}/")
}

fn emit_loading(
    e: &Engine,
    me: ObjectId,
    url: &str,
    status: LoadStatus,
    code: i32,
    error: String,
    domain: i32,
) {
    let info = WebEngineLoadingInfo {
        url: Url(Atom::from(url)),
        is_error_page: false,
        status: status as i32,
        error_string: error,
        error_domain: domain,
        error_code: code,
        http_status_code: if domain == 7 { code } else { 0 },
    };
    // WebEngineLoadingInfo is a value in Qt: a function that keeps it
    // (a runJavaScript callback) reads it after the handler, so the
    // scripts holding it decide how long it lives, not the turn.
    let Ok(info) = e.create_native(info, None) else {
        return;
    };
    e.give_to_script(info);
    let _ = e.emit_by_name(me, "loadingChanged", &[Value::Object(info)]);
    e.leave_to_scripts(info);
}

fn new_window(
    e: &Engine,
    me: ObjectId,
    url: &str,
    destination: i32,
    (x, y, w, h): (f64, f64, f64, f64),
    user_initiated: bool,
    waiting: bool,
) -> Option<ObjectId> {
    let request = WebEngineNewWindowRequest {
        destination,
        requested_url: Url(Atom::from(url)),
        requested_geometry: ljos_engine::Rect {
            x,
            y,
            width: w,
            height: h,
        },
        user_initiated,
        handled: false,
        waiting,
        opened_in: None,
    };
    let request = e.create_native(request, Some(me)).ok()?;
    let _ = e.emit_by_name(me, "newWindowRequested", &[Value::Object(request)]);
    let opened = e
        .with_mut::<WebEngineNewWindowRequest, _>(request, |r| {
            r.waiting = false;
            r.opened_in.take()
        })
        .ok()
        .flatten();
    e.destroy_at_turn_end(request);
    match opened {
        // The page's own view cannot be given a window while its page
        // waits on it: it goes to the address instead.
        Some(view) if view == me => {
            open_request(e, me, url);
            None
        }
        opened => opened.filter(|v| e.is_alive(*v)),
    }
}

/// A value a page's script gave, as a QML script is handed it.
fn from_json(v: &serde_json::Value) -> Value {
    match v {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) => Value::Real(n.as_f64().unwrap_or(f64::NAN)),
        serde_json::Value::String(s) => Value::String(Atom::from(s.as_str())),
        serde_json::Value::Array(items) => {
            Value::List(Arc::new(items.iter().map(from_json).collect()))
        }
        serde_json::Value::Object(fields) => Value::Map(Arc::new(
            fields
                .iter()
                .map(|(k, v)| (Atom::from(k.as_str()), from_json(v)))
                .collect(),
        )),
    }
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn bump(e: &Engine, serial: Option<NodeId>) {
    if let Some(n) = serial {
        let next = e.graph().get_untracked(n).to_number() as i32 + 1;
        e.graph().set(n, Value::Int(next));
    }
}

/// Whether `me` can be seen: of some size, and it and its ancestors
/// visible and not transparent.
fn shown_tracked(e: &Engine, me: ObjectId) -> bool {
    let w = e.get(me, Item::WIDTH).unwrap_or(0.0);
    let h = e.get(me, Item::HEIGHT).unwrap_or(0.0);
    if w <= 0.0 || h <= 0.0 {
        return false;
    }
    let mut at = Some(me);
    while let Some(o) = at {
        if ljos_quick::is_item(e, o)
            && (!e.get(o, Item::VISIBLE).unwrap_or(true)
                || e.get(o, Item::OPACITY).unwrap_or(1.0) <= 0.0)
        {
            return false;
        }
        at = e.visual_parent(o);
    }
    true
}

/// What a view paints: its background, then the page over all of it.
#[derive(Debug)]
struct PagePaint {
    frame: Option<ImageHandle>,
    background: Rgba,
}

impl ItemPaint for PagePaint {
    fn paint(&self, size: kurbo::Size, _text: &mut TextEngine, out: &mut DisplayListBuilder) {
        let item = kurbo::Rect::new(0.0, 0.0, size.width, size.height);
        if item.width() <= 0.0 || item.height() <= 0.0 {
            return;
        }
        if self.background.a > 0.0 {
            out.fill_rect(item, self.background);
        }
        let Some(frame) = &self.frame else {
            return;
        };
        // The page was drawn for the size the view had then; until one of
        // the new size comes it is shown at its own size, not stretched.
        let px = frame.rect();
        let scale = if item.width() > 0.0 {
            (px.width() / item.width()).max(f64::MIN_POSITIVE)
        } else {
            1.0
        };
        let shown = kurbo::Rect::new(0.0, 0.0, px.width() / scale, px.height() / scale);
        let dst = shown.intersect(item);
        if dst.width() <= 0.0 || dst.height() <= 0.0 {
            return;
        }
        let src = kurbo::Rect::new(0.0, 0.0, dst.width() * scale, dst.height() * scale);
        out.push(DrawOp::Image {
            image: frame.clone(),
            src,
            dst,
            tile: None,
            mirror: [false, false],
            smooth: true,
            opacity: 1.0,
            tint: None,
        });
    }
}

fn read_paint(e: &Engine, me: ObjectId) -> Rc<dyn ItemPaint> {
    let serial = e
        .with::<WebEngineView, _>(me, |v| v.run.serial)
        .ok()
        .flatten();
    if let Some(n) = serial {
        let _ = e.graph().get(n);
    }
    let bg = e
        .get(me, WebEngineView::BACKGROUND_COLOR)
        .unwrap_or_default();
    let [r, g, b, a] = bg.to_rgba8();
    let frame = e
        .with::<WebEngineView, _>(me, |v| v.run.frame.clone())
        .ok()
        .flatten();
    Rc::new(PagePaint {
        frame,
        background: Rgba::from_straight_u8(r, g, b, a),
    })
}

pub(crate) fn register_paint(engine: &Engine) {
    ljos_quick::register_paint_item(
        engine,
        ljos_engine::MetaRef::Static(<WebEngineView as LjosType>::static_meta()),
        read_paint,
    );
    // On Qt a view has its scripts from the start, so a file may declare
    // what is in them.
    let meta = <WebEngineView as LjosType>::static_meta();
    engine.register_made_when_reached(meta, |e, view, name| {
        if name == "userScripts"
            && let Err(err) = e.untrack(|| ensure_scripts(e, view))
        {
            e.warn(format!("userScripts: {err}"));
        }
    });
    crate::input::register(engine);
}

/// What the views hold of their pages' pictures, for app memory.
pub(crate) fn frames_held() -> (usize, usize) {
    (
        SHOWN_BYTES.load(Ordering::Relaxed),
        SHOWN_FRAMES.load(Ordering::Relaxed),
    )
}

static SHOWN_BYTES: AtomicUsize = AtomicUsize::new(0);
static SHOWN_FRAMES: AtomicUsize = AtomicUsize::new(0);

/// Puts `frame` in `run`, keeping [`frames_held`] true.
fn keep_frame(run: &mut Run, frame: Option<ImageHandle>) {
    let held = |f: &Option<ImageHandle>| f.as_ref().map_or((0, 0), |i| (i.byte_len(), 1));
    let (was_b, was_n) = held(&run.frame);
    run.frame = frame;
    let (b, n) = held(&run.frame);
    SHOWN_BYTES.fetch_add(b, Ordering::Relaxed);
    SHOWN_BYTES.fetch_sub(was_b, Ordering::Relaxed);
    SHOWN_FRAMES.fetch_add(n, Ordering::Relaxed);
    SHOWN_FRAMES.fetch_sub(was_n, Ordering::Relaxed);
}

/// The browser of `me`, for the input hooks.
pub(crate) fn browser_of(e: &Engine, me: ObjectId) -> Option<Rc<dyn Browser>> {
    browser(e, me)
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::time::Duration;

    use ljos_engine::WriteKind;

    use super::*;
    use crate::backend::{Key, Mouse};
    use crate::types::Script;

    const A: &str = "http://127.0.0.1:8000/a";
    const B: &str = "http://127.0.0.1:8000/b";
    const C: &str = "http://127.0.0.1:8000/c";
    const TOOLS: &str = "devtools://devtools/bundled/inspector.html";

    /// A browser that keeps where it was told to go, and what its profile
    /// calls itself. An address with `#` is within the page it shows.
    #[derive(Default)]
    struct Told(RefCell<Vec<String>>, RefCell<Option<[String; 2]>>);

    impl Told {
        fn heard(&self, what: &str) {
            self.0.borrow_mut().push(what.to_owned());
        }
    }

    impl Browser for Told {
        fn navigate(&self, url: &str) {
            self.heard(url);
        }
        fn within(&self, url: &str) -> bool {
            url.contains('#')
        }
        fn go_back(&self) {
            self.heard("back");
        }
        fn go_forward(&self) {
            self.heard("forward");
        }
        fn reload(&self) {
            self.heard("reload");
        }
        fn stop(&self) {
            self.heard("stop");
        }
        fn resize(&self, _: f64, _: f64, _: f64) {}
        fn set_zoom(&self, _: f64) {}
        fn set_hidden(&self, _: bool) {}
        fn set_focus(&self, _: bool) {}
        fn set_muted(&self, _: bool) {}
        fn set_error_pages(&self, on: bool) {
            self.heard(&format!("error pages {on}"));
        }
        fn set_agent(&self, user_agent: &str, accept_language: &str) {
            let agent = [user_agent, accept_language].map(str::to_owned);
            self.1.replace(Some(agent));
        }
        fn set_javascript(&self, on: bool) {
            self.heard(&format!("scripts {on}"));
        }
        fn set_background(&self, color: [u8; 4]) {
            self.heard(&format!("on {color:?}"));
        }
        fn run_script(&self, _: u64, _: &str, _: i32) {}
        fn set_scripts(&self, _: &[Script]) {}
        fn post_message(&self, _: &str) {}
        fn mouse(&self, _: Mouse) {}
        fn wheel(&self, _: f64, _: f64, _: f64, _: f64, _: u32) {}
        fn key(&self, _: &Key) {}
        fn compose(&self, _: &str, _: usize) {}
        fn commit(&self, _: &str) {}
        fn paste(&self, _: &str, _: &Key) {}
        fn answer(&self, _: u64, _: bool) {}
        fn forget_permission(&self, _: &str, _: i32) {}
        fn redraw(&self) {}
        fn dev_tools_url(&self) -> Option<String> {
            Some(TOOLS.to_owned())
        }
        fn close_dev_tools(&self) {}
        fn close(&self) {
            self.heard("close");
        }
    }

    /// A view showing the page at [`A`], and its browser.
    fn view_at_a(e: &Engine) -> (ObjectId, Rc<Told>) {
        at_a_in(e, WebEngineView::default(), None)
    }

    /// `view`, made with `profile`, showing the page at [`A`].
    fn at_a_in(
        e: &Engine,
        mut view: WebEngineView,
        profile: Option<ObjectId>,
    ) -> (ObjectId, Rc<Told>) {
        view.profile = profile;
        let view = e.create_native(view, None).unwrap();
        let told = Rc::new(Told::default());
        let browser: Rc<dyn Browser> = Rc::<Told>::clone(&told);
        e.with_mut::<WebEngineView, _>(view, |v| v.run.browser = Some(browser))
            .unwrap();
        apply(e, view, Event::Url(A.to_owned()));
        (view, told)
    }

    /// Where the browser was told to go since asked last, once what waits
    /// for the end of the turn is done.
    fn went(e: &Engine, told: &Told) -> Vec<String> {
        // What is asked for now comes due on the clock's next millisecond.
        for _ in 0..2 {
            e.advance_timers(e.now() + Duration::from_millis(1));
        }
        told.0.take()
    }

    fn url_of(e: &Engine, view: ObjectId) -> String {
        let url = e.get(view, WebEngineView::URL).unwrap();
        url.0.as_str().to_owned()
    }

    fn go(e: &Engine, view: ObjectId, url: &str) {
        e.set(view, WebEngineView::URL, Url(Atom::from(url)))
            .unwrap();
    }

    /// What the view says of its loads from now on, with where it is as it
    /// says so.
    fn loads_of(e: &Engine, view: ObjectId) -> Rc<RefCell<Vec<String>>> {
        let said = Rc::new(RefCell::new(Vec::new()));
        let to = Rc::clone(&said);
        e.connect_by_name(view, "loadingChanged", move |e, args| {
            let Value::Object(info) = args[0] else {
                panic!("no loading info: {args:?}");
            };
            let of = e.get(info, WebEngineLoadingInfo::URL).unwrap();
            let status = e.get(info, WebEngineLoadingInfo::STATUS).unwrap();
            let loading = e.get(view, WebEngineView::LOADING).unwrap();
            let last = |u: &str| u.rsplit('/').next().unwrap_or_default().to_owned();
            to.borrow_mut().push(format!(
                "{status} {} loading={loading} at {}",
                last(of.0.as_str()),
                last(&url_of(e, view))
            ));
        })
        .unwrap();
        said
    }

    /// The view rejects going to `url`.
    fn rejecting(e: &Engine, view: ObjectId, url: &'static str) {
        e.connect_by_name(view, "navigationRequested", move |e, args| {
            let Value::Object(request) = args[0] else {
                panic!("no request: {args:?}");
            };
            let asked = e.get(request, WebEngineNavigationRequest::URL).unwrap();
            if asked.0.as_str() == url {
                e.set_internal(request, WebEngineNavigationRequest::ACTION, IGNORE_REQUEST)
                    .unwrap();
            }
        })
        .unwrap();
    }

    /// What the view says its `url` is, each time that changes.
    fn urls_of(e: &Engine, view: ObjectId) -> Rc<RefCell<Vec<String>>> {
        let said = Rc::new(RefCell::new(Vec::new()));
        let to = Rc::clone(&said);
        e.connect_by_name(view, "urlChanged", move |e, _| {
            to.borrow_mut().push(url_of(e, view));
        })
        .unwrap();
        said
    }

    /// The view says the URL dropped until what dropped it is done.
    #[test]
    fn a_url_stopped_as_soon_as_it_is_written_is_not_gone_to() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        let said = loads_of(&e, view);
        for (method, heard) in [("stop", "stop"), ("reload", "reload")] {
            go(&e, view, B);
            e.invoke_by_name(view, method, &[]).unwrap();
            assert_eq!(url_of(&e, view), B, "{method}");
            assert_eq!(went(&e, &told), [heard]);
            assert_eq!(url_of(&e, view), A, "{method}");
        }
        assert!(said.borrow().is_empty(), "{:?}", said.borrow());
        // What is written after that is gone to.
        go(&e, view, C);
        assert_eq!(went(&e, &told), [C]);
    }

    #[test]
    fn a_url_written_after_one_was_dropped_is_the_view_s_with_no_way_back_between() {
        // The one dropped, too, is gone to when it is written again.
        for next in [C, B] {
            let e = Engine::new();
            let (view, told) = view_at_a(&e);
            let urls = urls_of(&e, view);
            go(&e, view, B);
            stop(&e, view);
            go(&e, view, next);
            assert_eq!(went(&e, &told), ["stop", next]);
            assert_eq!(url_of(&e, view), next);
            assert!(!urls.borrow().contains(&A.to_owned()), "{urls:?}");
        }
    }

    /// The view goes back to the page before in place of going to the URL
    /// just written; with no page before, it goes to the URL.
    #[test]
    fn a_url_written_before_going_back_is_dropped_when_there_is_a_way_back() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        go(&e, view, B);
        e.invoke_by_name(view, "goBack", &[]).unwrap();
        assert_eq!(went(&e, &told), ["back", B]);
        apply(&e, view, Event::LoadStarted { url: B.to_owned() });
        apply(&e, view, Event::Url(B.to_owned()));
        let back = Event::Navigation {
            back: true,
            forward: false,
        };
        apply(&e, view, back);
        go(&e, view, C);
        e.invoke_by_name(view, "goBack", &[]).unwrap();
        assert_eq!(url_of(&e, view), C);
        assert_eq!(went(&e, &told), ["back"]);
        assert_eq!(url_of(&e, view), B);
    }

    #[test]
    fn a_url_stopped_as_its_own_change_is_heard_is_gone_to() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        e.connect_by_name(view, "urlChanged", move |e, _| {
            e.invoke_by_name(view, "stop", &[]).unwrap();
        })
        .unwrap();
        go(&e, view, B);
        assert_eq!(went(&e, &told), ["stop", B]);
    }

    /// Binds the view's `url` to what is written to the node it gives. The
    /// view went to [`A`], which it was given first.
    fn bound_url(e: &Engine, view: ObjectId, told: &Told) -> ljos_engine::NodeId {
        let from = e.graph().root();
        let from = e.graph().property(from, Value::from(A)).unwrap();
        e.bind(view, WebEngineView::URL.index, move |e| e.graph().get(from))
            .unwrap();
        assert_eq!(went(e, told), [A]);
        from
    }

    /// A URL a binding gives is dropped as one written is.
    #[test]
    fn a_bound_url_that_changed_is_dropped_by_what_drops_a_written_one() {
        for (method, heard) in [("stop", "stop"), ("reload", "reload"), ("goBack", "back")] {
            let e = Engine::new();
            let (view, told) = view_at_a(&e);
            let from = bound_url(&e, view, &told);
            let back = Event::Navigation {
                back: true,
                forward: false,
            };
            apply(&e, view, back);
            e.graph().set(from, Value::from(B));
            assert_eq!(url_of(&e, view), B);
            e.invoke_by_name(view, method, &[]).unwrap();
            assert_eq!(url_of(&e, view), B, "{method}");
            assert_eq!(went(&e, &told), [heard]);
            assert_eq!(url_of(&e, view), A, "{method}");
            // What the binding gives after that is gone to.
            e.graph().set(from, Value::from(C));
            assert_eq!(went(&e, &told), [C], "{method}");
        }
    }

    /// Where the page is goes over what the binding gave and leaves the
    /// binding, whether the view knew of the way there or not.
    #[test]
    fn a_bound_url_is_followed_after_the_page_went_elsewhere() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        let from = bound_url(&e, view, &told);
        apply(&e, view, Event::LoadStarted { url: C.to_owned() });
        apply(&e, view, Event::Url(C.to_owned()));
        assert_eq!(url_of(&e, view), C);
        assert_eq!(went(&e, &told), Vec::<String>::new());
        e.graph().set(from, Value::from(B));
        assert_eq!(url_of(&e, view), B);
        assert_eq!(went(&e, &told), [B]);
    }

    #[test]
    fn a_bound_url_is_followed_after_a_page_was_opened_in_the_view() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        let from = bound_url(&e, view, &told);
        open_request(&e, view, C);
        assert_eq!(url_of(&e, view), C);
        assert_eq!(went(&e, &told), [C]);
        // Heard once it is written, as one a program writes.
        open_request(&e, view, B);
        stop(&e, view);
        assert_eq!(url_of(&e, view), B);
        assert_eq!(went(&e, &told), ["stop"]);
        assert_eq!(url_of(&e, view), A);
        e.graph().set(from, Value::from(B));
        assert_eq!(url_of(&e, view), B);
        assert_eq!(went(&e, &told), [B]);
    }

    /// Two pages bound to swap the views their DevTools show in: the link
    /// one of them takes from the other is not the other's last word.
    #[test]
    fn bound_dev_tools_views_that_swap_are_both_followed() {
        let e = Engine::new();
        let [one, two, left, right] =
            [(); 4].map(|()| e.create_native(WebEngineView::default(), None).unwrap());
        let turned = e.graph().property(e.graph().root(), false.into()).unwrap();
        for (page, usual, other) in [(one, left, right), (two, right, left)] {
            e.bind(page, WebEngineView::DEV_TOOLS_VIEW.index, move |e| {
                let on = e.graph().get(turned).to_boolean();
                Value::Object(if on { other } else { usual })
            })
            .unwrap();
        }
        let links = || [left, right].map(|t| inspected_view(&e, t));
        assert_eq!(links(), [Some(one), Some(two)]);
        for _ in 0..2 {
            e.graph().set(turned, true.into());
            assert_eq!(links(), [Some(two), Some(one)]);
            e.graph().set(turned, false.into());
            assert_eq!(links(), [Some(one), Some(two)]);
        }
    }

    /// Measured on Qt 6.11: what a view that shows DevTools is given as its
    /// `url` takes it away from them, written or bound. The link stays, and
    /// making it again changes nothing; let go of and made anew, it has the
    /// DevTools show again.
    #[test]
    fn a_dev_tools_view_goes_where_its_url_says_and_keeps_its_link() {
        let e = Engine::new();
        let (page, page_told) = view_at_a(&e);
        let (tools, told) = view_at_a(&e);
        let from = bound_url(&e, tools, &told);
        let link_to = |to: Option<ObjectId>| {
            e.set(page, WebEngineView::DEV_TOOLS_VIEW, to).unwrap();
            went(&e, &page_told);
            url_of(&e, tools)
        };
        assert_eq!(link_to(Some(tools)), TOOLS);
        for (bound, to) in [(true, B), (false, C)] {
            if bound {
                e.graph().set(from, Value::from(to));
            } else {
                go(&e, tools, to);
            }
            assert_eq!(url_of(&e, tools), to);
            assert_eq!(dev_tools_view(&e, page), Some(tools));
            assert_eq!(inspected_view(&e, tools), Some(page));
            assert_eq!(link_to(Some(tools)), to, "linked as it was");
            assert_eq!(link_to(None), to, "let go of");
            assert_eq!(link_to(Some(tools)), TOOLS, "linked anew");
        }
    }

    #[test]
    fn a_bound_collection_of_scripts_is_followed_after_it_was_cleared() {
        let e = Engine::new();
        let view = e.create_native(WebEngineView::default(), None).unwrap();
        let scripts = e.get(view, WebEngineView::USER_SCRIPTS).unwrap().unwrap();
        let named = |name: &str| {
            let name = Value::from(name);
            Value::List(Arc::new(vec![Value::Map(Arc::new(vec![(
                Atom::from("name"),
                name,
            )]))]))
        };
        let from = e.graph().property(e.graph().root(), named("a")).unwrap();
        e.bind(
            scripts,
            WebEngineScriptCollection::COLLECTION.index,
            move |e| e.graph().get(from),
        )
        .unwrap();
        let names = || {
            let scripts = WebEngineScriptCollection::scripts_of(&e, scripts);
            scripts.into_iter().map(|s| s.name).collect::<Vec<_>>()
        };
        assert_eq!(names(), ["a"]);
        e.invoke_by_name(scripts, "clear", &[]).unwrap();
        assert_eq!(names(), Vec::<String>::new());
        e.graph().set(from, named("b"));
        assert_eq!(names(), ["b"]);
    }

    #[test]
    fn a_bound_url_stopped_as_its_own_change_is_heard_is_gone_to() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        let from = bound_url(&e, view, &told);
        e.connect_by_name(view, "urlChanged", move |e, _| {
            e.invoke_by_name(view, "stop", &[]).unwrap();
        })
        .unwrap();
        e.graph().set(from, Value::from(B));
        assert_eq!(went(&e, &told), ["stop", B]);
    }

    /// The binding runs as it is read, by a script or by another binding,
    /// and its listeners wait for the end of the batch, as those of a URL
    /// written do.
    #[test]
    fn a_url_stopped_as_its_change_in_a_batch_is_heard_is_gone_to() {
        let ways = ["written", "read", "read by a binding"];
        let all = ways.map(|how| {
            let e = Engine::new();
            let (view, told) = view_at_a(&e);
            let from = bound_url(&e, view, &told);
            let (other, _) = view_at_a(&e);
            e.bind(other, WebEngineView::URL.index, move |e| {
                Value::from(url_of(e, view).as_str())
            })
            .unwrap();
            let stops = Rc::new(Cell::new(true));
            let on = Rc::clone(&stops);
            e.connect_by_name(view, "urlChanged", move |e, _| {
                if on.get() {
                    e.invoke_by_name(view, "stop", &[]).unwrap();
                }
            })
            .unwrap();
            e.batch(|| match how {
                "written" => go(&e, view, B),
                "read" => {
                    e.graph().set(from, Value::from(B));
                    assert_eq!(url_of(&e, view), B);
                }
                _ => {
                    e.graph().set(from, Value::from(B));
                    assert_eq!(url_of(&e, other), B);
                }
            });
            let heard = went(&e, &told).join(" ");
            // The batch is over: a stop drops what it gave.
            stops.set(false);
            e.batch(|| go(&e, view, C));
            e.invoke_by_name(view, "stop", &[]).unwrap();
            format!("{how}: {heard}, {}", went(&e, &told).join(" "))
        });
        assert_eq!(all, ways.map(|how| format!("{how}: stop {B}, stop")));
    }

    #[test]
    fn a_url_rejected_starts_and_stops_and_the_view_is_where_it_was() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        rejecting(&e, view, B);
        let said = loads_of(&e, view);
        go(&e, view, B);
        assert_eq!(url_of(&e, view), B);
        assert_eq!(went(&e, &told), Vec::<String>::new());
        assert_eq!(
            said.take(),
            ["0 b loading=false at b", "1 b loading=false at a"]
        );
        assert_eq!(e.get(view, WebEngineView::LOAD_PROGRESS).unwrap(), 100);
    }

    /// A load the view hears stopped has it back at the page shown before
    /// it is told so.
    #[test]
    fn a_load_that_did_not_come_ends_with_the_view_back_at_its_page() {
        let e = Engine::new();
        let (view, _told) = view_at_a(&e);
        let said = loads_of(&e, view);
        go(&e, view, B);
        apply(&e, view, Event::LoadStarted { url: B.to_owned() });
        apply(
            &e,
            view,
            Event::LoadEnded {
                url: B.to_owned(),
                status: LoadStatus::Stopped,
                code: -3,
                error: String::new(),
                domain: 1,
                at: Some(A.to_owned()),
            },
        );
        assert_eq!(
            said.take(),
            ["0 b loading=true at b", "1 b loading=false at a"]
        );
    }

    #[test]
    fn nobody_is_asked_about_an_address_within_the_page() {
        const INSIDE: &str = "http://127.0.0.1:8000/a#x";
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        rejecting(&e, view, INSIDE);
        go(&e, view, INSIDE);
        assert_eq!(went(&e, &told), [INSIDE]);
        apply(&e, view, Event::Url(INSIDE.to_owned()));
        assert_eq!(url_of(&e, view), INSIDE);
    }

    /// `settings.errorPageEnabled` is read by its place among the view's
    /// properties.
    #[test]
    fn the_error_page_setting_is_the_view_s_property_after_its_group() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        assert!(e.read(view, ERROR_PAGE_ENABLED).to_boolean());
        assert!(start_of(&e, view, A).error_pages);
        e.write(
            view,
            ERROR_PAGE_ENABLED,
            Value::Bool(false),
            WriteKind::Imperative,
        )
        .unwrap();
        let of_group = e.with::<WebEngineView, _>(view, |v| v.settings.error_page_enabled);
        assert!(!of_group.unwrap());
        assert_eq!(told.0.take(), ["error pages false"]);
        assert!(!start_of(&e, view, A).error_pages);
    }

    /// The page shown is told of these as they change; what a browser starts
    /// with is what they are then.
    #[test]
    fn the_browser_is_told_what_changes_in_the_view_s_settings_and_profile() {
        let e = Engine::new();
        let profile = profile(&e, "mine");
        let (view, told) = at_a_in(&e, WebEngineView::default(), Some(profile));
        let off = Value::Bool(false);
        e.write(view, JAVASCRIPT_ENABLED, off, WriteKind::Imperative)
            .unwrap();
        let red = Color::from_rgba_f(1.0, 0.0, 0.0, 1.0);
        e.set(view, WebEngineView::BACKGROUND_COLOR, red).unwrap();
        assert_eq!(told.0.take(), ["scripts false", "on [255, 0, 0, 255]"]);
        assert!(!start_of(&e, view, A).javascript);

        let agent = || told.1.take().unwrap_or_default();
        e.set(profile, WebEngineProfile::HTTP_USER_AGENT, "mine".into())
            .unwrap();
        assert_eq!(agent(), ["mine", ""]);
        e.set(profile, WebEngineProfile::HTTP_ACCEPT_LANGUAGE, "is".into())
            .unwrap();
        assert_eq!(agent(), ["mine", "is"]);
        assert_eq!(went(&e, &told), Vec::<String>::new(), "nothing is loaded");
    }

    /// A profile of its own, on disk under `name`.
    fn profile(e: &Engine, name: &str) -> ObjectId {
        let profile = e.create_native(WebEngineProfile::default(), None).unwrap();
        e.set(profile, WebEngineProfile::STORAGE_NAME, name.into())
            .unwrap();
        e.set(profile, WebEngineProfile::OFF_THE_RECORD, false)
            .unwrap();
        profile
    }

    /// This build has no browser to start: the load of the page in the
    /// other profile fails, and is seen by that.
    #[cfg(not(any(web_cef, web_system)))]
    #[test]
    fn a_page_is_loaded_again_in_the_profile_its_view_is_given() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        let title = Event::Title("the page".to_owned());
        apply(&e, view, title);
        let back = Event::Navigation {
            back: true,
            forward: true,
        };
        apply(&e, view, back);
        let said = loads_of(&e, view);
        let mine = e.get(view, WebEngineView::PROFILE).unwrap();
        e.set(view, WebEngineView::PROFILE, mine).unwrap();
        assert_eq!(went(&e, &told), Vec::<String>::new(), "the same profile");

        let other = Some(profile(&e, "other"));
        e.set(view, WebEngineView::PROFILE, other).unwrap();
        assert_eq!(url_of(&e, view), A);
        assert_eq!(&*e.get(view, WebEngineView::TITLE).unwrap(), "");
        assert!(!e.get(view, WebEngineView::CAN_GO_BACK).unwrap());
        assert!(!e.get(view, WebEngineView::CAN_GO_FORWARD).unwrap());
        assert_eq!(said.take(), Vec::<String>::new(), "not in the same breath");
        assert_eq!(went(&e, &told), ["close"]);
        assert_eq!(
            said.take(),
            ["0 a loading=true at a", "3 a loading=false at a"]
        );
        assert_eq!(e.get(view, WebEngineView::PROFILE).unwrap(), other);
    }

    /// What the view is told after it was given a profile, in the same
    /// breath, is what it does.
    #[cfg(not(any(web_cef, web_system)))]
    #[test]
    fn a_view_given_a_profile_and_told_where_to_go_goes_there_alone() {
        type Tells = fn(&Engine, ObjectId);
        let given: Tells = |e, view| {
            let other = Some(profile(e, "other"));
            e.set(view, WebEngineView::PROFILE, other).unwrap();
        };
        let ways: [(&str, [Tells; 2], &[&str]); 5] = [
            ("a url after", [given, |e, v| go(e, v, B)], &["0 b", "3 b"]),
            ("a url before", [|e, v| go(e, v, B), given], &["0 b", "3 b"]),
            ("reload", [given, reload], &["0 a", "3 a"]),
            ("stop", [given, stop], &[]),
            ("another", [given, given], &["0 a", "3 a"]),
        ];
        for (how, tells, loads) in ways {
            let e = Engine::new();
            let (view, told) = view_at_a(&e);
            let said = loads_of(&e, view);
            for tell in tells {
                tell(&e, view);
            }
            assert_eq!(went(&e, &told), ["close"], "{how}");
            let said = said.take();
            let said: Vec<_> = said.iter().map(|s| &s[..3]).collect();
            assert_eq!(said, loads, "{how}");
            assert!(!e.get(view, WebEngineView::LOADING).unwrap(), "{how}");
        }
    }

    /// Measured on Qt 6.11: nobody hears how the load under way ended, and
    /// the page it was to show is the one loaded.
    #[cfg(not(any(web_cef, web_system)))]
    #[test]
    fn a_page_on_its_way_as_the_view_is_given_a_profile_is_loaded_in_that_one() {
        for stops in [false, true] {
            let e = Engine::new();
            let (view, told) = view_at_a(&e);
            go(&e, view, B);
            assert_eq!(went(&e, &told), [B]);
            apply(&e, view, Event::LoadStarted { url: B.to_owned() });
            let said = loads_of(&e, view);
            let other = Some(profile(&e, "other"));
            e.set(view, WebEngineView::PROFILE, other).unwrap();
            assert!(e.get(view, WebEngineView::LOADING).unwrap());
            if stops {
                stop(&e, view);
                assert!(!e.get(view, WebEngineView::LOADING).unwrap());
            }
            assert_eq!(went(&e, &told), ["close"]);
            let loads = ["0 b loading=true at b", "3 b loading=false at b"];
            let loads = if stops { &loads[..0] } else { &loads[..] };
            assert_eq!(said.take(), loads);
        }
    }

    /// A question asked of a page that went with its profile is answered no
    /// more.
    #[test]
    fn what_a_page_asked_goes_with_its_profile() {
        let e = Engine::new();
        let (view, _told) = view_at_a(&e);
        let kept = Rc::new(Cell::new(None));
        let to = Rc::clone(&kept);
        e.connect_by_name(view, "permissionRequested", move |_, args| {
            if let Value::Object(permission) = args[0] {
                to.set(Some(permission));
            }
        })
        .unwrap();
        let asked = Event::Permission {
            id: 3,
            origin: "http://127.0.0.1:8000/".to_owned(),
            kind: 7,
        };
        apply(&e, view, asked);
        let permission = kept.get().expect("the view was asked");
        let valid = || e.get(permission, WebEnginePermission::IS_VALID).unwrap();
        assert!(valid());
        let_go(&e, view);
        assert!(!valid());
    }

    /// The page shown stays as it is; the next one is kept where the
    /// profile keeps its pages by then.
    #[cfg(not(any(web_cef, web_system)))]
    #[test]
    fn a_profile_that_keeps_its_pages_elsewhere_has_the_next_one_in_a_browser_of_its_own() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        let mine = profile(&e, "mine");
        e.with_mut::<WebEngineView, _>(view, |v| v.profile = Some(mine))
            .unwrap();
        let kept = kept_in(&e, view);
        e.with_mut::<WebEngineView, _>(view, |v| v.run.kept_in = Some(kept))
            .unwrap();
        go(&e, view, B);
        assert_eq!(went(&e, &told), [B]);
        let said = loads_of(&e, view);
        e.set(mine, WebEngineProfile::STORAGE_NAME, "other".into())
            .unwrap();
        assert_eq!(went(&e, &told), Vec::<String>::new());
        go(&e, view, C);
        assert_eq!(went(&e, &told), ["close"]);
        assert_eq!(
            said.take(),
            ["0 c loading=true at c", "3 c loading=false at c"]
        );
    }

    #[test]
    fn the_address_the_browser_reports_is_nowhere_to_go() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        assert_eq!(url_of(&e, view), A);
        // The address the view shows already changes nothing, and the next
        // URL written is still the program's.
        apply(&e, view, Event::Url(A.to_owned()));
        assert_eq!(went(&e, &told), Vec::<String>::new());
        go(&e, view, B);
        assert_eq!(went(&e, &told), [B]);
    }

    #[test]
    fn a_url_written_on_hearing_the_page_s_address_is_gone_to() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        e.connect_by_name(view, "urlChanged", move |e, _| {
            if url_of(e, view) == B {
                go(e, view, A);
            }
        })
        .unwrap();
        apply(&e, view, Event::Url(B.to_owned()));
        assert_eq!(url_of(&e, view), A);
        // The browser still says where the page it is leaving is.
        apply(&e, view, Event::Url(C.to_owned()));
        assert_eq!(url_of(&e, view), A);
        assert_eq!(went(&e, &told), [A]);
        apply(&e, view, Event::LoadStarted { url: A.to_owned() });
        apply(&e, view, Event::Url(A.to_owned()));
        assert_eq!(went(&e, &told), Vec::<String>::new());
        // From then on what it says is the view's again.
        apply(&e, view, Event::Url(C.to_owned()));
        assert_eq!(url_of(&e, view), C);
    }

    /// Android tells only of the address the script gave the page.
    #[test]
    fn a_script_written_as_the_url_hides_no_address_of_its_page_s() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        let script = "JavaScript:void history.pushState(0, '', '/b')";
        go(&e, view, script);
        assert_eq!(went(&e, &told), [script]);
        assert_eq!(url_of(&e, view), script);
        apply(&e, view, Event::Url(B.to_owned()));
        assert_eq!(url_of(&e, view), B);
        assert_eq!(went(&e, &told), Vec::<String>::new());
        assert!(!is_script("https://a.is/?javascript:"));
        assert!(!is_script("þjóð"));
    }

    #[test]
    fn a_script_written_as_the_url_is_no_load_and_nobody_is_asked() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        let asked = Rc::new(Cell::new(0));
        let count = Rc::clone(&asked);
        e.connect_by_name(view, "navigationRequested", move |_, _| {
            count.set(count.get() + 1);
        })
        .unwrap();
        let loads = loads_of(&e, view);
        // As within a page: `#` in a script does not make it an address.
        for script in ["javascript:void 0", "javascript:void '#'"] {
            go(&e, view, script);
            assert_eq!(went(&e, &told), [script]);
        }
        assert_eq!(asked.get(), 0);
        assert_eq!(*loads.borrow(), Vec::<String>::new());
        assert!(!e.get(view, WebEngineView::LOADING).unwrap());
        // A page is asked about as before.
        go(&e, view, B);
        assert_eq!(went(&e, &told), [B]);
        assert_eq!(asked.get(), 1);
    }

    #[test]
    fn a_url_written_while_another_is_rejected_is_gone_to() {
        let e = Engine::new();
        let (view, told) = view_at_a(&e);
        rejecting(&e, view, B);
        go(&e, view, B);
        assert_eq!(went(&e, &told), Vec::<String>::new());
        assert_eq!(url_of(&e, view), A, "it stays where it was");
        let once = Cell::new(false);
        e.connect_by_name(view, "loadingChanged", move |e, _| {
            if !once.replace(true) {
                go(e, view, C);
            }
        })
        .unwrap();
        go(&e, view, B);
        assert_eq!(went(&e, &told), [C]);
        assert_eq!(url_of(&e, view), C);
    }

    /// This build has no browser to start: a page's load fails, and a script
    /// is no load that could.
    #[cfg(not(any(web_cef, web_system)))]
    #[test]
    fn a_script_is_no_load_where_no_browser_starts() {
        let e = Engine::new();
        let view = e.create_native(WebEngineView::default(), None).unwrap();
        let loads = loads_of(&e, view);
        e.set_internal(view, WebEngineView::TITLE, "as it was".into())
            .unwrap();
        let script = "javascript:void 0";
        navigate(&e, view, script);
        assert_eq!(*loads.borrow(), Vec::<String>::new());
        assert!(!e.get(view, WebEngineView::LOADING).unwrap());
        assert_eq!(&*e.get(view, WebEngineView::TITLE).unwrap(), "as it was");
        navigate(&e, view, A);
        let said = loads.borrow();
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said[0].starts_with("0 a loading=true"), "{said:?}");
        assert!(said[1].starts_with("3 a loading=false"), "{said:?}");
    }

    /// A question's way through the view reads apart from a question the
    /// view never had: the scenarios look for "the view is not asked", and
    /// a view that was asked must not be taken for one that was not.
    #[test]
    fn a_question_s_way_through_the_view_is_said_and_not_taken_for_one_unasked() {
        let lines = [
            asked_line(
                3,
                Step::Asked {
                    origin: "http://127.0.0.1:8000/",
                    kind: 7,
                },
            ),
            asked_line(3, Step::Answered { allow: false }),
            asked_line(3, Step::Gone),
        ];
        assert_eq!(
            lines,
            [
                "WebEngineView: \"http://127.0.0.1:8000/\" asked for permission type 7, and the \
                 view is asked (question 3)",
                "WebEngineView: question 3 is denied by the view",
                "WebEngineView: question 3 went with its page, unanswered",
            ]
        );
        for line in &lines {
            assert!(!line.contains("the view is not asked"), "{line}");
        }
    }
}
