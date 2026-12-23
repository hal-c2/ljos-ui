//! What a system's web view says of its page, as the seam's [`Event`]s.
//!
//! Android's WebView tells of a load in pieces (a start, the errors of the
//! main frame, a finish) and hands back a script's result as JSON. The
//! rules that make those into what `WebEngineView` reports live here, apart
//! from the Java calls (`system/android.rs`), so they are tested on any
//! machine.

use crate::backend::{Event, LoadStatus};
use crate::host::{HOST, POSTING};
use crate::types::{DEFERRED, DOCUMENT_READY, Script};

#[cfg(web_system)]
pub(crate) mod android;

/// Chromium's code of a load that was stopped.
const ERR_ABORTED: i32 = -3;

/// How a load failed, kept until the page finishes.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Failure {
    status: LoadStatus,
    code: i32,
    error: String,
    domain: i32,
}

/// The load of a view's main frame, as its pieces come.
#[derive(Debug, Default)]
pub(crate) struct Loads {
    /// The page whose load the view was told began and not yet how it ended.
    url: Option<String>,
    failure: Option<Failure>,
}

impl Loads {
    /// The main frame began to load `url`.
    pub(crate) fn started(&mut self, url: &str) -> Vec<Event> {
        let mut out = Vec::new();
        if let Some(old) = self.url.replace(url.to_owned()) {
            // A load that another replaces was stopped.
            out.push(stopped(old));
        }
        self.failure = None;
        out.push(Event::LoadStarted {
            url: url.to_owned(),
        });
        out.push(Event::Url(url.to_owned()));
        out
    }

    /// The main frame's load of `url` failed: `description` is what the
    /// system says (Chromium's error name on Android's WebView), `code` its
    /// `WebViewClient.ERROR_*`.
    pub(crate) fn failed(&mut self, url: &str, description: &str, code: i32) -> Vec<Event> {
        if self.url.is_none() {
            return Vec::new();
        }
        let code = net_code(description, code);
        self.failure = Some(if code == ERR_ABORTED {
            Failure {
                status: LoadStatus::Stopped,
                code,
                error: crate::errors::name(code),
                domain: crate::errors::domain(code),
            }
        } else {
            Failure {
                status: LoadStatus::Failed,
                code,
                error: crate::errors::name(code),
                domain: crate::errors::domain(code),
            }
        });
        // The view shows the page that failed, as qml6 does.
        vec![Event::Url(url.to_owned())]
    }

    /// The server answered the main frame with `status`, an error.
    pub(crate) fn http_failed(&mut self, status: i32) {
        if self.url.is_some() && self.failure.is_none() && status >= 400 {
            self.failure = Some(Failure {
                status: LoadStatus::Failed,
                code: status,
                error: String::new(),
                domain: HTTP_STATUS_DOMAIN,
            });
        }
    }

    /// The view asked the load under way to stop.
    pub(crate) fn stopping(&mut self) {
        if self.url.is_some() && self.failure.is_none() {
            self.failure = Some(Failure {
                status: LoadStatus::Stopped,
                code: ERR_ABORTED,
                error: crate::errors::name(ERR_ABORTED),
                domain: crate::errors::domain(ERR_ABORTED),
            });
        }
    }

    /// The main frame finished loading `url`; nothing when the view was
    /// told of no load (the system finishes the blank page it starts on).
    pub(crate) fn finished(&mut self, url: &str) -> Vec<Event> {
        let Some(started) = self.url.take() else {
            return Vec::new();
        };
        let url = if url.is_empty() {
            started
        } else {
            url.to_owned()
        };
        let event = match self.failure.take() {
            Some(f) => Event::LoadEnded {
                url,
                status: f.status,
                code: f.code,
                error: f.error,
                domain: f.domain,
                at: None,
            },
            // DECISION: Android's WebView says the HTTP status only of a
            // response that failed, so a load that succeeded reports 200,
            // which is what Chromium reports for files, `data:` pages and
            // pages a server answered.
            None => Event::LoadEnded {
                url,
                status: LoadStatus::Succeeded,
                code: 200,
                error: String::new(),
                domain: HTTP_STATUS_DOMAIN,
                at: None,
            },
        };
        vec![Event::Progress(1.0), event]
    }
}

/// `WebEngineLoadingInfo.HttpStatusCodeDomain`.
const HTTP_STATUS_DOMAIN: i32 = 7;

fn stopped(url: String) -> Event {
    Event::LoadEnded {
        url,
        status: LoadStatus::Stopped,
        code: ERR_ABORTED,
        error: crate::errors::name(ERR_ABORTED),
        domain: crate::errors::domain(ERR_ABORTED),
        at: None,
    }
}

/// Chromium's code of a load error: by its name, which Android's WebView
/// gives as the description (`net::ERR_NAME_NOT_RESOLVED`), else by the
/// nearest of `WebViewClient`'s own codes.
pub(crate) fn net_code(description: &str, android: i32) -> i32 {
    if let Some(code) = crate::errors::code_of(description) {
        return code;
    }
    match android {
        // ERROR_HOST_LOOKUP
        -2 => -105,
        // ERROR_CONNECT
        -6 => -102,
        // ERROR_TIMEOUT
        -8 => -7,
        // ERROR_REDIRECT_LOOP
        -9 => -310,
        // ERROR_UNSUPPORTED_SCHEME
        -10 => -301,
        // ERROR_FAILED_SSL_HANDSHAKE
        -11 => -107,
        // ERROR_BAD_URL
        -12 => -300,
        // ERROR_FILE, ERROR_FILE_NOT_FOUND
        -13 | -14 => -6,
        // ERROR_TOO_MANY_REQUESTS
        -15 => -2,
        // ERROR_UNSAFE_RESOURCE
        -16 => -20,
        _ => -2,
    }
}

/// `WebEngineView.JavaScriptConsoleMessageLevel` of an Android
/// `ConsoleMessage.MessageLevel`, by its ordinal (TIP, LOG, WARNING, ERROR,
/// DEBUG).
pub(crate) fn console_level(android: i32) -> i32 {
    match android {
        2 => 1,
        3 => 2,
        _ => 0,
    }
}

/// The script `source` as the system's web view is asked to run it, so
/// that its result says whether it threw: an object holding what the
/// script's last expression is under `v`, or `null` when it threw. The
/// source runs by indirect `eval`, in the page's global scope.
pub(crate) fn wrap_script(source: &str) -> String {
    let quoted = serde_json::Value::String(source.to_owned()).to_string();
    format!("(function(){{try{{return {{v:(0,eval)({quoted})}}}}catch(e){{return null}}}})()")
}

/// What a script [`wrap_script`] wrapped gave back, from the JSON the web
/// view hands over: `None` when it threw or gave nothing a script can be
/// handed (`undefined`, a function).
pub(crate) fn script_value(json: Option<&str>) -> Option<serde_json::Value> {
    let value: serde_json::Value = serde_json::from_str(json?).ok()?;
    match value {
        serde_json::Value::Object(mut o) => o.remove("v"),
        _ => None,
    }
}

/// One script that runs `scripts` in a page as it starts loading, each at
/// its injection point: at once for `DocumentCreation`, when the document
/// is parsed for `DocumentReady`, when it has loaded for `Deferred`. One
/// that throws does not keep the others from running.
pub(crate) fn page_scripts(scripts: &[Script]) -> String {
    let mut out = String::new();
    for s in scripts {
        let run = format!(
            "function(){{try{{(0,eval)({})}}catch(e){{console.error(e)}}}}",
            serde_json::Value::String(s.source.clone())
        );
        let line = match s.injection_point {
            DOCUMENT_READY => format!(
                "(function(f){{document.readyState==='loading'?document.addEventListener('DOMContentLoaded',f,{{once:true}}):f()}})({run});"
            ),
            DEFERRED => format!(
                "(function(f){{document.readyState==='complete'?setTimeout(f):addEventListener('load',function(){{setTimeout(f)}},{{once:true}})}})({run});"
            ),
            _ => format!("({run})();"),
        };
        out.push_str(&line);
    }
    out
}

/// The name the Java side gives its bridge in every frame of a page.
pub(crate) const BRIDGE: &str = "__ljosBridge";

/// The page's way to its view on the system WebView, as a function of the
/// view's secret: the Java side calls it with the secret as each page
/// starts. The bridge is in every frame and takes only messages that carry
/// the secret, which only the main frame's [`POSTING`] holds, so a frame
/// inside the page (an advertisement, a widget of another site) cannot
/// speak for the page, as on CEF. Run in a document that has it already,
/// it does nothing.
pub(crate) fn host_function() -> String {
    format!(
        "function(secret){{if(globalThis.top!==globalThis||'ljosHost' in globalThis)return;\
         const bridge=globalThis.{BRIDGE};\
         if(bridge)Object.defineProperty(globalThis,'{POSTING}',{{value:text=>bridge.post(secret,text)}});\
         {HOST}}}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ended(events: &[Event]) -> Option<(LoadStatus, i32, String, i32)> {
        events.iter().find_map(|e| match e {
            Event::LoadEnded {
                status,
                code,
                error,
                domain,
                ..
            } => Some((*status, *code, error.clone(), *domain)),
            _ => None,
        })
    }

    #[test]
    fn a_load_that_finishes_succeeds_with_200() {
        let mut loads = Loads::default();
        let started = loads.started("data:text/html,x");
        assert!(matches!(&started[0], Event::LoadStarted { url } if url == "data:text/html,x"));
        let done = loads.finished("data:text/html,x");
        assert!(matches!(done[0], Event::Progress(p) if p == 1.0));
        assert_eq!(
            ended(&done),
            Some((LoadStatus::Succeeded, 200, String::new(), 7))
        );
    }

    #[test]
    fn a_finish_the_view_was_not_told_began_says_nothing() {
        let mut loads = Loads::default();
        assert!(loads.finished("about:blank").is_empty());
        loads.started("a");
        loads.finished("a");
        assert!(loads.finished("a").is_empty());
    }

    #[test]
    fn a_main_frame_error_fails_the_load_with_chromiums_code() {
        let mut loads = Loads::default();
        loads.started("file:///nope.html");
        let shown = loads.failed("file:///nope.html", "net::ERR_FILE_NOT_FOUND", -14);
        assert!(matches!(&shown[0], Event::Url(u) if u == "file:///nope.html"));
        assert_eq!(
            ended(&loads.finished("file:///nope.html")),
            Some((
                LoadStatus::Failed,
                -6,
                "net::ERR_FILE_NOT_FOUND".to_owned(),
                1
            ))
        );
    }

    #[test]
    fn an_error_without_chromiums_name_takes_the_nearest_code() {
        assert_eq!(net_code("Host not found", -2), -105);
        assert_eq!(net_code("whatever", -14), -6);
        assert_eq!(net_code("whatever", -1), -2);
        assert_eq!(net_code("net::ERR_CONNECTION_REFUSED", -6), -102);
    }

    #[test]
    fn a_server_error_fails_the_load_with_its_status() {
        let mut loads = Loads::default();
        loads.started("http://127.0.0.1/missing");
        loads.http_failed(404);
        assert_eq!(
            ended(&loads.finished("http://127.0.0.1/missing")),
            Some((LoadStatus::Failed, 404, String::new(), 7))
        );
    }

    #[test]
    fn a_stopped_load_says_it_stopped() {
        let mut loads = Loads::default();
        loads.started("a");
        loads.stopping();
        assert_eq!(
            ended(&loads.finished("a")),
            Some((LoadStatus::Stopped, -3, "net::ERR_ABORTED".to_owned(), 1))
        );
    }

    #[test]
    fn a_load_another_replaces_says_it_stopped_first() {
        let mut loads = Loads::default();
        loads.started("a");
        let next = loads.started("b");
        assert!(matches!(
            &next[0],
            Event::LoadEnded { url, status: LoadStatus::Stopped, code: -3, .. } if url == "a"
        ));
        assert!(matches!(&next[1], Event::LoadStarted { url } if url == "b"));
    }

    #[test]
    fn console_levels_are_info_warning_and_error() {
        // TIP, LOG, WARNING, ERROR, DEBUG
        assert_eq!([0, 1, 2, 3, 4].map(console_level), [0, 0, 1, 2, 0]);
    }

    #[test]
    fn a_wrapped_scripts_result_is_its_value_or_nothing() {
        assert_eq!(script_value(Some(r#"{"v":3}"#)), Some(serde_json::json!(3)));
        assert_eq!(
            script_value(Some(r#"{"v":null}"#)),
            Some(serde_json::Value::Null)
        );
        // undefined: the key is left out.
        assert_eq!(script_value(Some("{}")), None);
        // It threw.
        assert_eq!(script_value(Some("null")), None);
        assert_eq!(script_value(None), None);
    }

    #[test]
    fn a_wrapped_script_quotes_its_source() {
        let wrapped = wrap_script("document.title + \"'\"\n");
        assert!(wrapped.contains(r#"(0,eval)("document.title + \"'\"\n")"#));
    }

    #[test]
    fn the_secret_is_in_the_main_frame_s_way_out_only() {
        let f = host_function();
        assert!(f.starts_with("function(secret){if(globalThis.top!==globalThis"));
        assert!(f.contains(&format!(
            "'{POSTING}',{{value:text=>bridge.post(secret,text)}}"
        )));
        assert!(f.contains(&format!("globalThis.{BRIDGE};")));
        assert!(f.ends_with(&format!("{HOST}}}")));
    }

    #[test]
    fn page_scripts_run_each_at_its_injection_point() {
        let script = |source: &str, point| Script {
            name: String::new(),
            source: source.to_owned(),
            injection_point: point,
            world: 0,
            sub_frames: false,
        };
        let all = page_scripts(&[script("a", 2), script("b", 1), script("c", 0)]);
        let creation = all.find(r#"eval)("a")"#).expect("creation");
        let ready = all.find("DOMContentLoaded").expect("ready");
        let deferred = all.find("'load'").expect("deferred");
        assert!(creation < ready && ready < deferred);
        assert!(all[ready..].contains(r#"eval)("b")"#));
        assert!(all[deferred..].contains(r#"eval)("c")"#));
    }
}
