//! `ljos android run --watch`: each save of the application's QML
//! directory goes to the running application, which writes it where its
//! user layer reads and applies it with its state kept (ARCHITECTURE.md
//! §12.1, `ljos_dev::sources`). The computer listens on a loopback port
//! and `adb reverse` leads a port the phone chose there; the application
//! connects out to it, so nothing of the application's listens.

use std::collections::BTreeSet;
use std::io::BufReader;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, bail};
use ljos_dev::sources::{self, Frame};
use ljos_mcp_core::Token;
use notify::{RecursiveMode, Watcher as _};

use super::Adb;
use crate::stdout::outln;

/// How long the files are quiet before what was saved is sent: an editor
/// writes a file, and often a backup and a rename, in one save.
const QUIET: Duration = Duration::from_millis(100);

/// How long a connection has to show the token.
const SHOW: Duration = Duration::from_secs(5);

/// How many connections may be showing their token at once. Each is
/// checked on a thread of its own, so one that shows nothing does not
/// keep the application waiting; past this many, a new one is closed.
const SHOWING: usize = 32;

/// The loopback port the saves are served on, and the phone's that leads
/// there.
pub(super) struct Saves<'a> {
    adb: &'a Adb,
    listener: TcpListener,
    /// The phone's, not the listener's.
    port: u16,
    token: Token,
    dir: PathBuf,
}

enum Heard {
    Changed(Vec<PathBuf>),
    Connected(TcpStream),
    /// A connection that was closed, and why.
    Refused(String),
}

impl<'a> Saves<'a> {
    /// Listens for the application and has adb lead a port of the phone's
    /// here.
    pub(super) fn open(adb: &'a Adb, dir: &Path) -> anyhow::Result<Self> {
        if !dir.is_dir() {
            bail!(
                "--watch follows a directory of QML, and {} is none",
                dir.display()
            );
        }
        let listener = TcpListener::bind("127.0.0.1:0").context("listening for the application")?;
        let token = Token::generate()?;
        let asked = sources::reverse_args(listener.local_addr()?.port());
        let printed = adb.output(&asked.each_ref().map(String::as_str))?;
        let port = sources::reversed_port(&printed).with_context(|| {
            format!(
                "adb {} did not say which port of the phone's it took: {printed:?}",
                asked.join(" ")
            )
        })?;
        remove_on_signals(adb.clone(), port);
        Ok(Self {
            adb,
            listener,
            port,
            token,
            dir: dir.to_owned(),
        })
    }

    /// What the application is started with to connect
    /// ([`sources::ENV`]).
    pub(super) fn extra(&self) -> String {
        format!("{} {}", self.port, self.token.as_str())
    }

    /// Sends each save to the application connected last, until this is
    /// stopped. Nothing runs while nothing is saved.
    pub(super) fn serve(self) -> anyhow::Result<()> {
        let (tx, rx) = mpsc::channel();
        let changed = tx.clone();
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                if let Ok(event) = event {
                    let _ = changed.send(Heard::Changed(event.paths));
                }
            })?;
        watcher.watch(&self.dir, RecursiveMode::Recursive)?;
        let listener = self.listener.try_clone()?;
        let token = self.token.clone();
        std::thread::spawn(move || admit(&listener, &token, &tx));
        outln!(
            "sending each save of {} to the application (adb reverse tcp:{} tcp:{})",
            self.dir.display(),
            self.port,
            self.listener.local_addr()?.port()
        );
        let mut application: Option<TcpStream> = None;
        let mut waiting: BTreeSet<PathBuf> = BTreeSet::new();
        loop {
            let heard = if waiting.is_empty() {
                rx.recv().ok()
            } else {
                match rx.recv_timeout(QUIET) {
                    Ok(heard) => Some(heard),
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        let saved = std::mem::take(&mut waiting);
                        let (frames, unsent) = frames(&self.dir, &saved);
                        for why in unsent {
                            outln!("not sent: {why}");
                        }
                        send(&mut application, &frames);
                        continue;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => None,
                }
            };
            match heard {
                Some(Heard::Changed(paths)) => waiting.extend(paths),
                Some(Heard::Refused(why)) => outln!("{why}"),
                Some(Heard::Connected(connection)) => {
                    outln!("the application connected");
                    application = Some(connection);
                }
                None => return Ok(()),
            }
        }
    }
}

impl Drop for Saves<'_> {
    fn drop(&mut self) {
        let _ = self.adb.run(&sources::unreverse_args(self.port));
    }
}

/// Takes the reverse away when this is stopped by a signal, which runs no
/// destructor: one left behind holds the phone's port until adb restarts.
fn remove_on_signals(adb: Adb, port: u16) {
    crate::signals::before_end(move |_| {
        let _ = adb.run(&sources::unreverse_args(port));
    });
}

/// Hands each connection that shows `token` to `heard`, checking each on
/// a thread of its own, at most [`SHOWING`] at once.
fn admit(listener: &TcpListener, token: &Token, heard: &mpsc::Sender<Heard>) {
    let showing = Arc::new(AtomicUsize::new(0));
    for connection in listener.incoming().flatten() {
        if showing.fetch_add(1, Ordering::SeqCst) >= SHOWING {
            showing.fetch_sub(1, Ordering::SeqCst);
            let _ = heard.send(Heard::Refused(format!(
                "a connection was closed: {SHOWING} others are still to show the token"
            )));
            continue;
        }
        let (token, heard, held) = (token.clone(), heard.clone(), Arc::clone(&showing));
        let checked = std::thread::Builder::new()
            .name("ljos-saves-token".into())
            .spawn(move || {
                let said = if shows(&connection, &token) {
                    Heard::Connected(connection)
                } else {
                    Heard::Refused("a connection that did not show the token was closed".into())
                };
                held.fetch_sub(1, Ordering::SeqCst);
                let _ = heard.send(said);
            });
        if checked.is_err() {
            showing.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

/// Whether `connection` shows `token` in time.
fn shows(connection: &TcpStream, token: &Token) -> bool {
    let _ = connection.set_read_timeout(Some(SHOW));
    let Ok(reader) = connection.try_clone() else {
        return false;
    };
    let shown = sources::shown(&mut BufReader::new(reader), |t| token.matches(t)).unwrap_or(false);
    let _ = connection.set_read_timeout(None);
    shown
}

/// Sends `frames` to the application, if one is connected; one that is
/// gone is forgotten, and the next to connect gets the saves after it.
fn send(application: &mut Option<TcpStream>, frames: &[Frame]) {
    let Some(connection) = application else {
        return;
    };
    for frame in frames {
        if let Err(e) = sources::write(connection, frame) {
            outln!("the application is gone ({e}); waiting for it to connect again");
            *application = None;
            return;
        }
        let (Frame::Put { path, .. } | Frame::Gone { path }) = frame;
        outln!("sent {path}");
    }
}

/// What the saves of `paths` under `dir` send: each file as it is now, or
/// gone; and why each file that sends nothing was not sent. Hidden files
/// and editors' backups (`.Main.qml.swp`, `Main.qml~`) and directories
/// send nothing, nor does a path outside `dir`, without a word. A file
/// the application would refuse (more than [`sources::MOST`], a line
/// break in its path) or that cannot be read now is not sent: only a
/// file that is not there any more is gone, and the application keeps
/// what it had of the others.
fn frames(dir: &Path, paths: &BTreeSet<PathBuf>) -> (Vec<Frame>, Vec<String>) {
    let mut unsent = Vec::new();
    let frames = paths
        .iter()
        .filter_map(|path| {
            let relative = path.strip_prefix(dir).ok()?;
            let parts: Vec<&str> = relative
                .components()
                .map(|c| c.as_os_str().to_str())
                .collect::<Option<_>>()?;
            let hidden = parts.iter().any(|p| p.starts_with('.') || p.ends_with('~'));
            if parts.is_empty() || hidden || path.is_dir() {
                return None;
            }
            let path_text = parts.join("/");
            if path_text.contains(['\n', '\r']) {
                unsent.push(format!("{path_text:?}: a path with a line break in it"));
                return None;
            }
            let read = std::fs::metadata(path).and_then(|meta| {
                let length = usize::try_from(meta.len()).unwrap_or(usize::MAX);
                if length > sources::MOST {
                    return Ok(Err(format!(
                        "{path_text}: {length} bytes, more than the {} a source file may be",
                        sources::MOST
                    )));
                }
                std::fs::read(path).map(Ok)
            });
            match read {
                // It grew as it was read.
                Ok(Ok(bytes)) if bytes.len() > sources::MOST => {
                    unsent.push(format!(
                        "{path_text}: more than the {} bytes a source file may be",
                        sources::MOST
                    ));
                    None
                }
                Ok(Ok(bytes)) => Some(Frame::Put {
                    path: path_text,
                    bytes,
                }),
                Ok(Err(why)) => {
                    unsent.push(why);
                    None
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    Some(Frame::Gone { path: path_text })
                }
                Err(e) => {
                    unsent.push(format!("{path_text}: {e}"));
                    None
                }
            }
        })
        .collect();
    (frames, unsent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_sends_the_file_as_it_is_now_and_a_removal_says_it_is_gone() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::create_dir(dir.join("parts")).unwrap();
        std::fs::write(dir.join("Main.qml"), "Item {}").unwrap();
        std::fs::write(dir.join("parts/A.qml"), "Rectangle {}").unwrap();
        std::fs::write(dir.join(".Main.qml.swp"), "x").unwrap();
        std::fs::write(dir.join("Main.qml~"), "x").unwrap();
        let saved: BTreeSet<PathBuf> = [
            "Main.qml",
            "parts/A.qml",
            "Gone.qml",
            ".Main.qml.swp",
            "Main.qml~",
            "parts",
        ]
        .iter()
        .map(|p| dir.join(p))
        .chain([PathBuf::from("/elsewhere/X.qml")])
        .collect();
        assert_eq!(
            frames(dir, &saved).0,
            [
                Frame::Gone {
                    path: "Gone.qml".into()
                },
                Frame::Put {
                    path: "Main.qml".into(),
                    bytes: b"Item {}".to_vec()
                },
                Frame::Put {
                    path: "parts/A.qml".into(),
                    bytes: b"Rectangle {}".to_vec()
                },
            ]
        );
    }

    /// An adb whose phone takes port 43011 for `tcp:0`, and refuses any
    /// port the computer names, as a phone where it is taken does.
    #[cfg(unix)]
    fn adb_of_a_phone(dir: &Path, printed: &str) -> Adb {
        let script = format!(
            r#"#!/bin/sh
echo "$*" >> '{log}'
case "$*" in
  "-s phone reverse tcp:0 tcp:"*) printf '{printed}' ;;
  "-s phone reverse --remove tcp:43011") ;;
  *) echo "adb: error: cannot bind listener: Address already in use" >&2; exit 1 ;;
esac
"#,
            log = dir.join("log").display(),
        );
        Adb {
            program: super::super::tests::stand_in(dir, "adb", &script).0,
            device: Some("phone".into()),
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_application_connects_to_the_port_the_phone_chose() {
        let tmp = tempfile::tempdir().unwrap();
        let adb = adb_of_a_phone(tmp.path(), r"43011\n");
        let saves = Saves::open(&adb, tmp.path()).unwrap();
        let here = saves.listener.local_addr().unwrap().port();
        assert_eq!(saves.extra(), format!("43011 {}", saves.token.as_str()));
        drop(saves);
        let log = std::fs::read_to_string(tmp.path().join("log")).unwrap();
        assert_eq!(
            log.lines().collect::<Vec<_>>(),
            [
                format!("-s phone reverse tcp:0 tcp:{here}"),
                "-s phone reverse --remove tcp:43011".to_owned(),
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_adb_that_names_no_port_is_an_error_that_says_so() {
        let tmp = tempfile::tempdir().unwrap();
        let adb = adb_of_a_phone(tmp.path(), "");
        let Err(e) = Saves::open(&adb, tmp.path()) else {
            panic!("opened without a port");
        };
        let said = format!("{e:#}");
        assert!(
            said.contains("did not say which port of the phone's it took"),
            "{said}"
        );
    }

    // Windows says a path under a file is not found, so there it is gone.
    #[cfg(unix)]
    #[test]
    fn a_file_the_application_would_refuse_or_that_cannot_be_read_is_not_sent() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::write(dir.join("Main.qml"), "Item {}").unwrap();
        let big = std::fs::File::create(dir.join("Big.qml")).unwrap();
        big.set_len(sources::MOST as u64 + 1).unwrap();
        // Not a file that is gone: reading it fails otherwise.
        let unreadable = dir.join("Main.qml/In.qml");
        let saved: BTreeSet<PathBuf> = [dir.join("Big.qml"), unreadable, dir.join("Main.qml")]
            .into_iter()
            .collect();
        let (frames, unsent) = frames(dir, &saved);
        assert_eq!(
            frames,
            [Frame::Put {
                path: "Main.qml".into(),
                bytes: b"Item {}".to_vec()
            }]
        );
        assert_eq!(unsent.len(), 2, "{unsent:?}");
        assert!(
            unsent[0].starts_with("Big.qml: 16777217 bytes"),
            "{unsent:?}"
        );
        assert!(unsent[1].starts_with("Main.qml/In.qml: "), "{unsent:?}");
    }

    #[cfg(unix)]
    #[test]
    fn a_path_no_frame_can_say_is_not_sent() {
        let tmp = tempfile::tempdir().unwrap();
        let odd = tmp.path().join("a\nb.qml");
        std::fs::write(&odd, "Item {}").unwrap();
        let (frames, unsent) = frames(tmp.path(), &BTreeSet::from([odd]));
        assert!(frames.is_empty(), "{frames:?}");
        assert_eq!(unsent, ["\"a\\nb.qml\": a path with a line break in it"]);
    }

    #[test]
    fn a_connection_that_shows_nothing_does_not_keep_the_application_waiting() {
        use std::io::Write as _;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let token = Token::generate().unwrap();
        let (tx, rx) = mpsc::channel();
        let admitted = token.clone();
        std::thread::spawn(move || admit(&listener, &admitted, &tx));
        // Says nothing, and stays.
        let _silent = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut application = TcpStream::connect(("127.0.0.1", port)).unwrap();
        writeln!(application, "{}", token.as_str()).unwrap();
        // Well before the silent one's SHOW is up.
        match rx.recv_timeout(SHOW / 2) {
            Ok(Heard::Connected(_)) => {}
            Ok(Heard::Refused(why)) => panic!("refused: {why}"),
            Ok(Heard::Changed(_)) => panic!("a change"),
            Err(e) => panic!("the application was not let in while another showed nothing: {e}"),
        }
    }
}
