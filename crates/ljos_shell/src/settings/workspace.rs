//! What macOS says, read from AppKit and followed (`crate::settings`):
//! [`AppKit`] is the [`Source`] `apple::read` reads, and each of three
//! notifications calls `apple::heard` with it.
//!
//! - `NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification`, on the
//!   workspace's centre: reduce motion, increase contrast, reduce
//!   transparency, differentiate without colour.
//! - `NSSystemColorsDidChangeNotification`, on the default centre: the
//!   accent colour (`controlAccentColor` says to watch it).
//! - Key-value observing of `NSGlassTintAmount` on the standard user
//!   defaults: the Liquid Glass slider.
//!
//! Sources: Apple's NSWorkspace, NSColor, NSAppearance, NSUserDefaults and
//! NSKeyValueObserving references (developer.apple.com/documentation), and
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
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str("AppleAccentColor");
        defaults.objectForKey(&key)?;
        Some(defaults.integerForKey(&key))
    }
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the class
    // does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "LjosShellGlassTintObserver"]
    #[ivars = Post]
    struct TintObserver;

    unsafe impl NSObjectProtocol for TintObserver {}

    impl TintObserver {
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
    tint: Option<Retained<TintObserver>>,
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
    // DECISION: the slider is followed by key-value observing, not by
    // NSUserDefaultsDidChangeNotification. That notification is posted for
    // changes made in this process only; since macOS 10.12, observing a key
    // of NSUserDefaults is told of changes other processes make to it too
    // (Foundation release notes), and System Settings is another process.
    let tint = TintObserver::alloc().set_ivars(post);
    // SAFETY: NSObject's `init` on a freshly allocated object.
    let tint: Retained<TintObserver> = unsafe { msg_send![super(tint), init] };
    // SAFETY: the observer implements `observeValueForKeyPath:…`, stays
    // alive until it is taken off in `drop`, and takes no context.
    unsafe {
        NSUserDefaults::standardUserDefaults().addObserver_forKeyPath_options_context(
            &tint,
            &NSString::from_str(GLASS_TINT_KEY),
            NSKeyValueObservingOptions::empty(),
            std::ptr::null_mut(),
        );
    }
    Watch {
        display: Some(display),
        colors: Some(colors),
        tint: Some(tint),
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
            if let Some(observer) = self.tint.take() {
                NSUserDefaults::standardUserDefaults()
                    .removeObserver_forKeyPath(&observer, &NSString::from_str(GLASS_TINT_KEY));
            }
        }
    }
}
