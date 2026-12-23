//! `app_watch`: what changed in the application, told when it changes.
//!
//! The transport has no channel the server may speak on by itself, so a
//! client that wants to follow the application asks and is answered when
//! there is something to tell. The inspector counts what the host already
//! tells it (a frame run, a pass drawn, a line logged, a reload) in one
//! `watch` cell, and a waiting call sleeps on that cell on the server's
//! thread. The UI thread is never woken for a watch: an application at
//! rest runs nothing, and a client waiting on it costs one sleeping task.
//!
//! Each time the UI thread goes to sleep it tells when it wakes next,
//! whether the primary window still owes a frame, and where its pointer
//! was in its last pass (`rests`): a client that drove the pointer from
//! outside, wants the application at rest, or its picture as drawn, waits
//! for that instead of for a while.
//!
//! A client can also follow a few items: each pass that changed the
//! picture where one of them lies counts for it. Only while some client
//! watches items does the host work out where a pass changed the picture,
//! and the items it looks at are the ones asked for in the last minute.

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ljos_mcp_core::ToolReply;
use ljos_platform::StartupWaits;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::watch;

pub const WATCH: &str = "\
Wait until the app changes: frames, `paints`, logs, reloads, `traces`, `models`, `wakes`, `items`; \
by name, `rests` (`rest`). Answers when a `topics` count differs from `since`, else after \
`wait_ms`; `settle_ms` gathers a burst. `until_rest` waits for `rest.at_rest`: the picture stopped \
moving.";

/// The longest a watch waits: a client that follows an application at
/// rest is answered, and asks again, this often.
pub const MAX_WAIT_MS: u64 = 3_600_000;
/// The longest a watch gathers a burst.
pub const MAX_SETTLE_MS: u64 = 5_000;
pub(crate) const DEFAULT_WAIT_MS: u64 = 10_000;
/// The most items a watch follows, and the most followed at once.
pub const MAX_ITEMS: usize = 16;
/// How long an item is followed after a watch last asked about it.
const KEEP_ITEM: Duration = Duration::from_secs(60);

/// What a watch can wait for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    /// Frames the application ran in any of its windows, including ones
    /// an inspector's request asked for.
    Frames,
    /// Passes of the primary window that presented a picture: the
    /// picture changed, and the window shows it.
    Paints,
    /// Lines in the log `app_logs` reads.
    Logs,
    /// Reloads, applied or failed.
    Reloads,
    /// Events `app_trace` wrote down.
    Traces,
    /// Changes of the models clients follow (`app_objects`' `model` with
    /// a `holder`).
    Models,
    /// Wakes of the UI thread kept for `app_frames`' `wakes` that not only
    /// an agent's requests caused.
    Wakes,
    /// Times the UI thread went to sleep with a different wake time or
    /// pointer than the last: the answer's `rest` says which.
    Rests,
    /// Passes that changed the picture where one of the watch's `items`
    /// lies.
    Items,
}

impl Topic {
    /// What a watch that names no topics waits for. Not `rests`: the
    /// thread rests after every turn that did anything, which the other
    /// topics already tell, so a client following everything would be
    /// answered twice as often for nothing new.
    const DEFAULT: [Topic; 8] = [
        Topic::Frames,
        Topic::Paints,
        Topic::Logs,
        Topic::Reloads,
        Topic::Traces,
        Topic::Models,
        Topic::Wakes,
        Topic::Items,
    ];

    fn name(self) -> &'static str {
        match self {
            Topic::Frames => "frames",
            Topic::Paints => "paints",
            Topic::Logs => "logs",
            Topic::Reloads => "reloads",
            Topic::Traces => "traces",
            Topic::Models => "models",
            Topic::Wakes => "wakes",
            Topic::Rests => "rests",
            Topic::Items => "items",
        }
    }
}

/// The counts a client was last told; a topic left out is not compared.
#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Since {
    #[serde(default)]
    pub frames: Option<u64>,
    #[serde(default)]
    pub paints: Option<u64>,
    #[serde(default)]
    pub logs: Option<u64>,
    #[serde(default)]
    pub reloads: Option<u64>,
    #[serde(default)]
    pub traces: Option<u64>,
    #[serde(default)]
    pub models: Option<u64>,
    #[serde(default)]
    pub wakes: Option<u64>,
    #[serde(default)]
    pub rests: Option<u64>,
    /// By handle; an item left out is not compared.
    #[serde(default)]
    pub items: Option<BTreeMap<String, u64>>,
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WatchArgs {
    /// The `counts` of the last answer. Without them the counts are
    /// answered at once.
    #[serde(default)]
    pub since: Option<Since>,
    /// Wait for these only: `frames`, `paints`, `logs`, `reloads`,
    /// `traces`, `models`, `wakes`, `rests`, `items`. All but `rests` by
    /// default.
    #[serde(default)]
    pub topics: Vec<Topic>,
    /// Items to follow, by handle (`@12.3`, as `app_objects` gives them),
    /// at most 16: how many passes changed the picture where each lies,
    /// counted from when it was first watched.
    #[serde(default)]
    pub items: Vec<String>,
    /// How long to wait at most, in milliseconds (default 10000, at most
    /// 3600000).
    #[serde(default)]
    pub wait_ms: Option<u64>,
    /// After the first change, wait this much longer so that a burst is
    /// one answer (at most 5000).
    #[serde(default)]
    pub settle_ms: Option<u64>,
    /// The name this client gave its traces (`app_trace`'s `holder`),
    /// recording and followed model: they last while it watches.
    #[serde(default)]
    pub holder: Option<String>,
    /// Wait until the application is at rest, for at most `wait_ms`,
    /// whatever `since` and `topics` say; `rest.at_rest` says whether it
    /// came. Input a tool sent counts at once. Input sent from outside
    /// does not until the application has seen it: wait for `rests` first.
    #[serde(default)]
    pub until_rest: bool,
    /// Wait until the application is at rest and nothing of its own is
    /// due (`rest.wake_in_ms` null) and no thread of it waits on what it
    /// asked as it started (`rest.waiting_on` empty: the desktop's
    /// settings, say), for at most `wait_ms`, whatever `since` and
    /// `topics` say; `rest.asleep` says whether it came. Only input or a
    /// message wakes it then, so its wakes can be counted from here:
    /// start-up's own work after the first frame is done.
    #[serde(default)]
    pub until_asleep: bool,
}

/// How many of each thing happened since the inspector attached.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    pub(crate) frames: u64,
    pub(crate) paints: u64,
    pub(crate) logs: u64,
    pub(crate) reloads: u64,
    pub(crate) traces: u64,
    pub(crate) models: u64,
    pub(crate) wakes: u64,
    pub(crate) rests: u64,
    /// Passes counted for any watched item: it moves so that a waiting
    /// watch looks at its own items again.
    pub(crate) items: u64,
}

impl Counts {
    /// `None` for the items, which are counted one by one.
    fn of(&self, topic: Topic) -> Option<u64> {
        match topic {
            Topic::Frames => Some(self.frames),
            Topic::Paints => Some(self.paints),
            Topic::Logs => Some(self.logs),
            Topic::Reloads => Some(self.reloads),
            Topic::Traces => Some(self.traces),
            Topic::Models => Some(self.models),
            Topic::Wakes => Some(self.wakes),
            Topic::Rests => Some(self.rests),
            Topic::Items => None,
        }
    }
}

impl Since {
    fn of(&self, topic: Topic) -> Option<u64> {
        match topic {
            Topic::Frames => self.frames,
            Topic::Paints => self.paints,
            Topic::Logs => self.logs,
            Topic::Reloads => self.reloads,
            Topic::Traces => self.traces,
            Topic::Models => self.models,
            Topic::Wakes => self.wakes,
            Topic::Rests => self.rests,
            Topic::Items => None,
        }
    }
}

/// What the UI thread said when it last went to sleep.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rest {
    /// When it wakes by itself next: a timer, an animation's frame, a
    /// pass asked for. `None` when only input or a message wakes it.
    pub wake_at: Option<Instant>,
    /// The primary window owes a frame: a pass of it is due, or was asked
    /// of the window system, which has not yet let it draw. A wake is due
    /// meanwhile only for the window system's stall, so `wake_at` alone
    /// cannot tell that what it shows is not yet what the scene is.
    pub frame_owed: bool,
    /// The pointer as the primary window's last pass saw it, in the
    /// window's points; `None` when it is not over the window.
    pub pointer: Option<PointerSeen>,
}

/// What the feed holds of the UI thread's rests.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rested {
    rest: Rest,
    /// An animation that is not paused is under way.
    animating: bool,
    /// The last rest does not count: it came before the first pass, or
    /// before input a tool sent or a reload, whose pass has not ended.
    /// Without this a watch right after a click, or one a reload woke, is
    /// told of the rest before it.
    stale: bool,
}

impl Rested {
    /// The picture has stopped moving. A wake that is due does not stop
    /// it: a timer moves nothing by itself, and `wake_in_ms` tells of it.
    fn at_rest(self) -> bool {
        !self.stale && !self.animating && !self.rest.frame_owed
    }

    /// At rest, and nothing of its own will wake it: no timer, no pass
    /// asked for, no start-up work still to come.
    fn asleep(self) -> bool {
        self.at_rest() && self.rest.wake_at.is_none()
    }
}

/// What woke the UI thread, as its host knows it: what was due when it
/// set its own time, or who posted into its loop. A wake an application
/// at rest has no reason for is a bug (principle 6), and this is the
/// reason the host can name for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WokeBy {
    /// The first passes of the run.
    Start,
    /// A pass the scene asked for: a timer, an animation's frame, a pass
    /// egui wanted after its own.
    Pass,
    /// Memory start-up or a burst freed being given back.
    HeapTrim,
    /// What the scripts left behind being collected after a rest.
    Collect,
    /// The size an agent asked for.
    Resize,
    /// Another thread's waker: a message to the UI thread, a request of
    /// the inspector, a save the watcher brought, a picture loaded.
    Posted,
    /// The UI context asked for a pass from another thread.
    Context,
    /// It woke before anything was due (a time set for later than now,
    /// or the system's own) and slept again.
    Early,
}

impl WokeBy {
    pub fn name(self) -> &'static str {
        match self {
            WokeBy::Start => "start",
            WokeBy::Pass => "pass",
            WokeBy::HeapTrim => "heap_trim",
            WokeBy::Collect => "collect",
            WokeBy::Resize => "resize",
            WokeBy::Posted => "posted",
            WokeBy::Context => "context",
            WokeBy::Early => "early",
        }
    }
}

/// One wake of the UI thread and what woke it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Woke {
    pub at: Instant,
    pub by: WokeBy,
}

/// The most wakes the feed keeps for `app_watch`'s `woke`: enough to
/// name what woke an application that should have been at rest, which
/// is one wake or a few.
pub const WOKE_KEPT: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerSeen {
    pub x: f32,
    pub y: f32,
    /// A button is held.
    pub pressed: bool,
}

impl Rest {
    fn to_json(
        self,
        now: Instant,
        told: Rested,
        waiting_on: &[(String, Duration)],
    ) -> serde_json::Value {
        let wake_in_ms = self.wake_at.map(|t| {
            u64::try_from(t.saturating_duration_since(now).as_millis()).unwrap_or(u64::MAX)
        });
        let pointer = self
            .pointer
            .map(|p| json!({"x": p.x, "y": p.y, "pressed": p.pressed}));
        json!({
            "wake_in_ms": wake_in_ms,
            "frame_owed": self.frame_owed,
            "animating": told.animating,
            "at_rest": told.at_rest(),
            "asleep": told.asleep() && waiting_on.is_empty(),
            "stale": told.stale,
            "waiting_on": waiting_on
                .iter()
                .map(|(what, ms)| json!({
                    "what": what,
                    "for_ms": u64::try_from(ms.as_millis()).unwrap_or(u64::MAX),
                }))
                .collect::<Vec<_>>(),
            "pointer": pointer,
        })
    }
}

/// An item a watch asked about.
#[derive(Debug)]
struct Followed {
    handle: String,
    drawn: u64,
    asked: Instant,
}

/// Written on the UI thread, read by the server's. A count moves with
/// something the host does anyway, so keeping it costs a store per frame.
#[derive(Debug)]
pub(crate) struct ChangeFeed {
    tx: watch::Sender<Counts>,
    /// Written by watches on the server's thread, counted on the UI
    /// thread after a pass.
    followed: Mutex<Vec<Followed>>,
    rest: Mutex<Rested>,
    /// The latest wakes of the UI thread, the oldest first. Kept whether
    /// or not a client asks: a wake nobody expected is gone by the time
    /// someone would ask to record it.
    woke: Mutex<VecDeque<Woke>>,
    /// What the application's other threads wait on as it starts: its UI
    /// thread may sleep, but the answer will wake it.
    waits: Arc<StartupWaits>,
}

impl ChangeFeed {
    /// With start-up waits of its own, which nothing begins but a test.
    #[cfg(test)]
    pub(crate) fn new() -> Arc<ChangeFeed> {
        Self::with_waits(StartupWaits::new())
    }

    /// Told when `waits` change, so that a watch waiting for the
    /// application to fall asleep looks again.
    pub(crate) fn with_waits(waits: Arc<StartupWaits>) -> Arc<ChangeFeed> {
        let (tx, _) = watch::channel(Counts::default());
        let feed = Arc::new(ChangeFeed {
            tx,
            followed: Mutex::new(Vec::new()),
            rest: Mutex::new(Rested {
                rest: Rest::default(),
                animating: false,
                stale: true,
            }),
            woke: Mutex::new(VecDeque::with_capacity(WOKE_KEPT)),
            waits: Arc::clone(&waits),
        });
        let told = Arc::downgrade(&feed);
        waits.on_change(move || {
            if let Some(feed) = told.upgrade() {
                feed.tx.send_modify(|_| {});
            }
        });
        feed
    }

    /// What the application's threads wait on as it starts, and for how
    /// long by `now`, the longest first.
    fn waiting_on(&self, now: Instant) -> Vec<(String, Duration)> {
        self.waits
            .waiting()
            .into_iter()
            .map(|(what, since)| (what, now.saturating_duration_since(since)))
            .collect()
    }

    /// The UI thread woke. Counts nothing: a watch waits for what a wake
    /// led to, and the wakes are told with every answer.
    pub(crate) fn woke(&self, woke: Woke) {
        let mut kept = self.woke.lock().unwrap_or_else(|e| e.into_inner());
        if kept.len() == WOKE_KEPT {
            kept.pop_front();
        }
        kept.push_back(woke);
    }

    /// The wakes kept, the latest first.
    fn wakes_kept(&self) -> Vec<Woke> {
        let kept = self.woke.lock().unwrap_or_else(|e| e.into_inner());
        kept.iter().rev().copied().collect()
    }

    fn followed(&self) -> std::sync::MutexGuard<'_, Vec<Followed>> {
        self.followed.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A watch asks about `handles`: they are followed for a while from
    /// now. Those no watch asked about for a minute are let go, and the
    /// ones asked about longest ago when there would be too many.
    fn follow(&self, handles: &[String], now: Instant) {
        let mut followed = self.followed();
        followed.retain(|f| now.duration_since(f.asked) < KEEP_ITEM);
        for h in handles {
            match followed.iter_mut().find(|f| &f.handle == h) {
                Some(f) => f.asked = now,
                None => followed.push(Followed {
                    handle: h.clone(),
                    drawn: 0,
                    asked: now,
                }),
            }
        }
        if followed.len() > MAX_ITEMS {
            followed.sort_by_key(|f| std::cmp::Reverse(f.asked));
            followed.truncate(MAX_ITEMS);
        }
    }

    pub(crate) fn follows_any(&self) -> bool {
        !self.followed().is_empty()
    }

    /// The handles of the items followed now, for the UI thread to look
    /// up after a pass. Empty when no watch asked for any.
    pub(crate) fn followed_items(&self) -> Vec<String> {
        self.followed().iter().map(|f| f.handle.clone()).collect()
    }

    /// A pass changed the picture where these items lie.
    pub(crate) fn drawn_again(&self, handles: &[String]) {
        if handles.is_empty() {
            return;
        }
        for f in self.followed().iter_mut() {
            if handles.contains(&f.handle) {
                f.drawn += 1;
            }
        }
        self.tx.send_modify(|c| c.items += 1);
    }

    /// How often each of `handles` was drawn again; 0 for one not
    /// followed.
    fn drawn(&self, handles: &[String]) -> BTreeMap<String, u64> {
        let followed = self.followed();
        handles
            .iter()
            .map(|h| {
                let n = followed
                    .iter()
                    .find(|f| &f.handle == h)
                    .map_or(0, |f| f.drawn);
                (h.clone(), n)
            })
            .collect()
    }

    pub(crate) fn frame(&self) {
        self.tx.send_modify(|c| c.frames += 1);
    }

    pub(crate) fn paint(&self) {
        self.tx.send_modify(|c| c.paints += 1);
    }

    pub(crate) fn log(&self) {
        self.tx.send_modify(|c| c.logs += 1);
    }

    /// A reload was applied, or failed. It is counted as its pass starts,
    /// so what the UI thread said last is from before it, and is marked so
    /// first: the count wakes a watch, which reads the rest at once.
    pub(crate) fn reload(&self) {
        self.stirred();
        self.tx.send_modify(|c| c.reloads += 1);
    }

    pub(crate) fn trace(&self) {
        self.tx.send_modify(|c| c.traces += 1);
    }

    pub(crate) fn model(&self) {
        self.tx.send_modify(|c| c.models += 1);
    }

    pub(crate) fn wake(&self) {
        self.tx.send_modify(|c| c.wakes += 1);
    }

    /// The UI thread goes to sleep. Counted only when it says something
    /// new, so that a loop that turns without change wakes no watch.
    pub(crate) fn rested(&self, rest: Rest, animating: bool) {
        let told = Rested {
            rest,
            animating,
            stale: false,
        };
        let mut was = self.rest.lock().unwrap_or_else(|e| e.into_inner());
        if *was != told {
            *was = told;
            drop(was);
            self.tx.send_modify(|c| c.rests += 1);
        }
    }

    /// A tool sent input, or the application was reloaded: what the UI
    /// thread said last is from before it.
    pub(crate) fn stirred(&self) {
        self.rest.lock().unwrap_or_else(|e| e.into_inner()).stale = true;
    }

    fn rest(&self) -> Rested {
        *self.rest.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[cfg(test)]
    fn counts(&self) -> Counts {
        *self.tx.borrow()
    }
}

/// The topics of `wanted` whose count is not the one in `since`. The
/// items moved when one given in `since` was drawn a different number of
/// times.
fn changed(
    now: &Counts,
    drawn: &BTreeMap<String, u64>,
    since: &Since,
    wanted: &[Topic],
) -> Vec<Topic> {
    wanted
        .iter()
        .copied()
        .filter(|t| match (now.of(*t), &since.items) {
            (Some(count), _) => since.of(*t).is_some_and(|was| was != count),
            (None, Some(was)) => drawn
                .iter()
                .any(|(h, n)| was.get(h).is_some_and(|w| w != n)),
            (None, None) => false,
        })
        .collect()
}

/// Answers `app_watch`, on the server's thread.
pub(crate) async fn watch(feed: &ChangeFeed, args: &WatchArgs) -> ToolReply {
    let wanted: Vec<Topic> = if args.topics.is_empty() {
        Topic::DEFAULT.to_vec()
    } else {
        args.topics.clone()
    };
    if !args.items.is_empty() {
        feed.follow(&args.items, Instant::now());
    }
    let mut rx = feed.tx.subscribe();
    let mut waited = false;
    let mut settled = false;
    if args.until_rest || args.until_asleep {
        let came = |rested: Rested| {
            if args.until_asleep {
                rested.asleep() && feed.waits.waiting().is_empty()
            } else {
                rested.at_rest()
            }
        };
        if !came(feed.rest()) {
            waited = true;
            let wait = Duration::from_millis(args.wait_ms.unwrap_or(DEFAULT_WAIT_MS));
            let waiting = async {
                // The application being gone ends the wait too.
                while rx.changed().await.is_ok() {
                    if came(feed.rest()) {
                        break;
                    }
                }
            };
            let _ = tokio::time::timeout(wait, waiting).await;
        }
    } else if let Some(since) = &args.since {
        // Takes the counts copied out, so that the channel is not held
        // while the items are looked at.
        let differs = |c: Counts| !changed(&c, &feed.drawn(&args.items), since, &wanted).is_empty();
        // An application that changes every frame has changed again by
        // the time a client asks anew. The burst is still gathered, or a
        // client following it would ask as fast as answers come.
        let mut came = differs(*rx.borrow_and_update());
        if !came {
            waited = true;
            let wait = Duration::from_millis(args.wait_ms.unwrap_or(DEFAULT_WAIT_MS));
            let waiting = async {
                loop {
                    match rx.changed().await {
                        Ok(()) if differs(*rx.borrow_and_update()) => return true,
                        Ok(()) => {}
                        // The application is gone.
                        Err(_) => return false,
                    }
                }
            };
            came = tokio::time::timeout(wait, waiting).await.unwrap_or(false);
        }
        if came && let Some(settle) = args.settle_ms.filter(|s| *s > 0) {
            // Sleeps without looking: what comes meanwhile is in the
            // counts read after.
            settled = true;
            tokio::time::sleep(Duration::from_millis(settle)).await;
        }
    }
    let now = *feed.tx.borrow();
    let drawn = feed.drawn(&args.items);
    let moved = match &args.since {
        Some(since) => changed(&now, &drawn, since, &wanted),
        None => Vec::new(),
    };
    let names: Vec<&str> = moved.iter().map(|t| t.name()).collect();
    let told = feed.rest();
    let rest = told.rest;
    let mut text = format!(
        "frames {}, paints {}, logs {}, reloads {}, traces {}, models {}, wakes {}, rests {}",
        now.frames, now.paints, now.logs, now.reloads, now.traces, now.models, now.wakes, now.rests
    );
    for (h, n) in &drawn {
        let _ = write!(text, ", {h} drawn {n}");
    }
    if args.since.is_none() {
        text.push_str(" (the counts to give as `since`)");
    } else if names.is_empty() {
        text.push_str("; nothing changed");
    } else {
        let _ = write!(text, "; changed: {}", names.join(", "));
    }
    let answered = Instant::now();
    match rest.wake_at {
        Some(t) if t <= answered => text.push_str(". The UI thread is due to run"),
        Some(t) => {
            let _ = write!(
                text,
                ". The UI thread sleeps for {} ms",
                t.duration_since(answered).as_millis()
            );
        }
        None => text.push_str(". The UI thread sleeps until something happens"),
    }
    text.push_str(if rest.frame_owed {
        "; the window owes a frame"
    } else {
        "; no frame is owed"
    });
    if let Some(p) = rest.pointer {
        let held = if p.pressed { ", held" } else { "" };
        let _ = write!(text, "; pointer at {}, {}{held}", p.x, p.y);
    }
    let waiting_on = feed.waiting_on(answered);
    let asleep = told.asleep() && waiting_on.is_empty();
    text.push_str(if asleep {
        "; at rest and asleep: nothing of its own is due"
    } else if told.at_rest() {
        "; at rest"
    } else if told.stale {
        "; not at rest: that is from before the last input or reload, whose pass has not ended"
    } else {
        "; not at rest"
    });
    for (what, ms) in &waiting_on {
        let _ = write!(
            text,
            "; start-up waits on {what}, for {} ms",
            ms.as_millis()
        );
    }
    let woke = feed.wakes_kept();
    if let Some(last) = woke.first() {
        let _ = write!(
            text,
            "; it last woke {} ms ago, by {}",
            answered.saturating_duration_since(last.at).as_millis(),
            last.by.name()
        );
    }
    let woke: Vec<serde_json::Value> = woke
        .iter()
        .map(|w| {
            json!({
                "ago_ms": u64::try_from(answered.saturating_duration_since(w.at).as_millis())
                    .unwrap_or(u64::MAX),
                "by": w.by.name(),
            })
        })
        .collect();
    let mut counts = json!({
        "frames": now.frames,
        "paints": now.paints,
        "logs": now.logs,
        "reloads": now.reloads,
        "traces": now.traces,
        "models": now.models,
        "wakes": now.wakes,
        "rests": now.rests,
    });
    if !args.items.is_empty() {
        counts["items"] = json!(drawn);
    }
    ToolReply::from(json!({
        "counts": counts,
        "changed": names,
        "waited": waited,
        "settled": settled,
        "rest": rest.to_json(answered, told, &waiting_on),
        "woke": woke,
    }))
    .with_text(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run<F: std::future::Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
            .block_on(f)
    }

    #[test]
    fn a_count_that_moved_is_told_at_once() {
        let feed = ChangeFeed::new();
        feed.log();
        let args = WatchArgs {
            since: Some(Since {
                logs: Some(0),
                ..Since::default()
            }),
            ..WatchArgs::default()
        };
        let reply = run(watch(&feed, &args));
        assert_eq!(reply.structured["changed"], json!(["logs"]));
        assert_eq!(reply.structured["waited"], json!(false));
        assert_eq!(reply.structured["settled"], json!(false));
    }

    #[test]
    fn a_change_already_there_is_gathered_for_the_settle() {
        let feed = ChangeFeed::new();
        feed.paint();
        let args = WatchArgs {
            since: Some(Since {
                paints: Some(0),
                ..Since::default()
            }),
            settle_ms: Some(30),
            ..WatchArgs::default()
        };
        let reply = run(async {
            let painter = async {
                tokio::time::sleep(Duration::from_millis(5)).await;
                feed.paint();
            };
            let (reply, ()) = tokio::join!(watch(&feed, &args), painter);
            reply
        });
        assert_eq!(reply.structured["waited"], json!(false));
        assert_eq!(reply.structured["settled"], json!(true));
        // The pass drawn while it settled is in the counts.
        assert_eq!(reply.structured["counts"]["paints"], json!(2));
    }

    #[test]
    fn a_watch_wakes_when_a_count_moves() {
        let feed = ChangeFeed::new();
        let args = WatchArgs {
            since: Some(Since {
                paints: Some(0),
                frames: Some(0),
                ..Since::default()
            }),
            topics: vec![Topic::Paints],
            wait_ms: Some(5_000),
            ..WatchArgs::default()
        };
        let reply = run(async {
            let painter = async {
                tokio::time::sleep(Duration::from_millis(10)).await;
                // A frame is not a topic of this watch; the pass is.
                feed.frame();
                tokio::time::sleep(Duration::from_millis(10)).await;
                feed.paint();
            };
            let (reply, ()) = tokio::join!(watch(&feed, &args), painter);
            reply
        });
        assert_eq!(reply.structured["changed"], json!(["paints"]));
        assert_eq!(reply.structured["waited"], json!(true));
        assert_eq!(feed.counts().frames, 1);
    }

    #[test]
    fn input_a_tool_sent_undoes_the_rest_until_the_next() {
        let feed = ChangeFeed::new();
        assert!(!feed.rest().at_rest(), "nothing has been told yet");
        feed.rested(Rest::default(), false);
        assert!(feed.rest().at_rest());
        let told = feed.counts().rests;
        feed.stirred();
        assert!(!feed.rest().at_rest());
        // The same words again are news: they are what a waiter waits for.
        feed.rested(Rest::default(), false);
        assert!(feed.rest().at_rest());
        assert_eq!(feed.counts().rests, told + 1);
    }

    /// The reload is counted as its pass starts, and the count wakes the
    /// watch: what the UI thread said last is then the rest of the old root.
    #[test]
    fn a_watch_a_reload_wakes_is_not_told_the_rest_from_before_it() {
        let feed = ChangeFeed::new();
        feed.rested(Rest::default(), false);
        let since = WatchArgs {
            since: Some(Since {
                reloads: Some(0),
                ..Since::default()
            }),
            topics: vec![Topic::Reloads],
            wait_ms: Some(5_000),
            ..WatchArgs::default()
        };
        let reply = run(async {
            let (reply, ()) = tokio::join!(watch(&feed, &since), async { feed.reload() });
            reply
        });
        assert_eq!(reply.structured["changed"], json!(["reloads"]));
        let rest = &reply.structured["rest"];
        assert_eq!(rest["stale"], json!(true), "{rest}");
        assert_eq!(rest["at_rest"], json!(false), "{rest}");
        assert_eq!(rest["asleep"], json!(false), "{rest}");
        let text = reply.text.unwrap_or_default();
        assert!(text.contains("from before the last input"), "{text}");

        // The pass ends in the same rest as before: it is news.
        let until = WatchArgs {
            until_rest: true,
            wait_ms: Some(5_000),
            ..WatchArgs::default()
        };
        let reply = run(async {
            let (reply, ()) = tokio::join!(watch(&feed, &until), async {
                feed.rested(Rest::default(), false);
            });
            reply
        });
        assert_eq!(reply.structured["waited"], json!(true));
        assert_eq!(reply.structured["counts"]["rests"], json!(2));
        assert_eq!(reply.structured["rest"]["stale"], json!(false));
        assert_eq!(reply.structured["rest"]["at_rest"], json!(true));
    }

    #[test]
    fn the_latest_wakes_are_told_with_what_woke_them_the_latest_first() {
        let feed = ChangeFeed::new();
        let at = Instant::now();
        for _ in 0..WOKE_KEPT {
            feed.woke(Woke {
                at,
                by: WokeBy::Start,
            });
        }
        feed.woke(Woke {
            at,
            by: WokeBy::HeapTrim,
        });
        let reply = run(watch(&feed, &WatchArgs::default()));
        let woke = reply.structured["woke"].as_array().unwrap();
        assert_eq!(woke.len(), WOKE_KEPT, "the oldest gave way");
        assert_eq!(woke[0]["by"], json!("heap_trim"));
        assert_eq!(woke[1]["by"], json!("start"));
        assert!(woke[0]["ago_ms"].as_u64().is_some());
        let text = reply.text.unwrap_or_default();
        assert!(text.contains("by heap_trim"), "{text}");
        // Nothing a watch waits for moved.
        assert_eq!(feed.counts(), Counts::default());
    }

    #[test]
    fn a_rest_is_told_only_when_it_says_something_new() {
        let feed = ChangeFeed::new();
        let at = Instant::now() + Duration::from_secs(60);
        let rest = Rest {
            wake_at: Some(at),
            frame_owed: true,
            pointer: Some(PointerSeen {
                x: 50.0,
                y: 30.0,
                pressed: true,
            }),
        };
        feed.rested(rest, false);
        feed.rested(rest, false);
        assert_eq!(feed.counts().rests, 1);
        let args = WatchArgs {
            topics: vec![Topic::Rests],
            ..WatchArgs::default()
        };
        let reply = run(watch(&feed, &args));
        let told = &reply.structured["rest"];
        assert_eq!(
            told["pointer"],
            json!({"x": 50.0, "y": 30.0, "pressed": true})
        );
        assert_eq!(told["frame_owed"], json!(true));
        let wake_in = told["wake_in_ms"].as_u64().unwrap();
        assert!((59_000..=60_000).contains(&wake_in), "{wake_in}");
        feed.rested(Rest::default(), false);
        let reply = run(watch(&feed, &args));
        assert_eq!(reply.structured["counts"]["rests"], json!(2));
        assert_eq!(
            reply.structured["rest"],
            json!({
                "wake_in_ms": null,
                "frame_owed": false,
                "animating": false,
                "at_rest": true,
                "asleep": true,
                "stale": false,
                "waiting_on": [],
                "pointer": null,
            })
        );
    }

    #[test]
    fn a_rest_with_a_wake_due_is_not_asleep_until_nothing_is_due() {
        let feed = ChangeFeed::new();
        let soon = Rest {
            wake_at: Some(Instant::now() + Duration::from_secs(1)),
            ..Rest::default()
        };
        feed.rested(soon, false);
        let args = WatchArgs {
            until_asleep: true,
            wait_ms: Some(10),
            ..WatchArgs::default()
        };
        let reply = run(watch(&feed, &args));
        let told = &reply.structured["rest"];
        assert_eq!(told["at_rest"], json!(true), "a timer moves nothing");
        assert_eq!(told["asleep"], json!(false), "but it wakes the thread");
        assert_eq!(reply.structured["waited"], json!(true));
        feed.rested(Rest::default(), false);
        let reply = run(watch(&feed, &args));
        assert_eq!(reply.structured["rest"]["asleep"], json!(true));
        assert_eq!(
            reply.structured["waited"],
            json!(false),
            "it was asleep already"
        );
        let text = reply.text.unwrap_or_default();
        assert!(text.contains("at rest and asleep"), "{text}");
    }

    #[test]
    fn a_rest_while_start_up_waits_on_an_answer_is_not_asleep_until_it_comes() {
        let waits = StartupWaits::new();
        let feed = ChangeFeed::with_waits(Arc::clone(&waits));
        feed.rested(Rest::default(), false);
        let asked = waits.begin("org.freedesktop.portal.Settings.ReadAll");
        let args = WatchArgs {
            until_asleep: true,
            wait_ms: Some(10),
            ..WatchArgs::default()
        };
        let reply = run(watch(&feed, &args));
        let told = &reply.structured["rest"];
        assert_eq!(told["at_rest"], json!(true), "the UI thread sleeps");
        assert_eq!(told["asleep"], json!(false), "but the answer will wake it");
        assert_eq!(
            told["waiting_on"][0]["what"],
            json!("org.freedesktop.portal.Settings.ReadAll")
        );
        let text = reply.text.unwrap_or_default();
        assert!(
            text.contains("start-up waits on org.freedesktop.portal.Settings.ReadAll"),
            "{text}"
        );
        // The answer coming ends a watch that waits for it.
        let answered = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            drop(asked);
        });
        let reply = run(watch(
            &feed,
            &WatchArgs {
                wait_ms: Some(5000),
                ..args
            },
        ));
        answered.join().unwrap();
        assert_eq!(reply.structured["rest"]["asleep"], json!(true));
        assert_eq!(reply.structured["rest"]["waiting_on"], json!([]));
    }

    fn items(handles: &[&str]) -> Vec<String> {
        handles.iter().map(|h| (*h).to_owned()).collect()
    }

    #[test]
    fn a_watch_of_an_item_wakes_only_when_that_item_is_drawn_again() {
        let feed = ChangeFeed::new();
        let args = WatchArgs {
            items: items(&["@1.1"]),
            since: Some(Since {
                items: Some([("@1.1".to_owned(), 0)].into()),
                ..Since::default()
            }),
            topics: vec![Topic::Items],
            wait_ms: Some(5_000),
            ..WatchArgs::default()
        };
        let reply = run(async {
            let painter = async {
                tokio::time::sleep(Duration::from_millis(10)).await;
                // Followed by another watch, drawn: not this one's item.
                feed.follow(&items(&["@2.1"]), Instant::now());
                feed.drawn_again(&items(&["@2.1"]));
                tokio::time::sleep(Duration::from_millis(10)).await;
                feed.drawn_again(&items(&["@1.1", "@2.1"]));
            };
            let (reply, ()) = tokio::join!(watch(&feed, &args), painter);
            reply
        });
        assert_eq!(reply.structured["changed"], json!(["items"]));
        assert_eq!(reply.structured["waited"], json!(true));
        assert_eq!(reply.structured["counts"]["items"], json!({"@1.1": 1}));
    }

    #[test]
    fn items_are_followed_while_asked_about_and_at_most_sixteen() {
        let feed = ChangeFeed::new();
        let start = Instant::now();
        let first: Vec<String> = (0..MAX_ITEMS).map(|n| format!("@{n}.1")).collect();
        feed.follow(&first, start);
        feed.follow(&items(&["@0.1"]), start + Duration::from_secs(1));
        // One more than there is room for: the one asked about longest
        // ago goes, not the one asked about again.
        feed.follow(&items(&["@99.1"]), start + Duration::from_secs(2));
        let now = feed.followed_items();
        assert_eq!(now.len(), MAX_ITEMS);
        assert!(now.contains(&"@0.1".to_owned()) && now.contains(&"@99.1".to_owned()));
        // A minute without being asked about lets an item go.
        feed.follow(
            &items(&["@99.1"]),
            start + KEEP_ITEM + Duration::from_millis(1500),
        );
        assert_eq!(feed.followed_items(), items(&["@99.1"]));
    }
}
