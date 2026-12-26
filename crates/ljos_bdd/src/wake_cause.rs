//! Why an application's thread woke, read from outside it so that asking
//! costs the application nothing: what each thread sleeps in now (its
//! `wchan`), and what a session bus sent it, read from the bus itself.
//!
//! The bus is watched by a monitor (`BecomeMonitor`,
//! <https://dbus.freedesktop.org/doc/dbus-specification.html#bus-messages-become-monitor>)
//! started before the application connects, so it sees each match rule
//! the application's connections ask for (`AddMatch`, `RemoveMatch`) as
//! well as each message. A message the bus sent the application is one
//! addressed to one of its connections, or a broadcast signal one of their
//! rules matched when it was sent. A reply says which of the
//! application's calls it answers and how long after it was asked, so a
//! wake a late answer caused names the question.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use zbus::blocking::{Connection, MessageIterator, connection};
use zbus::message::{Flags, Message, Type};
use zbus::names::BusName;
use zbus::zvariant::{OwnedValue, Structure, Value};

/// How many messages a watch keeps: a scenario's bus at rest says a
/// handful, and one that says more than this says something else is wrong.
const KEPT: usize = 20_000;

/// How long the bus may take to answer the watch's questions.
const ANSWER: Duration = Duration::from_secs(5);

/// How often [`BusWatch::joined`] looks. The watch keeps the looking too, so
/// it is not done all the time.
const LOOK: Duration = Duration::from_millis(250);

const BUS: &str = "org.freedesktop.DBus";
const BUS_PATH: &str = "/org/freedesktop/DBus";

/// A monitor on a bus while it lives.
pub struct BusWatch {
    address: String,
    seen: Arc<Mutex<Seen>>,
    monitor: Option<Connection>,
    /// Asks the bus who its connections are. Connected with the monitor,
    /// so that asking adds no name the bus would announce to the
    /// application.
    asker: Connection,
}

#[derive(Default)]
struct Seen {
    /// Each message, with when the watch read it.
    messages: Vec<(Instant, Message)>,
    /// Messages past [`KEPT`], not kept.
    dropped: usize,
    /// The monitor's connection ended, and with it the watch.
    ended: bool,
}

impl fmt::Debug for BusWatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BusWatch")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

/// Where a watch had got to: the messages after it are the ones asked for.
#[derive(Clone, Copy, Debug)]
pub struct Mark(usize);

/// One message the bus sent the application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    /// `signal`, `method call`, `method return` or `error`.
    pub kind: &'static str,
    pub interface: String,
    pub member: String,
    pub path: String,
    /// The sender's unique name, with the well-known names it owns.
    pub sender: String,
    /// The connection of the application's it went to.
    pub to: String,
    /// The body's leading text arguments, at most three.
    pub args: Vec<String>,
    /// A reply's error, by name.
    pub error: Option<String>,
    /// For a reply, the application's call it answers (`interface.member`)
    /// and how long after the call it came.
    pub answers: Option<(String, Duration)>,
}

/// A call of the application's on the bus, and when it was answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// `interface.member`.
    pub call: String,
    /// Who it asked.
    pub of: String,
    /// How long the answer took, or `None` while there is none.
    pub answered_after: Option<Duration>,
    /// How long ago it was asked.
    pub ago: Duration,
    /// The answer's error, by name.
    pub error: Option<String>,
}

impl fmt::Display for Asked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} of {}", self.call, self.of)?;
        match (self.answered_after, &self.error) {
            (None, _) => write!(f, " unanswered {} ms on", self.ago.as_millis()),
            (Some(after), None) => write!(f, " answered after {} ms", after.as_millis()),
            (Some(after), Some(error)) => {
                write!(f, " answered with {error} after {} ms", after.as_millis())
            }
        }
    }
}

impl Sent {
    /// `interface.member`.
    pub fn name(&self) -> String {
        format!("{}.{}", self.interface, self.member)
    }
}

impl fmt::Display for Sent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.kind)?;
        if let Some(error) = &self.error {
            write!(f, " {error}")?;
        }
        if !self.member.is_empty() {
            write!(f, " {}.{}", self.interface, self.member)?;
        }
        if !self.args.is_empty() {
            let args: Vec<String> = self.args.iter().map(|a| format!("{a:?}")).collect();
            write!(f, "({})", args.join(", "))?;
        }
        if let Some((call, after)) = &self.answers {
            write!(f, " answering {call} asked {} ms before", after.as_millis())?;
        }
        if !self.path.is_empty() {
            write!(f, " on {}", self.path)?;
        }
        write!(f, " from {} to {}", self.sender, self.to)
    }
}

fn lock(seen: &Mutex<Seen>) -> std::sync::MutexGuard<'_, Seen> {
    seen.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl BusWatch {
    /// Starts watching the bus at `address`.
    ///
    /// # Errors
    /// The bus cannot be reached, or will not let a monitor watch it.
    pub fn start(address: &str) -> Result<Self, String> {
        let asker = connect(address)?;
        let monitor = connect(address)?;
        // Listened to before the bus is asked, so nothing falls between.
        let messages = MessageIterator::from(&monitor);
        let rules: Vec<&str> = Vec::new();
        monitor
            .call_method(
                Some(BUS),
                BUS_PATH,
                Some("org.freedesktop.DBus.Monitoring"),
                "BecomeMonitor",
                &(rules, 0u32),
            )
            .map_err(|e| format!("the bus at {address} would not be monitored: {e}"))?;
        let seen = Arc::new(Mutex::new(Seen::default()));
        let shared = Arc::clone(&seen);
        std::thread::Builder::new()
            .name("bus-watch".to_owned())
            .spawn(move || {
                for message in messages {
                    let mut seen = lock(&shared);
                    match message {
                        Ok(m) if seen.messages.len() < KEPT => {
                            seen.messages.push((Instant::now(), m));
                        }
                        Ok(_) => seen.dropped += 1,
                        Err(_) => break,
                    }
                }
                lock(&shared).ended = true;
            })
            .map_err(|e| format!("cannot start the bus's watch: {e}"))?;
        Ok(BusWatch {
            address: address.to_owned(),
            seen,
            monitor: Some(monitor),
            asker,
        })
    }

    /// Where the watch is now.
    pub fn mark(&self) -> Mark {
        let seen = lock(&self.seen);
        Mark(seen.messages.len() + seen.dropped)
    }

    /// What the bus sent the connections of process `pid` after `since`.
    ///
    /// # Errors
    /// The watch ended or kept too little to say, or the bus does not
    /// answer who its connections are.
    pub fn sent_to(&self, pid: u32, since: Mark) -> Result<Vec<Sent>, String> {
        let walk = self.walk(pid)?;
        Ok(walk.sent.into_iter().skip(since.0).flatten().collect())
    }

    /// Each call the connections of process `pid` made since the watch
    /// began, and when it was answered.
    ///
    /// # Errors
    /// As [`BusWatch::sent_to`].
    pub fn asked_by(&self, pid: u32) -> Result<Vec<Asked>, String> {
        Ok(self.walk(pid)?.asked)
    }

    /// Waits until process `pid` has a connection on the bus, for `within`
    /// at most.
    ///
    /// # Errors
    /// The bus does not say who its connections are, or the process has none
    /// on it by then: how long that was, and which connections the bus has.
    pub fn joined(&self, pid: u32, within: Duration) -> Result<(), String> {
        let began = Instant::now();
        loop {
            let names = self.names()?;
            if names.pids.values().any(|p| *p == pid) {
                return Ok(());
            }
            let waited = began.elapsed();
            if waited >= within {
                return Err(format!(
                    "{} after {} ms",
                    self.none_of(&names),
                    waited.as_millis()
                ));
            }
            std::thread::sleep(LOOK.min(within.saturating_sub(waited)));
        }
    }

    fn names(&self) -> Result<Names, String> {
        Names::read(&self.asker)
            .map_err(|e| format!("the bus at {} does not say its names: {e}", self.address))
    }

    /// That the application is not among the connections of `names`.
    fn none_of(&self, names: &Names) -> String {
        format!(
            "the application has no connection on the bus at {}, which has {names},",
            self.address
        )
    }

    /// Pings each connection process `pid` has on the bus
    /// (`org.freedesktop.DBus.Peer.Ping`), as an assistive technology's
    /// registry pings the applications it knows of to see they are still
    /// there, and waits for each answer. Says how many answered.
    ///
    /// # Errors
    /// The bus does not say who its connections are, the process has
    /// none on it, or one of them did not answer.
    pub fn ping(&self, pid: u32) -> Result<usize, String> {
        let names = self.names()?;
        let app: Vec<&str> = names
            .pids
            .iter()
            .filter(|(_, p)| **p == pid)
            .map(|(n, _)| n.as_str())
            .collect();
        if app.is_empty() {
            return Err(format!("{} to ping", self.none_of(&names)));
        }
        for name in &app {
            self.asker
                .call_method(
                    Some(*name),
                    "/",
                    Some("org.freedesktop.DBus.Peer"),
                    "Ping",
                    &(),
                )
                .map_err(|e| format!("the application's {name} did not answer a ping: {e}"))?;
        }
        Ok(app.len())
    }

    /// Goes through what the watch saw, as the application's connections
    /// saw it: per message, what it sent them, and each of their calls.
    fn walk(&self, pid: u32) -> Result<Walk, String> {
        // Taken before asking the bus anything: the asking is the watch's
        // own traffic, not the application's.
        let (messages, ended) = {
            let seen = lock(&self.seen);
            if seen.dropped > 0 {
                return Err(format!(
                    "the bus said more than the {KEPT} messages its watch keeps"
                ));
            }
            (seen.messages.clone(), seen.ended)
        };
        if ended {
            return Err("the bus's watch was cut off".to_owned());
        }
        let now = Instant::now();
        let names = self.names()?;
        let app: BTreeSet<&str> = names
            .pids
            .iter()
            .filter(|(_, p)| **p == pid)
            .map(|(n, _)| n.as_str())
            .collect();
        let mut rules: HashMap<String, Vec<zbus::OwnedMatchRule>> = HashMap::new();
        // Each call by its connection and serial, at its place in `asked`.
        let mut calls: HashMap<(String, u32), (usize, Instant)> = HashMap::new();
        let mut walk = Walk::default();
        for (at, message) in &messages {
            let header = message.header();
            let sender = header.sender().map(|s| s.to_string()).unwrap_or_default();
            let member = header.member().map(|m| m.to_string()).unwrap_or_default();
            walk.sent.push(None);
            if app.contains(sender.as_str()) && message.message_type() == Type::MethodCall {
                if header.destination().is_some_and(|d| d.as_str() == BUS)
                    && matches!(member.as_str(), "AddMatch" | "RemoveMatch")
                {
                    let Ok(rule) = message.body().deserialize::<String>() else {
                        continue;
                    };
                    let Ok(rule) = zbus::OwnedMatchRule::try_from(rule.as_str()) else {
                        continue;
                    };
                    let held = rules.entry(sender.clone()).or_default();
                    if member == "AddMatch" {
                        held.push(rule);
                    } else if let Some(at) = held.iter().position(|r| *r == rule) {
                        held.remove(at);
                    }
                }
                if !header.primary().flags().contains(Flags::NoReplyExpected) {
                    let serial = header.primary().serial_num().get();
                    calls.insert((sender.clone(), serial), (walk.asked.len(), *at));
                    let interface = header
                        .interface()
                        .map(|i| i.to_string())
                        .unwrap_or_default();
                    walk.asked.push(Asked {
                        call: format!("{interface}.{member}"),
                        of: header
                            .destination()
                            .map(|d| d.to_string())
                            .unwrap_or_default(),
                        answered_after: None,
                        ago: now.saturating_duration_since(*at),
                        error: None,
                    });
                }
                continue;
            }
            let to = match header.destination() {
                Some(d) => names.owner(d.as_str()).filter(|o| app.contains(o)),
                None if message.message_type() == Type::Signal => rules
                    .iter()
                    .find(|(_, held)| held.iter().any(|r| names.matches(r, message)))
                    .map(|(c, _)| c.as_str()),
                None => None,
            };
            let Some(to) = to else { continue };
            let mut sent = names.sent(message, to);
            if let Some(serial) = header.reply_serial()
                && let Some((i, asked_at)) = calls.remove(&(to.to_owned(), serial.get()))
            {
                let after = at.saturating_duration_since(asked_at);
                let asked = &mut walk.asked[i];
                asked.answered_after = Some(after);
                asked.error.clone_from(&sent.error);
                sent.answers = Some((asked.call.clone(), after));
            }
            *walk.sent.last_mut().expect("pushed above") = Some(sent);
        }
        Ok(walk)
    }
}

/// What [`BusWatch::walk`] found.
#[derive(Default)]
struct Walk {
    /// Per message the watch saw, what it sent the application.
    sent: Vec<Option<Sent>>,
    /// The application's calls, in the order made.
    asked: Vec<Asked>,
}

impl Drop for BusWatch {
    fn drop(&mut self) {
        if let Some(monitor) = self.monitor.take() {
            let _ = monitor.close();
        }
        let _ = self.asker.clone().close();
    }
}

/// The address of the accessibility bus (AT-SPI) that the session bus at
/// `session` names (`org.a11y.Bus.GetAddress`), starting it if its
/// launcher is not yet running, as an application's toolkit would.
///
/// # Errors
/// The session bus cannot be reached or knows no accessibility bus.
pub fn a11y_bus_address(session: &str) -> Result<String, String> {
    let bus = connect(session)?;
    let address = bus
        .call_method(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            Some("org.a11y.Bus"),
            "GetAddress",
            &(),
        )
        .and_then(|reply| reply.body().deserialize::<String>())
        .map_err(|e| format!("the session bus at {session} names no accessibility bus: {e}"));
    let _ = bus.close();
    address
}

/// Whether the session bus at `session` says that something reads
/// accessibility trees (`IsEnabled` of `org.a11y.Status`). An application
/// joins the accessibility bus while it does, and no sooner.
///
/// # Errors
/// The session bus cannot be reached or does not say.
pub fn a11y_enabled(session: &str) -> Result<bool, String> {
    let bus = connect(session)?;
    let enabled = bus
        .call_method(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.a11y.Status", "IsEnabled"),
        )
        .and_then(|reply| {
            let value = reply.body().deserialize::<OwnedValue>()?;
            bool::try_from(value).map_err(Into::into)
        })
        .map_err(|e| format!("the session bus at {session} has no org.a11y.Status: {e}"));
    let _ = bus.close();
    enabled
}

fn connect(address: &str) -> Result<Connection, String> {
    connection::Builder::address(address)
        .map(|b| b.method_timeout(ANSWER))
        .and_then(connection::Builder::build)
        .map_err(|e| format!("cannot reach the bus at {address}: {e}"))
}

/// The bus's names as it says them now: who owns each well-known name,
/// and each connection's process.
struct Names {
    owners: BTreeMap<String, String>,
    pids: BTreeMap<String, u32>,
}

/// Each connection with its process and the well-known names it owns, as
/// `:1.4 (pid 12 at-spi2-registryd, org.a11y.atspi.Registry)`.
impl fmt::Display for Names {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.pids.is_empty() {
            return f.write_str("none");
        }
        for (i, (name, pid)) in self.pids.iter().enumerate() {
            let before = if i == 0 { "" } else { ", " };
            write!(f, "{before}{name} (pid {pid}")?;
            if let Ok(comm) = std::fs::read_to_string(format!("/proc/{pid}/comm")) {
                write!(f, " {}", comm.trim_end())?;
            }
            for (owned, _) in self.owners.iter().filter(|(_, owner)| *owner == name) {
                write!(f, ", {owned}")?;
            }
            f.write_str(")")?;
        }
        Ok(())
    }
}

impl Names {
    fn read(bus: &Connection) -> zbus::Result<Self> {
        let ask =
            |member: &str, arg: &str| bus.call_method(Some(BUS), BUS_PATH, Some(BUS), member, &arg);
        let listed: Vec<String> = bus
            .call_method(Some(BUS), BUS_PATH, Some(BUS), "ListNames", &())?
            .body()
            .deserialize()?;
        let mut owners = BTreeMap::new();
        let mut pids = BTreeMap::new();
        for name in listed.iter().filter(|n| *n != BUS) {
            if !name.starts_with(':') {
                // A name that changed hands since it was listed has none.
                if let Ok(owner) = ask("GetNameOwner", name).and_then(|m| m.body().deserialize()) {
                    owners.insert(name.clone(), owner);
                }
                continue;
            }
            if let Ok(pid) =
                ask("GetConnectionUnixProcessID", name).and_then(|m| m.body().deserialize())
            {
                pids.insert(name.clone(), pid);
            }
        }
        Ok(Names { owners, pids })
    }

    /// The unique name `name` is, or is owned by.
    fn owner<'a>(&'a self, name: &'a str) -> Option<&'a str> {
        if name.starts_with(':') {
            Some(name)
        } else {
            self.owners.get(name).map(String::as_str)
        }
    }

    /// As the bus matches: a rule's well-known sender is whoever owns it.
    fn matches(&self, rule: &zbus::MatchRule<'_>, message: &Message) -> bool {
        if let Some(BusName::WellKnown(name)) = rule.sender() {
            let owner = self.owners.get(name.as_str()).map(String::as_str);
            let header = message.header();
            let from = header.sender().map(|s| s.as_str());
            if owner.is_none() || owner != from {
                return false;
            }
        }
        rule.matches(message).unwrap_or(false)
    }

    fn sent(&self, message: &Message, to: &str) -> Sent {
        let header = message.header();
        let sender = header.sender().map(|s| s.to_string()).unwrap_or_default();
        let owned: Vec<&str> = self
            .owners
            .iter()
            .filter(|(_, o)| **o == sender)
            .map(|(n, _)| n.as_str())
            .collect();
        let sender = if owned.is_empty() {
            sender
        } else {
            format!("{sender} ({})", owned.join(", "))
        };
        Sent {
            kind: match message.message_type() {
                Type::Signal => "signal",
                Type::MethodCall => "method call",
                Type::MethodReturn => "method return",
                Type::Error => "error",
            },
            interface: header
                .interface()
                .map(|i| i.to_string())
                .unwrap_or_default(),
            member: header.member().map(|m| m.to_string()).unwrap_or_default(),
            path: header.path().map(|p| p.to_string()).unwrap_or_default(),
            sender,
            to: to.to_owned(),
            args: text_args(message),
            error: header.error_name().map(|e| e.to_string()),
            answers: None,
        }
    }
}

/// The body's leading arguments that are text, at most three.
fn text_args(message: &Message) -> Vec<String> {
    let body = message.body();
    let Ok(fields) = body.deserialize::<Structure<'_>>() else {
        // A body of one argument is no structure.
        return body.deserialize::<String>().into_iter().collect();
    };
    fields
        .fields()
        .iter()
        .map_while(|v| match v {
            Value::Str(s) => Some(s.as_str().to_owned()),
            Value::ObjectPath(p) => Some(p.as_str().to_owned()),
            _ => None,
        })
        .take(3)
        .collect()
}

/// What thread `tid` of process `pid` sleeps in now, in words: the
/// kernel's wait channel, which a process of the same user may read
/// without stopping the thread.
pub fn asleep_in(pid: u32, tid: u32) -> String {
    let wchan =
        std::fs::read_to_string(format!("/proc/{pid}/task/{tid}/wchan")).unwrap_or_default();
    let wchan = wchan.trim();
    let what = if wchan.contains("epoll") {
        "an event loop's poll (sockets, timers or another thread's nudge)"
    } else if wchan.contains("futex") {
        "a futex (a channel, a lock or a condition)"
    } else if wchan.contains("nanosleep") || wchan.contains("hrtimer") {
        "a sleep"
    } else if wchan.contains("poll") || wchan.contains("select") {
        "a poll"
    } else if wchan.is_empty() || wchan == "0" {
        return "running, or nothing the kernel names".to_owned();
    } else {
        "a wait"
    };
    format!("asleep in {what}, `{wchan}`")
}

/// Each thread of process `pid` by its id: its name, and how many times it
/// was woken. The process has to be one this one started: the kernel says
/// whether a thread sleeps only to who may trace it.
///
/// A thread that has ended is left out, however much of it the kernel still
/// keeps ([`slept`]).
///
/// # Errors
/// The process has ended, whether or not its parent has asked how, or the
/// kernel does not say whether one of its threads sleeps.
pub fn thread_wakes(pid: u32) -> std::io::Result<BTreeMap<u32, (String, u64)>> {
    let mut threads = BTreeMap::new();
    for task in std::fs::read_dir(format!("/proc/{pid}/task"))? {
        let task = task?;
        let Some(tid) = task.file_name().to_str().and_then(|t| t.parse().ok()) else {
            continue;
        };
        if let Some(thread) = woken(&task.path())? {
            threads.insert(tid, thread);
        }
    }
    // Said to have no threads, an application that crashed would pass for
    // one that nothing woke.
    if !threads.contains_key(&pid) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("process {pid} has ended: its main thread is gone"),
        ));
    }
    Ok(threads)
}

/// How often a thread is read again when it went to sleep during the
/// reading.
const READINGS: usize = 100;

/// The name of the thread `task` of `/proc`, and how many times it was
/// woken: the times it went to sleep, and once more while it is awake. The
/// kernel counts only the sleeps. A thread that is still finishing its work
/// when a count begins goes to sleep after it with nothing having woken it,
/// and one woken just before the count ends has not gone to sleep again.
/// `None` when the thread has ended.
fn woken(task: &Path) -> std::io::Result<Option<(String, u64)>> {
    woken_by(
        || slept(task),
        // `running` is what it says of a thread that does not sleep. Of one
        // that does it answers once the thread is off its processor and
        // its sleep is counted. `wchan` does not wait for that: under load
        // it says nothing of a thread whose sleep is counted already.
        || std::fs::read_to_string(task.join("syscall")),
    )
    .map_err(|(name, e)| {
        let task = task.display();
        let why = format!("whether thread {name} sleeps is not in {task}/syscall: {e}");
        std::io::Error::new(e.kind(), why)
    })
}

/// [`woken`], from what `slept` and `syscall` read of the thread. An error
/// names the thread.
fn woken_by(
    slept: impl Fn() -> Option<(String, u64)>,
    syscall: impl Fn() -> std::io::Result<String>,
) -> Result<Option<(String, u64)>, (String, std::io::Error)> {
    let Some((mut name, mut sleeps)) = slept() else {
        return Ok(None);
    };
    for _ in 0..READINGS {
        let syscall = syscall();
        let Some(again) = slept() else {
            return Ok(None);
        };
        let awake = match syscall {
            Ok(syscall) => syscall.trim_end() == "running",
            Err(e) => return Err((again.0, e)),
        };
        let settled = again.1 == sleeps;
        (name, sleeps) = again;
        if settled {
            return Ok(Some((name, sleeps + u64::from(awake))));
        }
    }
    // It went to sleep during each reading, so whether it is awake now is
    // not known. Said to be awake while it sleeps, it would have been woken
    // once already, and its next wake would count as none.
    Ok(Some((name, sleeps)))
}

/// The name of the thread `task` of `/proc`, and how many times it went to
/// sleep; `None` when it has ended. The times the scheduler made it give way
/// are left out: it was awake already, and how often that is depends on the
/// machine's load, not on the application (the inspector leaves them out of
/// its wakeups too; `ljos bench` adds them to its count).
///
/// A thread that is ending lets go of its memory before the kernel takes it
/// off the list, and one nobody has waited for stays there. Its `status` has
/// no `VmSize` from then on, and Linux up to 7.0 gives its files to root, so
/// that `syscall` is refused as a live thread's is that we may not trace.
/// The live one's `status` still says its memory.
fn slept(task: &Path) -> Option<(String, u64)> {
    let status = std::fs::read_to_string(task.join("status")).ok()?;
    let field = |key: &str| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(key))
            .map(str::trim)
    };
    field("VmSize:")?;
    let sleeps = field("voluntary_ctxt_switches:")?.parse().ok()?;
    Some((field("Name:").unwrap_or("?").to_owned(), sleeps))
}

/// Each thread that woke between two readings of a process's threads
/// (thread id to name and wakes), other than those `skip` names, said
/// with how often and what it sleeps in now.
pub fn threads_woke(
    pid: u32,
    from: &BTreeMap<u32, (String, u64)>,
    now: &BTreeMap<u32, (String, u64)>,
    skip: impl Fn(u32, &str) -> bool,
) -> Vec<String> {
    now.iter()
        .filter(|(tid, (name, _))| !skip(**tid, name))
        .filter_map(|(tid, (name, n))| {
            let was = from.get(tid).map_or(0, |(_, w)| *w);
            let woke = n.saturating_sub(was);
            (woke > 0).then(|| {
                format!(
                    "{name} (thread {tid}) {woke} times, {}",
                    asleep_in(pid, *tid)
                )
            })
        })
        .collect()
}

/// How many of the lines an application wrote a failure shows.
const LINES_SHOWN: usize = 10;

/// The lines received from the application's errors since the counting
/// began, in words for a check's failure. A line of its log wakes the thread
/// that writes them (`ljos-stderr`), so the line is why, and says what the
/// application was at: a turn that took too long, a warning of the scene's.
/// One written just before the counting may be received only after it.
pub fn said_written(lines: &[impl AsRef<str>]) -> String {
    if lines.is_empty() {
        return "nothing was received from the application's errors since the counting began"
            .to_owned();
    }
    let shown: Vec<String> = lines
        .iter()
        .take(LINES_SHOWN)
        .map(|line| format!("{:?}", line.as_ref()))
        .collect();
    let more = match lines.len() - shown.len() {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    format!(
        "received from the application's errors since the counting began: {}{more}",
        shown.join(", ")
    )
}

/// What the bus sent, in words for a check's failure.
pub fn said_sent(sent: &Result<Vec<Sent>, String>) -> String {
    said_sent_on("bus", sent)
}

/// [`said_sent`] of the bus called `bus` (`session bus`, `accessibility
/// bus`).
pub fn said_sent_on(bus: &str, sent: &Result<Vec<Sent>, String>) -> String {
    match sent {
        Ok(sent) if sent.is_empty() => format!("the {bus} sent the application nothing"),
        Ok(sent) => {
            let each: Vec<String> = sent.iter().map(ToString::to_string).collect();
            format!("the {bus} sent the application: {}", each.join("; "))
        }
        Err(why) => format!("what the {bus} sent the application is not known: {why}"),
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    use super::*;

    #[test]
    fn what_an_application_wrote_is_shown_line_by_line_up_to_a_bound() {
        assert_eq!(
            said_written(&[] as &[&str]),
            "nothing was received from the application's errors since the counting began"
        );
        assert_eq!(
            said_written(&["warn: a slow turn", "warn: another"]),
            r#"received from the application's errors since the counting began: "warn: a slow turn", "warn: another""#
        );
        let lines: Vec<String> = (0..LINES_SHOWN + 2).map(|n| n.to_string()).collect();
        let said = said_written(&lines);
        assert!(said.ends_with(r#", "9" and 2 more"#), "{said}");
    }

    /// Lets other threads run until `seen` is.
    fn until(what: &str, mut seen: impl FnMut() -> bool) {
        let by = Instant::now() + Duration::from_secs(10);
        while !seen() {
            assert!(Instant::now() < by, "{what}");
            std::thread::yield_now();
        }
    }

    /// The thread is held awake while the count begins, as an inspector's
    /// is that has sent its answer and is not done with it.
    #[test]
    fn a_thread_is_woken_when_something_wakes_it_not_when_it_goes_to_sleep() {
        let held = Arc::new(AtomicBool::new(true));
        let (tid, woke) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
        let thread = std::thread::spawn({
            let (held, tid, woke) = (held.clone(), tid.clone(), woke.clone());
            move || {
                let me = std::fs::read_link("/proc/thread-self").unwrap();
                let me = me.file_name().unwrap().to_str().unwrap().parse().unwrap();
                tid.store(me, Ordering::SeqCst);
                while held.load(Ordering::SeqCst) {
                    std::hint::spin_loop();
                }
                while woke.load(Ordering::SeqCst) < 2 {
                    std::thread::park();
                    woke.fetch_add(1, Ordering::SeqCst);
                }
            }
        });
        until("the thread runs", || tid.load(Ordering::SeqCst) != 0);
        let tid = tid.load(Ordering::SeqCst);
        let count = || thread_wakes(std::process::id()).unwrap()[&tid].1;

        let before = count();
        held.store(false, Ordering::SeqCst);
        until("the thread goes to sleep", || {
            let syscall = format!("/proc/self/task/{tid}/syscall");
            std::fs::read_to_string(syscall).unwrap().trim_end() != "running"
        });
        assert_eq!(count() - before, 0, "it only went to sleep");

        thread.thread().unpark();
        until("the thread is woken", || woke.load(Ordering::SeqCst) == 1);
        // Asleep again by now or not yet, it was woken once.
        assert_eq!(count() - before, 1);

        thread.thread().unpark();
        thread.join().unwrap();
    }

    /// It says it runs and is asleep before the reading is over, each time.
    #[test]
    fn a_thread_that_never_rests_is_not_counted_a_wake_ahead() {
        let sleeps = std::cell::Cell::new(0);
        let count = || {
            let slept = || {
                sleeps.set(sleeps.get() + 1);
                Some(("busy".to_owned(), sleeps.get()))
            };
            let woken = woken_by(slept, || Ok("running\n".to_owned()));
            woken.unwrap().unwrap().1
        };
        let before = count();
        assert_eq!(before, sleeps.get(), "a wake it has not had is counted");
        assert!(count() > before);
    }

    #[test]
    fn a_process_that_is_gone_has_no_threads_to_count() {
        let mut child = Command::new("true").spawn().unwrap();
        let pid = child.id();
        child.wait().unwrap();
        assert!(thread_wakes(pid).is_err());
    }

    /// A process nobody has waited for keeps its main thread as a thread
    /// that is ending is for a moment: listed, its memory gone.
    #[test]
    fn a_thread_that_has_ended_and_is_still_listed_is_not_counted() {
        let mut child = Command::new("true").spawn().unwrap();
        let pid = child.id();
        let task = format!("/proc/{pid}/task/{pid}");
        until("the process ends", || {
            let status = std::fs::read_to_string(format!("{task}/status")).unwrap();
            status.contains("State:\tZ")
        });
        let thread = woken(Path::new(&task));
        let process = thread_wakes(pid);
        child.wait().unwrap();

        assert_eq!(thread.unwrap(), None);
        let e = process.unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound);
        assert_eq!(
            e.to_string(),
            format!("process {pid} has ended: its main thread is gone")
        );
    }

    #[test]
    fn a_live_thread_that_may_not_be_read_is_an_error() {
        let refused = || Err(std::io::ErrorKind::PermissionDenied.into());
        // This thread is live, so what it slept is read.
        let (name, e) = woken_by(|| slept(Path::new("/proc/thread-self")), refused).unwrap_err();
        assert!(!name.is_empty());
        assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied);
    }

    /// It ended between the reading of its sleeps and of its `syscall`.
    #[test]
    fn a_thread_that_ends_while_it_is_read_is_not_counted() {
        let readings = std::cell::Cell::new(0);
        let slept = || {
            readings.set(readings.get() + 1);
            (readings.get() == 1).then(|| ("ending".to_owned(), 3))
        };
        let refused = || Err(std::io::ErrorKind::PermissionDenied.into());
        assert_eq!(woken_by(slept, refused).unwrap(), None);
    }

    struct Daemon(std::process::Child, String);

    impl Drop for Daemon {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn daemon(name: &str) -> Option<Daemon> {
        let mut child = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .arg(format!(
                "--address=unix:abstract={name}-{}",
                std::process::id()
            ))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut address = String::new();
        BufReader::new(child.stdout.take()?)
            .read_line(&mut address)
            .ok()?;
        Some(Daemon(child, address.trim().to_owned()))
    }

    fn signal(bus: &Connection, interface: &str, member: &str, args: &(&str, &str)) {
        bus.emit_signal(None::<&str>, "/a", interface, member, args)
            .expect("a signal");
    }

    /// Until the watch has seen `n` more messages than at `from`.
    fn seen(watch: &BusWatch, from: Mark, n: usize) {
        let until = std::time::Instant::now() + ANSWER;
        while watch.mark().0 < from.0 + n {
            assert!(
                std::time::Instant::now() < until,
                "the watch saw too little"
            );
            std::thread::yield_now();
        }
    }

    /// The watch's mark once it has seen all the bus sent before now: the
    /// bus sends a new connection its name after the connection has it, so
    /// the watch may still be reading those when the connection is made.
    /// A signal `bus` says now comes after them.
    fn caught_up(watch: &BusWatch, bus: &Connection) -> Mark {
        signal(bus, "org.example.Sync", "Now", &("", ""));
        let until = std::time::Instant::now() + ANSWER;
        loop {
            let synced = lock(&watch.seen).messages.iter().any(|(_, m)| {
                m.header()
                    .interface()
                    .is_some_and(|i| i.as_str() == "org.example.Sync")
            });
            if synced {
                return watch.mark();
            }
            assert!(
                std::time::Instant::now() < until,
                "the watch never caught up"
            );
            std::thread::yield_now();
        }
    }

    #[test]
    fn what_a_rule_lets_through_is_sent_and_the_rest_is_not() {
        let Some(daemon) = daemon("ljos-bdd-wake-cause") else {
            eprintln!("skipped: no dbus-daemon to start");
            return;
        };
        let watch = BusWatch::start(&daemon.1).expect("a watch");
        // The listener is this process; so is the talker, whose
        // connection asks for no rule.
        let listener = connect(&daemon.1).unwrap();
        let rule = zbus::MatchRule::builder()
            .msg_type(Type::Signal)
            .interface("org.example.A")
            .unwrap()
            .arg(0, "kept")
            .unwrap()
            .build();
        let _held = MessageIterator::for_match_rule(rule, &listener, None).unwrap();
        let talker = connect(&daemon.1).unwrap();
        let mark = caught_up(&watch, &talker);
        signal(&talker, "org.example.A", "Said", &("dropped", "x"));
        signal(&talker, "org.example.B", "Said", &("kept", "x"));
        signal(&talker, "org.example.A", "Said", &("kept", "y"));
        seen(&watch, mark, 3);

        let sent = watch.sent_to(std::process::id(), mark).unwrap();
        // The talker is this process too, and its connection sent them:
        // the listener's rule alone lets one through.
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert_eq!(sent[0].name(), "org.example.A.Said");
        assert_eq!(sent[0].args, ["kept", "y"]);
        assert_eq!(sent[0].to, listener.unique_name().unwrap().as_str());
        assert!(
            sent[0]
                .to_string()
                .starts_with(r#"signal org.example.A.Said("kept", "y") on /a from :"#),
            "{}",
            sent[0]
        );
        // Another process's connections were sent nothing.
        assert_eq!(watch.sent_to(1, mark).unwrap(), []);
    }

    #[test]
    fn a_process_that_joins_the_bus_late_is_waited_for() {
        const JOIN: &str = "LJOS_BDD_TEST_JOINS";
        // The process that joins is this test, run once more: every tool
        // that comes with the daemon leaves again at once, or gives its
        // name back, as dbus-monitor does.
        if let Ok(address) = std::env::var(JOIN) {
            std::thread::sleep(Duration::from_millis(200));
            let _there = connect(&address).unwrap();
            std::thread::sleep(ANSWER);
            return;
        }
        let Some(daemon) = daemon("ljos-bdd-joined") else {
            eprintln!("skipped: no dbus-daemon to start");
            return;
        };
        let watch = BusWatch::start(&daemon.1).expect("a watch");
        let name = "wake_cause::tests::a_process_that_joins_the_bus_late_is_waited_for";
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env(JOIN, &daemon.1)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("this program runs again");
        let joined = watch.joined(child.id(), ANSWER);
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(joined, Ok(()));
    }

    #[test]
    fn a_process_that_does_not_join_the_bus_is_told_from_those_that_did() {
        let Some(daemon) = daemon("ljos-bdd-not-joined") else {
            eprintln!("skipped: no dbus-daemon to start");
            return;
        };
        let watch = BusWatch::start(&daemon.1).expect("a watch");
        let here = connect(&daemon.1).unwrap();
        here.request_name("org.example.Here").unwrap();
        let why = watch.joined(1, Duration::from_millis(10)).unwrap_err();
        let me = std::process::id();
        let comm = std::fs::read_to_string("/proc/self/comm").unwrap();
        let there = format!(
            "{} (pid {me} {}, org.example.Here)",
            here.unique_name().unwrap(),
            comm.trim_end()
        );
        assert!(why.contains(&there), "{why}");
        assert!(why.ends_with(" ms"), "{why}");
        let why = watch.ping(1).unwrap_err();
        assert!(why.contains(&there), "{why}");
    }

    #[test]
    fn a_late_answer_names_the_call_it_answers() {
        const LATE: Duration = Duration::from_millis(200);
        let Some(daemon) = daemon("ljos-bdd-late-answer") else {
            eprintln!("skipped: no dbus-daemon to start");
            return;
        };
        let watch = BusWatch::start(&daemon.1).expect("a watch");
        let service = connect(&daemon.1).unwrap();
        service.request_name("org.example.Slow").unwrap();
        let calls = MessageIterator::from(&service);
        let asker = connect(&daemon.1).unwrap();
        // Past the answer to the asker's Hello, which the watch may not
        // have read yet.
        let mark = caught_up(&watch, &asker);
        let call = Message::method_call("/a", "Ask")
            .and_then(|b| b.destination("org.example.Slow"))
            .and_then(|b| b.interface("org.example.Slow"))
            .and_then(|b| b.build(&()))
            .unwrap();
        // The watch stamps a message when it reads it, which may be after
        // the service has it: held for a while here, it reads the call
        // late, as a watch the scheduler left waiting would.
        let held = lock(&watch.seen);
        asker.send(&call).unwrap();
        let asked = calls
            .filter_map(Result::ok)
            .find(|m| m.header().member().is_some_and(|m| m.as_str() == "Ask"))
            .expect("the call");
        std::thread::sleep(Duration::from_millis(50));
        drop(held);
        // So the answer is held back for `LATE` from the watch's stamp, not
        // the service's, and the gap the watch measures is at least that.
        let until = std::time::Instant::now() + ANSWER;
        while !lock(&watch.seen).messages.iter().any(|(_, m)| {
            m.message_type() == Type::MethodCall
                && m.header().member().is_some_and(|m| m.as_str() == "Ask")
        }) {
            assert!(std::time::Instant::now() < until, "the watch saw no call");
            std::thread::yield_now();
        }
        std::thread::sleep(LATE);
        let answer = Message::error(&asked.header(), "org.example.Error.Late")
            .and_then(|b| b.build(&()))
            .unwrap();
        service.send(&answer).unwrap();
        let until = std::time::Instant::now() + ANSWER;
        while !lock(&watch.seen)
            .messages
            .iter()
            .any(|(_, m)| m.message_type() == Type::Error)
        {
            assert!(std::time::Instant::now() < until, "the watch saw no answer");
            std::thread::yield_now();
        }

        let sent = watch.sent_to(std::process::id(), mark).unwrap();
        let late: Vec<String> = sent
            .iter()
            .filter(|s| s.answers.is_some())
            .map(ToString::to_string)
            .collect();
        assert_eq!(late.len(), 1, "{sent:?}");
        assert!(
            late[0]
                .starts_with("error org.example.Error.Late answering org.example.Slow.Ask asked "),
            "{}",
            late[0]
        );
        let asked = watch.asked_by(std::process::id()).unwrap();
        let ask = asked
            .iter()
            .find(|a| a.call == "org.example.Slow.Ask")
            .expect("the call is listed");
        assert!(
            ask.answered_after.is_some_and(|after| after >= LATE),
            "answered after {:?}, held back {LATE:?}: {ask}",
            ask.answered_after
        );
        assert_eq!(ask.error.as_deref(), Some("org.example.Error.Late"));
    }
}
