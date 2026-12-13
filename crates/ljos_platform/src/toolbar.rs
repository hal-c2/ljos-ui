//! A toolbar the system shows in a window's title bar, as macOS's is: its
//! items laid out, grouped and spaced by the system, with what it offers
//! beside them (overflow, customization, hiding the toolbar, the small
//! size).
//!
//! The controls describe a window's toolbar ([`SystemToolbar`]) and hand
//! it to the installed [`ToolbarService`]; the service shows it in that
//! window and, when the user chooses an item, the host gives the item's
//! [`ToolbarItem::id`] back to the controls. Where the system has no
//! toolbar of its own (the default, [`RecordedToolbars`] unless told
//! otherwise) the toolbar is drawn in its window.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;

/// What shows the system's toolbars, or a stand-in. Called on the Engine
/// thread; `show` must not wait for the desktop.
pub trait ToolbarService {
    /// Whether the system has toolbars of its own. A toolbar is drawn in
    /// its window where it has not.
    fn native(&self) -> bool;
    /// Shows `toolbar` in the window `window` (the window object's key),
    /// in place of the one shown there before; `None` takes it away.
    fn show(&self, window: u64, toolbar: Option<&SystemToolbar>);
}

/// One window's toolbar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SystemToolbar {
    pub style: ToolbarStyle,
    /// Whether the user may change the items and their order; the system
    /// keeps what they made under [`SystemToolbar::autosave`].
    pub customizable: bool,
    /// The name the system keeps the user's arrangement under; empty keeps
    /// nothing.
    pub autosave: String,
    pub entries: Vec<ToolbarEntry>,
}

/// How the system lays the toolbar out with the title.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolbarStyle {
    /// As the system lays out a window of its kind.
    #[default]
    Automatic,
    /// The toolbar and the title in one bar.
    Unified,
    /// A settings window's: the items are its panes, labelled, the chosen
    /// one shown chosen.
    Preference,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ToolbarEntry {
    Item(ToolbarItem),
    /// Items the system keeps together, as one control.
    Group(Vec<ToolbarItem>),
    /// Room that grows to push what follows to the far end.
    FlexibleSpace,
    /// Room of a fixed width.
    Space,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolbarItem {
    /// What the host gives back when the item is chosen.
    pub id: u64,
    /// Without the `&` of a mnemonic. The system shows it under the icon,
    /// in the overflow menu and when customizing.
    pub text: String,
    /// The icon's name, as the platform names its symbols (SF Symbols on
    /// macOS); empty shows the text.
    pub icon: String,
    pub enabled: bool,
    pub checkable: bool,
    pub checked: bool,
    /// Shown as the toolbar's main action (in the accent colour).
    pub prominent: bool,
}

impl SystemToolbar {
    /// The item `id` in the toolbar, in a group or not.
    pub fn item(&self, id: u64) -> Option<&ToolbarItem> {
        self.items().find(|i| i.id == id)
    }

    /// The item whose text is `text`.
    pub fn item_named(&self, text: &str) -> Option<&ToolbarItem> {
        self.items().find(|i| i.text == text)
    }

    /// Every item, those of groups in their place.
    pub fn items(&self) -> impl Iterator<Item = &ToolbarItem> {
        self.entries.iter().flat_map(|e| match e {
            ToolbarEntry::Item(i) => std::slice::from_ref(i),
            ToolbarEntry::Group(g) => g.as_slice(),
            ToolbarEntry::FlexibleSpace | ToolbarEntry::Space => &[],
        })
    }
}

/// One line an entry: `Open`, `[Bold | Italic]` for a group, `<->` for
/// room that grows and `< >` for room that does not; an item that cannot
/// be chosen ends in ` (disabled)`, a checked one starts with `✓ `, a
/// prominent one ends in ` !`, an icon follows in braces.
impl fmt::Display for SystemToolbar {
    /// One line an entry; a first line in brackets says how the bar is
    /// laid out and kept, when that is not the system's default.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut how = Vec::new();
        match self.style {
            ToolbarStyle::Automatic => {}
            ToolbarStyle::Unified => how.push("unified".to_owned()),
            ToolbarStyle::Preference => how.push("preference".to_owned()),
        }
        if self.customizable {
            how.push("customizable".to_owned());
        }
        if !self.autosave.is_empty() {
            how.push(format!("kept as \"{}\"", self.autosave));
        }
        if !how.is_empty() {
            writeln!(f, "({})", how.join(", "))?;
        }
        for entry in &self.entries {
            match entry {
                ToolbarEntry::Item(i) => writeln!(f, "{i}")?,
                ToolbarEntry::Group(g) => {
                    let items: Vec<String> = g.iter().map(ToString::to_string).collect();
                    writeln!(f, "[{}]", items.join(" | "))?;
                }
                ToolbarEntry::FlexibleSpace => writeln!(f, "<->")?,
                ToolbarEntry::Space => writeln!(f, "< >")?,
            }
        }
        Ok(())
    }
}

impl fmt::Display for ToolbarItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.checked {
            f.write_str("✓ ")?;
        }
        f.write_str(&self.text)?;
        if !self.icon.is_empty() {
            write!(f, " {{{}}}", self.icon)?;
        }
        if self.prominent {
            f.write_str(" !")?;
        }
        if !self.enabled {
            f.write_str(" (disabled)")?;
        }
        Ok(())
    }
}

/// Shows nothing and keeps the last toolbar each window was given. Says
/// the system has toolbars of its own only when made with
/// [`RecordedToolbars::native`]. Its clones share one record.
#[derive(Clone, Debug, Default)]
pub struct RecordedToolbars {
    native: bool,
    shown: Rc<RefCell<BTreeMap<u64, SystemToolbar>>>,
    shows: Rc<Cell<usize>>,
}

impl RecordedToolbars {
    /// A stand-in for a system with toolbars of its own.
    pub fn native() -> Self {
        Self {
            native: true,
            ..Self::default()
        }
    }

    /// The toolbar shown in `window` last; `None` if none is.
    pub fn shown(&self, window: u64) -> Option<SystemToolbar> {
        self.shown.borrow().get(&window).cloned()
    }

    /// Every window's toolbar, by window.
    pub fn all(&self) -> Vec<(u64, SystemToolbar)> {
        self.shown
            .borrow()
            .iter()
            .map(|(w, t)| (*w, t.clone()))
            .collect()
    }

    /// How many times a toolbar was shown or taken away.
    pub fn shows(&self) -> usize {
        self.shows.get()
    }
}

impl ToolbarService for RecordedToolbars {
    fn native(&self) -> bool {
        self.native
    }

    fn show(&self, window: u64, toolbar: Option<&SystemToolbar>) {
        let mut shown = self.shown.borrow_mut();
        match toolbar {
            Some(t) => shown.insert(window, t.clone()),
            None => shown.remove(&window),
        };
        self.shows.set(self.shows.get() + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u64, text: &str) -> ToolbarItem {
        ToolbarItem {
            id,
            text: text.to_owned(),
            icon: String::new(),
            enabled: true,
            checkable: false,
            checked: false,
            prominent: false,
        }
    }

    #[test]
    fn a_toolbar_is_written_one_line_an_entry() {
        let toolbar = SystemToolbar {
            entries: vec![
                ToolbarEntry::Item(ToolbarItem {
                    icon: "folder".into(),
                    ..item(1, "Open")
                }),
                ToolbarEntry::Group(vec![
                    ToolbarItem {
                        checkable: true,
                        checked: true,
                        ..item(2, "Bold")
                    },
                    item(3, "Italic"),
                ]),
                ToolbarEntry::FlexibleSpace,
                ToolbarEntry::Space,
                ToolbarEntry::Item(ToolbarItem {
                    prominent: true,
                    enabled: false,
                    ..item(4, "Send")
                }),
            ],
            ..SystemToolbar::default()
        };
        assert_eq!(
            toolbar.to_string(),
            "Open {folder}\n[✓ Bold | Italic]\n<->\n< >\nSend ! (disabled)\n"
        );
        assert_eq!(toolbar.item(3).map(|i| i.text.as_str()), Some("Italic"));
        assert_eq!(toolbar.item_named("Send").map(|i| i.id), Some(4));
    }

    #[test]
    fn a_recorded_toolbar_is_kept_per_window_until_taken_away() {
        let rec = RecordedToolbars::native();
        let toolbar = SystemToolbar {
            entries: vec![ToolbarEntry::Item(item(1, "Open"))],
            ..SystemToolbar::default()
        };
        rec.show(7, Some(&toolbar));
        assert_eq!(rec.shown(7), Some(toolbar));
        assert_eq!(rec.shown(8), None);
        rec.show(7, None);
        assert_eq!(rec.shown(7), None);
        assert_eq!(rec.shows(), 2);
    }
}
