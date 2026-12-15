//! The page's way to its view and back (`ljosHost`), the same for every
//! backend: what a backend adds is how a message gets out of the page
//! (CEF's binding, the system WebView's bridge) and how it calls
//! [`deliver_script`].

/// What [`HOST`] calls with each message the page posts, as JSON.
pub(crate) const POSTING: &str = "__ljosPost";
/// What the view calls in the page with each message it posts, as JSON.
pub(crate) const DELIVER: &str = "__ljosDeliver";

/// The page's way to its view: `ljosHost`, in the main frame's own world
/// only, so a frame inside the page (an advertisement, a widget of
/// another site) cannot speak for it. A message goes as JSON, so what
/// arrives is a copy and a value JSON cannot write (a function,
/// `undefined`) is refused where it is posted. The backend's way out,
/// [`POSTING`], is looked for when the page posts: it may come to a new
/// document after this script does.
pub(crate) const HOST: &str = r#"(() => {
  if (globalThis.top !== globalThis) return;
  const host = new EventTarget();
  let handler = null;
  Object.defineProperty(host, "onmessage", {
    get: () => handler,
    set: f => {
      if (handler) host.removeEventListener("message", handler);
      handler = typeof f === "function" ? f : null;
      if (handler) host.addEventListener("message", handler);
    },
  });
  host.postMessage = function postMessage(message) {
    const text = JSON.stringify(message);
    if (typeof text !== "string")
      throw new TypeError("ljosHost.postMessage: the message cannot be written as JSON");
    const post = globalThis.__ljosPost;
    if (typeof post === "function") post(text);
  };
  Object.defineProperty(globalThis, "ljosHost", { value: host, enumerable: false });
  Object.defineProperty(globalThis, "__ljosDeliver", {
    value: text => host.dispatchEvent(new MessageEvent("message", { data: JSON.parse(text) })),
  });
})();"#;

/// The expression that hands `json` to the page's `ljosHost`; nothing in a
/// page that has none (scripts off, a page still loading).
pub(crate) fn deliver_script(json: &str) -> String {
    let text = serde_json::to_string(json).expect("a string is JSON");
    format!("globalThis.{DELIVER} && globalThis.{DELIVER}({text})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_s_way_to_its_view_calls_the_names_the_view_uses() {
        assert!(HOST.contains(&format!("globalThis.{POSTING};")));
        assert!(HOST.contains(&format!("\"{DELIVER}\"")));
    }

    #[test]
    fn a_message_to_the_page_is_handed_over_as_a_string() {
        assert_eq!(
            deliver_script(r#"{"a":1}"#),
            r#"globalThis.__ljosDeliver && globalThis.__ljosDeliver("{\"a\":1}")"#
        );
    }
}
