//! Where a picture an animation names is read from, and the one rule that
//! keeps it beside the animation.
//!
//! A Lottie file is data, and a player may be handed one from anywhere: the
//! names its image assets give (`u`, the folder, then `p`, the file) must
//! not let it read whatever the program can. So every picture the file
//! does not carry goes through [`contained`] and then [`beside`]:
//!
//! - It is read relative to the animation file, and only at or below the
//!   folder the file is in: for a remote file, on the same origin and below
//!   the same path.
//! - Its name is percent-decoded, its backslashes read as slashes, and
//!   repeated slashes and `.` segments dropped before anything is compared,
//!   so an encoded `%2e%2e` or a `..\` is seen for what it is.
//! - A `..` that would climb above the file's folder, an absolute path
//!   (`/etc`, `//host`, `C:`), a URL of any scheme, a control character and
//!   a name that names no file are refused. A refused picture is not read
//!   at all: its layer draws nothing, and the file's warnings name it.
//! - A picture the file carries as a `data:` URL is the file's own and is
//!   always drawn.
//!
//! Ordinary exports keep working: lottie-web also reads `u` + `p` relative
//! to the page, and exporters write `images/` beside the file.

/// Why a picture's name was refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("{0:?} is outside the animation's folder")]
    Outside(String),
    #[error("{0:?} names no file")]
    Empty(String),
}

/// The name `u` + `p` give a picture, as a path below the animation's
/// folder: its segments joined by `/`, each percent-encoded where a URL
/// would read it otherwise, so it means the same once a reader decodes it.
/// Refused when it would leave that folder (see the module's rule).
pub fn contained(folder: &str, file: &str) -> Result<String, Refused> {
    let raw = format!("{folder}{file}");
    let outside = || Refused::Outside(raw.clone());
    let decoded = String::from_utf8(percent_decode(&raw)).map_err(|_| outside())?;
    let name = decoded.replace('\\', "/");
    if name.starts_with('/') || name.chars().any(|c| c == ':' || c.is_control()) {
        return Err(outside());
    }
    let mut kept: Vec<&str> = Vec::new();
    for segment in name.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                kept.pop().ok_or_else(outside)?;
            }
            s => kept.push(s),
        }
    }
    // A name that ends at a folder (`images/`, `images/.`) names no file,
    // even though the folder it names is inside.
    let last = name.rsplit('/').next().unwrap_or_default();
    if kept.is_empty() || matches!(last, "" | "." | "..") {
        return Err(Refused::Empty(raw));
    }
    let mut out = String::with_capacity(name.len());
    for (i, segment) in kept.iter().enumerate() {
        if i > 0 {
            out.push('/');
        }
        for c in segment.chars() {
            match c {
                '%' | '#' | '?' | ' ' | '"' | '<' | '>' | '[' | ']' | '^' | '`' | '{' | '|'
                | '}' => out.push_str(&format!("%{:02X}", c as u32)),
                c => out.push(c),
            }
        }
    }
    Ok(out)
}

/// `name` ([`contained`]) in the folder the animation at `url` is in. None
/// when `url` is in no folder, where nothing can be beside it.
pub fn beside(url: &str, name: &str) -> Option<String> {
    let url = url.split(['?', '#']).next().unwrap_or_default();
    let folder = &url[..=url.rfind('/')?];
    Some(format!("{folder}{name}"))
}

/// `text` with each `%XX` read as its byte; a `%` that starts no escape is
/// kept.
fn percent_decode(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| char::from(b).to_digit(16);
        if bytes[i] == b'%'
            && let (Some(hi), Some(lo)) = (
                bytes.get(i + 1).copied().and_then(hex),
                bytes.get(i + 2).copied().and_then(hex),
            )
        {
            out.push((hi * 16 + lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "file:///home/me/anim/spinner.json";

    fn resolved(folder: &str, file: &str) -> Result<String, Refused> {
        Ok(beside(BASE, &contained(folder, file)?).expect("a file in a folder"))
    }

    #[test]
    fn a_picture_in_a_subfolder_loads_from_there() {
        assert_eq!(
            resolved("images/", "img_0.png").as_deref(),
            Ok("file:///home/me/anim/images/img_0.png")
        );
        // A `..` that stays inside, and the noise around it, are folded.
        assert_eq!(
            resolved("./images//old/../", "img_0.png").as_deref(),
            Ok("file:///home/me/anim/images/img_0.png")
        );
    }

    #[test]
    fn a_dot_dot_that_climbs_out_is_refused() {
        assert!(matches!(
            resolved("../", "secret.png"),
            Err(Refused::Outside(_))
        ));
        assert!(matches!(
            resolved("images/", "../../secret.png"),
            Err(Refused::Outside(_))
        ));
        assert!(matches!(
            resolved("images\\..\\..\\", "secret.png"),
            Err(Refused::Outside(_))
        ));
    }

    #[test]
    fn an_absolute_path_is_refused() {
        for (u, p) in [
            ("/etc/", "secret.png"),
            ("", "/etc/secret.png"),
            ("\\\\server\\share\\", "secret.png"),
            ("C:/Users/", "secret.png"),
            ("C:", "secret.png"),
        ] {
            assert!(
                matches!(contained(u, p), Err(Refused::Outside(_))),
                "{u:?} {p:?}"
            );
        }
    }

    #[test]
    fn a_url_of_another_scheme_is_refused() {
        for (u, p) in [
            ("file:///etc/", "secret.png"),
            ("", "file:///etc/secret.png"),
            ("", "qrc:/secret.png"),
            ("", "javascript:alert(1)"),
        ] {
            assert!(
                matches!(contained(u, p), Err(Refused::Outside(_))),
                "{u:?} {p:?}"
            );
        }
    }

    #[test]
    fn another_origin_is_refused() {
        for (u, p) in [
            ("https://elsewhere.example/", "a.png"),
            ("", "http://elsewhere.example/a.png"),
            ("//elsewhere.example/", "a.png"),
            ("%2F%2Felsewhere.example/", "a.png"),
        ] {
            assert!(
                matches!(contained(u, p), Err(Refused::Outside(_))),
                "{u:?} {p:?}"
            );
        }
        // Beside a remote file, a contained name stays on its origin and
        // below its path, whatever the file's URL carries after it.
        let name = contained("images/", "a.png").unwrap();
        assert_eq!(
            beside("https://cdn.example/anims/x.json?from=/other/", &name).as_deref(),
            Some("https://cdn.example/anims/images/a.png")
        );
    }

    #[test]
    fn an_encoded_dot_dot_is_refused() {
        for (u, p) in [
            ("%2e%2e/", "secret.png"),
            ("", "%2E%2E%2Fsecret.png"),
            ("images/", "%2e%2e%5c%2e%2e%5csecret.png"),
        ] {
            assert!(
                matches!(contained(u, p), Err(Refused::Outside(_))),
                "{u:?} {p:?}"
            );
        }
    }

    #[test]
    fn a_name_that_a_url_reads_otherwise_is_escaped() {
        // `%25` is a literal percent sign: decoded once here, it must stay
        // one when the reader decodes the URL.
        assert_eq!(
            contained("", "100%25 #1?.png").as_deref(),
            Ok("100%25%20%231%3F.png")
        );
        assert!(matches!(contained("images/", ""), Err(Refused::Empty(_))));
        assert!(matches!(contained("", "a\0.png"), Err(Refused::Outside(_))));
    }
}
