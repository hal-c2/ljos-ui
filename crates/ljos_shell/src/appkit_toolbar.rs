//! The system's toolbars on macOS: an `NSToolbar` in a window's title
//! bar, made from the [`SystemToolbar`] the controls describe
//! (`ljos_controls::system_toolbar`).
//!
//! Each window has a toolbar and a delegate of its own; the delegate makes
//! the items AppKit asks for from what the controls said last. A change
//! that keeps the items (one enabled, checked or renamed) is made to the
//! items shown, so the user's arrangement and the toolbar's state stay; a
//! change to which items there are makes the toolbar again. A toolbar the
//! controls describe before its window is open is put in the window when
//! the shell hands the window over (`Platform::on_native_window`).
//!
//! A chosen item, in the toolbar, in its overflow menu or in a group, is
//! handed to the Engine thread through the platform's inbox and clicked
//! at the next frame: AppKit calls the target from inside its own event
//! handling, where the shell's loop and the Engine are not to be entered.

use std::cell::RefCell;
use std::collections::HashMap;

use ljos_engine::ObjectId;
use ljos_platform::raw_window_handle::RawWindowHandle;
use ljos_platform::{
    NativeWindow, Platform, Post, SystemToolbar, ToolbarEntry, ToolbarItem, ToolbarService,
    ToolbarStyle,
};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSImage, NSMenuItem, NSToolbar, NSToolbarDelegate, NSToolbarItem, NSToolbarItemGroup,
    NSToolbarItemGroupSelectionMode, NSToolbarItemStyle, NSView, NSWindow, NSWindowToolbarStyle,
};
use objc2_foundation::{NSArray, NSObjectProtocol, NSString};

/// AppKit's identifiers of room that grows and room that does not; their
/// constants are deprecated in the newest SDK, their values are not.
const FLEXIBLE_SPACE: &str = "NSToolbarFlexibleSpaceItem";
const SPACE: &str = "NSToolbarSpaceItem";

/// What one window's delegate answers from.
struct Described {
    post: Post,
    toolbar: RefCell<SystemToolbar>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the class
    // does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "LjosShellToolbarDelegate"]
    #[ivars = Described]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSToolbarDelegate for Delegate {
        #[unsafe(method_id(toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:))]
        fn item_for(
            &self,
            _toolbar: &NSToolbar,
            identifier: &NSString,
            _inserted: bool,
        ) -> Option<Retained<NSToolbarItem>> {
            let described = self.ivars().toolbar.borrow();
            let wanted = identifier.to_string();
            described
                .entries
                .iter()
                .find(|e| identifier_of(e).as_deref() == Some(&wanted))
                .map(|entry| self.make(entry))
        }

        #[unsafe(method_id(toolbarDefaultItemIdentifiers:))]
        fn default_items(&self, _toolbar: &NSToolbar) -> Retained<NSArray<NSString>> {
            identifiers(&self.ivars().toolbar.borrow(), |_| true)
        }

        #[unsafe(method_id(toolbarAllowedItemIdentifiers:))]
        fn allowed_items(&self, _toolbar: &NSToolbar) -> Retained<NSArray<NSString>> {
            identifiers(&self.ivars().toolbar.borrow(), |_| true)
        }

        #[unsafe(method_id(toolbarSelectableItemIdentifiers:))]
        fn selectable_items(&self, _toolbar: &NSToolbar) -> Retained<NSArray<NSString>> {
            let described = self.ivars().toolbar.borrow();
            let preference = described.style == ToolbarStyle::Preference;
            identifiers(&described, |e| {
                preference && matches!(e, ToolbarEntry::Item(i) if i.checkable)
            })
        }
    }

    impl Delegate {
        /// An item, a group's segment or an overflow menu's item: its tag
        /// (a segmented group's, its chosen segment's) is the button's id.
        /// A group of plain buttons is made of items of their own, each
        /// its own sender.
        #[unsafe(method(choose:))]
        fn choose(&self, sender: &AnyObject) {
            let id = if let Some(group) = sender.downcast_ref::<NSToolbarItemGroup>() {
                let at = group.selectedIndex();
                let subitems = group.subitems();
                if at < 0 || at as usize >= subitems.count() {
                    return;
                }
                subitems.objectAtIndex(at as usize).tag()
            } else if let Some(item) = sender.downcast_ref::<NSToolbarItem>() {
                item.tag()
            } else if let Some(item) = sender.downcast_ref::<NSMenuItem>() {
                item.tag()
            } else {
                return;
            };
            let id = id as u64;
            self.ivars().post.send(move |e| {
                ljos_controls::system_toolbar::choose(e, id);
            });
        }
    }
);

impl Delegate {
    fn new(mtm: MainThreadMarker, post: Post, toolbar: SystemToolbar) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(Described {
            post,
            toolbar: RefCell::new(toolbar),
        });
        // SAFETY: NSObject's `init` on a freshly allocated object.
        unsafe { msg_send![super(this), init] }
    }

    fn make(&self, entry: &ToolbarEntry) -> Retained<NSToolbarItem> {
        let mtm = self.mtm();
        let identifier = NSString::from_str(&identifier_of(entry).unwrap_or_default());
        match entry {
            // Plain buttons: a group of items, each with its own action, as
            // the system groups a toolbar's buttons. A momentary segmented
            // group would leave which segment was clicked to the group's
            // selection, which a momentary one does not keep.
            ToolbarEntry::Group(items) if !items.iter().any(|i| i.checkable) => {
                let group = NSToolbarItemGroup::initWithItemIdentifier(
                    NSToolbarItemGroup::alloc(mtm),
                    &identifier,
                );
                let subitems: Vec<Retained<NSToolbarItem>> = items
                    .iter()
                    .map(|item| self.make(&ToolbarEntry::Item(item.clone())))
                    .collect();
                group.setSubitems(&NSArray::from_retained_slice(&subitems));
                group.setAutovalidates(false);
                group.setEnabled(items.iter().any(|i| i.enabled));
                Retained::into_super(group)
            }
            // Checkable buttons: one segmented control that keeps which are
            // checked.
            ToolbarEntry::Group(items) => {
                let titles: Vec<Retained<NSString>> =
                    items.iter().map(|i| NSString::from_str(&i.text)).collect();
                let mode = NSToolbarItemGroupSelectionMode::SelectAny;
                // A segment without an icon of its own keeps its title; the
                // others still show theirs (`update_group`).
                let images: Option<Vec<Retained<NSImage>>> =
                    items.iter().map(|i| symbol(&i.icon, &i.text)).collect();
                let target: &AnyObject = self.as_ref();
                // SAFETY: the target is this delegate, which answers
                // `choose:`, and lives as long as the toolbar it serves.
                let group = unsafe {
                    match images {
                        Some(images) => {
                            NSToolbarItemGroup::groupWithItemIdentifier_images_selectionMode_labels_target_action(
                                &identifier,
                                &NSArray::from_retained_slice(&images),
                                mode,
                                Some(&NSArray::from_retained_slice(&titles)),
                                Some(target),
                                Some(sel!(choose:)),
                                mtm,
                            )
                        }
                        None => {
                            NSToolbarItemGroup::groupWithItemIdentifier_titles_selectionMode_labels_target_action(
                                &identifier,
                                &NSArray::from_retained_slice(&titles),
                                mode,
                                Some(&NSArray::from_retained_slice(&titles)),
                                Some(target),
                                Some(sel!(choose:)),
                                mtm,
                            )
                        }
                    }
                };
                self.update_group(&group, items);
                Retained::into_super(group)
            }
            ToolbarEntry::Item(item) => {
                let made =
                    NSToolbarItem::initWithItemIdentifier(NSToolbarItem::alloc(mtm), &identifier);
                // SAFETY: as for a group.
                unsafe {
                    made.setTarget(Some(self.as_ref()));
                    made.setAction(Some(sel!(choose:)));
                }
                // The controls say when an item can be chosen; AppKit's
                // own check would enable every item the target answers.
                made.setAutovalidates(false);
                made.setBordered(true);
                self.update_item(&made, item);
                made
            }
            // AppKit makes the system's own items itself.
            ToolbarEntry::FlexibleSpace | ToolbarEntry::Space => {
                NSToolbarItem::initWithItemIdentifier(NSToolbarItem::alloc(mtm), &identifier)
            }
        }
    }

    /// Makes `made` show what `item` says.
    fn update_item(&self, made: &NSToolbarItem, item: &ToolbarItem) {
        let text = NSString::from_str(&item.text);
        made.setLabel(&text);
        made.setPaletteLabel(&text);
        made.setToolTip(Some(&text));
        made.setTag(item.id as isize);
        made.setEnabled(item.enabled);
        made.setImage(symbol(&item.icon, &item.text).as_deref());
        // AppKit has the style from macOS 26.
        let styled: bool = unsafe { msg_send![made, respondsToSelector: sel!(setStyle:)] };
        if styled {
            made.setStyle(if item.prominent {
                NSToolbarItemStyle::Prominent
            } else {
                NSToolbarItemStyle::Plain
            });
        }
        let menu = NSMenuItem::new(self.mtm());
        menu.setTitle(&text);
        menu.setTag(item.id as isize);
        menu.setEnabled(item.enabled);
        // SAFETY: as for a group.
        unsafe {
            menu.setTarget(Some(self.as_ref()));
            menu.setAction(Some(sel!(choose:)));
        }
        made.setMenuFormRepresentation(Some(&menu));
    }

    /// Makes a group's segments or items show what its buttons say.
    fn update_group(&self, group: &NSToolbarItemGroup, items: &[ToolbarItem]) {
        let subitems = group.subitems();
        let segmented = items.iter().any(|i| i.checkable);
        for (at, item) in items.iter().enumerate().take(subitems.count()) {
            let sub = subitems.objectAtIndex(at);
            if segmented {
                // A segment's text and icon follow as a plain item's do;
                // whether the group shows images or titles was settled when
                // it was made, and `shape` makes it again when that changes.
                let text = NSString::from_str(&item.text);
                sub.setLabel(&text);
                sub.setPaletteLabel(&text);
                sub.setTitle(&text);
                sub.setToolTip(Some(&text));
                sub.setTag(item.id as isize);
                sub.setEnabled(item.enabled);
                sub.setAutovalidates(false);
                sub.setImage(symbol(&item.icon, &item.text).as_deref());
                group.setSelected_atIndex(item.checked, at as isize);
            } else {
                sub.setAutovalidates(false);
                self.update_item(&sub, item);
            }
        }
        group.setAutovalidates(false);
        group.setEnabled(items.iter().any(|i| i.enabled));
    }
}

/// The system's symbol `name`, described by `text`; `None` for none.
fn symbol(name: &str, text: &str) -> Option<Retained<NSImage>> {
    if name.is_empty() {
        return None;
    }
    NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        Some(&NSString::from_str(text)),
    )
}

/// The identifier AppKit knows `entry` by: the button's id, a group's
/// first, or the system's own for room.
fn identifier_of(entry: &ToolbarEntry) -> Option<String> {
    match entry {
        ToolbarEntry::Item(i) => Some(format!("ljos.{}", i.id)),
        ToolbarEntry::Group(g) => g.first().map(|i| format!("ljos.group.{}", i.id)),
        ToolbarEntry::FlexibleSpace => Some(FLEXIBLE_SPACE.to_owned()),
        ToolbarEntry::Space => Some(SPACE.to_owned()),
    }
}

fn identifiers(
    toolbar: &SystemToolbar,
    keep: impl Fn(&ToolbarEntry) -> bool,
) -> Retained<NSArray<NSString>> {
    let ids: Vec<Retained<NSString>> = toolbar
        .entries
        .iter()
        .filter(|e| keep(e))
        .filter_map(identifier_of)
        .map(|s| NSString::from_str(&s))
        .collect();
    NSArray::from_retained_slice(&ids)
}

/// Which items there are, in order, and which buttons each group holds
/// and how: what a toolbar is made again for. A group is made with its
/// number of segments, so one that gains or loses a button is made anew;
/// a segmented group is made from images when every button has one and
/// from titles otherwise, so one that crosses between the two is too.
fn shape(toolbar: &SystemToolbar) -> Vec<String> {
    toolbar
        .entries
        .iter()
        .filter_map(|e| {
            let id = identifier_of(e)?;
            Some(match e {
                ToolbarEntry::Group(g) => {
                    let members: Vec<String> = g.iter().map(|i| i.id.to_string()).collect();
                    let segmented = g.iter().any(|i| i.checkable);
                    let images = segmented && g.iter().all(|i| symbol(&i.icon, &i.text).is_some());
                    format!("{id}:{segmented}:{images}:{}", members.join(","))
                }
                _ => id,
            })
        })
        .collect()
}

/// One window's toolbar, made or waiting for its window.
struct Shown {
    toolbar: SystemToolbar,
    made: Option<(Retained<NSToolbar>, Retained<Delegate>)>,
}

/// The windows' toolbars, by the window object's key.
struct Windows {
    windows: HashMap<u64, Weak<NSWindow>>,
    shown: HashMap<u64, Shown>,
}

pub(crate) struct AppKitToolbars {
    mtm: MainThreadMarker,
    post: Post,
    state: std::rc::Rc<RefCell<Windows>>,
}

impl AppKitToolbars {
    /// Made on the main thread, before the QML is loaded, so that it hears
    /// of every window. `None` off the main thread.
    pub(crate) fn new(platform: &Platform) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let state = std::rc::Rc::new(RefCell::new(Windows {
            windows: HashMap::new(),
            shown: HashMap::new(),
        }));
        let heard = std::rc::Rc::clone(&state);
        let post = platform.poster();
        let for_hook = post.clone();
        platform.on_native_window(move |_, window: Option<ObjectId>, native| {
            let Some(window) = window else { return };
            let Some(ns) = ns_window(native) else { return };
            let key = ljos_controls::system_toolbar::window_key(window);
            let mut state = heard.borrow_mut();
            // Closed windows' entries go as new ones come.
            state.windows.retain(|_, w| w.load().is_some());
            state.windows.insert(key, Weak::from_retained(&ns));
            // A window opened again in another's place gets its toolbar
            // anew.
            if let Some(shown) = state.shown.get_mut(&key) {
                shown.made = None;
                install(mtm, &for_hook, &ns, shown);
            }
        });
        Some(Self { mtm, post, state })
    }
}

fn ns_window(native: &dyn NativeWindow) -> Option<Retained<NSWindow>> {
    let view = match native.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::AppKit(h)) => h.ns_view,
        _ => return None,
    };
    // SAFETY: winit's handle is to the window's live content view, and
    // the shell runs the Engine on the main thread, AppKit's.
    let view: &NSView = unsafe { view.cast().as_ref() };
    view.window()
}

/// Shows `shown` in `window`: makes the toolbar where there is none or
/// its items changed, else changes the items in place.
fn install(mtm: MainThreadMarker, post: &Post, window: &NSWindow, shown: &mut Shown) {
    let toolbar = &shown.toolbar;
    window.setToolbarStyle(match toolbar.style {
        ToolbarStyle::Automatic => NSWindowToolbarStyle::Automatic,
        ToolbarStyle::Unified => NSWindowToolbarStyle::Unified,
        ToolbarStyle::Preference => NSWindowToolbarStyle::Preference,
    });
    let reuse = shown.made.as_ref().is_some_and(|(made, delegate)| {
        window.toolbar().as_deref() == Some(made)
            && shape(&delegate.ivars().toolbar.borrow()) == shape(toolbar)
    });
    if reuse {
        let (made, delegate) = shown.made.as_ref().expect("reused");
        *delegate.ivars().toolbar.borrow_mut() = toolbar.clone();
        update(made, delegate, toolbar);
    } else {
        let name = if toolbar.autosave.is_empty() {
            format!("ljos.toolbar.{:p}", window)
        } else {
            toolbar.autosave.clone()
        };
        let made = NSToolbar::initWithIdentifier(NSToolbar::alloc(mtm), &NSString::from_str(&name));
        let delegate = Delegate::new(mtm, post.clone(), toolbar.clone());
        made.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        made.setAllowsUserCustomization(toolbar.customizable);
        made.setAutosavesConfiguration(!toolbar.autosave.is_empty());
        window.setToolbar(Some(&made));
        update(&made, &delegate, toolbar);
        shown.made = Some((made, delegate));
    }
}

/// The items shown made to say what `toolbar` says, and the chosen one
/// of a settings window's toolbar chosen.
fn update(made: &NSToolbar, delegate: &Delegate, toolbar: &SystemToolbar) {
    let items = made.items();
    for at in 0..items.count() {
        let shown = items.objectAtIndex(at);
        let id = shown.itemIdentifier().to_string();
        let Some(entry) = toolbar
            .entries
            .iter()
            .find(|e| identifier_of(e).as_deref() == Some(&id))
        else {
            continue;
        };
        match entry {
            ToolbarEntry::Item(item) => delegate.update_item(&shown, item),
            ToolbarEntry::Group(group) => {
                if let Some(g) = shown.downcast_ref::<NSToolbarItemGroup>() {
                    delegate.update_group(g, group);
                }
            }
            ToolbarEntry::FlexibleSpace | ToolbarEntry::Space => {}
        }
    }
    if toolbar.style == ToolbarStyle::Preference {
        let chosen = toolbar.entries.iter().find_map(|e| match e {
            ToolbarEntry::Item(i) if i.checkable && i.checked => identifier_of(e),
            _ => None,
        });
        made.setSelectedItemIdentifier(chosen.map(|c| NSString::from_str(&c)).as_deref());
    }
}

impl ToolbarService for AppKitToolbars {
    fn native(&self) -> bool {
        true
    }

    fn show(&self, window: u64, toolbar: Option<&SystemToolbar>) {
        let mut state = self.state.borrow_mut();
        let ns = state.windows.get(&window).and_then(Weak::load);
        let Some(toolbar) = toolbar else {
            state.shown.remove(&window);
            if let Some(ns) = ns {
                ns.setToolbar(None);
            }
            return;
        };
        let shown = state.shown.entry(window).or_insert_with(|| Shown {
            toolbar: toolbar.clone(),
            made: None,
        });
        shown.toolbar = toolbar.clone();
        if let Some(ns) = ns {
            install(self.mtm, &self.post, &ns, shown);
        }
    }
}
