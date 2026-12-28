//! `ljos android`: build an application's library for Android, pack it
//! into the Gradle template (`android/` in the repository) and, with
//! `run`, install and start it (ARCHITECTURE.md §10.3).
//!
//! The application is a crate whose library is a `cdylib` with an
//! `android_main` (`examples/android_hello`). Nothing is installed: the
//! NDK, the SDK, `cargo-ndk`, Gradle and a JDK are found where they are,
//! or named in the error.
//!
//! | Step | What runs |
//! |---|---|
//! | the library | `cargo ndk -t <abi> -P 26 build --lib -p <package>`, each ABI, then its `lib<name>.so` alone, stripped with the NDK's `llvm-strip`, into `<project>/app/src/main/jniLibs/<abi>/`; cargo's own file keeps its symbols for symbolication |
//! | the project | the template, filled from the package and its `[package.metadata.ljos.android]` (`android/README.md`), in `<target>/android/<package>/` |
//! | the package | `gradle -p <project> assembleDebug` (or `assembleRelease`), on `JAVA_HOME`'s JDK |
//! | `run` | `adb install -r <apk>`, then `adb shell am start -n <id>/dev.ljos.LjosActivity` |
//! | `run --mcp=<caps>` | the library built with `ljos/mcp`, a debug package, and `am start -S … --es dev.ljos.MCP <caps>`: the activity hands the capabilities to the application as `LJOS_MCP`, with its files directory as `LJOS_MCP_DIR` |
//! | `run --watch[=<dir>]` | the library built with `ljos/dev` (or `ljos/mcp`), a debug package, a port the phone chooses led to a loopback port here (`adb reverse tcp:0 tcp:<port here>`, which prints it), and `am start -S … --es dev.ljos.SOURCES "<phone's port> <token>"`: the activity hands it to the application as `LJOS_DEV_SOURCES`, which connects back, and each save of `<dir>` (`qml` in the crate) is sent to it, written where its user layer reads and applied with its state kept (`android/saves.rs`) |
//! | `connect` | `adb shell run-as <id>` lists and reads the inspector's token file, `adb forward tcp:<port> tcp:<port>` reaches its port at the same port here, the one its Host check takes, and a token file for this computer is written (ARCHITECTURE.md §19.7) |
//! | `disconnect` | `adb forward --remove tcp:<port>` of the forward `connect` made, while adb lists it as this device's, and its token file removed |

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, bail};
use clap::{Args, Subcommand};
use ljos_mcp_core::CapSet;
use ljos_mcp_core::protocol::TokenFileBody;

use crate::stdout::outln;

mod saves;

/// The lowest Android API level Ljós runs on (ARCHITECTURE.md §10.3).
const MIN_SDK: u32 = 26;

/// The ABIs Ljós builds, as Android names them.
const ABIS: [&str; 2] = ["arm64-v8a", "x86_64"];

/// The Rust target an ABI's library is built for, under which cargo puts it.
fn rust_target(abi: &str) -> Option<&'static str> {
    match abi {
        "arm64-v8a" => Some("aarch64-linux-android"),
        "x86_64" => Some("x86_64-linux-android"),
        _ => None,
    }
}

/// The activity the template's manifest declares.
const ACTIVITY: &str = "dev.ljos.LjosActivity";

/// The extra of the intent that starts the activity with the inspector:
/// the capabilities, as `--mcp=` takes them. LjosActivity reads it only in
/// a debuggable package.
const MCP_EXTRA: &str = "dev.ljos.MCP";

/// The extra of the intent that starts the activity following the
/// developer's saves: the port and token, as `ljos_dev::sources::ENV`
/// takes them. LjosActivity reads it only in a debuggable package.
const SOURCES_EXTRA: &str = "dev.ljos.SOURCES";

/// Where the inspector of an application on the phone writes its token
/// file, below the application's own directory (`LJOS_MCP_DIR` is its
/// files directory, and the token file goes to `target/ljos/` below it).
const TOKEN_DIR: &str = "files/target/ljos";

/// The Gradle template, by the path it is written to in the project.
const TEMPLATE: [(&str, &str); 15] = [
    (
        "settings.gradle.kts",
        include_str!("../../../android/settings.gradle.kts"),
    ),
    (
        "build.gradle.kts",
        include_str!("../../../android/build.gradle.kts"),
    ),
    (
        "gradle.properties",
        include_str!("../../../android/gradle.properties"),
    ),
    (
        "app/build.gradle.kts",
        include_str!("../../../android/app/build.gradle.kts"),
    ),
    (
        "app/src/main/AndroidManifest.xml",
        include_str!("../../../android/app/src/main/AndroidManifest.xml"),
    ),
    (
        "app/src/main/java/dev/ljos/LjosActivity.java",
        include_str!("../../../android/app/src/main/java/dev/ljos/LjosActivity.java"),
    ),
    (
        "app/src/main/java/com/google/androidgamesdk/TextInputOf.java",
        include_str!(
            "../../../android/app/src/main/java/com/google/androidgamesdk/TextInputOf.java"
        ),
    ),
    (
        "app/src/main/java/dev/ljos/LjosServices.java",
        include_str!("../../../android/app/src/main/java/dev/ljos/LjosServices.java"),
    ),
    (
        "app/src/main/java/dev/ljos/LjosDocuments.java",
        include_str!("../../../android/app/src/main/java/dev/ljos/LjosDocuments.java"),
    ),
    (
        "app/src/main/java/dev/ljos/LjosPermissions.java",
        include_str!("../../../android/app/src/main/java/dev/ljos/LjosPermissions.java"),
    ),
    (
        "app/src/main/java/dev/ljos/LjosCamera.java",
        include_str!("../../../android/app/src/main/java/dev/ljos/LjosCamera.java"),
    ),
    (
        "app/src/main/java/dev/ljos/LjosWebView.java",
        include_str!("../../../android/app/src/main/java/dev/ljos/LjosWebView.java"),
    ),
    (
        "app/src/debug/AndroidManifest.xml",
        include_str!("../../../android/app/src/debug/AndroidManifest.xml"),
    ),
    (
        "app/src/main/res/xml/ljos_clipboard_paths.xml",
        include_str!("../../../android/app/src/main/res/xml/ljos_clipboard_paths.xml"),
    ),
    ("README.md", include_str!("../../../android/README.md")),
];

/// The build script of the application's own sources, written only for a
/// package that names a directory of them ([`Own`]).
const OWN_TEMPLATE: (&str, &str) = (
    "own/build.gradle.kts",
    include_str!("../../../android/own/build.gradle.kts"),
);

#[derive(Subcommand)]
pub enum AndroidCommand {
    /// Build the application's package (an `.apk`) and print its path.
    Bundle(Build),
    /// Build the package, install it on the device or emulator `adb` sees,
    /// and start it.
    Run {
        #[command(flatten)]
        build: Build,
        /// The device to install on (`adb -s`), when there is more than one.
        #[arg(long)]
        device: Option<String>,
        /// Serve the application's inspector to clients holding these
        /// capabilities (inspect, input, mutate, eval, app), as `ljos run --mcp`
        /// does; `ljos android connect` then reaches it. Builds the library
        /// with `ljos/mcp`; a debug package only.
        #[arg(long, value_name = "CAPS", value_parser = crate::run::parse_caps)]
        mcp: Option<CapSet>,
        /// Send each save of the application's QML directory (`qml` in its
        /// crate, or DIR there) to the running application, which applies
        /// it with its state kept, until this is stopped. Over `adb
        /// reverse`: the application connects to a loopback port here.
        /// Builds the library with `ljos/dev`; a debug package only.
        #[arg(long, value_name = "DIR", num_args = 0..=1, default_missing_value = "qml")]
        watch: Option<PathBuf>,
    },
    /// Reach the inspector of an application running on the phone, one
    /// started with `ljos android run --mcp`: forward a port of this
    /// computer to it over adb, read its token with `run-as`, and write a
    /// token file that `ljos observe`, `ljos attach` and agents take.
    Connect {
        /// The application's crate, for its id, as `run` takes it.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// The application's id, instead of the one its crate gets.
        #[arg(long)]
        application_id: Option<String>,
        /// The device (`adb -s`), when there is more than one.
        #[arg(long)]
        device: Option<String>,
        /// The token file to write, by default
        /// `target/ljos/android-<id>.json` here.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Undo `connect`: remove the forward its token file names, while adb
    /// still lists it as this device's going to the same port, and the
    /// token file. A forward another device or application holds stays.
    Disconnect {
        /// The application's crate, for its id, as `connect` takes it.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// The application's id, instead of the one its crate gets.
        #[arg(long)]
        application_id: Option<String>,
        /// The device (`adb -s`), when there is more than one.
        #[arg(long)]
        device: Option<String>,
        /// The token file `connect` wrote, by default
        /// `target/ljos/android-<id>.json` here.
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

#[derive(Args)]
pub struct Build {
    /// The application's crate: a directory with its `Cargo.toml`.
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Build with optimisations and pack a release package.
    #[arg(long)]
    release: bool,
    /// One ABI to build (arm64-v8a or x86_64) instead of both; repeatable.
    #[arg(long = "abi")]
    abis: Vec<String>,
    /// The application's id, by default `dev.ljos.<package>`.
    #[arg(long)]
    application_id: Option<String>,
    /// The name the launcher shows, by default the package's.
    #[arg(long)]
    label: Option<String>,
    /// An argument passed on to Gradle (`--offline`, a signing property);
    /// repeatable.
    #[arg(long = "gradle-arg", allow_hyphen_values = true)]
    gradle_args: Vec<String>,
}

pub fn run(command: AndroidCommand) -> anyhow::Result<()> {
    match command {
        AndroidCommand::Bundle(build) => {
            let built = build.bundle()?;
            outln!("{}", built.apk.display());
            Ok(())
        }
        AndroidCommand::Run {
            build,
            device,
            mcp,
            watch,
        } => {
            if mcp.is_some() && build.release {
                bail!(
                    "--mcp serves the inspector from a debug package only \
                     (ARCHITECTURE.md §19.7): leave out --release"
                );
            }
            if watch.is_some() && build.release {
                bail!("--watch follows saves in a debug package only: leave out --release");
            }
            let built = build.bundle_with(features(mcp.is_some(), watch.is_some()))?;
            let adb = Adb::found(device)?;
            let apk = built.apk.to_string_lossy();
            adb.run(&["install", "-r", &apk])?;
            let saves = match &watch {
                Some(dir) => Some(saves::Saves::open(&adb, &build.path.join(dir))?),
                None => None,
            };
            let extra = saves.as_ref().map(saves::Saves::extra);
            adb.run(&start_args(&built.application_id, mcp, extra.as_deref()))?;
            outln!("started {}", built.application_id);
            match saves {
                Some(saves) => saves.serve(),
                None => Ok(()),
            }
        }
        AndroidCommand::Connect {
            path,
            application_id,
            device,
            out,
        } => {
            let id = match application_id {
                Some(id) => id,
                None => default_application_id(&package(&path)?.name),
            };
            let out = out.unwrap_or_else(|| {
                PathBuf::from("target")
                    .join("ljos")
                    .join(format!("android-{id}.json"))
            });
            let url = connect(&Adb::found(device)?, &id, &out)?;
            outln!("{} at {url}, token in {}", id, out.display());
            Ok(())
        }
        AndroidCommand::Disconnect {
            path,
            application_id,
            device,
            out,
        } => {
            let out = match out {
                Some(out) => out,
                None => {
                    let id = match application_id {
                        Some(id) => id,
                        None => default_application_id(&package(&path)?.name),
                    };
                    PathBuf::from("target")
                        .join("ljos")
                        .join(format!("android-{id}.json"))
                }
            };
            disconnect(&Adb::found(device)?, &out)
        }
    }
}

/// The features of the facade the library is built with: the inspector's
/// (`ljos/mcp`, which has the development build's), or the development
/// build's alone (`ljos/dev`: the compiler and the user layer the saves
/// go to).
fn features(mcp: bool, watch: bool) -> &'static [&'static str] {
    match (mcp, watch) {
        (true, _) => &["ljos/mcp"],
        (false, true) => &["ljos/dev"],
        (false, false) => &[],
    }
}

/// What `adb shell am start` is given to start the application, with the
/// inspector when `mcp` asks for it and following the developer's saves
/// when `sources` names where (`ljos_dev::sources::ENV`). `-S` stops a
/// running one first: the application reads both once, as its process
/// starts.
fn start_args(application_id: &str, mcp: Option<CapSet>, sources: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = ["shell", "am", "start"].map(String::from).into();
    if mcp.is_some() || sources.is_some() {
        args.push("-S".into());
    }
    if let Some(caps) = mcp {
        let caps: Vec<String> = caps.iter().map(|c| c.to_string()).collect();
        args.extend(["--es".into(), MCP_EXTRA.into(), caps.join(",")]);
    }
    if let Some(sources) = sources {
        // `adb shell` hands the line to the phone's shell: quoted, the
        // port and token are one argument.
        args.extend(["--es".into(), SOURCES_EXTRA.into(), format!("'{sources}'")]);
    }
    args.extend(["-n".into(), format!("{application_id}/{ACTIVITY}")]);
    args
}

/// adb, talking to one device.
#[derive(Clone)]
struct Adb {
    program: PathBuf,
    device: Option<String>,
}

impl Adb {
    /// adb: `ADB`, on `PATH`, else in the SDK.
    fn found(device: Option<String>) -> anyhow::Result<Self> {
        let program = match std::env::var_os("ADB").filter(|a| !a.is_empty()) {
            Some(adb) => PathBuf::from(adb),
            None => tool("adb", "platform-tools/adb")?,
        };
        Ok(Self { program, device })
    }

    fn command(&self, args: &[impl AsRef<std::ffi::OsStr>]) -> Command {
        let mut c = Command::new(&self.program);
        if let Some(d) = &self.device {
            c.args(["-s", d]);
        }
        c.args(args);
        c
    }

    fn run(&self, args: &[impl AsRef<std::ffi::OsStr>]) -> anyhow::Result<()> {
        status(&mut self.command(args), "adb")
    }

    /// What adb printed, without the carriage returns a device's shell
    /// puts before each newline.
    fn output(&self, args: &[&str]) -> anyhow::Result<String> {
        let out = self.command(args).output().context("starting adb")?;
        if !out.status.success() {
            bail!(
                "adb {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        Ok(String::from_utf8_lossy(&out.stdout).replace('\r', ""))
    }
}

/// Reaches the inspector of `application_id` on the device and writes a
/// token file for this computer to `out`; returns the address there.
fn connect(adb: &Adb, application_id: &str, out: &Path) -> anyhow::Result<String> {
    connect_asking(adb, application_id, out, &asking(adb))
}

/// How [`connect`] and [`disconnect`] ask who answers at a port here
/// whose forward goes to the same port on the device.
fn asking(adb: &Adb) -> impl Fn(u16, &str, &str) -> Answer + '_ {
    |port, path, token| {
        unless_unheard(listens_on_device(adb, port), || {
            who_answers(port, path, token)
        })
    }
}

/// [`connect`], asking `ask` who answers at a port here.
fn connect_asking(
    adb: &Adb,
    application_id: &str,
    out: &Path,
    ask: &dyn Fn(u16, &str, &str) -> Answer,
) -> anyhow::Result<String> {
    let run_as = |args: &[&str]| {
        let mut all = vec!["shell", "run-as", application_id];
        all.extend_from_slice(args);
        adb.output(&all)
    };
    const START: &str = "start it with `ljos android run --mcp=inspect` \
                         (a debug package; run-as reads only those)";
    let listed = run_as(&["ls", "-t", TOKEN_DIR])
        .with_context(|| format!("no inspector of {application_id} on the device: {START}"))?;
    let names: Vec<&str> = listed
        .lines()
        .map(str::trim)
        // Only an inspector's name: the application names the files, and
        // a name reaches the device's shell as it is.
        .filter(|n| {
            n.strip_prefix("mcp-")
                .and_then(|n| n.strip_suffix(".json"))
                .is_some_and(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()))
        })
        .collect();
    if names.is_empty() {
        bail!("{application_id} serves no inspector: {START}");
    }
    // An inspector removes its file when it stops, but one the system
    // killed (`am start -S` kills the last run) leaves it: only the file of
    // the process running now is the inspector's.
    // What runs is asked before anything is removed: a file is removed
    // only when `pidof` answered and its process is not among them.
    let running = running(adb, application_id)?;
    let mut found = None;
    for name in names {
        let path = format!("{TOKEN_DIR}/{name}");
        let text = run_as(&["cat", &path])?;
        let body =
            TokenFileBody::parse(&text).with_context(|| format!("{path} of {application_id}"))?;
        if body.pid.is_none_or(|pid| running.contains(&pid)) {
            found = Some(body);
            break;
        }
        // Left by a process that is gone: no one else removes it.
        let _ = run_as(&["rm", "-f", &path]);
    }
    let Some(body) = found else {
        bail!("the inspector of {application_id} is not running: {START}");
    };
    let (port, rest) = loopback_port(&body.url)?;
    // The inspector answers only a request whose Host names its own port,
    // and a client names the port of the address it was given: the port
    // here is the device's.
    let forward = format!("tcp:{port}");
    let listed = device_forwards(adb)?;
    let goes = |local: &str| {
        listed
            .iter()
            .find(|(here, _)| here == local)
            .map(|(_, there)| there.as_str())
    };
    // The last connect's forward, while adb still lists it as this
    // device's and going where that connect made it go: after adb
    // restarted, or once rebound, the port may be another's forward, and
    // `--remove` names the port alone.
    // Read before this connect writes its own over it: the old forward's
    // inspector is asked with the token it gave.
    let before = last_connect(out);
    let last = before.as_ref().map(|(old, _, _)| *old).filter(|old| {
        let local = format!("tcp:{old}");
        goes(&local) == Some(local.as_str())
    });
    let made = if goes(&forward) == Some(forward.as_str()) {
        // One reaches it already: the last connect's, even when its token
        // file went with `target/`.
        false
    } else {
        // Over the last connect's own forward at this port only: a port
        // that is not this device's forward is another's.
        let mut args = vec!["forward"];
        if last != Some(port) {
            args.push("--no-rebind");
        }
        args.extend([forward.as_str(), forward.as_str()]);
        adb.output(&args).with_context(|| {
            // One adb keeps every device's forwards: the port may be
            // another phone's, which is not this connect's to take.
            let held = holder(adb, &forward)
                .map(|(serial, there)| format!(" is {serial}'s forward to its {there}, so it"))
                .unwrap_or_default();
            format!(
                "port {port} of this computer{held} could not be forwarded to the inspector: \
                 the inspector answers only at its own port, so that port must be free here"
            )
        })?;
        true
    };
    let url = format!("http://127.0.0.1:{port}{rest}");
    // The process is the phone's, not one of this computer's.
    let here = TokenFileBody {
        url: url.clone(),
        pid: None,
        ..body
    };
    // Whole, renamed into place: `attach` reads it again for every
    // message, and must not find it half written.
    if let Err(e) = ljos_mcp_core::write_token_text(out, &here.to_text()) {
        // No file records this forward, so no later connect would remove
        // it: each retry would leave one more. The last connect's at
        // another port, which its file still names, stays; one at this
        // port the new forward has replaced already.
        if made {
            let _ = adb.output(&["forward", "--remove", &forward]);
        }
        return Err(e.into());
    }
    // Nothing names the last connect's forward now, and nothing else
    // removes it: adb keeps it until it restarts. Unless another
    // application's connect took it: its inspector got the port on the
    // device the forward goes to, and that connect's token file may be
    // anywhere, so the inspector is asked with the last connect's token,
    // as disconnect asks it.
    if let Some(old) = last.filter(|old| *old != port)
        && let Some((_, path, token)) = &before
        && ask(old, path, token) != Answer::Another
    {
        let _ = adb.output(&["forward", "--remove", &format!("tcp:{old}")]);
    }
    Ok(url)
}

/// Removes the forward the connect that wrote `out` made, and `out`.
fn disconnect(adb: &Adb, out: &Path) -> anyhow::Result<()> {
    disconnect_asking(adb, out, &asking(adb))
}

/// Who answers at a port whose forward goes to the same port on the
/// device, `listening` saying whether anything listens there (`None` when
/// the device did not say): nobody when nothing does, what `ask` hears
/// otherwise. adb closes a connection to where nothing listens, but a busy
/// adb server closes it later than the question waits, and that silence
/// would keep a forward that leads nowhere.
fn unless_unheard(listening: Option<bool>, ask: impl FnOnce() -> Answer) -> Answer {
    match listening {
        Some(false) => Answer::Nobody,
        _ => ask(),
    }
}

/// Whether anything listens at `port` on the device, by its sockets.
fn listens_on_device(adb: &Adb, port: u16) -> Option<bool> {
    adb.output(&["shell", "cat /proc/net/tcp /proc/net/tcp6"])
        .ok()
        .map(|sockets| listens_at(&sockets, port))
}

/// Whether `sockets` (the kernel's `/proc/net/tcp` or `tcp6`) hold one
/// listening at `port`.
fn listens_at(sockets: &str, port: u16) -> bool {
    // `sl local_address rem_address st …`, the address `<hex ip>:<hex
    // port>`, and 0A the state LISTEN.
    sockets.lines().any(|line| {
        let mut fields = line.split_whitespace().skip(1);
        let (Some(local), Some(_), Some(state)) = (fields.next(), fields.next(), fields.next())
        else {
            return false;
        };
        state == "0A"
            && local
                .rsplit_once(':')
                .and_then(|(_, hex)| u16::from_str_radix(hex, 16).ok())
                == Some(port)
    })
}

/// [`disconnect`], asking `ask` who answers at a port here.
fn disconnect_asking(
    adb: &Adb,
    out: &Path,
    ask: &dyn Fn(u16, &str, &str) -> Answer,
) -> anyhow::Result<()> {
    // Only while adb lists it as this device's, going where the connect
    // made it go, and no other inspector answers through it: `--remove`
    // names the port alone, whoever holds it. Another application's
    // connect may have taken it with a token file anywhere, so the
    // inspector is asked, not the files.
    if let Some((port, path, token)) = last_connect(out) {
        let local = format!("tcp:{port}");
        // A listing adb did not give is not one without the forward: the
        // token file stays, naming it, for another try.
        let ours = device_forwards(adb)
            .context("the forward could not be told apart from another's, so it was kept")?
            .iter()
            .any(|(here, there)| *here == local && *there == local);
        if ours && ask(port, &path, &token) != Answer::Another {
            adb.output(&["forward", "--remove", &local])?;
        }
    }
    match std::fs::remove_file(out) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(anyhow::Error::new(e).context(format!("removing {}", out.display())))
        }
        _ => Ok(()),
    }
}

/// Who answers at a port of this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    /// Nothing does, or the connection closes unanswered: adb closes it
    /// when nothing listens at the port on the device.
    Nobody,
    /// An inspector that takes the token asked with.
    Ours,
    /// One that refuses it, or one that says nothing in time: what
    /// cannot be told is kept.
    Another,
}

/// How long a port here has to answer.
const ASKED_FOR: std::time::Duration = std::time::Duration::from_secs(2);

/// Who answers a request to `path` at `port` here that carries `token`:
/// an inspector refuses (401) a token not of its own start.
fn who_answers(port: u16, path: &str, token: &str) -> Answer {
    use std::io::{ErrorKind, Read, Write};
    let at = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = std::net::TcpStream::connect_timeout(&at, ASKED_FOR) else {
        return Answer::Nobody;
    };
    let _ = stream.set_read_timeout(Some(ASKED_FOR));
    let _ = stream.set_write_timeout(Some(ASKED_FOR));
    let path = if path.is_empty() { "/" } else { path };
    let asked = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\
         Authorization: Bearer {token}\r\nConnection: close\r\n\r\n"
    );
    if stream.write_all(asked.as_bytes()).is_err() {
        return Answer::Nobody;
    }
    // `HTTP/1.1 401`: the status is all that is read.
    let mut head = [0u8; 12];
    let mut got = 0;
    while got < head.len() {
        match stream.read(&mut head[got..]) {
            Ok(0) => break,
            Ok(n) => got += n,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Answer::Another;
            }
            Err(_) => return Answer::Nobody,
        }
    }
    if got == 0 {
        return Answer::Nobody;
    }
    let head = String::from_utf8_lossy(&head[..got]);
    match head.strip_prefix("HTTP/1.").and_then(|h| h.get(2..5)) {
        Some("401" | "403") | None => Answer::Another,
        Some(_) => Answer::Ours,
    }
}

/// Which device's forward, and to where on it, holds `local` here, by
/// what adb lists for every device.
fn holder(adb: &Adb, local: &str) -> Option<(String, String)> {
    let listed = adb.output(&["forward", "--list"]).ok()?;
    listed.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let (serial, here, there) = (fields.next()?, fields.next()?, fields.next()?);
        (here == local).then(|| (serial.to_owned(), there.to_owned()))
    })
}

/// The port here of the forward the last connect to `out` made, the path
/// its inspector answers at, and the token it gave.
fn last_connect(out: &Path) -> Option<(u16, String, String)> {
    let last = TokenFileBody::parse(&std::fs::read_to_string(out).ok()?).ok()?;
    let (port, path) = loopback_port(&last.url).ok()?;
    Some((port, path.to_owned(), last.token))
}

/// The forwards adb holds for this device, by their port here and where
/// they go on it (`tcp:<port>` both); an error when adb does not say.
fn device_forwards(adb: &Adb) -> anyhow::Result<Vec<(String, String)>> {
    let serial = match &adb.device {
        Some(device) => device.clone(),
        None => adb.output(&["get-serialno"])?.trim().to_owned(),
    };
    if serial.is_empty() || serial == "unknown" {
        bail!("adb names no device whose forwards to list");
    }
    let listed = adb.output(&["forward", "--list"])?;
    Ok(listed
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            (fields.next() == Some(serial.as_str()))
                .then(|| Some((fields.next()?.to_owned(), fields.next()?.to_owned())))
                .flatten()
        })
        .collect())
}

/// The processes of `application_id` on the device. `pidof` exits 1 when
/// none runs; anything else it or adb says is an error, not "none".
fn running(adb: &Adb, application_id: &str) -> anyhow::Result<Vec<u32>> {
    let asked = format!("pidof {application_id}; echo pidof-exit:$?");
    let out = adb
        .output(&["shell", &asked])
        .context("asking the device which processes run")?;
    let (pids, status) = out
        .trim_end()
        .rsplit_once("pidof-exit:")
        .unwrap_or((out.as_str(), ""));
    match status.trim() {
        "0" => Ok(pids
            .split_whitespace()
            .filter_map(|p| p.parse().ok())
            .collect()),
        "1" => Ok(Vec::new()),
        _ => bail!(
            "the device's pidof did not say which processes run: {}",
            out.trim()
        ),
    }
}

/// The port of an inspector's address on the device's loopback, and what
/// follows it.
fn loopback_port(url: &str) -> anyhow::Result<(u16, &str)> {
    let not_reachable = || {
        anyhow::anyhow!(
            "the inspector on the device is at {url}: adb forwards only a port of the \
             device's loopback address"
        )
    };
    let after = url.strip_prefix("http://").ok_or_else(not_reachable)?;
    let (authority, rest) = after.find('/').map_or((after, ""), |i| after.split_at(i));
    let (host, port) = authority.rsplit_once(':').ok_or_else(not_reachable)?;
    if !matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
        return Err(not_reachable());
    }
    Ok((port.parse().map_err(|_| not_reachable())?, rest))
}

/// What `bundle` made.
struct Built {
    apk: PathBuf,
    application_id: String,
}

/// What the template is filled with.
#[derive(Debug, PartialEq)]
struct Fill {
    application_id: String,
    label: String,
    lib_name: String,
    /// The permissions the manifest declares, by Android's whole names.
    permissions: Vec<String>,
    /// The package's `versionCode` and `versionName`.
    version: Version,
    /// The schemes of the links that open the application.
    schemes: Vec<String>,
    /// The application's own sources, if its package names them.
    own: Option<Own>,
}

/// What a package is to the system's store and updates.
#[derive(Clone, Debug, PartialEq)]
struct Version {
    /// Which of two packages is newer; an update must raise it.
    code: u32,
    /// What the user is shown.
    name: String,
}

/// The application's own Java, manifest entries and resources:
/// `[package.metadata.ljos.android] dir`, a library of the project the
/// template's application depends on, so Gradle merges its manifest into
/// the template's.
#[derive(Clone, Debug, PartialEq)]
struct Own {
    /// The directory, whole: `AndroidManifest.xml`, `src/` and `res/` in it.
    dir: PathBuf,
    /// The library's namespace, its `R`'s package, when the package names
    /// one.
    namespace: Option<String>,
    /// What its Java uses, as Gradle names a library (`group:name:version`).
    dependencies: Vec<String>,
}

impl Fill {
    fn apply(&self, text: &str) -> String {
        let declared: String = self
            .permissions
            .iter()
            .map(|p| format!("    <uses-permission android:name=\"{}\" />\n", xml_text(p)))
            .collect();
        let links: String = self
            .schemes
            .iter()
            .map(|scheme| {
                format!(
                    concat!(
                        "            <intent-filter>\n",
                        "                <action android:name=\"android.intent.action.VIEW\" />\n",
                        "                <category android:name=\"android.intent.category.DEFAULT\" />\n",
                        "                <category android:name=\"android.intent.category.BROWSABLE\" />\n",
                        "                <data android:scheme=\"{}\" />\n",
                        "            </intent-filter>\n",
                    ),
                    xml_text(scheme)
                )
            })
            .collect();
        let (include, dependency) = if self.own.is_some() {
            (
                "include(\":own\")\n",
                "    implementation(project(\":own\"))\n",
            )
        } else {
            ("", "")
        };
        text.replace("@APPLICATION_ID@", &self.application_id)
            .replace("@LABEL@", &xml_text(&self.label))
            .replace("@LIB_NAME@", &self.lib_name)
            .replace("    @PERMISSIONS@\n", &declared)
            .replace("@VERSION_CODE@", &self.version.code.to_string())
            .replace("@VERSION_NAME@", &kotlin_text(&self.version.name))
            .replace("            @LINKS@\n", &links)
            .replace("@OWN_INCLUDE@\n", include)
            .replace("@OWN_DEPENDENCY@\n", dependency)
    }

    /// The own library's build script, for a package that names its own
    /// sources.
    fn apply_own(&self, text: &str) -> Option<String> {
        let own = self.own.as_ref()?;
        let path = |p: PathBuf| kotlin_text(&p.to_string_lossy());
        let mut sources = String::new();
        // A library may have no manifest of its own; one named that is not
        // there stops Gradle.
        let manifest = own.dir.join("AndroidManifest.xml");
        if manifest.is_file() {
            sources += &format!("        manifest.srcFile(\"{}\")\n", path(manifest));
        }
        sources += &format!("        java.srcDirs(\"{}\")\n", path(own.dir.join("src")));
        sources += &format!("        res.srcDirs(\"{}\")\n", path(own.dir.join("res")));
        let dependencies: String = own
            .dependencies
            .iter()
            .map(|d| format!("    implementation(\"{}\")\n", kotlin_text(d)))
            .collect();
        let namespace = own
            .namespace
            .clone()
            .unwrap_or_else(|| format!("{}.own", self.application_id));
        Some(
            text.replace("@OWN_NAMESPACE@", &namespace)
                .replace("@OWN_SOURCES@\n", &sources)
                .replace("@OWN_DEPENDENCIES@\n", &dependencies),
        )
    }
}

/// `text` as it may stand in a Kotlin string: Gradle's build scripts
/// would otherwise read a `$` as a template.
fn kotlin_text(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
}

/// The list of strings `[package.metadata.ljos.android] <key>` holds,
/// empty when it is not there.
fn listed(metadata: &serde_json::Value, key: &str) -> anyhow::Result<Vec<String>> {
    let listed = &metadata["ljos"]["android"][key];
    if listed.is_null() {
        return Ok(Vec::new());
    }
    let not_a_list = || format!("[package.metadata.ljos.android] {key} is a list of strings");
    listed
        .as_array()
        .with_context(not_a_list)?
        .iter()
        .map(|v| v.as_str().map(str::to_owned).with_context(not_a_list))
        .collect()
}

/// Whether `name` is a name as Java's packages and Android's permissions
/// are written: dotted parts, each a letter or `_` and then letters, digits
/// and `_`.
fn dotted_name(name: &str) -> bool {
    !name.is_empty()
        && name.split('.').all(|part| {
            part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

/// The schemes of the links that open the application, as
/// `[package.metadata.ljos.android] schemes` names them: Android matches a
/// scheme as it is written, and a link's scheme is lower case (RFC 3986).
fn declared_schemes(metadata: &serde_json::Value) -> anyhow::Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for scheme in listed(metadata, "schemes")? {
        let valid = scheme.starts_with(|c: char| c.is_ascii_lowercase())
            && scheme
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.".contains(c));
        if !valid {
            bail!(
                "{scheme:?} is not the scheme of a link: a lower-case letter, then lower-case letters, digits, `+`, `-` and `.`"
            );
        }
        if !out.contains(&scheme) {
            out.push(scheme);
        }
    }
    Ok(out)
}

/// The application's own sources, if `[package.metadata.ljos.android]
/// dir` names them, relative to the package's directory `package_dir`.
fn own_sources(metadata: &serde_json::Value, package_dir: &Path) -> anyhow::Result<Option<Own>> {
    let android = &metadata["ljos"]["android"];
    let dir = match &android["dir"] {
        // A `namespace` or `dependencies` with no `dir` is a forgotten or
        // misspelt `dir`: without one there is no module to give them to.
        serde_json::Value::Null => {
            if let Some(key) = ["namespace", "dependencies"]
                .into_iter()
                .find(|key| !android[*key].is_null())
            {
                bail!(
                    "[package.metadata.ljos.android] {key} is for the application's own sources: set dir to their directory"
                );
            }
            return Ok(None);
        }
        serde_json::Value::String(dir) => package_dir.join(dir),
        _ => bail!("[package.metadata.ljos.android] dir is a directory's path"),
    };
    if !dir.is_dir() {
        bail!(
            "[package.metadata.ljos.android] dir: {} is not a directory",
            dir.display()
        );
    }
    let dir = std::fs::canonicalize(&dir).with_context(|| format!("reading {}", dir.display()))?;
    let namespace = match &android["namespace"] {
        serde_json::Value::Null => None,
        serde_json::Value::String(ns) if dotted_name(ns) => Some(ns.clone()),
        other => {
            bail!("[package.metadata.ljos.android] namespace: {other} is not a Java package's name")
        }
    };
    let dependencies = listed(metadata, "dependencies")?;
    if let Some(bad) = dependencies.iter().find(|d| {
        !d.contains(':')
            || !d
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-:+@".contains(c))
    }) {
        bail!("{bad:?} is not a library as Gradle names one (group:name:version)");
    }
    Ok(Some(Own {
        dir,
        namespace,
        dependencies,
    }))
}

/// The package's version on the phone: `versionName` is its version, and
/// `versionCode` `[package.metadata.ljos.android] version_code` or else
/// MAJOR·1 000 000 + MINOR·1 000 + PATCH, which rises with each release as
/// long as MINOR and PATCH stay below 1 000.
fn version(metadata: &serde_json::Value, version: &str) -> anyhow::Result<Version> {
    // The largest code Google Play takes.
    const MAX: u64 = 2_100_000_000;
    let code = match &metadata["ljos"]["android"]["version_code"] {
        serde_json::Value::Null => {
            let core = version.split(['-', '+']).next().unwrap_or_default();
            let parts: Vec<u64> = core
                .split('.')
                .map(str::parse)
                .collect::<Result<_, _>>()
                .with_context(|| format!("the version {version:?} is not MAJOR.MINOR.PATCH"))?;
            let [major, minor, patch] = parts[..] else {
                bail!("the version {version:?} is not MAJOR.MINOR.PATCH");
            };
            if minor >= 1000 || patch >= 1000 {
                bail!(
                    "the version {version:?} has no versionCode of its own: set [package.metadata.ljos.android] version_code"
                );
            }
            // A versionCode is at least 1.
            (major * 1_000_000 + minor * 1_000 + patch).max(1)
        }
        given => given
            .as_u64()
            .filter(|c| (1..=MAX).contains(c))
            .with_context(|| {
                format!(
                    "[package.metadata.ljos.android] version_code is a whole number from 1 to {MAX}"
                )
            })?,
    };
    let code = u32::try_from(code)
        .ok()
        .filter(|c| u64::from(*c) <= MAX)
        .with_context(|| format!("the version {version:?} makes a versionCode above {MAX}: set [package.metadata.ljos.android] version_code"))?;
    Ok(Version {
        code,
        name: version.to_owned(),
    })
}

/// The permissions a package declares as `[package.metadata.ljos.android]
/// permissions`, each by Android's whole name: one of the system's
/// (`CAMERA`) may be given without its `android.permission.`. A runtime
/// permission the manifest does not declare the system denies without
/// asking.
fn declared_permissions(metadata: &serde_json::Value) -> anyhow::Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for name in listed(metadata, "permissions")? {
        if !dotted_name(&name) {
            bail!("{name:?} is not the name of an Android permission");
        }
        let whole = if name.contains('.') {
            name.to_owned()
        } else {
            format!("android.permission.{name}")
        };
        if !out.contains(&whole) {
            out.push(whole);
        }
    }
    Ok(out)
}

/// `text` as it may stand in an XML attribute.
fn xml_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The application id a package is given unless told: its name, as Java
/// takes a package segment and Android an application id's, which starts
/// with a letter.
fn default_application_id(package: &str) -> String {
    let segment: String = package
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let segment = if !segment.starts_with(|c: char| c.is_ascii_alphabetic()) {
        format!("app_{segment}")
    } else {
        segment
    };
    format!("dev.ljos.{segment}")
}

/// The package `Cargo.toml` names and its library, as cargo metadata
/// gives them.
struct Package {
    name: String,
    lib: String,
    target_dir: PathBuf,
    permissions: Vec<String>,
    version: Version,
    schemes: Vec<String>,
    own: Option<Own>,
}

fn package(dir: &Path) -> anyhow::Result<Package> {
    let manifest = dir.join("Cargo.toml");
    let out = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--manifest-path",
        ])
        .arg(&manifest)
        .output()
        .context("running cargo metadata")?;
    if !out.status.success() {
        bail!(
            "cargo metadata for {}: {}",
            manifest.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let meta: serde_json::Value =
        serde_json::from_slice(&out.stdout).context("reading cargo metadata")?;
    let manifest = std::fs::canonicalize(&manifest).unwrap_or(manifest);
    let packages = meta["packages"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let found = packages
        .iter()
        .find(|p| p["manifest_path"].as_str().map(Path::new) == Some(manifest.as_path()))
        .with_context(|| format!("no package at {}", manifest.display()))?;
    let name = found["name"].as_str().unwrap_or_default().to_owned();
    let lib = found["targets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|t| {
            t["crate_types"]
                .as_array()
                .is_some_and(|k| k.iter().any(|k| k == "cdylib"))
        })
        .and_then(|t| t["name"].as_str())
        .map(|n| n.replace('-', "_"))
        .with_context(|| {
            format!("{name} has no cdylib library for the activity to load ([lib] crate-type)")
        })?;
    let target_dir = PathBuf::from(meta["target_directory"].as_str().unwrap_or("target"));
    let metadata = &found["metadata"];
    let of = || format!("the metadata of {name}");
    let permissions = declared_permissions(metadata).with_context(of)?;
    let version =
        version(metadata, found["version"].as_str().unwrap_or("0.1.0")).with_context(of)?;
    let schemes = declared_schemes(metadata).with_context(of)?;
    let package_dir = manifest.parent().unwrap_or(dir);
    let own = own_sources(metadata, package_dir).with_context(of)?;
    Ok(Package {
        name,
        lib,
        target_dir,
        permissions,
        version,
        schemes,
        own,
    })
}

impl Build {
    fn bundle(&self) -> anyhow::Result<Built> {
        self.bundle_with(&[])
    }

    /// As [`bundle`](Self::bundle), with the library built with
    /// `features` too (`ljos/mcp`).
    fn bundle_with(&self, features: &[&str]) -> anyhow::Result<Built> {
        let abis: Vec<&str> = if self.abis.is_empty() {
            ABIS.to_vec()
        } else {
            self.abis.iter().map(String::as_str).collect()
        };
        if let Some(bad) = abis.iter().find(|a| !ABIS.contains(a)) {
            bail!("no Android ABI {bad}; Ljós builds {}", ABIS.join(" and "));
        }
        let package = package(&self.path)?;
        let fill = Fill {
            application_id: self
                .application_id
                .clone()
                .unwrap_or_else(|| default_application_id(&package.name)),
            label: self.label.clone().unwrap_or_else(|| package.name.clone()),
            lib_name: package.lib.clone(),
            permissions: package.permissions.clone(),
            version: package.version.clone(),
            schemes: package.schemes.clone(),
            own: package.own.clone(),
        };
        let project = package.target_dir.join("android").join(&package.name);
        write_project(&project, &fill)?;
        let jni = project.join("app/src/main/jniLibs");
        keep_only_abis(&jni, &abis)?;
        let strip = llvm_strip();
        if strip.is_none() {
            eprintln!(
                "ljos android: no llvm-strip in the NDK (set ANDROID_NDK_HOME); the library is packed with its debug information"
            );
        }
        for abi in &abis {
            let mut c = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
            // Without `-o`: cargo-ndk would copy every cdylib of the build,
            // a dependency's too, and stops at one that is not a `.so`,
            // which a build dependency's is on a macOS computer
            // (`oxc_sourcemap`'s, under the QML compiler of a `build.rs`).
            c.args(["ndk", "-t", abi, "-P", &MIN_SDK.to_string()])
                // Only the library the package is made of: a binary of the
                // package for the desktop need not build for a phone.
                .args(["build", "--lib", "-p", &package.name])
                .current_dir(&self.path);
            if !features.is_empty() {
                c.args(["--features", &features.join(",")]);
            }
            if self.release {
                c.arg("--release");
            }
            status(
                &mut c,
                "cargo ndk (cargo install cargo-ndk, and the NDK r27 or newer)",
            )?;
            let profile = if self.release { "release" } else { "debug" };
            copy_library(&package, abi, profile, &jni, strip.as_deref())?;
        }
        if let Some(sdk) = android_sdk() {
            std::fs::write(
                project.join("local.properties"),
                format!("sdk.dir={}\n", sdk.display()),
            )
            .context("writing local.properties")?;
        }
        let task = if self.release {
            "assembleRelease"
        } else {
            "assembleDebug"
        };
        let mut gradle = Command::new(gradle()?);
        gradle.arg("--no-daemon").arg("-q").arg("-p").arg(&project);
        if let Some(java) = std::env::var_os("JAVA_HOME") {
            let mut prop = std::ffi::OsString::from("-Dorg.gradle.java.home=");
            prop.push(java);
            gradle.arg(prop);
        }
        // Gradle reads a relative path against the `app` module, deep in the
        // target directory; the person who set it meant where they ran us.
        if let Some(keystore) = std::env::var_os("LJOS_ANDROID_KEYSTORE") {
            let cwd = std::env::current_dir().context("reading the working directory")?;
            gradle.env(
                "LJOS_ANDROID_KEYSTORE",
                absolute_from(&cwd, keystore.as_ref()),
            );
        }
        gradle.args(&self.gradle_args).arg(task);
        status(&mut gradle, "gradle")?;
        let kind = if self.release { "release" } else { "debug" };
        let apk = project
            .join("app/build/outputs/apk")
            .join(kind)
            .join(format!("app-{kind}.apk"));
        if !apk.is_file() {
            bail!("gradle made no {}", apk.display());
        }
        Ok(Built {
            apk,
            application_id: fill.application_id,
        })
    }
}

/// Removes the libraries of the ABIs not built now: the package takes
/// whatever is in `jni`, and an earlier build's library for another ABI
/// would be installed on a device of that ABI without a word.
fn keep_only_abis(jni: &Path, abis: &[&str]) -> anyhow::Result<()> {
    let entries = match std::fs::read_dir(jni) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("reading {}", jni.display())),
    };
    for entry in entries {
        let entry = entry.with_context(|| format!("reading {}", jni.display()))?;
        let name = entry.file_name();
        if !abis.iter().any(|abi| name == *abi) {
            let path = entry.path();
            let removed = if entry.file_type()?.is_dir() {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
            removed.with_context(|| format!("removing {}", path.display()))?;
        }
    }
    Ok(())
}

/// Copies the package's own library, as cargo built it for `abi` with
/// `profile`, into `jni/<abi>/`, and nothing else of the build. With
/// `strip`, the copy is stripped by it: Gradle packs the library as it
/// finds it, since the template names no NDK for it to strip with, and an
/// application's debug information can run to gigabytes (#974). Cargo's
/// file keeps its symbols, for a crash's stack to be read against.
fn copy_library(
    package: &Package,
    abi: &str,
    profile: &str,
    jni: &Path,
    strip: Option<&Path>,
) -> anyhow::Result<()> {
    let target = rust_target(abi).with_context(|| format!("no Android ABI {abi}"))?;
    let file = format!("lib{}.so", package.lib);
    let built = package.target_dir.join(target).join(profile).join(&file);
    let dir = jni.join(abi);
    std::fs::create_dir_all(&dir).with_context(|| format!("making {}", dir.display()))?;
    let to = dir.join(&file);
    if !built.is_file() {
        bail!("no {}: cargo ndk built no library there", built.display());
    }
    // Always: Gradle knows an unchanged library by its bytes, and one of
    // another profile is never mistaken for it.
    match strip {
        Some(strip) => status(
            Command::new(strip)
                .arg("--strip-unneeded")
                .arg("-o")
                .arg(&to)
                .arg(&built),
            "llvm-strip",
        )?,
        None => {
            std::fs::copy(&built, &to)
                .with_context(|| format!("copying {} to {}", built.display(), to.display()))?;
        }
    }
    Ok(())
}

/// The NDK's `llvm-strip`, of the NDK cargo-ndk builds with: the one its
/// variables name, else the newest in the SDK's `ndk/`.
fn llvm_strip() -> Option<PathBuf> {
    let named = [
        "ANDROID_NDK_HOME",
        "ANDROID_NDK_ROOT",
        "ANDROID_NDK_PATH",
        "NDK_HOME",
    ]
    .into_iter()
    .filter_map(std::env::var_os)
    .map(PathBuf::from);
    strip_of(named, android_sdk().map(|sdk| sdk.join("ndk")).as_deref())
}

/// The first `llvm-strip` of the NDKs `named`, else of the newest NDK in
/// `sdk_ndk`. A named directory without the toolchain (a stale variable,
/// an NDK half removed) is passed over, so the library is still stripped
/// when the SDK has one.
fn strip_of(named: impl IntoIterator<Item = PathBuf>, sdk_ndk: Option<&Path>) -> Option<PathBuf> {
    named
        .into_iter()
        .filter(|d| d.is_dir())
        .find_map(|d| strip_in(&d))
        .or_else(|| strip_in(&newest_ndk(sdk_ndk?)?))
}

/// The NDK of the highest version in `dir` (the SDK's `ndk/`, one
/// directory a version).
fn newest_ndk(dir: &Path) -> Option<PathBuf> {
    let version = |p: &Path| -> Vec<u64> {
        p.file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.split('.').map(|v| v.parse().unwrap_or(0)).collect())
            .unwrap_or_default()
    };
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.is_dir())
        .max_by_key(|p| version(p))
}

/// `llvm-strip` of the NDK at `ndk`, for the computer it runs on: the
/// NDK has one prebuilt toolchain (`linux-x86_64`, `darwin-x86_64`,
/// `windows-x86_64`).
fn strip_in(ndk: &Path) -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "llvm-strip.exe"
    } else {
        "llvm-strip"
    };
    std::fs::read_dir(ndk.join("toolchains/llvm/prebuilt"))
        .ok()?
        .filter_map(|e| Some(e.ok()?.path().join("bin").join(name)))
        .find(|p| p.is_file())
}

/// Writes the filled template into `project`, leaving what Gradle and
/// the library builds put there before.
fn write_project(project: &Path, fill: &Fill) -> anyhow::Result<()> {
    for (path, text) in TEMPLATE {
        let to = project.join(path);
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
        }
        write_changed(&to, &fill.apply(text))?;
    }
    let (path, text) = OWN_TEMPLATE;
    if let Some(text) = fill.apply_own(text) {
        let to = project.join(path);
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
        }
        write_changed(&to, &text)?;
    }
    Ok(())
}

/// Writes `text` to `to` unless it holds it already: unchanged files keep
/// their time, so Gradle has nothing to redo.
fn write_changed(to: &Path, text: &str) -> anyhow::Result<()> {
    if std::fs::read_to_string(to).ok().as_deref() != Some(text) {
        std::fs::write(to, text).with_context(|| format!("writing {}", to.display()))?;
    }
    Ok(())
}

fn status(command: &mut Command, what: &str) -> anyhow::Result<()> {
    let ran = command
        .status()
        .with_context(|| format!("starting {what}"))?;
    if !ran.success() {
        bail!("{what} failed ({ran})");
    }
    Ok(())
}

/// The SDK: `ANDROID_HOME`, `ANDROID_SDK_ROOT`, else where Android Studio
/// puts it.
fn android_sdk() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    [
        std::env::var_os("ANDROID_HOME").map(PathBuf::from),
        std::env::var_os("ANDROID_SDK_ROOT").map(PathBuf::from),
        home.as_ref().map(|h| h.join("Android/Sdk")),
        home.as_ref().map(|h| h.join("Library/Android/sdk")),
    ]
    .into_iter()
    .flatten()
    .find(|d| d.is_dir())
}

/// A tool of the SDK's: on `PATH`, else in the SDK.
fn tool(name: &str, in_sdk: &str) -> anyhow::Result<PathBuf> {
    if let Some(found) = on_path(name) {
        return Ok(found);
    }
    android_sdk()
        .map(|sdk| sdk.join(in_sdk))
        .filter(|p| p.is_file())
        .with_context(|| {
            format!("no {name}: put the Android SDK's {in_sdk} on PATH or set ANDROID_HOME")
        })
}

/// `path` as it is if it is absolute, else read against `cwd`.
fn absolute_from(cwd: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_owned()
    } else {
        cwd.join(path)
    }
}

/// Gradle: `GRADLE`, else on `PATH`.
fn gradle() -> anyhow::Result<PathBuf> {
    if let Some(g) = std::env::var_os("GRADLE").filter(|g| !g.is_empty()) {
        return Ok(PathBuf::from(g));
    }
    on_path("gradle")
        .context("no gradle: install Gradle 8.13 or newer, or set GRADLE to its bin/gradle")
}

/// The program of this name on `PATH`.
pub fn on_path(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill() -> Fill {
        Fill {
            application_id: String::from("dev.ljos.hello"),
            label: String::from("Hello & \"you\""),
            lib_name: String::from("ljos_example_android_hello"),
            permissions: vec![String::from("android.permission.CAMERA")],
            version: Version {
                code: 1_002_003,
                name: String::from("1.2.3"),
            },
            schemes: Vec::new(),
            own: None,
        }
    }

    #[test]
    fn only_the_package_library_is_packed() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("target/aarch64-linux-android/debug");
        std::fs::create_dir_all(out.join("deps")).unwrap();
        std::fs::write(out.join("libapp.so"), b"app").unwrap();
        // A dependency's cdylib, which cargo-ndk's `-o` copied too, and
        // another library beside the package's.
        std::fs::write(out.join("deps/libdep-1234.so"), b"dep").unwrap();
        std::fs::write(out.join("libother.so"), b"other").unwrap();
        let package = Package {
            name: String::from("app"),
            lib: String::from("app"),
            target_dir: dir.path().join("target"),
            permissions: Vec::new(),
            version: fill().version,
            schemes: Vec::new(),
            own: None,
        };
        let jni = dir.path().join("jniLibs");
        copy_library(&package, "arm64-v8a", "debug", &jni, None).unwrap();
        let packed: Vec<_> = std::fs::read_dir(jni.join("arm64-v8a"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(packed, ["libapp.so"]);
        assert_eq!(
            std::fs::read(jni.join("arm64-v8a/libapp.so")).unwrap(),
            b"app"
        );
        // Built again, the new library replaces the old.
        std::fs::write(out.join("libapp.so"), b"app, again").unwrap();
        copy_library(&package, "arm64-v8a", "debug", &jni, None).unwrap();
        assert_eq!(
            std::fs::read(jni.join("arm64-v8a/libapp.so")).unwrap(),
            b"app, again"
        );
        // Not built: said so, by the file looked for.
        let missing = copy_library(&package, "x86_64", "debug", &jni, None).unwrap_err();
        assert!(format!("{missing:#}").contains("x86_64-linux-android/debug/libapp.so"));
    }

    #[cfg(unix)]
    #[test]
    fn the_packed_library_is_stripped_and_cargos_keeps_its_symbols() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("target/x86_64-linux-android/release");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("libapp.so"), b"app and its symbols").unwrap();
        // A stand-in for llvm-strip that says what it was asked.
        let (strip, written) = stand_in(
            dir.path(),
            "llvm-strip",
            "#!/bin/sh\necho \"$1 $(cat \"$4\" | cut -c1-3)\" > \"$3\"\n",
        );
        // The race behind #1548, made certain: another test thread forked
        // while the stand-in was written, and its child still holds it.
        let _held = std::fs::OpenOptions::new()
            .append(true)
            .open(&written)
            .unwrap();
        let package = Package {
            name: String::from("app"),
            lib: String::from("app"),
            target_dir: dir.path().join("target"),
            permissions: Vec::new(),
            version: fill().version,
            schemes: Vec::new(),
            own: None,
        };
        let jni = dir.path().join("jniLibs");
        copy_library(&package, "x86_64", "release", &jni, Some(&strip)).unwrap();
        assert_eq!(
            std::fs::read_to_string(jni.join("x86_64/libapp.so")).unwrap(),
            "--strip-unneeded app\n"
        );
        assert_eq!(
            std::fs::read(out.join("libapp.so")).unwrap(),
            b"app and its symbols"
        );
    }

    #[test]
    fn the_strip_is_the_newest_ndks() {
        let dir = tempfile::tempdir().unwrap();
        let ndk = dir.path().join("ndk");
        let name = if cfg!(windows) {
            "llvm-strip.exe"
        } else {
            "llvm-strip"
        };
        for version in ["27.2.12479018", "30.0.16248370", "9.1.0"] {
            let bin = ndk.join(version).join("toolchains/llvm/prebuilt/host/bin");
            std::fs::create_dir_all(&bin).unwrap();
            std::fs::write(bin.join(name), b"").unwrap();
        }
        let newest = newest_ndk(&ndk).unwrap();
        assert!(newest.ends_with("30.0.16248370"));
        assert_eq!(
            strip_in(&newest).unwrap(),
            newest.join("toolchains/llvm/prebuilt/host/bin").join(name)
        );
        // An NDK without the toolchain has none.
        assert_eq!(strip_in(dir.path()), None);
    }

    #[test]
    fn a_named_ndk_without_the_toolchain_falls_back_to_the_sdks() {
        let dir = tempfile::tempdir().unwrap();
        let name = if cfg!(windows) {
            "llvm-strip.exe"
        } else {
            "llvm-strip"
        };
        let bin = |root: &Path| root.join("toolchains/llvm/prebuilt/host/bin");
        let empty = dir.path().join("empty-ndk");
        std::fs::create_dir_all(&empty).unwrap();
        let sdk_ndk = dir.path().join("sdk/ndk");
        let newest = sdk_ndk.join("30.0.16248370");
        std::fs::create_dir_all(bin(&newest)).unwrap();
        std::fs::write(bin(&newest).join(name), b"").unwrap();
        let missing = dir.path().join("gone");

        assert_eq!(
            strip_of([missing.clone(), empty.clone()], Some(&sdk_ndk)),
            Some(bin(&newest).join(name))
        );
        // A named NDK that has the toolchain wins over the SDK's.
        let named = dir.path().join("named-ndk");
        std::fs::create_dir_all(bin(&named)).unwrap();
        std::fs::write(bin(&named).join(name), b"").unwrap();
        assert_eq!(
            strip_of([empty.clone(), named.clone()], Some(&sdk_ndk)),
            Some(bin(&named).join(name))
        );
        assert_eq!(strip_of([missing, empty], None), None);
    }

    #[test]
    fn a_build_for_one_abi_packs_no_library_of_another() {
        let dir = tempfile::tempdir().unwrap();
        let jni = dir.path().join("jniLibs");
        for abi in ABIS {
            std::fs::create_dir_all(jni.join(abi)).unwrap();
            std::fs::write(jni.join(abi).join("libapp.so"), b"old").unwrap();
        }
        keep_only_abis(&jni, &["x86_64"]).unwrap();
        assert!(jni.join("x86_64/libapp.so").is_file());
        assert!(!jni.join("arm64-v8a").exists());
        // Nothing built before: nothing to remove.
        keep_only_abis(&dir.path().join("none"), &["x86_64"]).unwrap();
    }

    /// A fill with the application's own sources in `dir`.
    fn fill_with_own(dir: &Path) -> Fill {
        Fill {
            schemes: vec![String::from("hello")],
            own: Some(Own {
                dir: dir.to_owned(),
                namespace: None,
                dependencies: vec![String::from("org.example:push:1.0")],
            }),
            ..fill()
        }
    }

    /// The template's file at `path`, filled by `fill`.
    fn filled(fill: &Fill, path: &str) -> String {
        TEMPLATE
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, t)| fill.apply(t))
            .unwrap()
    }

    #[test]
    fn the_filled_template_has_no_placeholder_left() {
        let dir = tempfile::tempdir().unwrap();
        let placeholder = |text: &str| {
            text.split('@')
                .skip(1)
                .step_by(2)
                .find(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_uppercase() || c == '_'))
                .map(str::to_owned)
        };
        for fill in [fill(), fill_with_own(dir.path())] {
            for (path, text) in TEMPLATE {
                assert_eq!(placeholder(&fill.apply(text)), None, "{path}");
            }
            if let Some(own) = fill.apply_own(OWN_TEMPLATE.1) {
                assert_eq!(placeholder(&own), None, "{}", OWN_TEMPLATE.0);
            }
        }
    }

    #[test]
    fn the_activity_takes_a_view_of_each_scheme_the_package_names() {
        let path = "app/src/main/AndroidManifest.xml";
        let manifest = filled(
            &Fill {
                schemes: vec![String::from("hello"), String::from("hello+x")],
                ..fill()
            },
            path,
        );
        let activity =
            &manifest[manifest.find("<activity").unwrap()..manifest.find("</activity>").unwrap()];
        for scheme in ["hello", "hello+x"] {
            let data = format!("<data android:scheme=\"{scheme}\" />");
            let at = activity
                .find(&data)
                .unwrap_or_else(|| panic!("{scheme}: {activity}"));
            let filter = &activity[activity[..at].rfind("<intent-filter>").unwrap()..at];
            assert!(filter.contains("android.intent.action.VIEW"), "{filter}");
            assert!(
                filter.contains("android.intent.category.BROWSABLE"),
                "{filter}"
            );
            assert!(
                filter.contains("android.intent.category.DEFAULT"),
                "{filter}"
            );
        }
        assert!(!filled(&fill(), path).contains("android.intent.action.VIEW"));
    }

    #[test]
    fn a_package_names_the_schemes_of_its_links() {
        let meta =
            serde_json::json!({"ljos": {"android": {"schemes": ["hal", "a1+b-c.d", "hal"]}}});
        assert_eq!(declared_schemes(&meta).unwrap(), ["hal", "a1+b-c.d"]);
        assert!(
            declared_schemes(&serde_json::Value::Null)
                .unwrap()
                .is_empty()
        );
        for bad in ["Hal", "1hal", "", "ha l", "hal:", "h\"/>"] {
            let meta = serde_json::json!({"ljos": {"android": {"schemes": [bad]}}});
            assert!(declared_schemes(&meta).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_package_is_versioned_as_its_crate() {
        let none = serde_json::Value::Null;
        let v = |m: &serde_json::Value, s: &str| version(m, s).map(|v| (v.code, v.name));
        assert_eq!(
            v(&none, "1.2.3").unwrap(),
            (1_002_003, String::from("1.2.3"))
        );
        assert_eq!(v(&none, "0.4.0-beta.1+abc").unwrap().0, 4_000);
        // A versionCode is at least 1.
        assert_eq!(v(&none, "0.0.0").unwrap().0, 1);
        let given = serde_json::json!({"ljos": {"android": {"version_code": 42}}});
        assert_eq!(v(&given, "1.2.3").unwrap(), (42, String::from("1.2.3")));
        assert!(v(&none, "1.1000.0").is_err());
        assert!(v(&none, "2101.0.0").is_err());
        for bad in [
            serde_json::json!(0),
            serde_json::json!("7"),
            serde_json::json!(2_100_000_001_u64),
        ] {
            let meta = serde_json::json!({"ljos": {"android": {"version_code": bad}}});
            assert!(v(&meta, "1.0.0").is_err(), "{meta}");
        }
        let app = filled(&fill(), "app/build.gradle.kts");
        assert!(app.contains("versionCode = 1002003\n"), "{app}");
        assert!(app.contains("versionName = \"1.2.3\"\n"), "{app}");
    }

    #[test]
    fn the_applications_own_sources_are_a_library_it_depends_on() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("AndroidManifest.xml"), "<manifest/>").unwrap();
        let with = fill_with_own(dir.path());
        assert!(
            filled(&with, "settings.gradle.kts").contains("include(\":app\")\ninclude(\":own\")\n")
        );
        assert!(
            filled(&with, "app/build.gradle.kts")
                .contains("    implementation(project(\":own\"))\n")
        );
        let own = with.apply_own(OWN_TEMPLATE.1).unwrap();
        let at = |p: &str| kotlin_text(&dir.path().join(p).to_string_lossy());
        assert!(own.contains("namespace = \"dev.ljos.hello.own\""), "{own}");
        assert!(
            own.contains(&format!(
                "manifest.srcFile(\"{}\")",
                at("AndroidManifest.xml")
            )),
            "{own}"
        );
        assert!(
            own.contains(&format!("java.srcDirs(\"{}\")", at("src"))),
            "{own}"
        );
        assert!(
            own.contains(&format!("res.srcDirs(\"{}\")", at("res"))),
            "{own}"
        );
        assert!(
            own.contains("    implementation(\"org.example:push:1.0\")\n"),
            "{own}"
        );

        let without = fill();
        assert!(without.apply_own(OWN_TEMPLATE.1).is_none());
        assert!(!filled(&without, "settings.gradle.kts").contains(":own"));
        assert!(!filled(&without, "app/build.gradle.kts").contains(":own"));
    }

    #[test]
    fn a_library_without_a_manifest_names_none() {
        let dir = tempfile::tempdir().unwrap();
        let own = fill_with_own(dir.path()).apply_own(OWN_TEMPLATE.1).unwrap();
        assert!(!own.contains("manifest.srcFile"), "{own}");
    }

    #[test]
    fn a_package_names_its_own_sources_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("android")).unwrap();
        let meta = serde_json::json!({"ljos": {"android": {
            "dir": "android", "namespace": "org.example.app",
            "dependencies": ["org.example:push:1.0"]
        }}});
        let own = own_sources(&meta, dir.path()).unwrap().unwrap();
        assert_eq!(
            own.dir,
            std::fs::canonicalize(dir.path().join("android")).unwrap()
        );
        assert_eq!(own.namespace.as_deref(), Some("org.example.app"));
        assert_eq!(own.dependencies, ["org.example:push:1.0"]);
        assert_eq!(
            own_sources(&serde_json::Value::Null, dir.path()).unwrap(),
            None
        );
        for bad in [
            serde_json::json!({"dir": "missing"}),
            serde_json::json!({"dir": 3}),
            serde_json::json!({"dir": "android", "namespace": "org.example.1app"}),
            serde_json::json!({"dir": "android", "dependencies": ["push"]}),
            serde_json::json!({"dir": "android", "dependencies": ["a:b:\")\nevil(\""]}),
            serde_json::json!({"namespace": "org.example.app"}),
            serde_json::json!({"dependencies": ["org.example:push:1.0"]}),
        ] {
            let meta = serde_json::json!({"ljos": {"android": bad}});
            assert!(own_sources(&meta, dir.path()).is_err(), "{meta}");
        }
    }

    #[test]
    fn a_relative_keystore_is_read_where_the_command_ran() {
        let cwd = Path::new("/home/me/app");
        assert_eq!(
            absolute_from(cwd, Path::new("keys/release.jks")),
            Path::new("/home/me/app/keys/release.jks")
        );
        assert_eq!(
            absolute_from(cwd, Path::new("/keys/release.jks")),
            Path::new("/keys/release.jks")
        );
    }

    #[test]
    fn a_path_in_a_build_script_is_taken_as_written() {
        assert_eq!(kotlin_text(r#"C:\a "b" $c"#), r#"C:\\a \"b\" \$c"#);
    }

    #[test]
    fn the_manifest_loads_the_library_and_takes_every_change() {
        let manifest = TEMPLATE
            .iter()
            .find(|(p, _)| p.ends_with("AndroidManifest.xml"))
            .map(|(_, t)| fill().apply(t))
            .unwrap();
        assert!(manifest.contains(r#"android:value="ljos_example_android_hello""#));
        assert!(manifest.contains(r#"android:label="Hello &amp; &quot;you&quot;""#));
        assert!(manifest.contains(&format!(r#"android:name="{ACTIVITY}""#)));
        for change in [
            "orientation",
            "screenSize",
            "density",
            "uiMode",
            "fontScale",
            "locale",
        ] {
            assert!(manifest.contains(change), "{change}");
        }
    }

    #[test]
    fn the_manifest_declares_the_packages_permissions() {
        let manifest = TEMPLATE
            .iter()
            .find(|(p, _)| p.ends_with("main/AndroidManifest.xml"))
            .map(|(_, t)| *t)
            .unwrap();
        let filled = fill().apply(manifest);
        assert!(filled.contains(
            "\n    <uses-permission android:name=\"android.permission.CAMERA\" />\n    <application"
        ));
        let none = Fill {
            permissions: Vec::new(),
            ..fill()
        }
        .apply(manifest);
        assert!(!none.contains("uses-permission"));
        assert!(none.contains(">\n    <application"));
    }

    #[test]
    fn a_package_names_its_permissions_in_its_metadata() {
        let meta = serde_json::json!({"ljos": {"android": {"permissions": [
            "CAMERA", "android.permission.RECORD_AUDIO", "com.example.OWN", "CAMERA"
        ]}}});
        assert_eq!(
            declared_permissions(&meta).unwrap(),
            [
                "android.permission.CAMERA",
                "android.permission.RECORD_AUDIO",
                "com.example.OWN"
            ]
        );
        assert!(
            declared_permissions(&serde_json::Value::Null)
                .unwrap()
                .is_empty()
        );
        for bad in [
            serde_json::json!({"ljos": {"android": {"permissions": "CAMERA"}}}),
            serde_json::json!({"ljos": {"android": {"permissions": ["CAM ERA"]}}}),
            serde_json::json!({"ljos": {"android": {"permissions": ["a\"/><x"]}}}),
            serde_json::json!({"ljos": {"android": {"permissions": [""]}}}),
        ] {
            assert!(declared_permissions(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_activity_hands_back_to_the_native_side() {
        let java = TEMPLATE
            .iter()
            .find(|(p, _)| p.ends_with("LjosActivity.java"))
            .map(|(_, t)| *t)
            .unwrap();
        // ljos_host's Java_dev_ljos_LjosActivity_nativeBack.
        assert!(java.contains("package dev.ljos;"));
        assert!(java.contains("class LjosActivity extends GameActivity"));
        assert!(java.contains("static native void nativeBack()"));
    }

    #[test]
    fn the_activity_takes_where_the_text_is_as_the_native_side_passes_it() {
        let java = |name: &str| {
            TEMPLATE
                .iter()
                .find(|(p, _)| p.ends_with(name))
                .map(|(_, t)| *t)
                .unwrap()
        };
        // ljos_host's `cursorAnchorChanged`, `([F[FIIILjava/lang/String;[F)V`.
        let activity: String = java("LjosActivity.java").split_whitespace().collect();
        assert!(activity.contains(
            "publicvoidcursorAnchorChanged(float[]editor,float[]cursor,intselStart,intselEnd,intcomposeStart,Stringcomposing,float[]chars)"
        ));
        // `cursorAnchorCleared`, `()V`.
        assert!(activity.contains("publicvoidcursorAnchorCleared()"));
        assert!(activity.contains("TextInputOf.surface(this,"));
        // GameTextInput's own connection refuses an input method that asks.
        assert!(java("TextInputOf.java").contains("public boolean requestCursorUpdates(int mode)"));
    }

    #[test]
    fn the_native_side_writes_to_the_templates_own_connection() {
        let activity: String = TEMPLATE
            .iter()
            .find(|(p, _)| p.ends_with("LjosActivity.java"))
            .map(|(_, t)| t.split_whitespace().collect())
            .unwrap();
        // What that connection tells is tests/it/android_text_input.rs's.
        assert!(activity.contains("TextInputOf.surface(this,"));
        // The native side writes through GameActivity_setTextInputState
        // straight to the connection; GameActivity's Java one is not on
        // that path.
        assert!(!activity.contains("setTextInputState"));
    }

    /// The template is listed by hand, as `include_str!` takes one file at a
    /// time; a file added to `android/` and not here builds on its own but
    /// leaves every generated project without it (#1437: LjosWebView).
    #[test]
    fn every_file_of_the_android_folder_is_written() {
        fn walk(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap().to_string_lossy();
                // What a Gradle run in the folder itself leaves behind.
                if name.starts_with('.') || name == "build" || name == "local.properties" {
                    continue;
                }
                if path.is_dir() {
                    walk(&path, root, out);
                } else {
                    let rel = path.strip_prefix(root).unwrap();
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../android");
        let mut files = Vec::new();
        walk(&root, &root, &mut files);
        let written: Vec<&str> = TEMPLATE
            .iter()
            .chain(std::iter::once(&OWN_TEMPLATE))
            .map(|(p, _)| *p)
            .collect();
        let missing: Vec<_> = files
            .iter()
            .filter(|f| !written.contains(&f.as_str()))
            .collect();
        assert!(
            missing.is_empty(),
            "android/ has files no generated project gets; add them to TEMPLATE: {missing:?}"
        );
    }

    #[test]
    fn each_java_file_is_written_where_its_package_says() {
        let java: Vec<_> = TEMPLATE
            .iter()
            .filter(|(p, _)| p.ends_with(".java"))
            .collect();
        for (path, text) in &java {
            let package = text
                .lines()
                .find_map(|l| l.strip_prefix("package "))
                .and_then(|l| l.strip_suffix(';'))
                .unwrap();
            let dir = format!("app/src/main/java/{}/", package.replace('.', "/"));
            assert!(path.starts_with(&dir), "{path} is not in {dir}");
        }
        // LjosActivity reaches GameTextInput's connection through it, to
        // type what a dead key composes into the field being edited.
        assert!(
            java.iter()
                .any(|(p, _)| p.ends_with("com/google/androidgamesdk/TextInputOf.java"))
        );
    }

    #[test]
    fn the_document_picker_answers_the_native_side() {
        let java = TEMPLATE
            .iter()
            .find(|(p, _)| p.ends_with("LjosDocuments.java"))
            .map(|(_, t)| *t)
            .unwrap();
        // ljos_platform's AndroidDialogs calls these by name and signature,
        // and Java_dev_ljos_LjosDocuments_nativeAnswered hears the answer.
        assert!(java.contains("public final class LjosDocuments"));
        for method in [
            "public static boolean show(Context context, int picker, String extensions, String name, int code)",
            "public static void close(int code)",
            "private static native boolean nativeAnswered(int code, String chosen);",
        ] {
            assert!(java.contains(method), "{method}");
        }
        let activity = TEMPLATE
            .iter()
            .find(|(p, _)| p.ends_with("LjosActivity.java"))
            .map(|(_, t)| *t)
            .unwrap();
        assert!(activity.contains("LjosDocuments.answered(this, code, result, data);"));
        assert!(activity.contains("static LjosActivity current()"));
    }

    #[test]
    fn the_permissions_answer_the_native_side() {
        let java = TEMPLATE
            .iter()
            .find(|(p, _)| p.ends_with("LjosPermissions.java"))
            .map(|(_, t)| *t)
            .unwrap();
        // ljos_platform's AndroidPermissions calls these by name and
        // signature, and Java_dev_ljos_LjosPermissions_nativeAnswered hears
        // the answer.
        assert!(java.contains("public final class LjosPermissions"));
        for method in [
            "public static String states(Context context, String stages)",
            "public static boolean request(Context context, String stages, int code)",
            "private static native void nativeAnswered(int code, String states);",
        ] {
            assert!(java.contains(method), "{method}");
        }
        let activity = TEMPLATE
            .iter()
            .find(|(p, _)| p.ends_with("LjosActivity.java"))
            .map(|(_, t)| *t)
            .unwrap();
        assert!(activity.contains("LjosPermissions.answered(this, code, names, results);"));
    }

    #[test]
    fn the_camera_answers_the_native_side() {
        let java = TEMPLATE
            .iter()
            .find(|(p, _)| p.ends_with("LjosCamera.java"))
            .map(|(_, t)| *t)
            .unwrap();
        // ljos_media's AndroidCameras calls these by name and signature, and
        // Java_dev_ljos_LjosCamera_nativeFrame / _nativeLost hear the
        // capture.
        assert!(java.contains("public final class LjosCamera"));
        for method in [
            "public static String list(Context context)",
            "public static void open(Context context, String id, long handle)",
            "public static void close(long handle)",
            "private static native void nativeLost(long handle, String why);",
            "private static native void nativeFrame(",
        ] {
            assert!(java.contains(method), "{method}");
        }
    }

    #[test]
    fn the_services_are_what_the_native_side_calls() {
        let java = TEMPLATE
            .iter()
            .find(|(p, _)| p.ends_with("LjosServices.java"))
            .map(|(_, t)| *t)
            .unwrap();
        // ljos_jni::SERVICES, and the methods ljos_platform and
        // ljos_secrets call by name and signature.
        assert!(java.contains("package dev.ljos;"));
        assert!(java.contains("public final class LjosServices"));
        for method in [
            "public static String clipboardText(Context context)",
            "public static void setClipboardText(Context context, String text)",
            "public static void clearClipboard(Context context)",
            "public static boolean openUrl(Context context, String url)",
            "public static String filesDir(Context context)",
            "public static String cacheDir(Context context)",
            "public static void secretWrite(Context context, String service, String key, byte[] secret)",
            "public static byte[] secretRead(Context context, String service, String key)",
            "public static boolean secretRemove(Context context, String service, String key)",
            "public static String clipboardHtml(Context context)",
            "public static void setClipboardHtml(Context context, String html, String text)",
            "public static int[] clipboardImage(Context context)",
            "public static void setClipboardImage(Context context, int[] argb, int width, int height)",
            "public static boolean showBadge(Context context, int count)",
        ] {
            assert!(java.contains(method), "{method}");
        }
    }

    #[test]
    fn the_saves_are_followed_when_the_intent_says_where() {
        assert_eq!(
            start_args("dev.ljos.hello", None, Some("4521 abc")),
            [
                "shell",
                "am",
                "start",
                "-S",
                "--es",
                "dev.ljos.SOURCES",
                "'4521 abc'",
                "-n",
                "dev.ljos.hello/dev.ljos.LjosActivity"
            ]
        );
        assert_eq!(features(false, true), ["ljos/dev"]);
        assert_eq!(features(true, true), ["ljos/mcp"]);
        assert!(features(false, false).is_empty());
        let java = TEMPLATE
            .iter()
            .find(|(p, _)| p.ends_with("LjosActivity.java"))
            .map(|(_, t)| *t)
            .unwrap();
        assert!(java.contains(&format!("\"{SOURCES_EXTRA}\"")));
        assert!(java.contains(&format!("\"{}\"", ljos_dev::sources::ENV)));
        assert!(java.contains(&format!("\"{}\"", ljos_dev::sources::DIR_ENV)));
        // Before super.onCreate, which starts the native side.
        let follows = java.find("followSaves();").unwrap();
        assert!(follows < java.find("super.onCreate(savedInstanceState)").unwrap());
    }

    #[test]
    fn the_inspector_is_asked_for_by_the_intent() {
        let plain = start_args("dev.ljos.hello", None, None);
        assert_eq!(
            plain,
            [
                "shell",
                "am",
                "start",
                "-n",
                "dev.ljos.hello/dev.ljos.LjosActivity"
            ]
        );
        let caps = CapSet::parse_list("input,inspect").unwrap();
        let served = start_args("dev.ljos.hello", Some(caps), None);
        assert_eq!(
            served,
            [
                "shell",
                "am",
                "start",
                "-S",
                "--es",
                "dev.ljos.MCP",
                "inspect,input",
                "-n",
                "dev.ljos.hello/dev.ljos.LjosActivity"
            ]
        );
        let java = TEMPLATE
            .iter()
            .find(|(p, _)| p.ends_with("LjosActivity.java"))
            .map(|(_, t)| *t)
            .unwrap();
        assert!(java.contains(&format!("\"{MCP_EXTRA}\"")));
        assert!(java.contains("FLAG_DEBUGGABLE"));
        // Before super.onCreate, which starts the native side.
        let serve = java.find("serveInspector();").unwrap();
        assert!(serve < java.find("super.onCreate(").unwrap());
        let debug = TEMPLATE
            .iter()
            .find(|(p, _)| *p == "app/src/debug/AndroidManifest.xml")
            .map(|(_, t)| *t)
            .unwrap();
        assert!(debug.contains("android.permission.INTERNET"));
    }

    #[test]
    fn only_the_device_loopback_is_forwarded() {
        assert_eq!(
            loopback_port("http://127.0.0.1:4410/mcp").unwrap(),
            (4410, "/mcp")
        );
        assert_eq!(loopback_port("http://localhost:9").unwrap(), (9, ""));
        assert!(loopback_port("http://10.0.2.15:4410/mcp").is_err());
        assert!(loopback_port("unix:/data/x.sock").is_err());
        assert!(loopback_port("http://127.0.0.1/mcp").is_err());
    }

    /// An adb that answers as one device whose application runs as process
    /// 4321 and serves its inspector at port 4410 would, and logs what it
    /// was asked. `stale` is a token file a killed process 1200 left,
    /// listed first.
    #[cfg(unix)]
    fn fake_adb(dir: &Path, token_file: &str, stale: Option<&str>) -> PathBuf {
        fake_adb_writing(dir, token_file, stale).0
    }

    /// [`fake_adb`], and every file this process opened for writing on
    /// the way: a test thread that forks meanwhile holds those open in
    /// its child until the child's `exec`.
    #[cfg(unix)]
    fn fake_adb_writing(
        dir: &Path,
        token_file: &str,
        stale: Option<&str>,
    ) -> (PathBuf, Vec<PathBuf>) {
        let mut written = Vec::new();
        let mut write = |name: &str, text: &str| {
            let path = dir.join(name);
            std::fs::write(&path, text).unwrap();
            written.push(path.clone());
            path
        };
        write("token.json", token_file);
        write("stale.json", stale.unwrap_or(""));
        write("pidof", "printf '4321\\r\\npidof-exit:0\\r\\n'\n");
        write("forwards", "");
        // The application names its files: one that is no inspector's
        // would run what it names in the device's shell.
        let listed = if stale.is_some() {
            r"mcp-1;id;.json\r\nmcp-1200.json\r\nmcp-4321.json\r\n"
        } else {
            r"mcp-1;id;.json\r\nmcp-4321.json\r\nmcp-1200.json\r\n"
        };
        let script = format!(
            r#"#!/bin/sh
echo "$*" >> '{log}'
case "$*" in
  "-s phone shell run-as dev.ljos.hello ls -t files/target/ljos")
    printf '{listed}' ;;
  "-s phone shell run-as dev.ljos.hello cat files/target/ljos/mcp-4321.json")
    cat '{token}' ;;
  "-s phone shell run-as dev.ljos.hello cat files/target/ljos/mcp-1200.json")
    cat '{stale}' ;;
  "-s phone shell run-as dev.ljos.hello rm -f files/target/ljos/mcp-1200.json") ;;
  "-s phone shell pidof dev.ljos.hello; echo pidof-exit:\$?")
    . '{pidof}' ;;
  "-s phone forward --no-rebind tcp:4410 tcp:4410"|"-s phone forward tcp:4410 tcp:4410")
    [ -e '{taken}' ] && {{ echo "adb: error: cannot bind listener: Address already in use" >&2; exit 1; }}
    echo "phone tcp:4410 tcp:4410" >> '{forwards}' ;;
  "-s phone forward --remove tcp:4410"|"-s phone forward --remove tcp:39001") ;;
  "-s phone forward --list")
    cat '{forwards}' ;;
  *) echo "adb: unexpected $*" >&2; exit 1 ;;
esac
"#,
            log = dir.join("log").display(),
            token = dir.join("token.json").display(),
            stale = dir.join("stale.json").display(),
            pidof = dir.join("pidof").display(),
            forwards = dir.join("forwards").display(),
            taken = dir.join("taken").display(),
        );
        let (adb, source) = stand_in(dir, "adb", &script);
        written.push(source);
        (adb, written)
    }

    /// A stand-in program `name` in `dir` that runs `script`, and the file
    /// this process wrote `script` to.
    #[cfg(unix)]
    pub(super) fn stand_in(dir: &Path, name: &str, script: &str) -> (PathBuf, PathBuf) {
        let source = dir.join(format!("{name}.sh"));
        std::fs::write(&source, script).unwrap();
        // The script this process writes is only read. What runs is a copy
        // a child process made and closed, a file no descriptor of this
        // process ever pointed at, so no fork can keep it busy (#718,
        // #1548). Renaming would not do: the name changes, the open file
        // is the same.
        let program = dir.join(name);
        let installed = std::process::Command::new("install")
            .args(["-m", "755"])
            .arg(&source)
            .arg(&program)
            .output()
            .unwrap();
        assert!(
            installed.status.success(),
            "install the stand-in {name}: {}",
            String::from_utf8_lossy(&installed.stderr)
        );
        (program, source)
    }

    /// The race behind #718, made certain: another test thread forked
    /// while `fake_adb` wrote, and its child still holds what it wrote.
    #[cfg(unix)]
    #[test]
    fn a_fake_adb_runs_while_a_forked_child_holds_what_was_written() {
        let dir = tempfile::tempdir().unwrap();
        let (program, written) = fake_adb_writing(dir.path(), "", None);
        let _held: Vec<_> = written
            .iter()
            .map(|p| std::fs::OpenOptions::new().append(true).open(p).unwrap())
            .collect();
        let adb = Adb {
            program,
            device: Some("phone".into()),
        };
        assert_eq!(adb.output(&["forward", "--list"]).unwrap(), "");
    }

    fn on_phone(pid: u32, port: u16) -> TokenFileBody {
        TokenFileBody {
            url: format!("http://127.0.0.1:{port}/mcp"),
            token: "ab".repeat(32),
            pid: Some(pid),
            capabilities: CapSet::parse_list("inspect").unwrap(),
            calls_per_second: Some(50),
        }
    }

    #[cfg(unix)]
    #[test]
    fn connect_forwards_a_port_and_writes_a_token_file_here() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let on_phone = on_phone(4321, 4410);
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone.to_text(), None),
            device: Some("phone".into()),
        };
        let out = dir.path().join("target/ljos/android-dev.ljos.hello.json");
        let url = connect(&adb, "dev.ljos.hello", &out).unwrap();
        assert_eq!(url, "http://127.0.0.1:4410/mcp");
        let written = TokenFileBody::parse(&std::fs::read_to_string(&out).unwrap()).unwrap();
        assert_eq!(written.url, url);
        assert_eq!(written.token, on_phone.token);
        assert_eq!(written.capabilities, on_phone.capabilities);
        assert_eq!(written.calls_per_second, Some(50));
        // The phone's process is no process of this computer.
        assert_eq!(written.pid, None);
        let mode = std::fs::metadata(&out).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        // Its directory is the owner's alone; the one above it is not
        // made so.
        let mode = |d: &str| {
            std::fs::metadata(dir.path().join(d))
                .unwrap()
                .permissions()
                .mode()
                & 0o777
        };
        assert_eq!(mode("target/ljos"), 0o700);
        // As any directory is made under this umask.
        std::fs::create_dir(dir.path().join("plain")).unwrap();
        assert_eq!(mode("target"), mode("plain"));
    }

    /// A token file here that a connect wrote when the inspector's port on
    /// this computer was 39001, in a directory that is its owner's alone
    /// unless it is there already, as connect makes it.
    #[cfg(unix)]
    fn connected_before(out: &Path) {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(out.parent().unwrap())
            .unwrap();
        let here = TokenFileBody {
            pid: None,
            ..on_phone(0, 39001)
        };
        std::fs::write(out, here.to_text()).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn connect_again_keeps_the_forward_the_last_connect_made() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        let out = dir.path().join("target/ljos/android-dev.ljos.hello.json");
        connect(&adb, "dev.ljos.hello", &out).unwrap();
        connect(&adb, "dev.ljos.hello", &out).unwrap();
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        // The same port of the device, at the same port here: one forward.
        assert_eq!(log.matches("forward --no-rebind").count(), 1, "{log}");
        assert!(!log.contains("--remove"), "{log}");
    }

    #[cfg(unix)]
    #[test]
    fn connect_takes_a_forward_that_reaches_the_inspector_already() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        // Its token file is gone with `target/`, but adb, not restarted
        // since, keeps the forward the last connect made.
        std::fs::write(dir.path().join("forwards"), "phone tcp:4410 tcp:4410\n").unwrap();
        std::fs::write(dir.path().join("taken"), "").unwrap();
        let out = dir.path().join("target/ljos/android-dev.ljos.hello.json");
        let url = connect(&adb, "dev.ljos.hello", &out).unwrap();
        assert_eq!(url, "http://127.0.0.1:4410/mcp");
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(
            !log.contains("forward tcp:") && !log.contains("--no-rebind"),
            "{log}"
        );
        assert!(!log.contains("--remove"), "{log}");
    }

    #[cfg(unix)]
    #[test]
    fn connect_removes_the_last_connects_forward_once_its_own_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        let out = dir.path().join("target/ljos/android-dev.ljos.hello.json");
        connected_before(&out);
        std::fs::write(dir.path().join("forwards"), "phone tcp:39001 tcp:39001\n").unwrap();
        connect_asking(&adb, "dev.ljos.hello", &out, &|_, _, _| Answer::Nobody).unwrap();
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        let made = log.find("forward --no-rebind").expect(&log);
        let removed = log.find("forward --remove tcp:39001").expect(&log);
        assert!(made < removed, "{log}");
    }

    #[cfg(unix)]
    #[test]
    fn connect_keeps_the_last_connects_forward_when_it_fails() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        let out = dir.path().join("target/ljos/android-dev.ljos.hello.json");
        connected_before(&out);
        std::fs::write(dir.path().join("forwards"), "phone tcp:39001 tcp:39001\n").unwrap();
        // The inspector's port is another's on this computer.
        std::fs::write(dir.path().join("taken"), "").unwrap();
        let err = connect(&adb, "dev.ljos.hello", &out).unwrap_err();
        assert!(format!("{err:#}").contains("4410"), "{err:#}");
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(!log.contains("--remove"), "{log}");
        // The token file still names the forward that works.
        let kept = TokenFileBody::parse(&std::fs::read_to_string(&out).unwrap()).unwrap();
        assert_eq!(kept.url, "http://127.0.0.1:39001/mcp");
    }

    #[cfg(unix)]
    #[test]
    fn disconnect_removes_the_forward_its_connect_made_and_the_token_file() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        let out = dir.path().join("target/ljos/android-dev.ljos.hello.json");
        connect(&adb, "dev.ljos.hello", &out).unwrap();
        disconnect_asking(&adb, &out, &|_, _, _| Answer::Ours).unwrap();
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(log.contains("-s phone forward --remove tcp:4410"), "{log}");
        assert!(!out.exists(), "the token file names a forward that is gone");
    }

    #[cfg(unix)]
    #[test]
    fn disconnect_leaves_a_forward_another_device_holds_at_the_port() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        let out = dir.path().join("target/ljos/android-dev.ljos.hello.json");
        connected_before(&out);
        // adb restarted since, and the port is another device's forward.
        std::fs::write(dir.path().join("forwards"), "tablet tcp:39001 tcp:39001\n").unwrap();
        disconnect_asking(&adb, &out, &|_, _, _| Answer::Nobody).unwrap();
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(!log.contains("--remove"), "{log}");
        assert!(!out.exists());
    }

    #[cfg(unix)]
    #[test]
    fn disconnect_leaves_a_forward_another_applications_connect_took() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        // Named as no other connect's file is looked for: the inspector
        // the forward reaches is asked, not the files.
        let out = dir.path().join("elsewhere/mine.json");
        connected_before(&out);
        std::fs::write(dir.path().join("forwards"), "phone tcp:39001 tcp:39001\n").unwrap();
        let asked = std::cell::RefCell::new(Vec::new());
        let ask = |port: u16, path: &str, token: &str| {
            asked
                .borrow_mut()
                .push((port, path.to_owned(), token.to_owned()));
            Answer::Another
        };
        disconnect_asking(&adb, &out, &ask).unwrap();
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(!log.contains("--remove"), "{log}");
        assert_eq!(
            asked.into_inner(),
            [(39001, "/mcp".to_owned(), "ab".repeat(32))]
        );
        assert!(!out.exists());
    }

    #[cfg(unix)]
    #[test]
    fn disconnect_removes_a_forward_nothing_answers_through() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        let out = dir.path().join("elsewhere/mine.json");
        connected_before(&out);
        std::fs::write(dir.path().join("forwards"), "phone tcp:39001 tcp:39001\n").unwrap();
        disconnect_asking(&adb, &out, &|_, _, _| Answer::Nobody).unwrap();
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(log.contains("-s phone forward --remove tcp:39001"), "{log}");
    }

    #[cfg(unix)]
    #[test]
    fn disconnect_keeps_the_token_file_when_adb_does_not_list_the_forwards() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        let out = dir.path().join("target/ljos/android-dev.ljos.hello.json");
        connected_before(&out);
        // `forward --list` cats this file: without it, adb fails.
        std::fs::remove_file(dir.path().join("forwards")).unwrap();
        let err = format!(
            "{:#}",
            disconnect_asking(&adb, &out, &|_, _, _| Answer::Nobody).unwrap_err()
        );
        assert!(err.contains("kept"), "{err}");
        assert!(out.exists(), "the token file is all that names the forward");
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(!log.contains("--remove"), "{log}");
    }

    /// A port here whose one connection gets `reply`, or is closed
    /// unanswered when there is none, as adb closes one when nothing
    /// listens on the device.
    fn answering(reply: Option<&'static str>) -> u16 {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut asked = [0u8; 1024];
            let _ = stream.read(&mut asked);
            if let Some(reply) = reply {
                let _ = stream.write_all(reply.as_bytes());
            }
        });
        port
    }

    #[test]
    fn an_inspector_that_refuses_the_token_is_another() {
        let port = answering(Some(
            "HTTP/1.1 401 Unauthorized\r\ncontent-length: 0\r\n\r\n",
        ));
        assert_eq!(who_answers(port, "/mcp", "ab"), Answer::Another);
    }

    #[test]
    fn an_inspector_that_takes_the_token_is_ours() {
        let port = answering(Some(
            "HTTP/1.1 405 Method Not Allowed\r\ncontent-length: 0\r\n\r\n",
        ));
        assert_eq!(who_answers(port, "/mcp", "ab"), Answer::Ours);
    }

    #[test]
    fn a_port_nothing_listens_at_on_the_device_has_nobody_however_slow_adb_is() {
        // adb closes the connection when nothing listens on the device, but
        // a busy adb server may close it later than the question waits: a
        // silence then reads as another inspector's, and the forward of a
        // stopped application stays (#824's phone run kept ten).
        assert_eq!(
            unless_unheard(Some(false), || Answer::Another),
            Answer::Nobody
        );
        assert_eq!(
            unless_unheard(Some(true), || Answer::Another),
            Answer::Another
        );
        assert_eq!(unless_unheard(Some(true), || Answer::Ours), Answer::Ours);
        assert_eq!(unless_unheard(None, || Answer::Another), Answer::Another);
    }

    #[test]
    fn a_listening_socket_is_told_by_its_port_and_state() {
        // An emulator's own, read through `adb shell`: 127.0.0.1:8872 and
        // [::]:5555 listen (0A); 39001 only has a connection (01) left.
        let sockets = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 0100007F:22A8 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1002        0 13811 1 0000000000000000 100 0 0 10 0
   1: 0100007F:9859 0100007F:BF5E 01 00000000:00000082 00:00000000 00000000 10144        0 16195 1 0000000000000000 20 4 28 10 -1
  sl  local_address                         remote_address                        st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 00000000000000000000000000000000:15B3 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  2000        0 8578 1 0000000000000000 100 0 0 10 0
";
        assert!(listens_at(sockets, 8872));
        assert!(listens_at(sockets, 5555));
        assert!(!listens_at(sockets, 39001));
        assert!(!listens_at(sockets, 4410));
        assert!(!listens_at("", 8872));
    }

    #[test]
    fn a_port_closed_unanswered_has_nobody() {
        let port = answering(None);
        assert_eq!(who_answers(port, "/mcp", "ab"), Answer::Nobody);
    }

    #[cfg(unix)]
    #[test]
    fn connect_names_the_device_whose_forward_holds_the_port() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        std::fs::write(dir.path().join("forwards"), "tablet tcp:4410 tcp:4410\n").unwrap();
        std::fs::write(dir.path().join("taken"), "").unwrap();
        let out = dir.path().join("target/ljos/android-dev.ljos.hello.json");
        let err = format!("{:#}", connect(&adb, "dev.ljos.hello", &out).unwrap_err());
        assert!(err.contains("tablet's forward to its tcp:4410"), "{err}");
        // The same words the scenarios' backend restarts the application on.
        assert!(
            err.contains("could not be forwarded to the inspector"),
            "{err}"
        );
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(!log.contains("--remove"), "{log}");
    }

    #[cfg(unix)]
    #[test]
    fn connect_leaves_a_forward_adb_now_holds_for_another_device() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        let out = dir.path().join("target/ljos/android-dev.ljos.hello.json");
        connected_before(&out);
        // adb restarted since, and the port is another device's forward.
        std::fs::write(dir.path().join("forwards"), "tablet tcp:39001 tcp:5000\n").unwrap();
        connect(&adb, "dev.ljos.hello", &out).unwrap();
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(!log.contains("--remove"), "{log}");
    }

    #[cfg(unix)]
    #[test]
    fn connect_leaves_the_last_connects_port_once_it_goes_elsewhere() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        let out = dir.path().join("target/ljos/android-dev.ljos.hello.json");
        connected_before(&out);
        // Rebound since to another of the device's ports: not the forward
        // the last connect made.
        std::fs::write(dir.path().join("forwards"), "phone tcp:39001 tcp:5000\n").unwrap();
        connect(&adb, "dev.ljos.hello", &out).unwrap();
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(!log.contains("--remove"), "{log}");
    }

    #[cfg(unix)]
    #[test]
    fn connect_leaves_the_last_connects_forward_to_another_application_that_took_it() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        // Named as no other connect's file is looked for: the inspector
        // the forward reaches is asked, not the files (#825).
        let out = dir.path().join("elsewhere/mine.json");
        connected_before(&out);
        std::fs::write(dir.path().join("forwards"), "phone tcp:39001 tcp:39001\n").unwrap();
        // The inspector the forward reached stopped, another application's
        // took its port on the device, and that one's connect, with its
        // token file somewhere else, took the forward as it was: that
        // inspector refuses the last connect's token.
        let asked = std::cell::RefCell::new(Vec::new());
        let ask = |port: u16, path: &str, token: &str| {
            asked
                .borrow_mut()
                .push((port, path.to_owned(), token.to_owned()));
            Answer::Another
        };
        connect_asking(&adb, "dev.ljos.hello", &out, &ask).unwrap();
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(!log.contains("--remove"), "{log}");
        assert_eq!(
            asked.into_inner(),
            [(39001, "/mcp".to_owned(), "ab".repeat(32))]
        );
    }

    #[cfg(unix)]
    #[test]
    fn connect_removes_the_last_connects_forward_beside_a_file_naming_its_port() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        let out = dir.path().join("target/ljos/android-dev.ljos.hello.json");
        connected_before(&out);
        std::fs::write(dir.path().join("forwards"), "phone tcp:39001 tcp:39001\n").unwrap();
        // Another application's token file, left from a connect long ago,
        // names the port; nothing listens at it on the device now.
        connected_before(&dir.path().join("target/ljos/android-dev.ljos.other.json"));
        connect_asking(&adb, "dev.ljos.hello", &out, &|_, _, _| Answer::Nobody).unwrap();
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(log.contains("-s phone forward --remove tcp:39001"), "{log}");
    }

    #[cfg(unix)]
    #[test]
    fn connect_replaces_a_link_at_its_token_file_and_writes_nothing_through_it() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        let out = dir.path().join("target/ljos/android-dev.ljos.hello.json");
        connect(&adb, "dev.ljos.hello", &out).unwrap();
        let victim = dir.path().join("victim");
        std::fs::write(&victim, "keep").unwrap();
        std::fs::remove_file(&out).unwrap();
        std::os::unix::fs::symlink(&victim, &out).unwrap();
        connect(&adb, "dev.ljos.hello", &out).unwrap();
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep");
        assert!(!std::fs::symlink_metadata(&out).unwrap().is_symlink());
        TokenFileBody::parse(&std::fs::read_to_string(&out).unwrap()).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn connect_refuses_a_token_directory_others_can_read() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let open = dir.path().join("open");
        std::fs::create_dir(&open).unwrap();
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), None),
            device: Some("phone".into()),
        };
        let out = open.join("out.json");
        connected_before(&out);
        std::fs::write(dir.path().join("forwards"), "phone tcp:39001 tcp:39001\n").unwrap();
        let err = connect(&adb, "dev.ljos.hello", &out).unwrap_err();
        assert!(
            format!("{err:#}").contains(&open.display().to_string()),
            "{err:#}"
        );
        // No file records the forward it made, so it is removed now: no
        // later connect would. The last connect's, which its file still
        // names, stays.
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(log.contains("forward --remove tcp:4410"), "{log}");
        assert!(!log.contains("forward --remove tcp:39001"), "{log}");
        let kept = TokenFileBody::parse(&std::fs::read_to_string(&out).unwrap()).unwrap();
        assert_eq!(kept.url, "http://127.0.0.1:39001/mcp");
    }

    #[cfg(unix)]
    #[test]
    fn connect_removes_nothing_when_it_cannot_tell_what_runs() {
        let dir = tempfile::tempdir().unwrap();
        let stale = on_phone(1200, 4999).to_text();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), Some(&stale)),
            device: Some("phone".into()),
        };
        // The device has no pidof.
        std::fs::write(
            dir.path().join("pidof"),
            "printf 'sh: pidof: not found\\r\\npidof-exit:127\\r\\n'\n",
        )
        .unwrap();
        let err = connect(&adb, "dev.ljos.hello", &dir.path().join("out.json")).unwrap_err();
        assert!(format!("{err:#}").contains("pidof"), "{err:#}");
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(!log.contains("rm -f"), "{log}");
        // Nor when adb itself fails.
        std::fs::write(
            dir.path().join("pidof"),
            "echo 'adb: device offline' >&2; exit 1\n",
        )
        .unwrap();
        let err = connect(&adb, "dev.ljos.hello", &dir.path().join("out.json")).unwrap_err();
        assert!(format!("{err:#}").contains("offline"), "{err:#}");
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(!log.contains("rm -f"), "{log}");
    }

    #[cfg(unix)]
    #[test]
    fn connect_says_how_to_start_an_inspector_when_there_is_none() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb {
            program: fake_adb(dir.path(), "", None),
            device: Some("phone".into()),
        };
        let err = connect(&adb, "dev.ljos.other", &dir.path().join("out.json")).unwrap_err();
        assert!(
            format!("{err:#}").contains("ljos android run --mcp"),
            "{err:#}"
        );
        assert!(!dir.path().join("out.json").exists());
    }

    #[cfg(unix)]
    #[test]
    fn connect_passes_over_and_removes_what_a_killed_process_left() {
        let dir = tempfile::tempdir().unwrap();
        // The killed process listened at another port.
        let stale = on_phone(1200, 4999).to_text();
        let adb = Adb {
            program: fake_adb(dir.path(), &on_phone(4321, 4410).to_text(), Some(&stale)),
            device: Some("phone".into()),
        };
        // In a directory connect makes its owner's alone, as a token's is.
        let out = dir.path().join("target/ljos/out.json");
        let url = connect(&adb, "dev.ljos.hello", &out).unwrap();
        assert_eq!(url, "http://127.0.0.1:4410/mcp");
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert!(
            log.contains("rm -f files/target/ljos/mcp-1200.json"),
            "{log}"
        );
        assert!(!log.contains("tcp:4999"), "{log}");
    }

    #[cfg(unix)]
    #[test]
    fn connect_says_an_application_is_not_running_when_only_its_files_are_left() {
        let dir = tempfile::tempdir().unwrap();
        // Both files were left by the killed process 1200; 4321 serves none.
        let stale = on_phone(1200, 4999).to_text();
        let adb = Adb {
            program: fake_adb(dir.path(), &stale, Some(&stale)),
            device: Some("phone".into()),
        };
        let out = dir.path().join("out.json");
        let err = connect(&adb, "dev.ljos.hello", &out).unwrap_err();
        assert!(format!("{err:#}").contains("not running"), "{err:#}");
        assert!(!out.exists());
    }

    #[test]
    fn run_refuses_capabilities_of_the_authoring_server() {
        use clap::Parser as _;
        #[derive(clap::Parser)]
        struct Line {
            #[command(subcommand)]
            android: AndroidCommand,
        }
        let parse = |caps: &str| Line::try_parse_from(["ljos-android", "run", caps]).map(|_| ());
        assert!(parse("--mcp=inspect,input").is_ok());
        for caps in ["--mcp=fs", "--mcp=run", "--mcp=inspect,fs"] {
            assert!(parse(caps).is_err(), "{caps} is refused");
        }
    }

    #[test]
    fn a_copied_picture_is_lent_by_the_templates_provider() {
        let file = |name: &str| {
            TEMPLATE
                .iter()
                .find(|(p, _)| p.ends_with(name))
                .map(|(_, t)| fill().apply(t))
                .unwrap_or_else(|| panic!("the template has no {name}"))
        };
        let manifest = file("main/AndroidManifest.xml");
        let services = file("LjosServices.java");
        let paths = file("res/xml/ljos_clipboard_paths.xml");
        // The authority LjosServices asks FileProvider for is the one the
        // manifest declares, which Gradle fills with the application's id.
        assert!(services.contains(r#"context.getPackageName() + ".ljos.clipboard""#));
        assert!(manifest.contains(r#"android:authorities="${applicationId}.ljos.clipboard""#));
        assert!(manifest.contains(r#"android:resource="@xml/ljos_clipboard_paths""#));
        assert!(manifest.contains(r#"android:exported="false""#));
        // It lends the directory the pictures are written to, and only it.
        assert!(services.contains(r#"new File(context.getCacheDir(), "ljos-clipboard")"#));
        assert!(paths.contains(r#"<cache-path name="clipboard" path="ljos-clipboard/" />"#));
        assert_eq!(paths.matches("-path ").count(), 1);
    }

    #[test]
    fn a_package_name_becomes_an_application_id() {
        assert_eq!(
            default_application_id("android-hello"),
            "dev.ljos.android_hello"
        );
        assert_eq!(default_application_id("Ljos_App"), "dev.ljos.ljos_app");
        // Android takes a segment only if it starts with a letter; cargo
        // takes a package named `_foo`.
        assert_eq!(default_application_id("_foo"), "dev.ljos.app__foo");
        assert_eq!(default_application_id("3d"), "dev.ljos.app_3d");
    }
}
