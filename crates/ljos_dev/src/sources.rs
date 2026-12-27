//! A developer's saves sent to an application on another device
//! (`ljos android run --watch`, ARCHITECTURE.md §12.1): the computer
//! serves them on a loopback port, `adb reverse` leads a port of the
//! phone's there ([`reverse_args`]), and the application connects to it
//! and writes each file it is sent into the directory its user layer
//! watches, which applies it with the application's state kept. The device
//! compiles, as a development build links the compiler; nothing compiled
//! crosses the wire.
//!
//! The application speaks first: the token it was started with, on a
//! line. The computer sends nothing to a connection that does not show
//! it, as any application on the phone can reach the reversed port. Then
//! the computer sends frames, until it ends the connection:
//!
//! ```text
//! put <length> <path>\n<length bytes>
//! gone <path>\n
//! ```
//!
//! A path is relative to the watched directory, with `/` between its
//! parts, and names nothing outside it.

use std::io::{self, BufRead, Read, Write};
use std::path::{Component, Path, PathBuf};

/// What the application is started with to follow a developer's saves:
/// `<port> <token>`, the loopback port of its device to connect to and the
/// token to show.
pub const ENV: &str = "LJOS_DEV_SOURCES";

/// The directory the application keeps the saves in when it has no user
/// directory of its own: on a phone, its files directory.
pub const DIR_ENV: &str = "LJOS_DEV_DIR";

/// The most one file may be: a project's source, not its media.
pub const MOST: usize = 16 << 20;

/// What the computer sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    /// A file saved, with all it holds.
    Put { path: String, bytes: Vec<u8> },
    /// A file removed.
    Gone { path: String },
}

/// Writes one frame.
///
/// # Errors
/// The connection's, or a path with a line break in it, which no frame
/// can say.
pub fn write(to: &mut impl Write, frame: &Frame) -> io::Result<()> {
    let bad = |path: &str| path.contains(['\n', '\r']);
    match frame {
        Frame::Put { path, .. } | Frame::Gone { path } if bad(path) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{path:?}: a path with a line break in it"),
        )),
        Frame::Put { path, bytes } => {
            writeln!(to, "put {} {path}", bytes.len())?;
            to.write_all(bytes)?;
            to.flush()
        }
        Frame::Gone { path } => {
            writeln!(to, "gone {path}")?;
            to.flush()
        }
    }
}

/// Reads the next frame, `None` once the computer ended the connection.
///
/// # Errors
/// The connection's, or what is not a frame.
pub fn read(from: &mut impl BufRead) -> io::Result<Option<Frame>> {
    let mut line = String::new();
    if from.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let bad = || io::Error::new(io::ErrorKind::InvalidData, format!("not a frame: {line:?}"));
    let line = line.strip_suffix('\n').ok_or_else(bad)?;
    if let Some(path) = line.strip_prefix("gone ") {
        return Ok(Some(Frame::Gone { path: path.into() }));
    }
    let (length, path) = line
        .strip_prefix("put ")
        .and_then(|rest| rest.split_once(' '))
        .ok_or_else(bad)?;
    let length: usize = length.parse().map_err(|_| bad())?;
    if length > MOST {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{path}: {length} bytes, more than a source file is"),
        ));
    }
    let mut bytes = vec![0; length];
    from.read_exact(&mut bytes)?;
    Ok(Some(Frame::Put {
        path: path.into(),
        bytes,
    }))
}

/// Where `path` is below `dir`, or `None` for a path that would leave it
/// (absolute, `..`, empty).
#[must_use]
pub fn below(dir: &Path, path: &str) -> Option<PathBuf> {
    let relative = Path::new(path);
    let inside = !path.is_empty()
        && relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
    inside.then(|| dir.join(relative))
}

/// Does what `frame` says to the files of `dir`. A file is written beside
/// itself under a name the watcher passes over and then renamed into
/// place, so the watcher never reads half of it.
///
/// # Errors
/// A path outside `dir`, or the file system's.
pub fn apply(dir: &Path, frame: &Frame) -> io::Result<()> {
    let (Frame::Put { path, .. } | Frame::Gone { path }) = frame;
    let to = below(dir, path).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{path:?} is not a path below the watched directory"),
        )
    })?;
    match frame {
        Frame::Put { bytes, .. } => {
            let parent = to.parent().unwrap_or(dir);
            std::fs::create_dir_all(parent)?;
            let name = to.file_name().unwrap_or_default().to_string_lossy();
            let beside = parent.join(format!(".{name}.ljos-incoming"));
            std::fs::write(&beside, bytes)?;
            std::fs::rename(&beside, &to)
        }
        Frame::Gone { .. } => match std::fs::remove_file(&to) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done,
        },
    }
}

/// The application's side: shows `token` on `connection`, then applies
/// each frame to `dir` until the computer ends the connection. A frame
/// that cannot be applied goes to `refused`, with why, and the next is
/// read: it was read whole, so the connection is still at a frame, and
/// one file the device cannot write does not end the saves to come.
///
/// # Errors
/// The connection's, or what is not a frame: after that the connection
/// is not at a frame.
pub fn follow(
    connection: impl Read + Write,
    token: &str,
    dir: &Path,
    mut refused: impl FnMut(&str, io::Error),
) -> io::Result<()> {
    let mut connection = io::BufReader::new(connection);
    writeln!(connection.get_mut(), "{token}")?;
    connection.get_mut().flush()?;
    while let Some(frame) = read(&mut connection)? {
        if let Err(e) = apply(dir, &frame) {
            let (Frame::Put { path, .. } | Frame::Gone { path }) = &frame;
            refused(path, e);
        }
    }
    Ok(())
}

/// The port and token of [`ENV`]'s value.
#[must_use]
pub fn parse_env(value: &str) -> Option<(u16, &str)> {
    let (port, token) = value.trim().split_once(' ')?;
    let port = port.parse().ok()?;
    (!token.is_empty()).then_some((port, token))
}

/// What adb is given to lead a port of the phone's to `port` here, which
/// it prints ([`reversed_port`]). The phone chooses its own: one that is
/// free here may be taken there, and not only by who listens at it. Each
/// connection adb makes to the phone's inspector holds a port of the
/// phone's for a minute after it closed.
#[must_use]
pub fn reverse_args(port: u16) -> [String; 3] {
    ["reverse".into(), "tcp:0".into(), format!("tcp:{port}")]
}

/// The phone's port, of what adb `printed` for [`reverse_args`].
#[must_use]
pub fn reversed_port(printed: &str) -> Option<u16> {
    printed.trim().parse().ok().filter(|port| *port != 0)
}

/// What adb is given to take the reverse of the phone's `port` away, and
/// no other.
#[must_use]
pub fn unreverse_args(port: u16) -> [String; 3] {
    ["reverse".into(), "--remove".into(), format!("tcp:{port}")]
}

/// The computer's side of a connection: whether its first line is
/// `token` shown (`matches` compares it).
///
/// # Errors
/// The connection's.
pub fn shown(from: &mut impl BufRead, matches: impl Fn(&str) -> bool) -> io::Result<bool> {
    let mut line = String::new();
    // A token is 64 characters: a longer line is not one.
    from.take(256).read_line(&mut line)?;
    Ok(line.strip_suffix('\n').is_some_and(matches))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::net::{TcpListener, TcpStream};

    fn put(path: &str, text: &str) -> Frame {
        Frame::Put {
            path: path.into(),
            bytes: text.as_bytes().to_vec(),
        }
    }

    #[test]
    fn frames_read_back_as_they_were_written() {
        let frames = [
            put("Main.qml", "import QtQuick\nItem {}\n"),
            put("parts/Ljós.qml", ""),
            Frame::Gone {
                path: "Old.qml".into(),
            },
        ];
        let mut wire = Vec::new();
        for f in &frames {
            write(&mut wire, f).unwrap();
        }
        let mut wire = Cursor::new(wire);
        for f in &frames {
            assert_eq!(read(&mut wire).unwrap().as_ref(), Some(f));
        }
        assert_eq!(read(&mut wire).unwrap(), None);
    }

    #[test]
    fn what_is_not_a_frame_is_refused() {
        for wire in [
            "hello\n",
            "put x Main.qml\n",
            "put 3 Main.qml",
            "put 9 Main.qml\nab",
        ] {
            assert!(read(&mut Cursor::new(wire)).is_err(), "{wire:?}");
        }
        let too_big = format!("put {} Main.qml\n", MOST + 1);
        assert!(read(&mut Cursor::new(too_big)).is_err());
        assert!(write(&mut Vec::new(), &put("a\nb.qml", "")).is_err());
    }

    #[test]
    fn a_path_never_leaves_the_directory() {
        let dir = Path::new("/w");
        assert_eq!(below(dir, "a/B.qml"), Some(PathBuf::from("/w/a/B.qml")));
        for outside in ["", "/etc/passwd", "../x.qml", "a/../../x.qml", "./x.qml"] {
            assert_eq!(below(dir, outside), None, "{outside:?}");
        }
        let tmp = tempfile::tempdir().unwrap();
        assert!(apply(tmp.path(), &put("../x.qml", "x")).is_err());
    }

    #[test]
    fn a_save_is_written_whole_and_a_removal_removes() {
        let tmp = tempfile::tempdir().unwrap();
        apply(tmp.path(), &put("parts/A.qml", "one")).unwrap();
        apply(tmp.path(), &put("parts/A.qml", "two")).unwrap();
        let names: Vec<_> = std::fs::read_dir(tmp.path().join("parts"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        // Nothing is left beside it.
        assert_eq!(names, ["A.qml"]);
        let a = tmp.path().join("parts/A.qml");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "two");
        let gone = Frame::Gone {
            path: "parts/A.qml".into(),
        };
        apply(tmp.path(), &gone).unwrap();
        assert!(!a.exists());
        // A file already gone is not an error.
        apply(tmp.path(), &gone).unwrap();
    }

    #[test]
    fn the_application_shows_its_token_then_takes_what_comes() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_owned();
        let app = std::thread::spawn(move || {
            let mut refused = Vec::new();
            let followed = follow(
                TcpStream::connect(("127.0.0.1", port)).unwrap(),
                "t0k",
                &dir,
                |path, e| refused.push(format!("{path}: {e}")),
            );
            followed.map(|()| refused)
        });
        let (connection, _) = listener.accept().unwrap();
        let mut reader = io::BufReader::new(connection.try_clone().unwrap());
        assert!(shown(&mut reader, |t| t == "t0k").unwrap());
        let mut connection = connection;
        write(&mut connection, &put("Main.qml", "Item {}")).unwrap();
        // One the device cannot write: a directory where a file is.
        write(&mut connection, &put("Main.qml/In.qml", "x")).unwrap();
        write(&mut connection, &put("Other.qml", "Item {}")).unwrap();
        drop(connection);
        drop(reader);
        let refused = app.join().unwrap().unwrap();
        // It is refused, and the saves after it still come.
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(refused[0].starts_with("Main.qml/In.qml: "), "{refused:?}");
        let main = tmp.path().join("Main.qml");
        assert_eq!(std::fs::read_to_string(main).unwrap(), "Item {}");
        let other = tmp.path().join("Other.qml");
        assert_eq!(std::fs::read_to_string(other).unwrap(), "Item {}");
    }

    #[test]
    fn a_connection_without_the_token_is_told_nothing() {
        let shows = |wire: &str| shown(&mut Cursor::new(wire), |t| t == "t0k").unwrap();
        assert!(shows("t0k\n"));
        assert!(!shows("t0kx\n"));
        assert!(!shows("t0k"));
        assert!(!shows(&"t".repeat(300)));
    }

    #[test]
    fn the_phone_chooses_the_port_that_is_reversed_and_adb_says_which() {
        assert_eq!(reverse_args(43210), ["reverse", "tcp:0", "tcp:43210"]);
        assert_eq!(reversed_port("43011\n"), Some(43011));
        assert_eq!(reversed_port("43011\r\n"), Some(43011));
        for not_one in ["", "\n", "0\n", "70000\n", "tcp:43011\n"] {
            assert_eq!(reversed_port(not_one), None, "{not_one:?}");
        }
        assert_eq!(unreverse_args(43011), ["reverse", "--remove", "tcp:43011"]);
    }

    #[test]
    fn the_environment_names_a_port_and_a_token() {
        assert_eq!(parse_env("4521 abc\n"), Some((4521, "abc")));
        for bad in ["", "4521", "x abc", "4521 ", "70000 abc"] {
            assert_eq!(parse_env(bad), None, "{bad:?}");
        }
    }
}
