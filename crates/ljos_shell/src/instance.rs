//! One instance per application where the desktop expects it
//! ([`crate::ShellConfig::single_instance`], ARCHITECTURE.md §10.4).
//!
//! - Linux and the BSDs: the first instance owns the session-bus name of
//!   its desktop entry and serves `org.freedesktop.Application` there, as
//!   the desktop-entry specification's D-Bus activation describes. A link
//!   the desktop opens with it (the `.desktop` file's
//!   `x-scheme-handler/<scheme>`) starts a second process, which finds
//!   the name taken, calls `Open` with its links on the first and exits.
//!   The first hands each link into its loop, where the router that takes
//!   it navigates.
//! - Elsewhere the system already keeps one instance (macOS, Android,
//!   iOS) or there is no hand-off yet (Windows): every process runs.

/// What claiming the application's name came to.
pub(crate) enum Claimed {
    /// This process is the application's instance. What it holds is
    /// served while it is kept.
    First(#[allow(dead_code)] Option<Served>),
    /// Another instance took the links; this one has nothing to do.
    HandedOver,
}

/// The served name and object; dropping it gives them up.
#[cfg(target_os = "linux")]
pub(crate) type Served = zbus::blocking::Connection;
#[cfg(not(target_os = "linux"))]
pub(crate) type Served = ();

/// What is told about a link that came in.
pub(crate) type Deliver = Box<dyn Fn(String) + Send + Sync>;

#[cfg(target_os = "linux")]
mod linux {
    use std::collections::HashMap;

    use zbus::blocking::{Connection, connection};
    use zbus::fdo::RequestNameFlags;
    use zbus::fdo::RequestNameReply;
    use zbus::zvariant::{OwnedValue, Value};

    use super::{Claimed, Deliver};

    const INTERFACE: &str = "org.freedesktop.Application";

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

    pub(crate) fn claim(id: &str, urls: &[String], deliver: Deliver) -> zbus::Result<Claimed> {
        let path = path_of(id);
        // The object is served before the name is asked for, so that an
        // `Open` that comes the moment the name is ours is answered.
        let bus = connection::Builder::session()?
            .serve_at(path.as_str(), Application { deliver })?
            .build()?;
        if is_ours(bus.request_name_with_flags(id, RequestNameFlags::DoNotQueue.into()))? {
            Ok(Claimed::First(Some(bus)))
        } else {
            hand_over(&bus, id, &path, urls)?;
            Ok(Claimed::HandedOver)
        }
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
pub(crate) fn claim(id: &str, urls: &[String], deliver: Deliver) -> Claimed {
    #[cfg(target_os = "linux")]
    {
        match linux::claim(id, urls, deliver) {
            Ok(claimed) => claimed,
            Err(_) => Claimed::First(None),
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (id, urls, deliver);
        Claimed::First(None)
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
}
