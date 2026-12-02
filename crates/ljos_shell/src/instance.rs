//! One instance per application where the desktop expects it
//! ([`crate::ShellConfig::single_instance`], ARCHITECTURE.md §10.4).
//!
//! - Linux: the first instance owns the session-bus name of
//!   its desktop entry and serves `org.freedesktop.Application` there, as
//!   the desktop-entry specification's D-Bus activation describes. A link
//!   the desktop opens with it (the `.desktop` file's
//!   `x-scheme-handler/<scheme>`) starts a second process, which finds
//!   the name taken, calls `Open` with its links on the first and exits.
//!   The first hands each link into its loop, where the router that takes
//!   it navigates.
//! - Elsewhere the system already keeps one instance (macOS, Android,
//!   iOS) or there is no hand-off yet (Windows, the BSDs): every process
//!   runs.

/// What claiming the application's name came to.
pub(crate) enum Claimed {
    /// This process is the application's instance. What it holds is
    /// served while it is kept.
    First(#[allow(dead_code)] Option<Served>),
    /// Another instance took the links; this one has nothing to do.
    /// Only the session bus hands links over.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    HandedOver,
}

/// The served name and object; dropping it gives them up.
#[cfg(target_os = "linux")]
pub(crate) type Served = zbus::blocking::Connection;
#[cfg(not(target_os = "linux"))]
pub(crate) type Served = ();

/// What is told about a link that came in.
pub(crate) type Deliver = Box<dyn Fn(String) + Send + Sync>;

/// An instance owns the application's name and did not take the links:
/// a second window would break the one-instance promise, so this process
/// stops and says which links it could not hand over.
// Made only where there is a bus to hand over on.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, thiserror::Error)]
#[error("another instance owns {id} and did not take {}: {why}", links(.urls))]
pub(crate) struct Unanswered {
    pub(crate) id: String,
    pub(crate) urls: Vec<String>,
    pub(crate) why: String,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn links(urls: &[String]) -> String {
    if urls.is_empty() {
        "the request to be raised".to_owned()
    } else {
        urls.join(", ")
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::collections::HashMap;

    use zbus::blocking::{Connection, connection};
    use zbus::fdo::RequestNameFlags;
    use zbus::fdo::RequestNameReply;
    use zbus::zvariant::{OwnedValue, Value};

    use super::{Claimed, Deliver, Unanswered};

    const INTERFACE: &str = "org.freedesktop.Application";

    /// How long the instance that owns the name has to answer `Open` or
    /// `Activate`. zbus waits forever by default, and so may the bus: an
    /// owner that is stopped, wedged or serves no such object would leave
    /// this process, started by a click on a link, hanging with no
    /// window. Its answer comes from zbus's own thread, not from a busy
    /// UI loop, so a live instance answers well within this.
    pub(crate) const HAND_OVER_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

    /// The object path of a desktop entry's name, as the specification
    /// gives it: `org.example.Notes` is `/org/example/Notes`, and a `-`,
    /// which a path may not have, is `_`.
    pub(crate) fn path_of(id: &str) -> String {
        format!("/{}", id.replace('.', "/").replace('-', "_"))
    }

    struct Application {
        deliver: Deliver,
    }

    #[zbus::interface(name = "org.freedesktop.Application")]
    impl Application {
        fn activate(&self, _platform_data: HashMap<String, OwnedValue>) {}

        fn open(&self, uris: Vec<String>, _platform_data: HashMap<String, OwnedValue>) {
            for uri in uris {
                (self.deliver)(uri);
            }
        }

        fn activate_action(
            &self,
            _name: String,
            _parameter: Vec<OwnedValue>,
            _platform_data: HashMap<String, OwnedValue>,
        ) {
        }
    }

    /// Why claiming the name came to nothing.
    pub(crate) enum Failed {
        /// No bus to ask on (none in the session, or it refused this
        /// process): there is no instance to hand over to either. What
        /// the bus said is read only by the tests, which say it.
        NoBus(#[cfg_attr(not(test), allow(dead_code))] zbus::Error),
        /// The name is taken, and its owner did not take the links.
        Unanswered(Unanswered),
    }

    /// Claims `id` on the bus `builder` connects to (the session's, or a
    /// test's own).
    pub(crate) fn claim_on(
        builder: connection::Builder<'_>,
        id: &str,
        urls: &[String],
        deliver: Deliver,
    ) -> Result<Claimed, Failed> {
        let path = path_of(id);
        // The object is served before the name is asked for, so that an
        // `Open` that comes the moment the name is ours is answered.
        let bus = builder
            .method_timeout(HAND_OVER_WAIT)
            .serve_at(path.clone(), Application { deliver })
            .and_then(connection::Builder::build)
            .map_err(Failed::NoBus)?;
        let ask = || is_ours(bus.request_name_with_flags(id, RequestNameFlags::DoNotQueue.into()));
        if ask().map_err(Failed::NoBus)? {
            return Ok(Claimed::First(Some(bus)));
        }
        let Err(first) = hand_over(&bus, id, &path, urls) else {
            return Ok(Claimed::HandedOver);
        };
        // The owner may have quit between the two calls, freeing the name:
        // then this process is the instance. One still there that did not
        // answer is not raced with a second window.
        match ask() {
            Ok(true) => Ok(Claimed::First(Some(bus))),
            Ok(false) | Err(_) => Err(Failed::Unanswered(Unanswered {
                id: id.to_owned(),
                urls: urls.to_vec(),
                why: why(&first),
            })),
        }
    }

    /// What the owner's silence or refusal was, said so that a timeout
    /// reads as one rather than as an I/O error.
    fn why(e: &zbus::Error) -> String {
        match e {
            zbus::Error::InputOutput(io) if io.kind() == std::io::ErrorKind::TimedOut => {
                format!("it did not answer within {} s", HAND_OVER_WAIT.as_secs())
            }
            e => e.to_string(),
        }
    }

    pub(crate) fn claim(id: &str, urls: &[String], deliver: Deliver) -> Result<Claimed, Failed> {
        let builder = connection::Builder::session().map_err(Failed::NoBus)?;
        claim_on(builder, id, urls, deliver)
    }

    /// Whether asking for the name made it this process's; `false` when
    /// another instance has it. zbus gives a name another owns
    /// (`Exists`) as `Error::NameTaken`, not as a reply.
    pub(crate) fn is_ours(asked: zbus::Result<RequestNameReply>) -> zbus::Result<bool> {
        match asked {
            Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => Ok(true),
            Ok(RequestNameReply::Exists | RequestNameReply::InQueue)
            | Err(zbus::Error::NameTaken) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// The links to the instance that owns `id`; with none, it is only
    /// raised (`Activate`).
    fn hand_over(bus: &Connection, id: &str, path: &str, urls: &[String]) -> zbus::Result<()> {
        let platform: HashMap<&str, Value<'_>> = activation_token()
            .map(|token| ("activation-token", Value::from(token)))
            .into_iter()
            .collect();
        if urls.is_empty() {
            bus.call_method(Some(id), path, Some(INTERFACE), "Activate", &(platform,))?;
        } else {
            bus.call_method(Some(id), path, Some(INTERFACE), "Open", &(urls, platform))?;
        }
        Ok(())
    }

    /// What the launcher gave this process to raise a window with, which
    /// the first instance needs instead (xdg-activation, startup
    /// notification).
    fn activation_token() -> Option<String> {
        std::env::var("XDG_ACTIVATION_TOKEN")
            .or_else(|_| std::env::var("DESKTOP_STARTUP_ID"))
            .ok()
            .filter(|t| !t.is_empty())
    }
}

/// Claims `id` for this process, or hands `urls` to the instance that
/// has it. Without a session bus every process is its own instance.
///
/// # Errors
/// An instance owns `id` and did not take `urls`.
pub(crate) fn claim(id: &str, urls: &[String], deliver: Deliver) -> Result<Claimed, Unanswered> {
    #[cfg(target_os = "linux")]
    {
        match linux::claim(id, urls, deliver) {
            Ok(claimed) => Ok(claimed),
            Err(linux::Failed::NoBus(_)) => Ok(Claimed::First(None)),
            Err(linux::Failed::Unanswered(e)) => Err(e),
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (id, urls, deliver);
        Ok(Claimed::First(None))
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn a_desktop_entry_name_is_its_path() {
        assert_eq!(
            super::linux::path_of("org.example.Notes"),
            "/org/example/Notes"
        );
        assert_eq!(
            super::linux::path_of("dev.ljos.router-demo"),
            "/dev/ljos/router_demo"
        );
    }

    #[test]
    fn a_name_another_instance_has_is_handed_over_to() {
        use super::linux::is_ours;
        use zbus::fdo::RequestNameReply;
        assert!(is_ours(Ok(RequestNameReply::PrimaryOwner)).unwrap());
        assert!(!is_ours(Ok(RequestNameReply::Exists)).unwrap());
        assert!(!is_ours(Err(zbus::Error::NameTaken)).unwrap());
        assert!(is_ours(Err(zbus::Error::InvalidReply)).is_err());
    }

    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc;
    use std::time::Duration;

    use super::Claimed;
    use super::linux::{Failed, HAND_OVER_WAIT, claim_on};
    use zbus::blocking::connection;

    /// A bus of the test's own, so that names are claimed and links handed
    /// over as on a desktop without touching the session's.
    struct Bus {
        daemon: Child,
        address: String,
    }

    impl Bus {
        fn start() -> Bus {
            let mut daemon = Command::new("dbus-daemon")
                .args(["--session", "--nofork", "--print-address=1"])
                .arg(format!(
                    "--address=unix:tmpdir={}",
                    std::env::temp_dir().display()
                ))
                .stdout(Stdio::piped())
                .spawn()
                .expect("dbus-daemon runs the bus the hand-over is tested on");
            let mut address = String::new();
            BufReader::new(daemon.stdout.take().expect("piped"))
                .read_line(&mut address)
                .expect("dbus-daemon prints its address");
            Bus {
                daemon,
                address: address.trim().to_owned(),
            }
        }

        fn builder(&self) -> connection::Builder<'static> {
            connection::Builder::address(self.address.as_str()).expect("the daemon's address")
        }
    }

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.daemon.kill();
            let _ = self.daemon.wait();
        }
    }

    const ID: &str = "dev.ljos.InstanceTest";

    fn links() -> (super::Deliver, mpsc::Receiver<String>) {
        let (tx, rx) = mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        (
            Box::new(move |url: String| {
                let _ = tx.lock().expect("one sender").send(url);
            }),
            rx,
        )
    }

    fn nothing() -> super::Deliver {
        Box::new(|url: String| panic!("a process that handed over was given {url}"))
    }

    #[test]
    fn a_second_process_hands_its_links_to_the_first_with_open() {
        let bus = Bus::start();
        let (deliver, got) = links();
        let first = claim_on(bus.builder(), ID, &[], deliver);
        assert!(matches!(first, Ok(Claimed::First(Some(_)))));
        let urls = vec!["demo://users/3".to_owned(), "demo://users/4".to_owned()];
        let second = claim_on(bus.builder(), ID, &urls, nothing());
        assert!(matches!(second, Ok(Claimed::HandedOver)));
        let wait = Duration::from_secs(10);
        assert_eq!(got.recv_timeout(wait).as_deref(), Ok("demo://users/3"));
        assert_eq!(got.recv_timeout(wait).as_deref(), Ok("demo://users/4"));
        // With no links the first is only raised: `Activate`, which gives
        // it nothing to open.
        let third = claim_on(bus.builder(), ID, &[], nothing());
        assert!(matches!(third, Ok(Claimed::HandedOver)));
        // `Activate` was answered before the call returned.
        assert!(got.try_recv().is_err());
        drop(first);
    }

    #[test]
    fn a_name_its_owner_does_not_answer_on_is_not_raced_with_a_second_window() {
        let bus = Bus::start();
        // Owns the name and serves no `org.freedesktop.Application`.
        let mute = bus.builder().name(ID).and_then(connection::Builder::build);
        let mute = mute.expect("the name is free on a bus of the test's own");
        let urls = vec!["demo://users/3".to_owned()];
        // The owner never answers, so only the hand-over's own bound
        // ends the wait, and the error says it was that bound.
        match claim_on(bus.builder(), ID, &urls, nothing()) {
            Err(Failed::Unanswered(e)) => {
                assert_eq!(e.urls, urls);
                assert!(e.to_string().contains("demo://users/3"), "{e}");
                let bound = format!("did not answer within {} s", HAND_OVER_WAIT.as_secs());
                assert!(e.why.contains(&bound), "{e}");
            }
            Ok(Claimed::First(_)) => panic!("a second instance ran while one owns the name"),
            Ok(Claimed::HandedOver) => panic!("nothing served the links, yet they went"),
            Err(Failed::NoBus(e)) => panic!("the test's bus refused: {e}"),
        }
        // Once the owner lets the name go, it is this process's.
        mute.release_name(ID)
            .expect("the name was the mute owner's");
        let (deliver, _got) = links();
        let after = claim_on(bus.builder(), ID, &urls, deliver);
        assert!(matches!(after, Ok(Claimed::First(Some(_)))));
    }
}
