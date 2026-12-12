//! `ljos android run --watch`: each save of the application's QML
//! directory goes to the running application, which writes it where its
//! user layer reads and applies it with its state kept (ARCHITECTURE.md
//! §12.1, `ljos_dev::sources`). The computer listens on a loopback port
//! and `adb reverse` gives the phone the same port; the application
//! connects out to it, so nothing on the phone listens.

use std::collections::BTreeSet;
use std::io::BufReader;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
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

/// The loopback port the saves are served on, reversed to the phone.
pub(super) struct Saves<'a> {
    adb: &'a Adb,
    listener: TcpListener,
    port: u16,
    token: Token,
    dir: PathBuf,
}

enum Heard {
    Changed(Vec<PathBuf>),
    Connected(TcpStream),
}

impl<'a> Saves<'a> {
    /// Listens for the application and reverses the port to the phone.
    pub(super) fn open(adb: &'a Adb, dir: &Path) -> anyhow::Result<Self> {
        if !dir.is_dir() {
            bail!(
                "--watch follows a directory of QML, and {} is none",
                dir.display()
            );
        }
        let listener = TcpListener::bind("127.0.0.1:0").context("listening for the application")?;
        let port = listener.local_addr()?.port();
        let token = Token::generate()?;
        let tcp = format!("tcp:{port}");
        adb.run(&["reverse", &tcp, &tcp])?;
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
        std::thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                if shows(&connection, &token) {
                    let _ = tx.send(Heard::Connected(connection));
                } else {
                    outln!("a connection that did not show the token was closed");
                }
            }
        });
        outln!(
            "sending each save of {} to the application (adb reverse tcp:{})",
            self.dir.display(),
            self.port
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
                        send(&mut application, &frames(&self.dir, &saved));
                        continue;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => None,
                }
            };
            match heard {
                Some(Heard::Changed(paths)) => waiting.extend(paths),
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
        let tcp = format!("tcp:{}", self.port);
        let _ = self.adb.run(&["reverse", "--remove", &tcp]);
    }
}

/// Takes the reverse away when this is stopped by SIGINT or SIGTERM,
/// which run no destructor, and ends as the signal would have: a reverse
/// left behind holds the phone's port until adb restarts.
#[cfg(unix)]
fn remove_on_signals(adb: Adb, port: u16) {
    std::thread::spawn(move || {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .build()
        else {
            return;
        };
        let code = runtime.block_on(async {
            use tokio::signal::unix::{SignalKind, signal};
            let mut interrupt = signal(SignalKind::interrupt()).ok()?;
            let mut terminate = signal(SignalKind::terminate()).ok()?;
            Some(tokio::select! {
                _ = interrupt.recv() => 128 + 2,
                _ = terminate.recv() => 128 + 15,
            })
        });
        if let Some(code) = code {
            let tcp = format!("tcp:{port}");
            let _ = adb.run(&["reverse", "--remove", &tcp]);
            std::process::exit(code);
        }
    });
}

/// Where there are no such signals, Ctrl-C ends the process as it is.
#[cfg(not(unix))]
fn remove_on_signals(_adb: Adb, _port: u16) {}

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
/// gone. Hidden files and editors' backups (`.Main.qml.swp`, `Main.qml~`)
/// and directories send nothing, nor does a path outside `dir`.
fn frames(dir: &Path, paths: &BTreeSet<PathBuf>) -> Vec<Frame> {
    paths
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
            Some(match std::fs::read(path) {
                Ok(bytes) => Frame::Put {
                    path: path_text,
                    bytes,
                },
                Err(_) => Frame::Gone { path: path_text },
            })
        })
        .collect()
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
            frames(dir, &saved),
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
}
