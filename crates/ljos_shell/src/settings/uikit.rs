//! `UIAccessibility`'s settings on iOS (`crate::settings`).
//!
//! Sources: Apple's UIAccessibility reference
//! (developer.apple.com/documentation/uikit/uiaccessibility: "Responding
//! to accessibility settings" and each setting's status notification),
//! NSNotificationCenter's `addObserverForName:object:queue:usingBlock:`, and
//! NSProcessInfo's `operatingSystemVersion`; docs/research/liquid-glass.md §7.

use std::ptr::NonNull;

use block2::RcBlock;
use ljos_a11y::{Contrast, HostPrefs};
use ljos_platform::Post;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSObjectProtocol, NSOperationQueue, NSProcessInfo,
};
use objc2_ui_kit::{
    UIAccessibilityButtonShapesEnabled,
    UIAccessibilityButtonShapesEnabledStatusDidChangeNotification,
    UIAccessibilityDarkerSystemColorsEnabled,
    UIAccessibilityDarkerSystemColorsStatusDidChangeNotification,
    UIAccessibilityIsReduceMotionEnabled, UIAccessibilityIsReduceTransparencyEnabled,
    UIAccessibilityReduceMotionStatusDidChangeNotification,
    UIAccessibilityReduceTransparencyStatusDidChangeNotification,
    UIAccessibilityShouldDifferentiateWithoutColor,
    UIAccessibilityShouldDifferentiateWithoutColorDidChangeNotification,
};

/// The observers of the settings' notifications, taken off when the engine
/// goes.
pub(crate) struct Watch {
    observers: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
}

fn read() -> HostPrefs {
    HostPrefs {
        reduced_motion: Some(UIAccessibilityIsReduceMotionEnabled()),
        // iOS's Increase Contrast is what UIKit calls darker system colours.
        contrast: Some(if UIAccessibilityDarkerSystemColorsEnabled() {
            Contrast::High
        } else {
            Contrast::NoPreference
        }),
        reduced_transparency: Some(UIAccessibilityIsReduceTransparencyEnabled()),
        differentiate_without_color: Some(UIAccessibilityShouldDifferentiateWithoutColor()),
        // DECISION: iOS's Button Shapes is the borders setting: both ask for
        // a control to be outlined rather than told by its colour alone.
        show_borders: Some(UIAccessibilityButtonShapesEnabled()),
        liquid_glass: Some(liquid_glass()),
        ..HostPrefs::default()
    }
}

pub(crate) fn watch(post: Post) -> Watch {
    super::report(&post, read());
    let block = RcBlock::new(move |_: NonNull<NSNotification>| {
        super::report(&post, read());
    });
    let center = NSNotificationCenter::defaultCenter();
    let queue = NSOperationQueue::mainQueue();
    // SAFETY: the names are UIKit's own constants, read once each; none of
    // the notifications has an object to type; the main queue is the Engine
    // thread's (the shell runs it on the main thread on iOS), and the block
    // only reads settings and sends a message.
    let observers = unsafe {
        [
            UIAccessibilityReduceMotionStatusDidChangeNotification,
            UIAccessibilityDarkerSystemColorsStatusDidChangeNotification,
            UIAccessibilityReduceTransparencyStatusDidChangeNotification,
            UIAccessibilityShouldDifferentiateWithoutColorDidChangeNotification,
            UIAccessibilityButtonShapesEnabledStatusDidChangeNotification,
        ]
        .into_iter()
        .map(|name| {
            center.addObserverForName_object_queue_usingBlock(
                Some(name),
                None,
                Some(&queue),
                &block,
            )
        })
        .collect()
    };
    Watch { observers }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let center = NSNotificationCenter::defaultCenter();
        for observer in self.observers.drain(..) {
            // SAFETY: the observer is one the centre gave.
            unsafe { center.removeObserver(observer.as_ref()) };
        }
    }
}

/// Whether the system draws Liquid Glass: iOS 26 and later do.
fn liquid_glass() -> bool {
    NSProcessInfo::processInfo()
        .operatingSystemVersion()
        .majorVersion
        >= 26
}
