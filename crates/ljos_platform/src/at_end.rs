//! What a part of the toolkit has left to do once the application has
//! closed its windows: the web engine shuts down, or its threads keep the
//! process from ending. The part says so as it registers, so whoever runs
//! the application names no part (docs/research/15-runtime-modules.md, D6).

use std::cell::RefCell;

thread_local! {
    static WORK: RefCell<Vec<fn()>> = const { RefCell::new(Vec::new()) };
}

/// Has [`end`] do `work` when the application on this thread has ended.
/// Said again, for another engine on the thread, it is still done once.
pub fn at_end(work: fn()) {
    WORK.with_borrow_mut(|all| {
        if !all.iter().any(|other| std::ptr::fn_addr_eq(*other, work)) {
            all.push(work);
        }
    });
}

/// Does what was asked for with [`at_end`] on this thread, the last asked
/// first. For what runs an application, on the thread that ran it, when
/// its engine is gone.
pub fn end() {
    while let Some(work) = WORK.with_borrow_mut(Vec::pop) {
        work();
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::{at_end, end};

    thread_local! {
        static DONE: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }

    fn first() {
        DONE.with_borrow_mut(|done| done.push("first"));
    }

    fn second() {
        DONE.with_borrow_mut(|done| done.push("second"));
    }

    #[test]
    fn what_was_asked_for_is_done_once_the_last_first() {
        at_end(first);
        at_end(second);
        at_end(first);
        end();
        DONE.with_borrow(|done| assert_eq!(done[..], ["second", "first"]));
        end();
        DONE.with_borrow(|done| assert_eq!(done.len(), 2));
    }
}
