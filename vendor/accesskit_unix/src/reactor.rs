// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

//! The adapter's own reactor: its thread waits on its sockets and timers
//! itself, so that what the accessibility bus says wakes that thread and
//! no other.
//!
//! zbus's own sockets wait on async-io's reactor, which the whole process
//! shares: the `async-io` thread, or whichever thread sits in
//! `async_io::block_on` at the time, wakes for every message any of their
//! connections gets, and hands it on to the thread that waits for it. A
//! screen reader's registry pings each application it knows of now and
//! then, so an application nobody touched woke on threads that have
//! nothing to do with accessibility. The adapter gives zbus sockets of
//! its own instead ([`Builder::socket`]), watched by a poller only the
//! adapter's thread waits on, and times its waits on the same poller.

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    fmt,
    future::{Future, poll_fn},
    io::{self, Read},
    net::Shutdown,
    os::{
        fd::{BorrowedFd, OwnedFd},
        unix::net::UnixStream,
    },
    pin::{Pin, pin},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, Weak,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    task::{Context, Poll, Wake, Waker},
    thread::{self, ThreadId},
    time::{Duration, Instant},
};

use polling::{Event, Events, Poller};
use rustix::net::{SendFlags, send};
use zbus::{
    Address,
    address::transport::{Transport, UnixSocket},
    connection::{
        Builder,
        socket::{ReadHalf, Socket, Split, WriteHalf},
    },
};

thread_local! {
    /// The reactor of the [`block_on`] this thread runs in, if any.
    static CURRENT: RefCell<Option<Arc<Reactor>>> = const { RefCell::new(None) };
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Reactor {
    poller: Poller,
    /// The thread that waits on the poller. A waker woken on it needs no
    /// nudge: the thread looks before it waits.
    thread: ThreadId,
    next_key: AtomicUsize,
    sources: Mutex<HashMap<usize, Weak<Source>>>,
    /// Each timer by when it is due, and a key that tells apart timers
    /// due at the same instant.
    timers: Mutex<BTreeMap<(Instant, usize), Waker>>,
}

impl Reactor {
    fn current() -> Option<Arc<Reactor>> {
        CURRENT.with(|current| current.borrow().clone())
    }

    fn key(&self) -> usize {
        self.next_key.fetch_add(1, Ordering::Relaxed)
    }

    /// Makes the waiting thread look again, unless it is this one.
    fn nudge(&self) {
        if thread::current().id() != self.thread {
            let _ = self.poller.notify();
        }
    }

    /// Waits until a socket is ready, a timer is due or a waker was woken
    /// on another thread, and wakes whoever waits for what happened.
    fn turn(&self, events: &mut Events) {
        let due = lock(&self.timers).keys().next().map(|(at, _)| *at);
        events.clear();
        let waited = match due {
            Some(at) => self.poller.wait_deadline(events, at),
            None => self.poller.wait(events, None),
        };
        if waited.is_ok() {
            for event in events.iter() {
                let source = lock(&self.sources).get(&event.key).and_then(Weak::upgrade);
                if let Some(source) = source {
                    source.ready(event);
                }
            }
        }
        let now = Instant::now();
        let due = {
            let mut timers = lock(&self.timers);
            let later = timers.split_off(&(now, usize::MAX));
            std::mem::replace(&mut *timers, later)
        };
        for waker in due.into_values() {
            waker.wake();
        }
    }
}

/// Wakes [`block_on`]'s thread to poll its future again.
struct Signal {
    woken: AtomicBool,
    reactor: Weak<Reactor>,
}

impl Wake for Signal {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        // Already woken: whoever woke it first nudged the thread, or is
        // the thread, which polls before it waits again.
        if self.woken.swap(true, Ordering::AcqRel) {
            return;
        }
        if let Some(reactor) = self.reactor.upgrade() {
            reactor.nudge();
        }
    }
}

/// Runs `future` to its end on this thread, which sleeps on the adapter's
/// own poller in between, so that the sockets [`builder`] opens and the
/// timers [`sleep`] sets while it runs wake this thread alone.
pub(crate) fn block_on<F: Future>(future: F) -> F::Output {
    let Ok(poller) = Poller::new() else {
        return futures_lite::future::block_on(future);
    };
    let reactor = Arc::new(Reactor {
        poller,
        thread: thread::current().id(),
        next_key: AtomicUsize::new(0),
        sources: Mutex::new(HashMap::new()),
        timers: Mutex::new(BTreeMap::new()),
    });
    struct Restore(Option<Arc<Reactor>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let previous = self.0.take();
            CURRENT.with(|current| *current.borrow_mut() = previous);
        }
    }
    let _restore = Restore(CURRENT.with(|current| current.replace(Some(Arc::clone(&reactor)))));
    let signal = Arc::new(Signal {
        woken: AtomicBool::new(true),
        reactor: Arc::downgrade(&reactor),
    });
    let waker = Waker::from(Arc::clone(&signal));
    let mut cx = Context::from_waker(&waker);
    let mut future = pin!(future);
    let mut events = Events::new();
    loop {
        if signal.woken.swap(false, Ordering::AcqRel) {
            if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
                return output;
            }
        } else {
            reactor.turn(&mut events);
        }
    }
}

/// Waits for `duration` on the reactor of the [`block_on`] it runs in, or
/// on async-io's when it runs in none.
pub(crate) async fn sleep(duration: Duration) {
    match Reactor::current() {
        Some(reactor) => {
            Sleep {
                reactor,
                at: Instant::now() + duration,
                key: None,
            }
            .await
        }
        None => {
            async_io::Timer::after(duration).await;
        }
    }
}

struct Sleep {
    reactor: Arc<Reactor>,
    at: Instant,
    /// The timer's key while one is set.
    key: Option<usize>,
}

impl Future for Sleep {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let this = self.get_mut();
        let mut timers = lock(&this.reactor.timers);
        if let Some(key) = this.key.take() {
            timers.remove(&(this.at, key));
        }
        if Instant::now() >= this.at {
            return Poll::Ready(());
        }
        let key = this.reactor.key();
        timers.insert((this.at, key), cx.waker().clone());
        this.key = Some(key);
        drop(timers);
        // The waiting thread worked out how long to wait without this one.
        this.reactor.nudge();
        Poll::Pending
    }
}

impl Drop for Sleep {
    fn drop(&mut self) {
        if let Some(key) = self.key.take() {
            lock(&self.reactor.timers).remove(&(self.at, key));
        }
    }
}

/// A builder for a connection to the bus at `address`, over a socket the
/// adapter's thread waits on itself when the address is one it can open
/// (a unix socket's path or abstract name), else zbus's own.
pub(crate) fn builder<'a>(address: Address) -> zbus::Result<Builder<'a>> {
    match open(&address) {
        Some(Ok(stream)) => Ok(Builder::socket(stream)),
        _ => Builder::address(address),
    }
}

fn open(address: &Address) -> Option<io::Result<Stream>> {
    let Transport::Unix(unix) = address.transport() else {
        return None;
    };
    let stream = match unix.path() {
        UnixSocket::File(path) => UnixStream::connect(path),
        #[cfg(target_os = "linux")]
        UnixSocket::Abstract(name) => {
            use std::os::{linux::net::SocketAddrExt, unix::ffi::OsStrExt, unix::net::SocketAddr};
            SocketAddr::from_abstract_name(name.as_bytes())
                .and_then(|address| UnixStream::connect_addr(&address))
        }
        _ => return None,
    };
    Some(stream.and_then(Stream::new))
}

/// A unix socket to a bus, watched by the reactor it was opened in.
pub(crate) struct Stream(Arc<Source>);

impl Stream {
    fn new(stream: UnixStream) -> io::Result<Self> {
        let reactor = Reactor::current()
            .ok_or_else(|| io::Error::other("opened outside the adapter's reactor"))?;
        stream.set_nonblocking(true)?;
        let key = reactor.key();
        // SAFETY: the source takes the socket out of the poller before it
        // closes it, when it is dropped.
        unsafe { reactor.poller.add(&stream, Event::none(key))? };
        let source = Arc::new(Source {
            stream,
            key,
            reactor,
            wakers: Mutex::new(Wakers::default()),
        });
        lock(&source.reactor.sources).insert(key, Arc::downgrade(&source));
        Ok(Stream(source))
    }
}

impl fmt::Debug for Stream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Stream").field(&self.0.stream).finish()
    }
}

impl Socket for Stream {
    type ReadHalf = Stream;
    type WriteHalf = Stream;

    fn split(self) -> Split<Stream, Stream> {
        let write = Stream(Arc::clone(&self.0));
        Split::new(self, write)
    }
}

#[async_trait::async_trait]
impl ReadHalf for Stream {
    async fn recvmsg(&mut self, buf: &mut [u8]) -> io::Result<(usize, Vec<OwnedFd>)> {
        // No descriptors come: the socket does not offer to pass them
        // (`can_pass_unix_fd`), so the bus sends none.
        let read = poll_fn(|cx| self.0.poll_io(cx, Way::Read, |mut stream| stream.read(buf))).await?;
        Ok((read, Vec::new()))
    }
}

#[async_trait::async_trait]
impl WriteHalf for Stream {
    async fn sendmsg(&mut self, buffer: &[u8], fds: &[BorrowedFd<'_>]) -> io::Result<usize> {
        if !fds.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "the accessibility adapter's sockets pass no file descriptors",
            ));
        }
        // NOSIGNAL: a bus that went away is an error to the caller, not a
        // SIGPIPE to an application that never asked to ignore it.
        poll_fn(|cx| {
            self.0.poll_io(cx, Way::Write, |stream| {
                send(stream, buffer, SendFlags::NOSIGNAL).map_err(io::Error::from)
            })
        })
        .await
    }

    async fn close(&mut self) -> io::Result<()> {
        // Both halves share the socket, so this ends both, as zbus's own
        // halves do.
        self.0.stream.shutdown(Shutdown::Both)
    }
}

#[derive(Clone, Copy)]
enum Way {
    Read,
    Write,
}

#[derive(Default)]
struct Wakers {
    reader: Option<Waker>,
    writer: Option<Waker>,
}

struct Source {
    stream: UnixStream,
    key: usize,
    reactor: Arc<Reactor>,
    wakers: Mutex<Wakers>,
}

impl Source {
    /// Asks the poller for what the wakers wait on. The poller looks at
    /// the socket as it is asked, so a readiness that came between a
    /// failed try and the asking is reported all the same.
    fn arm(&self, wakers: &Wakers) -> io::Result<()> {
        let interest = Event::new(self.key, wakers.reader.is_some(), wakers.writer.is_some());
        self.reactor.poller.modify(&self.stream, interest)
    }

    fn ready(&self, event: Event) {
        let (reader, writer) = {
            let mut wakers = lock(&self.wakers);
            let reader = if event.readable { wakers.reader.take() } else { None };
            let writer = if event.writable { wakers.writer.take() } else { None };
            // The poller stops watching a socket once it has reported it;
            // whoever still waits is watched for again.
            if wakers.reader.is_some() || wakers.writer.is_some() {
                let _ = self.arm(&wakers);
            }
            (reader, writer)
        };
        for waker in [reader, writer].into_iter().flatten() {
            waker.wake();
        }
    }

    fn poll_io<T>(
        &self,
        cx: &mut Context<'_>,
        way: Way,
        mut op: impl FnMut(&UnixStream) -> io::Result<T>,
    ) -> Poll<io::Result<T>> {
        loop {
            match op(&self.stream) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    let mut wakers = lock(&self.wakers);
                    let slot = match way {
                        Way::Read => &mut wakers.reader,
                        Way::Write => &mut wakers.writer,
                    };
                    match slot {
                        Some(waker) => waker.clone_from(cx.waker()),
                        None => *slot = Some(cx.waker().clone()),
                    }
                    return match self.arm(&wakers) {
                        Ok(()) => Poll::Pending,
                        Err(error) => Poll::Ready(Err(error)),
                    };
                }
                result => return Poll::Ready(result),
            }
        }
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        let _ = self.reactor.poller.delete(&self.stream);
        lock(&self.reactor.sources).remove(&self.key);
    }
}

#[cfg(test)]
mod tests {
    use super::{Stream, block_on, sleep};
    use std::{
        io::Write,
        os::unix::net::UnixStream,
        thread,
        time::{Duration, Instant},
    };
    use zbus::connection::socket::{ReadHalf, WriteHalf};

    #[test]
    fn a_read_waits_for_what_another_thread_writes() {
        let (ours, mut theirs) = UnixStream::pair().unwrap();
        let writer = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            theirs.write_all(b"ping").unwrap();
            theirs
        });
        let mut buf = [0; 16];
        let (read, fds) = block_on(async {
            let mut stream = Stream::new(ours).unwrap();
            stream.recvmsg(&mut buf).await.unwrap()
        });
        assert_eq!(&buf[..read], b"ping");
        assert!(fds.is_empty());
        drop(writer.join().unwrap());
    }

    #[test]
    fn what_is_sent_arrives_and_close_ends_it() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        block_on(async {
            let mut stream = Stream::new(ours).unwrap();
            assert_eq!(stream.sendmsg(b"pong", &[]).await.unwrap(), 4);
            stream.close().await.unwrap();
        });
        let mut got = Vec::new();
        std::io::Read::read_to_end(&mut &theirs, &mut got).unwrap();
        assert_eq!(got, b"pong");
    }

    #[test]
    fn a_sleep_ends_when_it_is_due() {
        let start = Instant::now();
        block_on(sleep(Duration::from_millis(30)));
        assert!(start.elapsed() >= Duration::from_millis(30));
    }

    #[test]
    fn a_waker_woken_on_another_thread_wakes_the_reactor() {
        let (sent, got) = async_channel::bounded(1);
        let sender = thread::spawn(move || {
            thread::sleep(Duration::from_millis(30));
            sent.send_blocking(7).unwrap();
        });
        assert_eq!(block_on(got.recv()).unwrap(), 7);
        sender.join().unwrap();
    }

    #[test]
    fn a_stream_opens_only_inside_the_reactor() {
        let (ours, _theirs) = UnixStream::pair().unwrap();
        assert!(Stream::new(ours).is_err());
    }
}
