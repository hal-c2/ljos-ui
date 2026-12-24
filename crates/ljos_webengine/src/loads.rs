//! What Chromium says of a view's main frame, as the loads the view hears
//! of.
//!
//! Chromium tells of a load in pieces, each naming an address: a navigation
//! is about to go, it is in (committed), its page is done, it came to
//! nothing, the frame as a whole started or stopped loading. The page before
//! goes on until the next one is in, so pieces of two loads come mixed, and
//! two loads can be of one address. The rules that make those into one start
//! and one end for each load live here, apart from CEF's handlers
//! (`cef.rs`), so they are tested without a browser.

use crate::backend::{Event, LoadStatus};

/// Chromium's code of a load that was stopped.
const ERR_ABORTED: i32 = -3;
/// Chromium's `net::ERR_HTTP_RESPONSE_CODE_FAILURE`.
const ERR_HTTP_RESPONSE_CODE_FAILURE: i32 = -379;
/// `WebEngineLoadingInfo.HttpStatusCodeDomain`.
const HTTP_STATUS: i32 = 7;

/// Whether `a` and `b`, as a view and Chromium write them, are one URL.
pub(crate) fn same_url(a: &str, b: &str) -> bool {
    a == b || matches!((url::Url::parse(a), url::Url::parse(b)), (Ok(a), Ok(b)) if a == b)
}

/// The load the view was told began and not yet how it ended.
#[derive(Debug)]
struct Told {
    url: String,
    /// Where a server's redirects took it, which is how Chromium names it
    /// from then on.
    at: String,
    /// The view was given this address, and its `url` says so from then on.
    by_view: bool,
    /// Its page is the one in the frame.
    is_in: bool,
    /// A load of this address was stopped, and it may be this one or another
    /// of the same address: the frame stopping says which.
    stopped: bool,
    /// The browser is told to stop the request on its way, to be asked for
    /// the page anew: the frame stopping once is no end of this load.
    halted: bool,
}

/// A load the view was told ended, or was never told of, that Chromium may
/// still have a word on.
#[derive(Debug)]
struct Gone {
    url: String,
    /// It was still on its way, so its page may come in yet.
    may_come: bool,
}

/// The loads of a view's main frame, as their pieces come.
#[derive(Debug, Default)]
pub(crate) struct Loads {
    told: Option<Told>,
    /// Where the page is taking itself while its own load is still going:
    /// it stays the page shown, and its load the one under way, until the
    /// next page is in or its own is done.
    next: Option<String>,
    gone: Vec<Gone>,
    /// Chromium says the frame is loading: the page, a frame in it, or the
    /// next page.
    busy: bool,
    /// The HTTP status the page on its way came with.
    status: Option<i32>,
    /// Where the page shown is, as the view names it; none was before the
    /// first.
    shown: Option<String>,
    /// The page the view asked for last.
    asked: Option<String>,
    /// How often the view was told to stop: a load the browser is told to
    /// stop is under way until it says so.
    stops: u32,
}

/// How things were as a reload of the first page began, before the view was
/// asked about it: what its handlers do, they do to that load.
#[derive(Debug)]
pub(crate) struct Reloading {
    pub(crate) url: String,
    waiting: bool,
    stops: u32,
}

/// What is left to do for a reload of the first page, the view asked.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Reload {
    /// The view went elsewhere, or stopped the load, as it was asked.
    Nothing,
    /// The page is gone to anew: no load of it is on its way.
    Go,
    /// The load on its way asks for its page once more ([`Loads::again`]).
    Again,
    /// The load on its way is stopped, the reload being rejected.
    Stop,
    /// Rejected with no load on its way ([`Loads::rejected`]).
    Reject,
}

impl Loads {
    /// The view goes to `url`: that load begins, in place of any other.
    pub(crate) fn go(&mut self, url: &str) -> Vec<Event> {
        if let Some(next) = self.next.take() {
            self.gone.push(Gone {
                url: next,
                may_come: true,
            });
        }
        self.status = None;
        self.asked = Some(url.to_owned());
        let mut out = Vec::new();
        self.tell(url, true, &mut out);
        out
    }

    /// The frame goes to `url` and the view let it: by itself (a link, a
    /// script, the history), or as Chromium writes the address the view was
    /// given, when it writes it differently (`rewritten`).
    pub(crate) fn leaving(&mut self, url: &str, rewritten: bool) -> Vec<Event> {
        self.status = None;
        let mut out = Vec::new();
        if let Some(told) = self.told.as_mut().filter(|t| !t.is_in)
            && (rewritten || told.is(url))
        {
            url.clone_into(&mut told.at);
        } else if self.told.is_none() && self.busy {
            self.tell(url, false, &mut out);
        } else {
            self.next = Some(url.to_owned());
        }
        out
    }

    /// The server sends the load on its way to `url` instead.
    pub(crate) fn redirected(&mut self, url: &str) {
        if let Some(next) = &mut self.next {
            url.clone_into(next);
        } else if let Some(told) = self.told.as_mut().filter(|t| !t.is_in) {
            url.clone_into(&mut told.at);
        }
    }

    /// The view kept the frame from going to `url`, a redirect of the load
    /// on its way or somewhere the page wanted.
    pub(crate) fn rejected(&mut self, url: &str, redirect: bool) -> Vec<Event> {
        let mut out = Vec::new();
        if redirect && self.next.take().is_none() {
            if self.told.as_ref().is_some_and(|t| !t.is_in) {
                self.end_with(url, LoadStatus::Stopped, ERR_ABORTED, &mut out);
            }
        } else if self.told.is_none() {
            // It stops before it starts: the view hears of both.
            self.tell(url, false, &mut out);
            self.end_with(url, LoadStatus::Stopped, ERR_ABORTED, &mut out);
        }
        self.gone.push(Gone {
            url: url.to_owned(),
            may_come: false,
        });
        out
    }

    /// The server answered the load on its way with `status`.
    pub(crate) fn answered(&mut self, status: i32) {
        self.status = Some(status);
    }

    /// The page at `url` is in the frame, in place of the one before.
    pub(crate) fn came_in(&mut self, url: &str) -> Vec<Event> {
        let mut out = Vec::new();
        self.shown = Some(url.to_owned());
        let is_next = self.next.as_deref().is_some_and(|n| same_url(n, url));
        let of_told = match &self.told {
            Some(t) if t.is_in => false,
            Some(t) if t.is(url) => true,
            // One the view was told had stopped was too far on its way.
            Some(_)
                if self
                    .gone
                    .iter()
                    .any(|g| g.may_come && same_url(&g.url, url)) =>
            {
                return out;
            }
            // An address the view and Chromium write differently.
            Some(_) => !is_next,
            None => false,
        };
        if is_next {
            self.next = None;
        }
        if !of_told {
            // A page nobody announced: it has a start as any other.
            self.tell(url, false, &mut out);
        }
        if let Some(told) = &mut self.told {
            told.is_in = true;
            told.stopped = false;
            told.halted = false;
        }
        self.gone.clear();
        out
    }

    /// The page shown is at `url`: a new page, or the same one moved within
    /// itself.
    pub(crate) fn at(&mut self, url: &str) -> Vec<Event> {
        self.shown = Some(url.to_owned());
        // The view's `url` is where it was told to go from the moment it
        // was, not where the page before still is.
        let heading = self.told.as_ref();
        if heading.is_some_and(|t| t.by_view && !t.is_in && !t.is(url)) {
            return Vec::new();
        }
        vec![Event::Url(url.to_owned())]
    }

    /// The page in the frame is done, at `url` by now, with the HTTP status
    /// `code`. While the next page is on its way that is the one before.
    pub(crate) fn finished(&mut self, url: &str, code: i32) -> Vec<Event> {
        let mut out = Vec::new();
        if self.told.as_ref().is_some_and(|t| t.is_in) {
            let (status, domain) = match code {
                400.. => (LoadStatus::Failed, HTTP_STATUS),
                0 => (LoadStatus::Succeeded, 0),
                1.. => (LoadStatus::Succeeded, HTTP_STATUS),
                // Chromium's code of an error that came once it was in.
                _ => return self.failed(url, code, url),
            };
            self.end(url, status, code, String::new(), domain, &mut out);
        }
        out
    }

    /// A load of `url` came to nothing, with Chromium's `code`; the frame is
    /// at `shown` meanwhile.
    pub(crate) fn failed(&mut self, url: &str, code: i32, shown: &str) -> Vec<Event> {
        let mut out = Vec::new();
        if code == ERR_ABORTED {
            self.stopped(url, shown, &mut out);
            return out;
        }
        let of_told = self.told.as_ref().is_some_and(|t| t.is(url));
        if !of_told {
            if self.is_gone(url) {
                return out;
            }
            let is_next = self.next.as_deref().is_some_and(|n| same_url(n, url));
            if is_next {
                self.next = None;
            }
            if is_next || self.told.is_none() {
                self.tell(url, false, &mut out);
            }
        }
        // A server's error page with nothing in it: the load failed with
        // the status the server gave, as one with a body does.
        if code == ERR_HTTP_RESPONSE_CODE_FAILURE
            && let Some(status) = self.status.filter(|s| *s >= 400)
        {
            if self.told.as_ref().is_some_and(|t| t.by_view) {
                self.shown = Some(url.to_owned());
            }
            self.end(
                url,
                LoadStatus::Failed,
                status,
                String::new(),
                HTTP_STATUS,
                &mut out,
            );
            return out;
        }
        // Chromium keeps the address of the page before; a view shows the
        // page that failed, as qml6 does.
        self.shown = Some(url.to_owned());
        out.push(Event::Url(url.to_owned()));
        self.end_with(url, LoadStatus::Failed, code, &mut out);
        out
    }

    /// A load of `url` was stopped: by the view, by the page, by another in
    /// its place, or because it has nothing to show (a download).
    fn stopped(&mut self, url: &str, shown: &str, out: &mut Vec<Event>) {
        let gone = self.gone.iter().position(|g| same_url(&g.url, url));
        let is_next = self.next.as_deref().is_some_and(|n| same_url(n, url));
        match &mut self.told {
            Some(t) if t.is_in => {
                // What is gone since the page came in was rejected: that
                // much is said of it once, and may be of the page's own
                // address (a reload).
                if let Some(rejected) = gone {
                    self.gone.swap_remove(rejected);
                    t.stopped |= t.is(url);
                    return;
                }
                // Its address moves with the page's own history.
                if t.is(url) || same_url(url, shown) {
                    self.end_with(url, LoadStatus::Stopped, ERR_ABORTED, out);
                } else if is_next {
                    self.next = None;
                }
            }
            Some(t) if gone.is_some() => t.stopped |= t.is(url),
            // The page before, still loading while this one is on its way.
            Some(t) if !t.is(url) && same_url(url, shown) => {}
            Some(_) => self.end_with(url, LoadStatus::Stopped, ERR_ABORTED, out),
            None if is_next => self.next = None,
            None => {}
        }
    }

    /// Chromium started or stopped loading the frame, which is at `url`.
    pub(crate) fn loading(&mut self, busy: bool, url: &str) -> Vec<Event> {
        let mut out = Vec::new();
        self.busy = busy;
        let next = self.next.take();
        if let Some(told) = &mut self.told
            && std::mem::take(&mut told.halted)
            && !busy
        {
            // What was said of the request before may still come late, so
            // it stays gone.
            told.stopped = false;
            return out;
        }
        if busy {
            // Where to is not said here, and the frame's address is still
            // the page's before: the load is told of once it is known. A
            // URL within the page, or a frame in it, is no load of its own.
            match next {
                Some(next) if self.told.is_none() => self.tell(&next, false, &mut out),
                next => self.next = next,
            }
            return out;
        }
        self.gone.clear();
        // Nothing said how the load ended. The page in the frame is done,
        // or the address was one within it; any other never came.
        let came = |t: &Told| !t.stopped && (t.is_in || t.is(url));
        if self.told.as_ref().is_some_and(|t| !came(t)) {
            let of = self.told.as_ref().map(|t| t.url.clone());
            let of = of.unwrap_or_default();
            self.end_with(&of, LoadStatus::Stopped, ERR_ABORTED, &mut out);
        } else {
            self.end(
                url,
                LoadStatus::Succeeded,
                200,
                String::new(),
                HTTP_STATUS,
                &mut out,
            );
        }
        out
    }

    /// The load the view was told of ends before Chromium was asked for it.
    pub(crate) fn dropped(&mut self, url: &str, status: LoadStatus, code: i32) -> Vec<Event> {
        let mut out = Vec::new();
        self.end_with(url, status, code, &mut out);
        out
    }

    /// Whether anything of the main frame is loading.
    pub(crate) fn under_way(&self) -> bool {
        self.told.is_some() || self.busy
    }

    /// The page the view asked for last, while none was ever shown: a reload
    /// is of that one, as the browser has nothing of the view's to load
    /// again.
    pub(crate) fn first_page(&self) -> Option<String> {
        self.asked.clone().filter(|_| self.shown.is_none())
    }

    /// The first page's reload, about to be asked of the view.
    pub(crate) fn reloading(&self) -> Option<Reloading> {
        Some(Reloading {
            url: self.first_page()?,
            waiting: self.waiting(),
            stops: self.stops,
        })
    }

    /// The view was asked about `reload` and lets it go on, or not (`goes`).
    pub(crate) fn reload(&self, reload: &Reloading, goes: bool) -> Reload {
        if self.first_page().as_deref() != Some(reload.url.as_str()) {
            return Reload::Nothing;
        }
        // The load it was to ask for once more was stopped meanwhile, or is
        // being. A load that had stopped before is what a reload brings back.
        if reload.waiting && self.stops != reload.stops {
            return Reload::Nothing;
        }
        match (goes, self.waiting()) {
            (true, false) => Reload::Go,
            (true, true) => Reload::Again,
            (false, true) => Reload::Stop,
            (false, false) => Reload::Reject,
        }
    }

    /// The view is told to stop what it loads.
    pub(crate) fn stopping(&mut self) {
        self.stops = self.stops.wrapping_add(1);
        if let Some(told) = &mut self.told {
            told.halted = false;
        }
    }

    /// Whether a page of the view's was ever in the frame.
    pub(crate) fn showing(&self) -> bool {
        self.shown.is_some()
    }

    /// Whether a page is on its way and not in yet.
    pub(crate) fn waiting(&self) -> bool {
        self.told.as_ref().is_some_and(|t| !t.is_in)
    }

    /// The first page, if it is still on its way, is asked for once more. It
    /// stays the one load it was: what comes of the request before is no end
    /// of it, and it starts from its own address, not from where that one was
    /// redirected to.
    // Qt 6.11: a reload of a page that is not in yet sends its request again
    // and tells of no other load.
    pub(crate) fn again(&mut self) {
        let Some(told) = self.told.as_mut().filter(|t| !t.is_in) else {
            return;
        };
        if self.shown.is_some() {
            return;
        }
        let at = std::mem::replace(&mut told.at, told.url.clone());
        for url in [told.url.clone(), at] {
            self.gone.push(Gone {
                url,
                may_come: true,
            });
        }
        self.status = None;
    }

    /// [`Loads::again`], by a browser told to stop the request on its way
    /// and then to go to the page as if for the first time.
    pub(crate) fn anew(&mut self) {
        self.again();
        if let Some(told) = self.told.as_mut().filter(|t| !t.is_in) {
            told.halted = true;
        }
    }

    fn is_gone(&self, url: &str) -> bool {
        self.gone.iter().any(|g| same_url(&g.url, url))
    }

    /// The view hears that the load of `url` began. One that another
    /// replaces was stopped.
    fn tell(&mut self, url: &str, by_view: bool, out: &mut Vec<Event>) {
        let new = Told {
            url: url.to_owned(),
            at: url.to_owned(),
            by_view,
            is_in: false,
            stopped: false,
            halted: false,
        };
        if let Some(old) = self.told.replace(new) {
            out.push(ended(&old.url, LoadStatus::Stopped, ERR_ABORTED));
            for url in [old.url, old.at] {
                self.gone.push(Gone {
                    url,
                    may_come: !old.is_in,
                });
            }
        }
        out.push(Event::LoadStarted {
            url: url.to_owned(),
        });
    }

    fn end_with(&mut self, url: &str, status: LoadStatus, code: i32, out: &mut Vec<Event>) {
        let (error, domain) = (crate::errors::name(code), crate::errors::domain(code));
        self.end(url, status, code, error, domain, out);
    }

    /// The view hears how the load it was told of ended, and that the one
    /// the page went on to meanwhile began.
    fn end(
        &mut self,
        url: &str,
        status: LoadStatus,
        code: i32,
        error: String,
        domain: i32,
        out: &mut Vec<Event>,
    ) {
        let Some(old) = self.told.take() else {
            return;
        };
        // The view said it was at the page that did not come: it is still
        // at the one before.
        if status == LoadStatus::Stopped
            && old.by_view
            && !old.is_in
            && let Some(shown) = &self.shown
        {
            out.push(Event::Url(shown.clone()));
        }
        out.push(Event::LoadEnded {
            url: url.to_owned(),
            status,
            code,
            error,
            domain,
        });
        if self.busy
            && let Some(next) = self.next.take()
        {
            // The two may be of one address: a word on the one that ended
            // is not the other's.
            self.gone.push(Gone {
                url: old.at,
                may_come: false,
            });
            self.tell(&next, false, out);
        }
    }
}

impl Told {
    fn is(&self, url: &str) -> bool {
        same_url(&self.url, url) || same_url(&self.at, url)
    }
}

fn ended(url: &str, status: LoadStatus, code: i32) -> Event {
    Event::LoadEnded {
        url: url.to_owned(),
        status,
        code,
        error: crate::errors::name(code),
        domain: crate::errors::domain(code),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "http://127.0.0.1:8000/a";
    const B: &str = "http://127.0.0.1:8000/b";
    const C: &str = "http://127.0.0.1:8000/c";

    /// What the view hears, a load's end with its status and code and its
    /// address by the last part of the path.
    #[derive(Default)]
    struct Heard {
        loads: Loads,
        said: Vec<String>,
    }

    impl Heard {
        fn step(&mut self, step: impl FnOnce(&mut Loads) -> Vec<Event>) -> &mut Self {
            let short = |url: &str| url.rsplit('/').next().unwrap_or_default().to_owned();
            for event in step(&mut self.loads) {
                self.said.push(match event {
                    Event::LoadStarted { url } => format!("start {}", short(&url)),
                    Event::LoadEnded {
                        url, status, code, ..
                    } => format!("{status:?} {} {code}", short(&url)),
                    Event::Url(url) => format!("at {}", short(&url)),
                    other => format!("{other:?}"),
                });
            }
            self
        }

        fn go(&mut self, url: &str) -> &mut Self {
            self.step(|l| l.go(url))
        }

        /// What Chromium says as the page at `url` comes in and is done.
        fn arrives(&mut self, url: &str) -> &mut Self {
            self.step(|l| l.came_in(url))
                .step(|l| l.finished(url, 200))
                .step(|l| l.loading(false, url))
        }

        /// The view shows the page at `url`, and what it heard of that is
        /// let go.
        fn showing(url: &str) -> Heard {
            let mut heard = Heard::default();
            heard
                .go(url)
                .step(|l| l.loading(true, ""))
                .arrives(url)
                .says(&[
                    &format!("start {}", &url[url.len() - 1..]),
                    &format!("Succeeded {} 200", &url[url.len() - 1..]),
                ]);
            heard
        }

        /// What was heard since asked last is `want`.
        #[track_caller]
        fn says(&mut self, want: &[&str]) {
            assert_eq!(std::mem::take(&mut self.said), want);
        }
    }

    #[test]
    fn the_late_end_of_the_page_before_is_not_the_new_load_s() {
        let mut heard = Heard::default();
        heard
            .go(A)
            .step(|l| l.loading(true, ""))
            .step(|l| l.came_in(A))
            .go(B)
            .step(|l| l.finished(A, 200))
            .says(&["start a", "Stopped a -3", "start b"]);
        assert!(heard.loads.under_way());
        heard.arrives(B).says(&["Succeeded b 200"]);
        assert!(!heard.loads.under_way());
    }

    #[test]
    fn the_late_stop_of_the_page_before_is_not_the_new_load_s() {
        let mut heard = Heard::default();
        heard
            .go(A)
            .step(|l| l.loading(true, ""))
            .step(|l| l.came_in(A))
            .go(B)
            .step(|l| l.failed(A, -3, A))
            .arrives(B)
            .says(&["start a", "Stopped a -3", "start b", "Succeeded b 200"]);
    }

    /// A page too far on its way to stop comes in although the view went
    /// elsewhere: it was said to have stopped, and the next one is still on
    /// its way.
    #[test]
    fn a_replaced_page_that_still_comes_in_is_not_the_new_one() {
        let mut heard = Heard::default();
        heard
            .go(A)
            .step(|l| l.loading(true, ""))
            .go(B)
            .step(|l| l.came_in(A))
            .step(|l| l.finished(A, 200))
            .says(&["start a", "Stopped a -3", "start b"]);
        heard.arrives(B).says(&["Succeeded b 200"]);
    }

    #[test]
    fn two_loads_of_one_address_each_end_once() {
        // The first is on its way, and stopping it is said late.
        let mut heard = Heard::default();
        heard
            .go(A)
            .step(|l| l.loading(true, ""))
            .go(A)
            .step(|l| l.failed(A, -3, ""))
            .says(&["start a", "Stopped a -3", "start a"]);
        heard.arrives(A).says(&["Succeeded a 200"]);
        // The first page is in and not done.
        let mut heard = Heard::default();
        heard
            .go(A)
            .step(|l| l.loading(true, ""))
            .step(|l| l.came_in(A))
            .go(A)
            .step(|l| l.finished(A, 200))
            .says(&["start a", "Stopped a -3", "start a"]);
        heard.arrives(A).says(&["Succeeded a 200"]);
    }

    #[test]
    fn the_second_load_of_an_address_stopped_says_so_once() {
        let mut heard = Heard::default();
        heard
            .go(A)
            .step(|l| l.loading(true, ""))
            .go(A)
            .step(|l| l.failed(A, -3, ""))
            .step(|l| l.failed(A, -3, ""))
            .step(|l| l.loading(false, ""))
            .says(&["start a", "Stopped a -3", "start a", "Stopped a -3"]);
    }

    #[test]
    fn a_link_s_load_is_of_the_page_it_goes_to() {
        let mut heard = Heard::showing(A);
        heard
            .step(|l| l.loading(true, A))
            .step(|l| l.leaving(B, false))
            .arrives(B)
            .says(&["start b", "Succeeded b 200"]);
        // Chromium may ask first and start loading after.
        heard
            .step(|l| l.leaving(C, false))
            .step(|l| l.loading(true, B))
            .arrives(C)
            .says(&["start c", "Succeeded c 200"]);
    }

    /// Chromium asks nobody about some pages (`about:blank`): the page
    /// that comes in still has its start and its end.
    #[test]
    fn a_page_nobody_announced_starts_as_it_comes_in() {
        let mut heard = Heard::showing(A);
        heard
            .step(|l| l.loading(true, A))
            .arrives(B)
            .says(&["start b", "Succeeded b 200"]);
    }

    #[test]
    fn a_page_that_goes_on_before_it_is_done_ends_and_the_next_one_begins() {
        // It is cut short by the next one coming in,
        let mut heard = Heard::default();
        heard
            .go(A)
            .step(|l| l.loading(true, ""))
            .step(|l| l.came_in(A))
            .step(|l| l.leaving(B, false))
            .says(&["start a"]);
        heard.step(|l| l.failed(A, -3, A)).arrives(B).says(&[
            "Stopped a -3",
            "start b",
            "Succeeded b 200",
        ]);
        // with nothing said of that,
        let mut heard = Heard::default();
        heard
            .go(A)
            .step(|l| l.loading(true, ""))
            .step(|l| l.came_in(A))
            .step(|l| l.leaving(B, false))
            .arrives(B)
            .says(&["start a", "Stopped a -3", "start b", "Succeeded b 200"]);
        // or is done while the next one is on its way.
        let mut heard = Heard::default();
        heard
            .go(A)
            .step(|l| l.loading(true, ""))
            .step(|l| l.came_in(A))
            .step(|l| l.leaving(B, false))
            .step(|l| l.finished(A, 200))
            .arrives(B)
            .says(&["start a", "Succeeded a 200", "start b", "Succeeded b 200"]);
    }

    #[test]
    fn a_page_reloaded_before_it_is_done_loads_twice() {
        let mut heard = Heard::default();
        heard
            .go(A)
            .step(|l| l.loading(true, ""))
            .step(|l| l.came_in(A))
            .step(|l| l.leaving(A, false))
            .step(|l| l.failed(A, -3, A))
            .arrives(A)
            .says(&["start a", "Stopped a -3", "start a", "Succeeded a 200"]);
    }

    /// A link to a download, or to nothing, leaves the page and its load
    /// where they were.
    #[test]
    fn a_link_that_comes_to_nothing_leaves_the_page_loading() {
        let mut heard = Heard::default();
        heard
            .go(A)
            .step(|l| l.loading(true, ""))
            .step(|l| l.came_in(A))
            .step(|l| l.leaving(B, false))
            .step(|l| l.failed(B, -3, A))
            .step(|l| l.finished(A, 200))
            .step(|l| l.loading(false, A))
            .says(&["start a", "Succeeded a 200"]);
        // Once the page is done, the link's load is one of its own.
        heard
            .step(|l| l.loading(true, A))
            .step(|l| l.leaving(B, false))
            .step(|l| l.failed(B, -3, A))
            .step(|l| l.loading(false, A))
            .says(&["start b", "Stopped b -3"]);
    }

    #[test]
    fn a_url_within_the_page_or_a_frame_in_it_is_no_load() {
        let mut heard = Heard::showing(A);
        heard
            .step(|l| l.loading(true, A))
            .step(|l| l.loading(false, A))
            .says(&[]);
        // One the view was given is told as it is asked for, so it ends.
        let inside = "http://127.0.0.1:8000/a#x";
        heard
            .go(inside)
            .step(|l| l.loading(true, A))
            .step(|l| l.loading(false, inside))
            .says(&["start a#x", "Succeeded a#x 200"]);
    }

    #[test]
    fn a_redirect_ends_where_it_led() {
        let mut heard = Heard::showing(A);
        let redirected = |l: &mut Loads| {
            l.redirected(C);
            Vec::new()
        };
        heard
            .go(B)
            .step(|l| l.loading(true, A))
            .step(redirected)
            .arrives(C)
            .says(&["start b", "Succeeded c 200"]);
        // Replaced after the redirect, Chromium says the redirect's address
        // stopped, which is not the load in its place.
        heard
            .go(B)
            .step(|l| l.loading(true, C))
            .step(redirected)
            .go(A)
            .step(|l| l.failed(C, -3, C))
            .arrives(A)
            .says(&["start b", "Stopped b -3", "start a", "Succeeded a 200"]);
    }

    #[test]
    fn a_failed_load_ends_once_and_its_page_is_the_view_s() {
        let mut heard = Heard::showing(A);
        heard
            .go(B)
            .step(|l| l.loading(true, A))
            .step(|l| l.failed(B, -102, A))
            // The browser's own page about it is done.
            .step(|l| l.finished(B, 0))
            .step(|l| l.loading(false, B))
            .says(&["start b", "at b", "Failed b -102"]);
        // A link to it, and one while the page is still loading.
        heard
            .step(|l| l.loading(true, B))
            .step(|l| l.leaving(C, false))
            .step(|l| l.failed(C, -102, B))
            .step(|l| l.loading(false, C))
            .says(&["start c", "at c", "Failed c -102"]);
        heard
            .go(A)
            .step(|l| l.loading(true, C))
            .step(|l| l.came_in(A))
            .step(|l| l.leaving(B, false))
            .step(|l| l.failed(B, -102, A))
            .step(|l| l.loading(false, B))
            .says(&[
                "start a",
                "Stopped a -3",
                "start b",
                "at b",
                "Failed b -102",
            ]);
    }

    #[test]
    fn a_server_s_error_is_the_load_s_that_got_it() {
        let mut heard = Heard::showing(A);
        let answered = |l: &mut Loads| {
            l.answered(404);
            Vec::new()
        };
        heard
            .go(B)
            .step(|l| l.loading(true, A))
            .step(answered)
            .step(|l| l.failed(B, -379, A))
            .step(|l| l.loading(false, B))
            .says(&["start b", "Failed b 404"]);
        // With a body it comes in as any page does.
        heard
            .go(C)
            .step(|l| l.loading(true, B))
            .step(answered)
            .step(|l| l.came_in(C))
            .step(|l| l.finished(C, 404))
            .step(|l| l.loading(false, C))
            .says(&["start c", "Failed c 404"]);
    }

    #[test]
    fn a_page_stopped_after_it_moved_within_itself_was_stopped() {
        let mut heard = Heard::default();
        heard
            .go(A)
            .step(|l| l.loading(true, ""))
            .step(|l| l.came_in(A))
            .step(|l| l.failed(B, -3, B))
            .step(|l| l.finished(B, -3))
            .step(|l| l.loading(false, B))
            .says(&["start a", "Stopped b -3"]);
    }

    #[test]
    fn what_the_view_rejects_stops_and_what_went_on_goes_on() {
        // A link: it stops before it starts.
        let mut heard = Heard::showing(A);
        heard
            .step(|l| l.loading(true, A))
            .step(|l| l.rejected(B, false))
            .step(|l| l.failed(B, -3, A))
            .step(|l| l.loading(false, A))
            .says(&["start b", "Stopped b -3"]);
        // A link of a page still loading, which goes on loading.
        heard
            .go(C)
            .step(|l| l.loading(true, A))
            .step(|l| l.came_in(C))
            .step(|l| l.rejected(B, false))
            .step(|l| l.failed(B, -3, C))
            .step(|l| l.finished(C, 200))
            .step(|l| l.loading(false, C))
            .says(&["start c", "Succeeded c 200"]);
        // Where a server sends the load the view asked for.
        heard
            .go(A)
            .step(|l| l.loading(true, C))
            .step(|l| l.rejected(B, true))
            .step(|l| l.failed(B, -3, C))
            .step(|l| l.loading(false, C))
            .says(&["start a", "at c", "Stopped b -3"]);
        // The page itself, again, while it is still loading: that goes on,
        heard
            .go(B)
            .step(|l| l.loading(true, C))
            .step(|l| l.came_in(B))
            .step(|l| l.rejected(B, false))
            .step(|l| l.failed(B, -3, B))
            .step(|l| l.finished(B, 200))
            .step(|l| l.loading(false, B))
            .says(&["start b", "Succeeded b 200"]);
        // unless it is stopped too.
        heard
            .go(A)
            .step(|l| l.loading(true, B))
            .step(|l| l.came_in(A))
            .step(|l| l.rejected(A, false))
            .step(|l| l.failed(A, -3, A))
            .step(|l| l.failed(A, -3, A))
            .step(|l| l.loading(false, A))
            .says(&["start a", "Stopped a -3"]);
    }

    /// The view's `url` is where it was told to go from then on; when that
    /// page never comes it is the page's shown again.
    #[test]
    fn a_stopped_load_leaves_the_view_at_the_page_shown() {
        let mut heard = Heard::showing(A);
        heard
            .step(|l| l.at(A))
            .go(B)
            .step(|l| l.loading(true, A))
            // The page before moves within itself meanwhile.
            .step(|l| l.at("http://127.0.0.1:8000/a#x"))
            .step(|l| l.failed(B, -3, A))
            .step(|l| l.loading(false, A))
            .says(&["at a", "start b", "at a#x", "Stopped b -3"]);
        // Nobody said it was stopped, and it did not come (a download).
        heard
            .go(C)
            .step(|l| l.loading(true, A))
            .step(|l| l.loading(false, A))
            .says(&["start c", "at a#x", "Stopped c -3"]);
        // The page's own never was the view's address.
        heard
            .step(|l| l.loading(true, A))
            .step(|l| l.leaving(C, false))
            .step(|l| l.failed(C, -3, A))
            .says(&["start c", "Stopped c -3"]);
        // One in its place is where the view is.
        heard.go(B).go(C).step(|l| l.failed(B, -3, A)).says(&[
            "start b",
            "Stopped b -3",
            "start c",
        ]);
        // One that came in and was cut short is the page shown.
        heard
            .step(|l| l.came_in(C))
            .step(|l| l.at(C))
            .step(|l| l.failed(C, -3, C))
            .says(&["at c", "Stopped c -3"]);
    }

    /// `view-source:` is asked of the browser, which goes to the page.
    #[test]
    fn an_address_the_browser_rewrites_is_one_load() {
        let source = "view-source:http://127.0.0.1:8000/b";
        let mut heard = Heard::showing(A);
        heard
            .go(source)
            .step(|l| l.loading(true, A))
            .step(|l| l.leaving(B, true))
            .step(|l| l.came_in(B))
            .step(|l| l.at(source))
            .step(|l| l.finished(B, 200))
            .step(|l| l.loading(false, B))
            .says(&["start b", "at b", "Succeeded b 200"]);
        heard
            .go(source)
            .step(|l| l.leaving(B, true))
            .step(|l| l.failed(B, -102, A))
            .step(|l| l.loading(false, B))
            .says(&["start b", "at b", "Failed b -102"]);
    }

    /// What the page wanted is stopped as the view goes elsewhere: that is
    /// not the view's load.
    #[test]
    fn the_view_going_elsewhere_ends_the_link_s_load_and_not_its_own() {
        let mut heard = Heard::showing(A);
        heard
            .step(|l| l.loading(true, A))
            .step(|l| l.leaving(B, false))
            .go(C)
            .step(|l| l.failed(B, -3, A))
            .arrives(C)
            .says(&["start b", "Stopped b -3", "start c", "Succeeded c 200"]);
        // The page was still loading, and its link was not told of.
        heard
            .go(A)
            .step(|l| l.loading(true, C))
            .step(|l| l.came_in(A))
            .step(|l| l.leaving(B, false))
            .go(C)
            .step(|l| l.failed(B, -3, A))
            .arrives(C)
            .says(&["start a", "Stopped a -3", "start c", "Succeeded c 200"]);
    }

    #[test]
    fn the_first_page_is_the_one_asked_for_last_until_one_is_in() {
        let mut loads = Loads::default();
        assert_eq!(loads.first_page(), None);
        loads.go(A);
        loads.loading(true, "");
        assert_eq!(loads.first_page().as_deref(), Some(A));
        // It never came: it is still the one to reload.
        loads.failed(A, -3, "");
        loads.loading(false, "");
        assert_eq!(loads.first_page().as_deref(), Some(A));
        loads.go(A);
        loads.came_in(A);
        assert_eq!(loads.first_page(), None);
    }

    /// The first page, asked for once more while it was on its way.
    fn asked_again() -> Heard {
        let mut heard = Heard::default();
        heard.go(A).step(|l| l.loading(true, ""));
        heard.loads.again();
        heard
    }

    #[test]
    fn a_first_page_reloaded_on_its_way_is_one_load() {
        // How the request before ended is said late.
        let mut heard = asked_again();
        heard
            .step(|l| l.failed(A, -3, ""))
            .arrives(A)
            .says(&["start a", "Succeeded a 200"]);
        let mut heard = asked_again();
        heard
            .step(|l| l.failed(A, -3, ""))
            .step(|l| l.failed(A, -102, ""))
            .says(&["start a", "at a", "Failed a -102"]);
        // Stopped after all.
        let mut heard = asked_again();
        heard
            .step(|l| l.failed(A, -3, ""))
            .step(|l| l.failed(A, -3, ""))
            .step(|l| l.loading(false, ""))
            .says(&["start a", "Stopped a -3"]);
        assert!(!heard.loads.under_way());
    }

    /// The first page, whose request the browser is told to stop before it
    /// is asked for the page anew.
    fn asked_anew() -> Heard {
        let mut heard = Heard::default();
        heard.go(A).step(|l| l.loading(true, ""));
        heard.loads.anew();
        heard
    }

    #[test]
    fn a_first_page_s_request_stopped_to_ask_anew_is_no_end_of_its_load() {
        let mut heard = asked_anew();
        heard
            .step(|l| l.failed(A, -3, ""))
            .step(|l| l.loading(false, ""));
        assert!(heard.loads.waiting(), "the page is still on its way");
        heard
            .step(|l| l.loading(true, ""))
            .arrives(A)
            .says(&["start a", "Succeeded a 200"]);
        assert!(!heard.loads.under_way());
        // The frame stopped and started before either was said.
        asked_anew()
            .step(|l| l.failed(A, -3, ""))
            .arrives(A)
            .says(&["start a", "Succeeded a 200"]);
        // Reloaded twice.
        let mut heard = asked_anew();
        heard
            .step(|l| l.failed(A, -3, ""))
            .step(|l| l.loading(false, ""))
            .step(|l| l.loading(true, ""));
        heard.loads.anew();
        heard
            .step(|l| l.failed(A, -3, ""))
            .step(|l| l.loading(false, ""))
            .step(|l| l.loading(true, ""))
            .arrives(A)
            .says(&["start a", "Succeeded a 200"]);
    }

    #[test]
    fn a_first_page_asked_for_anew_still_ends_as_any_other() {
        // The one asked for last is stopped, by the page or the network.
        let mut heard = asked_anew();
        heard
            .step(|l| l.failed(A, -3, ""))
            .step(|l| l.loading(false, ""))
            .step(|l| l.loading(true, ""))
            .step(|l| l.failed(A, -3, ""))
            .step(|l| l.loading(false, ""))
            .says(&["start a", "Stopped a -3"]);
        assert!(!heard.loads.under_way());
        // The view stops it before the browser says a word.
        let mut heard = asked_anew();
        heard.loads.stopping();
        heard
            .step(|l| l.failed(A, -3, ""))
            .step(|l| l.loading(false, ""))
            .says(&["start a", "Stopped a -3"]);
        // The view goes elsewhere: that load's end is its own.
        let mut heard = asked_anew();
        heard
            .go(B)
            .step(|l| l.failed(B, -3, ""))
            .step(|l| l.loading(false, ""))
            .says(&["start a", "Stopped a -3", "start b", "Stopped b -3"]);
    }

    #[test]
    fn a_first_page_reloaded_after_a_redirect_starts_from_its_own_address() {
        let mut heard = Heard::default();
        heard.go(A).step(|l| l.loading(true, "")).step(|l| {
            l.redirected(B);
            Vec::new()
        });
        heard.loads.again();
        heard
            .step(|l| l.failed(B, -3, ""))
            .step(|l| {
                l.redirected(C);
                Vec::new()
            })
            .arrives(C)
            .says(&["start a", "Succeeded c 200"]);
    }

    #[test]
    fn a_first_page_stopped_as_its_reload_is_asked_for_is_not_loaded() {
        for goes in [true, false] {
            // The browser was not asked for it yet: it stops at once.
            let mut heard = Heard::default();
            heard.go(A);
            let asked = heard.loads.reloading().unwrap();
            heard.loads.stopping();
            heard.step(|l| l.dropped(A, LoadStatus::Stopped, -3));
            assert_eq!(heard.loads.reload(&asked, goes), Reload::Nothing);
            // The browser says later that it did.
            let mut heard = Heard::default();
            heard.go(A).step(|l| l.loading(true, ""));
            let asked = heard.loads.reloading().unwrap();
            heard.loads.stopping();
            assert_eq!(heard.loads.reload(&asked, goes), Reload::Nothing);
            heard
                .step(|l| l.failed(A, -3, ""))
                .step(|l| l.loading(false, ""))
                .says(&["start a", "Stopped a -3"]);
        }
    }

    #[test]
    fn a_reload_of_the_first_page_does_what_the_view_answers() {
        let mut heard = Heard::default();
        assert!(heard.loads.reloading().is_none(), "there is no page yet");
        heard.go(A);
        let asked = heard.loads.reloading().unwrap();
        assert_eq!(heard.loads.reload(&asked, true), Reload::Again);
        assert_eq!(heard.loads.reload(&asked, false), Reload::Stop);
        // The view went elsewhere as it was asked.
        heard.go(B);
        assert_eq!(heard.loads.reload(&asked, true), Reload::Nothing);
        // Stopped before the reload, which brings it back, whatever the view
        // stops as it is asked: nothing is on its way.
        heard.loads.stopping();
        heard.step(|l| l.dropped(B, LoadStatus::Stopped, -3));
        let asked = heard.loads.reloading().unwrap();
        assert_eq!(heard.loads.reload(&asked, true), Reload::Go);
        assert_eq!(heard.loads.reload(&asked, false), Reload::Reject);
        heard.loads.stopping();
        assert_eq!(heard.loads.reload(&asked, true), Reload::Go);
    }

    /// A window a page opened loads its first page by itself; the view never
    /// asked for it, and the browser asks before it reloads.
    #[test]
    fn a_window_s_first_page_reloaded_on_its_way_is_one_load() {
        let mut heard = Heard::default();
        heard
            .step(|l| l.loading(true, ""))
            .step(|l| l.leaving(A, false));
        assert_eq!(heard.loads.first_page(), None);
        heard.loads.again();
        heard
            .step(|l| l.leaving(A, false))
            .step(|l| l.failed(A, -3, ""))
            .arrives(A)
            .says(&["start a", "Succeeded a 200"]);
    }

    /// A page that waited for a browser that was never made, or was stopped
    /// while it waited.
    #[test]
    fn a_page_the_browser_was_never_asked_for_ends_once() {
        let mut heard = Heard::default();
        heard
            .go(A)
            .step(|l| l.dropped(A, LoadStatus::Failed, -2))
            .step(|l| l.dropped(A, LoadStatus::Failed, -2))
            .says(&["start a", "Failed a -2"]);
        assert!(!heard.loads.under_way());
    }

    #[test]
    fn an_address_the_view_writes_its_own_way_is_the_same_page() {
        let mut heard = Heard::default();
        heard
            .go("http://127.0.0.1:8000")
            .step(|l| l.loading(true, ""))
            .step(|l| l.came_in("http://127.0.0.1:8000/"))
            .step(|l| l.finished("http://127.0.0.1:8000/", 200))
            .says(&["start 127.0.0.1:8000", "Succeeded  200"]);
    }
}
