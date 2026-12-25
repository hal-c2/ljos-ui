//! A Rust application asks to quit as QML does with `Qt.quit()`.

use std::cell::Cell;
use std::rc::Rc;

#[test]
fn request_quit_is_seen_by_the_host_and_wakes_it() {
    let engine = ljos::engine();
    let woken = Rc::new(Cell::new(0));
    let w = Rc::clone(&woken);
    engine.set_timer_wake(move || w.set(w.get() + 1));
    assert!(!engine.quit_requested());

    engine.request_quit();

    assert!(engine.quit_requested());
    assert!(woken.get() > 0, "the host was not woken");
}

#[test]
fn qt_quit_and_request_quit_are_the_same_request() {
    let engine = ljos::engine();
    engine.eval_js("Qt.quit()").unwrap();
    assert!(engine.quit_requested());
}

#[test]
fn the_host_reads_the_code_of_the_last_request() {
    let engine = ljos::engine();
    assert_eq!(engine.exit_code(), 0);
    engine.request_exit(4);
    assert!(engine.quit_requested());
    assert_eq!(engine.exit_code(), 4);
    engine.eval_js("Qt.exit(-2)").unwrap();
    assert_eq!(engine.exit_code(), -2);
    engine.request_quit();
    assert_eq!(engine.exit_code(), 0);
}
