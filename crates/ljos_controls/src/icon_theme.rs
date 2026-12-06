//! The system's icons by name: what a button's `icon.name` shows.
//!
//! Qt asks its platform's icon theme for the name. On macOS (Qt 6.12, the
//! cocoa platform) that theme is SF Symbols: `"sidebar.left"` and
//! `"gearshape"` come back as pictures, an unknown name as nothing; on the
//! offscreen platform every name is nothing. Ljós has no icon theme of
//! its own, so a name shows nothing until a host that can draw its
//! system's icons installs one ([`set_icon_theme`]): `ljos_shell` does on
//! macOS. A picture the theme has wins over `icon.source`, as Qt's does;
//! `icon.source` is the fallback for a name it does not have.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use ljos_engine::Engine;
use ljos_quick::ImageStore;

/// Draws the icon `name` as a PNG, `side` pixels square, in one colour on
/// transparent (the label tints it); `None` for a name it does not have.
pub type DrawIcon = dyn Fn(&str, u32) -> Option<Vec<u8>>;

#[derive(Default)]
struct Theme {
    draw: RefCell<Option<Rc<DrawIcon>>>,
    /// Which theme this is, in the URL of each of its pictures: the store
    /// keeps a URL's bytes and its decoded copies, so a new theme's
    /// pictures need URLs no older theme used.
    generation: Cell<u64>,
    /// URLs already asked for and not had, asked again only under a new
    /// theme.
    missing: RefCell<HashSet<String>>,
}

/// Installs the theme `icon.name` is looked up in, for the labels made
/// from now on and those that show their icon again.
///
/// An older theme's pictures stay in the image store: the labels that
/// show them still name them, and the store decodes from those bytes
/// again after it lets a picture go.
pub fn set_icon_theme(engine: &Engine, draw: impl Fn(&str, u32) -> Option<Vec<u8>> + 'static) {
    let theme = engine.extension::<Theme>();
    *theme.draw.borrow_mut() = Some(Rc::new(draw));
    theme.generation.set(theme.generation.get() + 1);
    theme.missing.borrow_mut().clear();
}

/// The URL of the theme's picture of `name`, `side` pixels square, which
/// the image store then has; `None` without a theme or when it has no
/// such icon.
pub(crate) fn themed(engine: &Engine, name: &str, side: u32) -> Option<String> {
    let theme = engine.extension::<Theme>();
    let draw = theme.draw.borrow().clone()?;
    let url = format!("ljos-icon-theme:{}/{name}?{side}", theme.generation.get());
    let store = ImageStore::of(engine);
    if store.has_resource(&url) {
        return Some(url);
    }
    if theme.missing.borrow().contains(&url) {
        return None;
    }
    match draw(name, side) {
        Some(png) => {
            store.register_resource(url.clone(), png);
            Some(url)
        }
        None => {
            theme.missing.borrow_mut().insert(url);
            None
        }
    }
}
