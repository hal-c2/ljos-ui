//! `app_routes` and `app_navigate`: where each `Router` is, and sending
//! one somewhere (ARCHITECTURE.md §10.4, §19.4).
//!
//! A navigation an agent asks for goes the way a link's does, through
//! the routes' guards and loaders and into the history, so the system's
//! Back comes back from it.

use std::collections::{HashMap, HashSet};

use ljos_engine::Engine;
use ljos_mcp_core::{ErrorCode, SurfaceError, ToolReply};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

pub const ROUTES: &str = "\
Each Router: its location, the route it shows (pattern), params, search, whether it is loading, \
the error of its last navigation, the history Back goes through and every route it has.";

pub const NAVIGATE: &str = "\
Send a Router to `to`: a location (`/users/3?tab=posts`) for the first router, or a link from \
outside (`demo://users/3`, `https://host/path`) for the router whose scheme or hosts take it. \
Goes through guards and loaders into the history, as a click on a link does.";

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RoutesArgs {}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NavigateArgs {
    /// A location from `/`, or a link from outside.
    pub to: String,
}

/// The names and values as an object. Two names masked alike are still
/// two entries: the later is numbered, `<redacted>#2`, so none is lost.
fn pairs(p: &[(String, String)]) -> Value {
    let mut out = Map::new();
    for (k, v) in p {
        let mut key = k.clone();
        let mut n = 1;
        while out.contains_key(&key) {
            n += 1;
            key = format!("{k}#{n}");
        }
        out.insert(key, Value::String(v.clone()));
    }
    Value::Object(out)
}

/// The application's strings in every router: what a field's text may
/// have been written into.
fn strings(info: &ljos_quick::RouterInfo) -> impl Iterator<Item = &String> {
    std::iter::once(&info.object_name)
        .chain([&info.location, &info.pattern, &info.error])
        .chain(info.params.iter().flat_map(|(k, v)| [k, v]))
        .chain(info.search.iter().flat_map(|(k, v)| [k, v]))
        .chain(&info.history)
        .chain(&info.routes)
}

/// What each string the routers hold was masked as while the inspector
/// knew its secrets. The routers keep their history for as long as they
/// live, and the inspector's book is bounded: once it forgets a secret, a
/// location Back still goes through is told as it was masked here.
#[derive(Debug, Default)]
pub(crate) struct RouteMasks {
    told: HashMap<String, String>,
}

impl RouteMasks {
    /// Masks every string the routers hold now with `secrets` (all the
    /// inspector knows, before it may forget any, and what it learns),
    /// keeping those that change. What no router holds any more is let go:
    /// the masks are bounded by the routers' own strings.
    pub(crate) fn keep(&mut self, engine: &Engine, secrets: &[&str]) {
        let all: Vec<ljos_quick::RouterInfo> = infos(engine);
        let held: HashSet<&String> = all.iter().flat_map(strings).collect();
        self.told.retain(|raw, _| held.contains(raw));
        for raw in held {
            let mut masked = self.told.get(raw).unwrap_or(raw).clone();
            super::redact::mask_text(&mut masked, secrets);
            if masked != *raw {
                self.told.insert(raw.clone(), masked);
            }
        }
    }

    /// `s` as it was masked, then masked with what the inspector knows now.
    /// A text that quotes a router's string, as a refusal's reason may,
    /// has each one it quotes masked as it was told: the longest first, so
    /// one that holds another is masked whole.
    pub(crate) fn mask(&self, s: &mut String, secrets: &[String]) {
        if let Some(was) = self.told.get(s.as_str()) {
            s.clone_from(was);
        } else {
            let mut quoted: Vec<(&String, &String)> = self
                .told
                .iter()
                .filter(|(raw, _)| s.contains(raw.as_str()))
                .collect();
            quoted.sort_by_key(|(raw, _)| std::cmp::Reverse(raw.len()));
            for (raw, masked) in quoted {
                *s = s.replace(raw.as_str(), masked);
            }
        }
        super::redact::mask_text(s, secrets);
    }

    fn mask_info(&self, info: &mut ljos_quick::RouterInfo, secrets: &[String]) {
        let m = |s: &mut String| self.mask(s, secrets);
        m(&mut info.object_name);
        m(&mut info.location);
        m(&mut info.pattern);
        m(&mut info.error);
        for (k, v) in info.params.iter_mut().chain(info.search.iter_mut()) {
            m(k);
            m(v);
        }
        info.history.iter_mut().for_each(m);
        info.routes.iter_mut().for_each(m);
    }
}

fn infos(engine: &Engine) -> Vec<ljos_quick::RouterInfo> {
    ljos_quick::routers(engine)
        .into_iter()
        .filter_map(|r| ljos_quick::router_info(engine, r))
        .collect()
}

fn router_json(info: &ljos_quick::RouterInfo) -> Value {
    json!({
        "objectName": info.object_name,
        "location": info.location,
        "pattern": info.pattern,
        "params": pairs(&info.params),
        "search": pairs(&info.search),
        "loading": info.loading,
        "error": info.error,
        "history": info.history,
        "index": info.index,
        "routes": info.routes,
    })
}

/// Every router of the application, in the order they were made, each
/// string masked with what `masks` kept and `secrets`.
pub(crate) fn routes(engine: &Engine, masks: &RouteMasks, secrets: &[String]) -> ToolReply {
    let mut all = infos(engine);
    for info in &mut all {
        masks.mask_info(info, secrets);
    }
    let text = if all.is_empty() {
        "The application has no router.".to_owned()
    } else {
        all.iter()
            .map(|r| {
                let mut line = format!("{} at {} ({})", name(r), r.location, r.pattern);
                if r.loading {
                    line.push_str(", loading");
                }
                if !r.error.is_empty() {
                    line.push_str(&format!(", last refused: {}", r.error));
                }
                line
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let value = json!({ "routers": all.iter().map(router_json).collect::<Vec<_>>() });
    ToolReply::from(value).with_text(text)
}

fn name(r: &ljos_quick::RouterInfo) -> &str {
    if r.object_name.is_empty() {
        "Router"
    } else {
        &r.object_name
    }
}

/// Sends a router to `to`: the location it is at then, or why it went
/// nowhere, masked by `mask` as `app_routes` masks it. A guard may have
/// built that location, or the reason it threw, from what no field holds
/// any more, which the act's own captures miss.
pub(crate) fn navigate(
    engine: &Engine,
    a: &NavigateArgs,
    mask: &dyn Fn(&mut String),
) -> Result<(String, Value), SurfaceError> {
    // A target nothing takes is not found; one a router took and turned
    // down was well formed, so asking again in other words will not help.
    let (router, at) = ljos_quick::navigate_to(engine, &a.to).map_err(|why| {
        let (code, mut message) = match why {
            ljos_quick::NavigateError::NoRouter(why) => {
                (ErrorCode::NotFound, format!("`app_navigate`: {why}"))
            }
            ljos_quick::NavigateError::Refused(why) => (
                ErrorCode::NotActionable,
                format!("`app_navigate`: the router refused `{}`: {why}", a.to),
            ),
        };
        mask(&mut message);
        SurfaceError::new(code, message)
    })?;
    let mut at = at;
    mask(&mut at);
    let loading = ljos_quick::router_info(engine, router).is_some_and(|i| i.loading);
    let summary = if loading {
        let mut to = a.to.clone();
        mask(&mut to);
        format!("sent the router to `{to}`; it waits for its loaders at {at}")
    } else {
        format!("sent the router to {at}")
    };
    Ok((summary, json!({ "location": at, "loading": loading })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_quoting_router_strings_masks_each_as_it_was_told() {
        let masks = RouteMasks {
            told: HashMap::from([
                ("/a?t=swordfish".to_owned(), "/a?t=<redacted>".to_owned()),
                (
                    "/a?t=swordfish&u=marlin".to_owned(),
                    "/a?t=<redacted>&u=<redacted>".to_owned(),
                ),
            ]),
        };
        let mut s = "from /a?t=swordfish&u=marlin, then /a?t=swordfish".to_owned();
        masks.mask(&mut s, &[]);
        assert_eq!(s, "from /a?t=<redacted>&u=<redacted>, then /a?t=<redacted>");
    }

    #[test]
    fn names_masked_alike_keep_every_entry() {
        let masked = [
            ("<redacted>".to_owned(), "1".to_owned()),
            ("<redacted>".to_owned(), "2".to_owned()),
            ("tab".to_owned(), "posts".to_owned()),
        ];
        assert_eq!(
            pairs(&masked),
            json!({ "<redacted>": "1", "<redacted>#2": "2", "tab": "posts" })
        );
    }
}
