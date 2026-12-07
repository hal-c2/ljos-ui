//! What a window shows in place of its root: a root the application asks
//! for ([`replace_root`]), and a window a root stands for
//! ([`RootSwaps::present`]), as a `ShellLoader` stands for a shell that is
//! a `Window`.

use crate::common;

use common::*;
use ljos_engine::{Engine, LjosType, MetaRef, ObjectId};
use ljos_quick::roots::{RootError, RootSwaps, adopt, fit, replace_root};
use ljos_quick::{Item, Rectangle};

/// A root with no parent, as an application makes one.
fn root(e: &Engine) -> ObjectId {
    make::<Rectangle>(e, None)
}

/// What a loader makes of a shell that is a window of its own: the
/// loader owns it, and it is in no item's tree.
fn window_of(e: &Engine, holder: ObjectId) -> ObjectId {
    let w = e.create_native(Rectangle::default(), Some(holder)).unwrap();
    e.complete(w).unwrap();
    w
}

/// A host of one window, which makes what was asked before each frame.
struct Host {
    root: ObjectId,
}

impl Host {
    fn open(e: &Engine, root: ObjectId) -> Self {
        RootSwaps::of(e).shows(e, None, root);
        Host { root }
    }

    fn frame(&mut self, e: &Engine) {
        self.frame_showing(e, true);
    }

    /// `can`: whether the window can show what it is given.
    fn frame_showing(&mut self, e: &Engine, can: bool) {
        let (root, _) = RootSwaps::of(e).swap_in(e, self.root, &mut |_, _| can);
        self.root = root;
    }
}

/// A loader at the root of the window, whose shell is a window shown in
/// its place: `(host, loader, shell)`.
fn loader_showing_its_shell(e: &Engine) -> (Host, ObjectId, ObjectId) {
    let loader = root(e);
    let shell = window_of(e, loader);
    // A loader makes its shell before a host shows it.
    assert!(!RootSwaps::of(e).present(e, loader, Some(shell)));
    let mut host = Host::open(e, loader);
    host.frame(e);
    assert_eq!(host.root, shell);
    (host, loader, shell)
}

#[test]
fn a_root_in_place_of_a_loader_that_stands_for_the_window_takes_the_window() {
    // The application names the loader, its root, or the window it sees.
    for name_the_window in [false, true] {
        let e = engine();
        let (mut host, loader, shell) = loader_showing_its_shell(&e);
        let new = root(&e);
        let old = if name_the_window { shell } else { loader };
        replace_root(&e, old, new).unwrap();
        host.frame(&e);
        assert_eq!(host.root, new);
        assert!(e.is_going(loader), "the loader goes");
        assert!(e.is_going(shell), "and its shell with it");
        assert!(!e.is_going(new));
        assert!(!RootSwaps::of(&e).is_pending());
        // The new root is the one shown: it is replaced in turn.
        let next = root(&e);
        replace_root(&e, new, next).unwrap();
        host.frame(&e);
        assert_eq!(host.root, next);
    }
}

#[test]
fn a_root_asked_for_before_the_window_shows_the_loaders_shell_takes_the_window() {
    let e = engine();
    let loader = root(&e);
    let shell = window_of(&e, loader);
    RootSwaps::of(&e).present(&e, loader, Some(shell));
    let mut host = Host::open(&e, loader);
    assert!(RootSwaps::of(&e).is_pending_for(loader));

    let new = root(&e);
    replace_root(&e, loader, new).unwrap();
    host.frame(&e);
    assert_eq!(host.root, new);
    assert!(e.is_going(loader) && e.is_going(shell));
    assert!(!e.is_going(new));
    assert!(!RootSwaps::of(&e).is_pending());
}

#[test]
fn a_window_that_cannot_show_the_loader_keeps_the_shell_until_the_next_one() {
    let e = engine();
    let (mut host, loader, shell) = loader_showing_its_shell(&e);
    let swaps = RootSwaps::of(&e);
    // The loader lets go of its shell; the window cannot show the loader.
    assert!(swaps.present(&e, loader, None));
    host.frame_showing(&e, false);
    assert_eq!(host.root, shell, "a window shows something");
    assert!(!swaps.is_pending(), "and asks for nothing every frame");

    // The loader's next shell takes the window, and the old one goes.
    let next = window_of(&e, loader);
    assert!(!swaps.present(&e, loader, Some(next)));
    host.frame(&e);
    assert_eq!(host.root, next);
    assert!(e.is_going(shell));
    assert!(!e.is_going(next));
}

#[test]
fn a_root_shown_by_the_host_drops_what_was_asked_for_in_its_place() {
    let e = engine();
    let old = root(&e);
    let mut host = Host::open(&e, old);
    let asked = root(&e);
    replace_root(&e, old, asked).unwrap();
    // A reload in the same pass shows a root of its own there first.
    let reloaded = root(&e);
    RootSwaps::of(&e).shows(&e, Some(old), reloaded);
    host.root = reloaded;

    assert!(!RootSwaps::of(&e).is_pending(), "nothing waits");
    assert!(
        e.is_going(asked),
        "what was asked for is not shown, and goes"
    );
    assert_eq!(
        replace_root(&e, asked, root(&e)),
        Err(RootError::NotShown(asked))
    );
    let next = root(&e);
    replace_root(&e, reloaded, next).unwrap();
    host.frame(&e);
    assert_eq!(host.root, next);
}

#[test]
fn a_loader_is_no_replacement_for_the_shell_it_stands_for() {
    // `let_go`: the loader let go of its shell, and its window could not
    // show the loader, so the shell stays shown as the loader's.
    for let_go in [false, true] {
        let e = engine();
        let (mut host, loader, shell) = loader_showing_its_shell(&e);
        let swaps = RootSwaps::of(&e);
        if let_go {
            assert!(swaps.present(&e, loader, None));
            host.frame_showing(&e, false);
        }
        assert_eq!(host.root, shell);
        assert_eq!(swaps.holder_of(shell), Some(loader));

        assert_eq!(
            replace_root(&e, shell, loader),
            Err(RootError::Shown(loader)),
            "let go: {let_go}"
        );
        assert!(!swaps.is_pending(), "nothing is asked of the host");
        // Whether the window could show something or not, nothing goes.
        for can in [true, false] {
            host.frame_showing(&e, can);
            assert_eq!(host.root, shell);
            assert!(!e.is_going(loader) && !e.is_going(shell));
        }

        // Another root still takes the window, the loader and shell going.
        let new = root(&e);
        replace_root(&e, shell, new).unwrap();
        host.frame(&e);
        assert_eq!(host.root, new);
        assert!(e.is_going(loader) && e.is_going(shell));
    }
}

#[test]
fn a_shell_that_stays_shown_is_the_loaders_until_what_replaces_it_is_shown() {
    let e = engine();
    let (mut host, loader, shell) = loader_showing_its_shell(&e);
    let swaps = RootSwaps::of(&e);
    assert!(swaps.present(&e, loader, None));
    host.frame_showing(&e, false);
    assert_eq!(host.root, shell);
    // What looks into the application finds the loader behind the shell.
    assert_eq!(swaps.holder_of(shell), Some(loader));

    // The loader's next shell goes before the window shows it.
    let gone = window_of(&e, loader);
    assert!(!swaps.present(&e, loader, Some(gone)));
    e.destroy(gone);
    host.frame(&e);
    assert_eq!(host.root, shell, "the shell shown stays");
    assert!(!e.is_going(shell));
    assert_eq!(swaps.holder_of(shell), Some(loader));

    // The one after takes the window.
    let next = window_of(&e, loader);
    assert!(!swaps.present(&e, loader, Some(next)));
    host.frame(&e);
    assert_eq!(host.root, next);
    assert!(e.is_going(shell));
    assert_eq!(swaps.holder_of(next), Some(loader));
}

#[test]
fn a_root_asked_back_before_the_frame_stays_in_its_window() {
    // Back at once, or after one more in between.
    for between in [false, true] {
        let e = engine();
        let first = root(&e);
        let mut host = Host::open(&e, first);
        let asked = root(&e);
        replace_root(&e, first, asked).unwrap();
        let last = if between {
            let next = root(&e);
            replace_root(&e, asked, next).unwrap();
            next
        } else {
            asked
        };
        replace_root(&e, last, first).unwrap();
        assert!(!RootSwaps::of(&e).is_pending(), "nothing is to change");
        assert!(e.is_going(asked) && e.is_going(last));

        for can in [true, false] {
            host.frame_showing(&e, can);
            assert_eq!(host.root, first, "between: {between}");
            assert!(!e.is_going(first), "between: {between}");
        }
        // The window's root is the one replaced next.
        let next = root(&e);
        replace_root(&e, first, next).unwrap();
        host.frame(&e);
        assert_eq!(host.root, next);
        assert!(e.is_going(first));
    }
}

#[test]
fn a_loader_asked_for_and_replaced_before_the_frame_goes_with_its_shell() {
    // Whether the window can show the last one asked for or not.
    for can in [true, false] {
        let e = engine();
        let first = root(&e);
        let mut host = Host::open(&e, first);
        let loader = root(&e);
        let shell = window_of(&e, loader);
        RootSwaps::of(&e).present(&e, loader, Some(shell));
        replace_root(&e, first, loader).unwrap();
        let last = root(&e);
        replace_root(&e, loader, last).unwrap();
        // The loader never got the window: it goes now, its shell with it.
        assert!(e.is_going(loader) && e.is_going(shell), "can: {can}");

        host.frame_showing(&e, can);
        let (shown, gone) = if can { (last, first) } else { (first, last) };
        assert_eq!(host.root, shown, "can: {can}");
        assert!(!e.is_going(shown) && e.is_going(gone), "can: {can}");
        assert!(!RootSwaps::of(&e).is_pending());
    }
}

#[test]
fn a_shell_whose_next_one_goes_before_the_frame_is_the_loaders_again() {
    // The loader lets go of its shell first, as a ShellLoader does, or
    // stands for the next one at once.
    for let_go_first in [true, false] {
        let e = engine();
        let (mut host, loader, shell) = loader_showing_its_shell(&e);
        let swaps = RootSwaps::of(&e);
        if let_go_first {
            assert!(swaps.present(&e, loader, None));
        }
        let gone = window_of(&e, loader);
        swaps.present(&e, loader, Some(gone));
        e.destroy(gone);
        host.frame(&e);
        assert_eq!(host.root, shell, "the shell shown stays");
        assert!(!e.is_going(shell));
        assert_eq!(
            swaps.holder_of(shell),
            Some(loader),
            "let go first: {let_go_first}"
        );

        // The loader's next shell takes the window, and the old one goes.
        let next = window_of(&e, loader);
        swaps.present(&e, loader, Some(next));
        host.frame(&e);
        assert_eq!(host.root, next, "let go first: {let_go_first}");
        assert!(e.is_going(shell));
        assert_eq!(swaps.holder_of(next), Some(loader));
    }
}

#[test]
fn a_loader_asked_back_before_the_frame_stands_for_its_window_still() {
    for can in [true, false] {
        let e = engine();
        let (mut host, loader, shell) = loader_showing_its_shell(&e);
        let swaps = RootSwaps::of(&e);
        let asked = root(&e);
        replace_root(&e, loader, asked).unwrap();
        replace_root(&e, asked, loader).unwrap();
        assert!(!swaps.is_pending(), "nothing is to change");
        assert!(e.is_going(asked));

        host.frame_showing(&e, can);
        assert_eq!(host.root, shell, "can: {can}");
        assert!(!e.is_going(loader) && !e.is_going(shell), "can: {can}");
        assert_eq!(swaps.holder_of(shell), Some(loader));

        // The loader is what is replaced next, its shell with it.
        let next = root(&e);
        replace_root(&e, loader, next).unwrap();
        host.frame(&e);
        assert_eq!(host.root, next, "can: {can}");
        assert!(e.is_going(loader) && e.is_going(shell), "can: {can}");
    }
}

#[test]
fn a_loader_that_let_go_of_its_shell_keeps_it_until_what_replaces_it_shows() {
    for can in [true, false] {
        let e = engine();
        let (mut host, loader, shell) = loader_showing_its_shell(&e);
        let swaps = RootSwaps::of(&e);
        // Its shell is shown, and would go with it.
        assert_eq!(
            replace_root(&e, loader, shell),
            Err(RootError::Shown(shell))
        );
        assert!(swaps.present(&e, loader, None));
        assert_eq!(
            replace_root(&e, loader, shell),
            Err(RootError::Owned(shell))
        );
        let asked = root(&e);
        replace_root(&e, loader, asked).unwrap();
        assert!(!e.is_going(loader) && !e.is_going(shell), "can: {can}");

        host.frame_showing(&e, can);
        if can {
            assert_eq!(host.root, asked);
            assert!(e.is_going(loader) && e.is_going(shell));
            continue;
        }
        assert_eq!(host.root, shell);
        assert!(!e.is_going(loader) && !e.is_going(shell) && e.is_going(asked));
        assert_eq!(swaps.holder_of(shell), Some(loader));
        // The loader's next shell takes the window.
        let next = window_of(&e, loader);
        swaps.present(&e, loader, Some(next));
        host.frame(&e);
        assert_eq!(host.root, next);
        assert!(e.is_going(shell));
    }
}

/// An engine whose `Rectangle` is a window type, as a `Window` is where
/// the controls are registered: what [`window`] makes.
fn engine_with_windows() -> Engine {
    let e = engine();
    ljos_quick::register_window_type(&e, MetaRef::Static(Rectangle::static_meta()));
    e
}

/// A window with no parent, declaring the width and height given.
fn window(e: &Engine, width: Option<f64>, height: Option<f64>) -> ObjectId {
    let w = make::<Rectangle>(e, None);
    for (size, v) in [(Item::WIDTH, width), (Item::HEIGHT, height)] {
        if let Some(v) = v {
            e.set(w, size, v).unwrap();
        }
    }
    w
}

/// The root a host shows in a window of 300 by 240.
fn shown_at_300_by_240(e: &Engine) -> (Host, ObjectId) {
    let old = make::<Item>(e, None);
    e.set(old, Item::WIDTH, 300.0).unwrap();
    e.set(old, Item::HEIGHT, 240.0).unwrap();
    (Host::open(e, old), old)
}

fn size(e: &Engine, obj: ObjectId) -> (f64, f64) {
    (num(e, obj, "width"), num(e, obj, "height"))
}

#[test]
fn a_window_put_in_place_of_a_root_is_shown_at_the_size_it_declares() {
    // Each size it declares none of is the window's.
    for (width, height, shown) in [
        (Some(200.0), Some(100.0), (200.0, 100.0)),
        (Some(200.0), None, (200.0, 240.0)),
        (None, Some(100.0), (300.0, 100.0)),
        (None, None, (300.0, 240.0)),
    ] {
        let e = engine_with_windows();
        let (mut host, old) = shown_at_300_by_240(&e);
        let new = window(&e, width, height);
        replace_root(&e, old, new).unwrap();
        host.frame(&e);
        assert_eq!(host.root, new);
        assert_eq!(size(&e, new), shown, "declaring {width:?} by {height:?}");
    }
}

#[test]
fn an_item_put_in_place_of_a_root_fills_the_window() {
    let e = engine_with_windows();
    let (mut host, old) = shown_at_300_by_240(&e);
    let new = make::<Item>(&e, None);
    e.set(new, Item::WIDTH, 20.0).unwrap();
    e.set(new, Item::HEIGHT, 10.0).unwrap();
    replace_root(&e, old, new).unwrap();
    host.frame(&e);
    assert_eq!(host.root, new);
    assert_eq!(size(&e, new), (300.0, 240.0));
}

#[test]
fn a_window_a_loader_stands_for_next_is_shown_at_the_size_it_declares() {
    let e = engine_with_windows();
    let loader = make::<Item>(&e, None);
    let first = window(&e, Some(300.0), Some(240.0));
    RootSwaps::of(&e).present(&e, loader, Some(first));
    let mut host = Host::open(&e, loader);
    host.frame(&e);
    assert_eq!(host.root, first);
    assert_eq!(size(&e, first), (300.0, 240.0), "the first at its own size");
    // The loader's next shell, as its source changed or the first failed.
    let next = e.create_native(Rectangle::default(), Some(loader)).unwrap();
    e.set(next, Item::WIDTH, 200.0).unwrap();
    e.set(next, Item::HEIGHT, 100.0).unwrap();
    e.complete(next).unwrap();
    RootSwaps::of(&e).present(&e, loader, Some(next));
    host.frame(&e);
    assert_eq!(host.root, next);
    assert_eq!(size(&e, next), (200.0, 100.0));
}

#[test]
fn a_window_a_reload_made_again_keeps_the_size_the_window_has() {
    let e = engine_with_windows();
    let loader = make::<Item>(&e, None);
    let shell = window(&e, Some(300.0), Some(240.0));
    RootSwaps::of(&e).present(&e, loader, Some(shell));
    let mut host = Host::open(&e, loader);
    host.frame(&e);
    // The person made the window larger.
    e.set(shell, Item::WIDTH, 500.0).unwrap();
    e.set(shell, Item::HEIGHT, 400.0).unwrap();
    // A reload makes the loader and its shell again, as declared.
    let again = make::<Item>(&e, None);
    let shell_again = e.create_native(Rectangle::default(), Some(again)).unwrap();
    e.set(shell_again, Item::WIDTH, 300.0).unwrap();
    e.set(shell_again, Item::HEIGHT, 240.0).unwrap();
    e.complete(shell_again).unwrap();
    RootSwaps::of(&e).present(&e, again, Some(shell_again));
    // What the host of a reload does: the new root at the old one's size.
    adopt(&e, shell, again);
    RootSwaps::of(&e).shows(&e, Some(shell), again);
    host.root = again;
    host.frame(&e);
    assert_eq!(host.root, shell_again);
    assert_eq!(size(&e, shell_again), (500.0, 400.0));
}

#[test]
fn a_root_fitted_to_one_that_is_gone_keeps_its_own_size() {
    let e = engine_with_windows();
    let (_host, old) = shown_at_300_by_240(&e);
    let window = window(&e, Some(200.0), None);
    let item = make::<Item>(&e, None);
    e.set(item, Item::WIDTH, 50.0).unwrap();
    e.set(item, Item::HEIGHT, 60.0).unwrap();
    let own = (size(&e, window), size(&e, item));
    assert!(e.destroy_now(old));
    // A root that is gone has no size to give either of them.
    fit(&e, old, window);
    fit(&e, old, item);
    assert_eq!((size(&e, window), size(&e, item)), own);
    assert_eq!(own.1, (50.0, 60.0));
}

#[test]
fn a_window_whose_implicit_size_follows_its_other_side_is_shown_at_the_window_size() {
    // Its implicit width is twice its height, or its implicit height twice
    // its width: giving it one side changes the implicit size of the
    // other, which it still follows.
    for (name, follows, of) in [
        ("implicitWidth", Item::IMPLICIT_WIDTH, Item::HEIGHT),
        ("implicitHeight", Item::IMPLICIT_HEIGHT, Item::WIDTH),
    ] {
        let e = engine_with_windows();
        let (_host, old) = shown_at_300_by_240(&e);
        let new = window(&e, None, None);
        e.bind(new, follows.index, move |e| {
            (e.get(new, of).unwrap_or(0.0) * 2.0).into()
        })
        .unwrap();
        fit(&e, old, new);
        assert_eq!(
            size(&e, new),
            (300.0, 240.0),
            "{name} follows the other side"
        );
        // Each side is still the one the window gave, so the next fit
        // takes the size the window has then.
        e.set(old, Item::WIDTH, 500.0).unwrap();
        e.set(old, Item::HEIGHT, 400.0).unwrap();
        fit(&e, old, new);
        assert_eq!(
            size(&e, new),
            (500.0, 400.0),
            "{name} follows the other side"
        );
    }
}

#[test]
fn a_window_fitted_again_takes_the_size_the_window_has_then() {
    let e = engine_with_windows();
    let (_host, old) = shown_at_300_by_240(&e);
    let new = window(&e, Some(200.0), None);
    fit(&e, old, new);
    assert_eq!(size(&e, new), (200.0, 240.0));
    // The window could not show it, and offers it again at another size:
    // the height it was given is not one it declares.
    e.set(old, Item::WIDTH, 500.0).unwrap();
    e.set(old, Item::HEIGHT, 400.0).unwrap();
    fit(&e, old, new);
    assert_eq!(size(&e, new), (200.0, 400.0));
}

#[test]
fn a_window_in_place_of_one_a_reload_made_again_is_shown_at_the_size_it_declares() {
    let e = engine_with_windows();
    let loader = make::<Item>(&e, None);
    let shell = window(&e, Some(300.0), Some(240.0));
    RootSwaps::of(&e).present(&e, loader, Some(shell));
    let mut host = Host::open(&e, loader);
    host.frame(&e);
    e.set(shell, Item::WIDTH, 500.0).unwrap();
    e.set(shell, Item::HEIGHT, 400.0).unwrap();
    // A reload makes the loader and its shell again ...
    let again = make::<Item>(&e, None);
    let shell_again = e.create_native(Rectangle::default(), Some(again)).unwrap();
    e.complete(shell_again).unwrap();
    RootSwaps::of(&e).present(&e, again, Some(shell_again));
    adopt(&e, shell, again);
    RootSwaps::of(&e).shows(&e, Some(shell), again);
    host.root = again;
    // ... and the loader changes to another shell before the frame.
    let other = e.create_native(Rectangle::default(), Some(again)).unwrap();
    e.set(other, Item::WIDTH, 200.0).unwrap();
    e.set(other, Item::HEIGHT, 100.0).unwrap();
    e.complete(other).unwrap();
    RootSwaps::of(&e).present(&e, again, Some(other));
    host.frame(&e);
    assert_eq!(host.root, other);
    assert_eq!(size(&e, other), (200.0, 100.0));
}

#[test]
fn a_window_a_reload_shows_from_another_file_is_shown_at_the_size_it_declares() {
    // A reload makes the loader again, and it stands for a window from
    // the file it stood for before, or from another: the user's shell
    // mended or removed, the application's in its place.
    for (file, shown) in [("Shell", (500.0, 400.0)), ("Other", (200.0, 100.0))] {
        let e = engine_with_windows();
        compile(
            &e,
            &[
                (
                    "Shell",
                    "import QtQuick\nRectangle { width: 300; height: 240 }",
                ),
                (
                    "Other",
                    "import QtQuick\nRectangle { width: 200; height: 100 }",
                ),
            ],
        );
        // Owned by the loader, as a loader owns the shell it makes.
        let made = |key: &str, holder| e.create_from_url(key, Some(holder), Vec::new()).unwrap();
        let loader = make::<Item>(&e, None);
        let shell = made("Shell", loader);
        RootSwaps::of(&e).present(&e, loader, Some(shell));
        let mut host = Host::open(&e, loader);
        host.frame(&e);
        // The person made the window larger.
        e.set(shell, Item::WIDTH, 500.0).unwrap();
        e.set(shell, Item::HEIGHT, 400.0).unwrap();
        let again = make::<Item>(&e, None);
        let window = made(file, again);
        RootSwaps::of(&e).present(&e, again, Some(window));
        adopt(&e, shell, again);
        RootSwaps::of(&e).shows(&e, Some(shell), again);
        host.root = again;
        host.frame(&e);
        assert_eq!(host.root, window);
        assert_eq!(size(&e, window), shown, "a window from {file}");
    }
}
