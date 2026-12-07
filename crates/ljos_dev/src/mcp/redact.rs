//! The mask the inspector puts over what a hidden field holds wherever the
//! application repeats it: in an act's answer, a line it logged, a fault
//! it threw.
//!
//! A line or a fault outlives the field's value: the field may be cleared
//! or changed, or go, before somebody asks for the log. So the secrets
//! every look at the scene found are kept ([`SecretBook`]), and what is
//! told later is masked with all of them, not only the ones there now.

use std::collections::{HashSet, VecDeque};
use std::ops::Range;
use std::sync::{Arc, PoisonError, RwLock};

use ljos_mcp_core::SurfaceError;
use serde_json::Value;

use super::capture::REDACTED;

/// Secrets kept. The oldest are forgotten after this many, or once they
/// hold more than [`MAX_SECRET_BYTES`] between them: a field typed into
/// for hours must not grow the inspector without end.
const MAX_SECRETS: usize = 1024;
const MAX_SECRET_BYTES: usize = 1 << 20;

/// Replaces every secret that is in `v`, inside strings too, by the mask.
/// `secrets` is longest first so that a secret that contains another is
/// masked whole. The keys are the answer's own and are left as they are;
/// what the application made is masked with [`mask_data`].
pub(crate) fn mask_json(v: &mut Value, secrets: &[String]) {
    match v {
        Value::String(s) => mask_text(s, secrets),
        Value::Array(items) => items.iter_mut().for_each(|i| mask_json(i, secrets)),
        Value::Object(map) => map.values_mut().for_each(|i| mask_json(i, secrets)),
        _ => {}
    }
}

/// [`mask_json`] for a value the application made (what a script or a
/// method answered), whose keys are its too: a script may build
/// `{[pw.text]: 1}`.
pub(crate) fn mask_data(v: &mut Value, secrets: &[String]) {
    match v {
        Value::String(s) => mask_text(s, secrets),
        Value::Array(items) => items.iter_mut().for_each(|i| mask_data(i, secrets)),
        Value::Object(map) => {
            map.values_mut().for_each(|i| mask_data(i, secrets));
            mask_keys(map, secrets);
        }
        _ => {}
    }
}

/// Masks the keys of `map`. Two keys that mask alike must not become one,
/// which would drop a value and tell that the secrets were the same, so a
/// masked key that is taken is numbered (`<redacted>#2`). The keys that
/// keep their text are placed first: a masked key never takes the place
/// of one of them.
fn mask_keys(map: &mut serde_json::Map<String, Value>, secrets: &[String]) {
    let masked = |k: &str| {
        let mut m = k.to_string();
        mask_text(&mut m, secrets);
        m
    };
    if !map.keys().any(|k| masked(k) != *k) {
        return;
    }
    let old = std::mem::take(map);
    let mut hidden = Vec::new();
    for (k, v) in old {
        let m = masked(&k);
        if m == k {
            map.insert(k, v);
        } else {
            hidden.push((m, v));
        }
    }
    for (m, v) in hidden {
        let mut key = m.clone();
        let mut n = 2usize;
        while map.contains_key(&key) {
            key = format!("{m}#{n}");
            n += 1;
        }
        map.insert(key, v);
    }
}

pub(crate) fn mask_text<S: AsRef<str>>(s: &mut String, secrets: &[S]) {
    if secrets.iter().any(|x| x.as_ref() == s.as_str()) {
        *s = REDACTED.to_string();
        return;
    }
    for secret in secrets {
        let secret = secret.as_ref();
        if s.contains(secret) {
            *s = s.replace(secret, REDACTED);
        }
    }
}

/// Masks a worker's inbox name, `owner (script)`. Its script is the last
/// part of the path, cut when the worker started, before any mask saw the
/// whole path: a secret that spans the path's last `/` no longer matches
/// what is left, so the part of the script it covers, the secret's own
/// last part, is masked too. A script's name may hold ` (` itself, and so
/// may its owner's, so the script may start after any of them. What each
/// secret covers is found in the name as it came, before any of it is
/// masked: a mask put in first would cut into another secret, which would
/// then no longer match and leave what it held outside the cut.
pub(crate) fn mask_inbox_name<S: AsRef<str>>(name: &mut String, secrets: &[S]) {
    let mut covered: Vec<Range<usize>> = Vec::new();
    for secret in secrets {
        let secret = secret.as_ref();
        if secret.is_empty() {
            continue;
        }
        // Overlapping matches too: each covers what it covers.
        let mut from = 0;
        while let Some(i) = name[from..].find(secret) {
            let at = from + i;
            covered.push(at..at + secret.len());
            from = at + name[at..].chars().next().map_or(1, char::len_utf8);
        }
    }
    if name.ends_with(')') {
        let end = name.len() - 1;
        let lasts: Vec<&str> = secrets
            .iter()
            .filter_map(|s| s.as_ref().rsplit_once(['/', '\\']).map(|(_, last)| last))
            .filter(|last| !last.is_empty())
            .collect();
        for (open, _) in name.match_indices(" (") {
            let at = open + 2;
            let script = &name[at..end];
            if let Some(len) = lasts
                .iter()
                .filter(|last| script.starts_with(**last))
                .map(|last| last.len())
                .max()
            {
                covered.push(at..at + len);
            }
        }
    }
    covered.sort_unstable_by_key(|r| r.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for range in covered {
        match merged.last_mut() {
            Some(prev) if range.start <= prev.end => prev.end = prev.end.max(range.end),
            _ => merged.push(range),
        }
    }
    for range in merged.into_iter().rev() {
        name.replace_range(range, REDACTED);
    }
}

/// A refusal is an answer too: what a method threw or a script said may
/// hold what a field hides.
pub(crate) fn mask_error(e: &mut SurfaceError, secrets: &[String]) {
    mask_text(&mut e.message, secrets);
    if let Some(details) = e.details.as_mut() {
        mask_json(details, secrets);
    }
}

/// The masks of the inspector's book ([`SecretBook::secrets`]) as the
/// server's thread reads them. It tells the mailboxes without the UI
/// thread, and a worker's inbox is named after its owner, which may be
/// bound to what a hidden field holds: it is masked with what the book
/// knows, as the UI thread masks its own rows.
#[derive(Debug, Default)]
pub(crate) struct SharedMasks(RwLock<Arc<[String]>>);

impl SharedMasks {
    /// Makes what `book` knows now the masks.
    pub(crate) fn publish(&self, book: &SecretBook) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = book.secrets().into();
    }

    /// The masks, longest first.
    pub(crate) fn get(&self) -> Arc<[String]> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Every secret the inspector has seen a field hold, the oldest first.
/// Each is kept with the forms a location writes it in
/// ([`ljos_route::encoded_forms`]): an application that puts a field's
/// text into a link has it written back as `blue+bird` or `blue%20bird`,
/// which must be masked as `blue bird` is.
#[derive(Debug, Default)]
pub(crate) struct SecretBook {
    order: VecDeque<(String, Vec<String>)>,
    known: HashSet<String>,
    /// What the secrets and their forms hold between them.
    bytes: usize,
    /// `known` and their forms, longest first, as the masks want them.
    longest_first: Vec<String>,
    /// Whether the bounds ever made it forget a secret.
    forgot: bool,
}

impl SecretBook {
    /// Adds what `secrets` holds that is not known yet, and returns all of
    /// it with its forms, longest first: what was written down before must
    /// be masked with them too. One the bounds made it forget again at once
    /// is among them, though not among [`SecretBook::secrets`]: what was
    /// written down keeps it masked, as it keeps the ones forgotten later.
    pub(crate) fn learn<'a>(
        &mut self,
        secrets: impl IntoIterator<Item = &'a String>,
    ) -> Vec<String> {
        let mut new: Vec<String> = secrets
            .into_iter()
            .filter(|s| !s.is_empty() && !self.known.contains(*s))
            .cloned()
            .collect();
        if new.is_empty() {
            return new;
        }
        new.sort_unstable();
        new.dedup();
        let mut masks = Vec::with_capacity(new.len());
        for s in new {
            let forms = ljos_route::encoded_forms(&s);
            self.bytes += s.len() + forms.iter().map(String::len).sum::<usize>();
            self.known.insert(s.clone());
            masks.extend(forms.iter().cloned());
            masks.push(s.clone());
            self.order.push_back((s, forms));
        }
        while self.order.len() > MAX_SECRETS
            || (self.bytes > MAX_SECRET_BYTES && self.order.len() > 1)
        {
            if let Some((old, forms)) = self.order.pop_front() {
                self.bytes -= old.len() + forms.iter().map(String::len).sum::<usize>();
                self.known.remove(&old);
                self.forgot = true;
            }
        }
        self.longest_first = self
            .order
            .iter()
            .flat_map(|(s, forms)| std::iter::once(s).chain(forms))
            .cloned()
            .collect();
        self.longest_first
            .sort_by_key(|s| std::cmp::Reverse(s.len()));
        masks.sort_by_key(|s| std::cmp::Reverse(s.len()));
        masks
    }

    /// Whether `secret` is one it holds now.
    pub(crate) fn knows(&self, secret: &str) -> bool {
        self.known.contains(secret)
    }

    /// Whether a secret it learned is no longer among
    /// [`SecretBook::secrets`].
    pub(crate) fn forgot(&self) -> bool {
        self.forgot
    }

    pub(crate) fn secrets(&self) -> &[String] {
        &self.longest_first
    }

    pub(crate) fn mask_text(&self, s: &mut String) {
        mask_text(s, &self.longest_first);
    }

    pub(crate) fn mask_json(&self, v: &mut Value) {
        mask_json(v, &self.longest_first);
    }

    pub(crate) fn mask_error(&self, e: &mut SurfaceError) {
        mask_error(e, &self.longest_first);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inbox_names_no_part_of_a_secret_that_was_its_script_path() {
        let shown = |name: &str, secrets: &[&str]| {
            let mut name = name.to_owned();
            mask_inbox_name(&mut name, secrets);
            name
        };
        let path = ["private/secret.js"];
        assert_eq!(
            shown("WorkerScript \"keeper\" (secret.js)", &path),
            "WorkerScript \"keeper\" (<redacted>)"
        );
        // Only what the secret covers of the script is masked.
        assert_eq!(
            shown("WorkerScript \"keeper\" (secret.js)", &["app\\sec"]),
            "WorkerScript \"keeper\" (<redacted>ret.js)"
        );
        assert_eq!(
            shown("w hunter2 (rest.js)", &["hunter2"]),
            "w <redacted> (rest.js)"
        );
        // A secret that is no path, or ends in a `/`, covers nothing the
        // path's last part alone shows.
        assert_eq!(
            shown("w (secret.js)", &["secret", "private/"]),
            "w (<redacted>.js)"
        );
        assert_eq!(shown("w (rest.js)", &path), "w (rest.js)");
        // A shorter secret masked first would cut into the script before
        // the path's last part is looked for.
        assert_eq!(
            shown(
                "w (account-session42.js)",
                &["private/account-session42.js", "account-"]
            ),
            "w (<redacted>)"
        );
        // A script whose name holds ` (` still starts after the owner's.
        assert_eq!(
            shown("w (report (final).js)", &["private/report (final).js"]),
            "w (<redacted>)"
        );
        // An owner's name may hold ` (` too: the script's mask must not cut
        // into a secret that spans it before that secret is looked for.
        assert_eq!(
            shown(
                "w account (token (rest.js)",
                &["account (token", "private/token"]
            ),
            "w <redacted> (rest.js)"
        );
    }

    #[test]
    fn a_secret_stays_known_after_its_field_lets_it_go() {
        let mut book = SecretBook::default();
        let new = book.learn(&["hunter2".to_string()]);
        assert_eq!(new, ["hunter2"]);
        // The field now holds another secret; the first one is kept.
        assert_eq!(book.learn(&["swordfish".to_string()]), ["swordfish"]);
        assert!(book.learn(&["hunter2".to_string()]).is_empty());
        let mut s = "was hunter2, is swordfish".to_string();
        book.mask_text(&mut s);
        assert_eq!(s, "was <redacted>, is <redacted>");
    }

    #[test]
    fn keys_are_masked_without_two_becoming_one() {
        let secrets = vec!["swordfish".to_string(), "hunter2".to_string()];
        let mut v = serde_json::json!({
            "hunter2": 1,
            "swordfish": 2,
            "<redacted>": 3,
            "is hunter2": { "swordfish": ["hunter2"] },
            "plain": "kept",
        });
        mask_data(&mut v, &secrets);
        let text = v.to_string();
        assert!(
            !text.contains("hunter2") && !text.contains("swordfish"),
            "{text}"
        );
        let map = v.as_object().unwrap();
        assert_eq!(map.len(), 5, "{text}");
        assert_eq!(
            map["<redacted>"], 3,
            "the application's own key keeps its place"
        );
        assert_eq!(map["plain"], "kept");
        let mut numbers: Vec<_> = ["<redacted>#2", "<redacted>#3"]
            .iter()
            .map(|k| map[*k].as_i64().unwrap())
            .collect();
        numbers.sort_unstable();
        assert_eq!(numbers, [1, 2]);
        assert_eq!(
            map["is <redacted>"],
            serde_json::json!({ "<redacted>": ["<redacted>"] })
        );
    }

    #[test]
    fn a_secret_is_masked_in_the_forms_a_location_writes_it_in() {
        let mut book = SecretBook::default();
        let new = book.learn(&["blue bird".to_string()]);
        assert_eq!(new, ["blue%20bird", "blue+bird", "blue bird"]);
        let mut s = "/sign-in?token=blue+bird#blue%20bird, blue bird".to_string();
        book.mask_text(&mut s);
        assert_eq!(s, "/sign-in?token=<redacted>#<redacted>, <redacted>");
    }

    #[test]
    fn the_book_forgets_the_oldest_when_full() {
        let mut book = SecretBook::default();
        let many: Vec<String> = (0..MAX_SECRETS + 5).map(|i| format!("s{i:05}")).collect();
        book.learn(&many);
        assert_eq!(book.secrets().len(), MAX_SECRETS);
        let mut s = "s00000 s01028".to_string();
        book.mask_text(&mut s);
        assert_eq!(s, "s00000 <redacted>");
    }

    #[test]
    fn what_is_learned_is_all_that_was_new_even_what_is_forgotten_at_once() {
        let mut book = SecretBook::default();
        let many: Vec<String> = (0..MAX_SECRETS + 5).map(|i| format!("s{i:05}")).collect();
        let new = book.learn(&many);
        assert_eq!(new.len(), many.len());
        // The smallest are forgotten at once, and still returned.
        assert!(!book.secrets().contains(&many[0]));
        assert!(new.contains(&many[0]));
        // Known ones are not new again.
        assert!(book.learn(&many[10..20]).is_empty());
    }
}
