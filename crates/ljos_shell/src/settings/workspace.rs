//! What macOS says, read from AppKit and followed (`crate::settings`):
//! [`AppKit`] is the [`Source`] `apple::read` reads, and each of three
//! notifications calls `apple::heard` with it.
//!
//! - `NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification`, on the
//!   workspace's centre: reduce motion, increase contrast, reduce
//!   transparency, differentiate without colour.
//! - `NSSystemColorsDidChangeNotification`, on the default centre: the
//!   accent colour (`controlAccentColor` says to watch it).
//! - Key-value observing of `NSGlassTintAmount` and
//!   `NSTableViewDefaultSizeMode` on the standard user defaults: the Liquid
//!   Glass slider and the sidebar icon size.
//!
//! Sources: Apple's NSWorkspace, NSColor, NSAppearance, NSUserDefaults and
//! NSKeyValueObserving references, NSTableView's `RowSizeStyle` (developer.apple.com/documentation), and
//! the Foundation release notes for macOS 10.12; NSProcessInfo's
//! `operatingSystemVersion`; docs/research/liquid-glass.md §7.

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::NonNull;

use block2::{RcBlock, StackBlock};
use ljos_platform::Post;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSColor, NSColorSpace,
    NSSystemColorsDidChangeNotification, NSWorkspace,
    NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
};
use objc2_foundation::{
    NSKeyValueObservingOptions, NSNotification, NSNotificationCenter, NSNotificationName,
    NSObjectNSKeyValueObserverRegistration, NSObjectProtocol, NSOperationQueue, NSProcessInfo,
    NSString, NSUserDefaults,
};

use super::apple::{self, Display, Source};

/// The global defaults key the Liquid Glass slider writes.
const GLASS_TINT_KEY: &str = "NSGlassTintAmount";

/// The global defaults key the sidebar icon size of Appearance settings
/// writes.
const SIDEBAR_SIZE_KEY: &str = "NSTableViewDefaultSizeMode";

/// The defaults keys followed by key-value observing.
const OBSERVED_KEYS: [&str; 2] = [GLASS_TINT_KEY, SIDEBAR_SIZE_KEY];

/// The system, as AppKit and Foundation say it.
pub(crate) struct AppKit;

impl Source for AppKit {
    fn display(&self) -> Display {
        let workspace = NSWorkspace::sharedWorkspace();
        Display {
            reduce_motion: workspace.accessibilityDisplayShouldReduceMotion(),
            increase_contrast: workspace.accessibilityDisplayShouldIncreaseContrast(),
            reduce_transparency: workspace.accessibilityDisplayShouldReduceTransparency(),
            differentiate_without_color: workspace
                .accessibilityDisplayShouldDifferentiateWithoutColor(),
        }
    }

    fn os_major(&self) -> isize {
        NSProcessInfo::processInfo()
            .operatingSystemVersion()
            .majorVersion
    }

    fn accent(&self, dark: bool) -> Option<[f64; 3]> {
        // `performAsCurrentDrawingAppearance:` is macOS 11's.
        if self.os_major() < 11 {
            return None;
        }
        // SAFETY: AppKit's appearance names, read.
        let name = unsafe {
            if dark {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        let appearance = NSAppearance::appearanceNamed(name)?;
        // The accent is a dynamic colour: it is the one it is under the
        // appearance current where it is resolved, which is the one
        // named here rather than the application's.
        let found = Cell::new(None);
        let block = StackBlock::new(|| {
            let color =
                NSColor::controlAccentColor().colorUsingColorSpace(&NSColorSpace::sRGBColorSpace());
            found.set(color.map(|c| [c.redComponent(), c.greenComponent(), c.blueComponent()]));
        });
        appearance.performAsCurrentDrawingAppearance(&block);
        found.get()
    }

    fn glass_tint(&self) -> Option<f64> {
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str(GLASS_TINT_KEY);
        defaults.objectForKey(&key)?;
        Some(defaults.doubleForKey(&key))
    }

    fn accent_picked(&self) -> Option<isize> {
        global_integer("AppleAccentColor")
    }

    fn sidebar_size_mode(&self) -> Option<isize> {
        global_integer(SIDEBAR_SIZE_KEY)
    }
}

/// The integer a global defaults key holds, `None` while it holds nothing.
fn global_integer(key: &str) -> Option<isize> {
    let defaults = NSUserDefaults::standardUserDefaults();
    let key = NSString::from_str(key);
    defaults.objectForKey(&key)?;
    Some(defaults.integerForKey(&key))
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the class
    // does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "LjosShellDefaultsObserver"]
    #[ivars = Post]
    struct DefaultsObserver;

    unsafe impl NSObjectProtocol for DefaultsObserver {}

    impl DefaultsObserver {
        /// Key-value observing calls it on the thread the change was made
        /// on, or for another process's change on one of its own; the read
        /// is made on the main queue, as the other notifications' are.
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observe(
            &self,
            _key_path: Option<&NSString>,
            _object: Option<&AnyObject>,
            _change: Option<&AnyObject>,
            _context: *mut c_void,
        ) {
            let post = self.ivars().clone();
            let block = RcBlock::new(move || apple::heard(&post, &AppKit));
            // SAFETY: the main queue runs the block on the main thread,
            // where the shell runs the Engine on macOS; it only reads and
            // sends a message.
            unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&block) };
        }
    }
);

/// The three observers, taken off when the engine goes.
pub(crate) struct Watch {
    display: Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
    colors: Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
    defaults: Option<Retained<DefaultsObserver>>,
}

/// Calls `apple::heard` on the main queue whenever `name` is posted to
/// `center`.
fn observe(
    center: &NSNotificationCenter,
    name: &NSNotificationName,
    post: &Post,
) -> Retained<ProtocolObject<dyn NSObjectProtocol>> {
    let post = post.clone();
    let block = RcBlock::new(move |_: NonNull<NSNotification>| {
        apple::heard(&post, &AppKit);
    });
    // SAFETY: the notifications have no object to type, the main queue is
    // the Engine thread's (the shell runs it on the main thread on macOS),
    // and the block only reads and sends a message.
    unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(name),
            None,
            Some(&NSOperationQueue::mainQueue()),
            &block,
        )
    }
}

pub(crate) fn watch(post: Post) -> Watch {
    apple::heard(&post, &AppKit);
    // SAFETY: AppKit's notification names, read.
    let (display_changed, colors_changed) = unsafe {
        (
            NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
            NSSystemColorsDidChangeNotification,
        )
    };
    let display = observe(
        &NSWorkspace::sharedWorkspace().notificationCenter(),
        display_changed,
        &post,
    );
    let colors = observe(
        &NSNotificationCenter::defaultCenter(),
        colors_changed,
        &post,
    );
    // DECISION: the slider (and the sidebar size, which System Settings
    // writes the same way) is followed by key-value observing, not by
    // NSUserDefaultsDidChangeNotification. That notification is posted for
    // changes made in this process only; since macOS 10.12, observing a key
    // of NSUserDefaults is told of changes other processes make to it too
    // (Foundation release notes), and System Settings is another process.
    let observer = DefaultsObserver::alloc().set_ivars(post);
    // SAFETY: NSObject's `init` on a freshly allocated object.
    let observer: Retained<DefaultsObserver> = unsafe { msg_send![super(observer), init] };
    for key in OBSERVED_KEYS {
        // SAFETY: the observer implements `observeValueForKeyPath:…`, stays
        // alive until it is taken off in `drop`, and takes no context.
        unsafe {
            NSUserDefaults::standardUserDefaults().addObserver_forKeyPath_options_context(
                &observer,
                &NSString::from_str(key),
                NSKeyValueObservingOptions::empty(),
                std::ptr::null_mut(),
            );
        }
    }
    Watch {
        display: Some(display),
        colors: Some(colors),
        defaults: Some(observer),
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: each observer is the one its centre gave, or the one
        // added to the defaults for the key.
        unsafe {
            if let Some(observer) = self.display.take() {
                NSWorkspace::sharedWorkspace()
                    .notificationCenter()
                    .removeObserver(observer.as_ref());
            }
            if let Some(observer) = self.colors.take() {
                NSNotificationCenter::defaultCenter().removeObserver(observer.as_ref());
            }
            if let Some(observer) = self.defaults.take() {
                for key in OBSERVED_KEYS {
                    NSUserDefaults::standardUserDefaults()
                        .removeObserver_forKeyPath(&observer, &NSString::from_str(key));
                }
            }
        }
    }
}
