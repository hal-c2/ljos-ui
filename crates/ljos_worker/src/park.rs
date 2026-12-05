//! Waiting on a future from inside a script's call.
//!
//! A reply is sent from the script's own `sendMessage`, a synchronous call
//! inside QuickJS, which cannot yield to the worker's async runtime, and
//! the runtime cannot be entered again from inside it. When the UI inbox is
//! full the call waits right there, parking the thread until the inbox has
//! room or the worker is stopped. Nothing is polled: the thread sleeps
//! until a waker unparks it.

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}

/// Runs `fut` to completion on this thread, asleep between polls.
pub(crate) fn block_on<F: Future>(fut: F) -> F::Output {
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut fut = pin!(fut);
    loop {
        if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
            return out;
        }
        // A wake that came before this park leaves its token, so the park
        // returns at once; a spurious return only polls again.
        thread::park();
    }
}
