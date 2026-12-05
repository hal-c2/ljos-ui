//! An iOS application's services, through UIKit: the system's clipboard
//! (`UIPasteboard`'s general pasteboard), for text and HTML with its text.
//!
//! What iOS has no answer for here yet stays with Ljós's own: the file and
//! message dialogs are the drawn ones (`NoSystemDialogs`; rfd, the
//! desktop's, has no iOS side), and a link opens nothing (#971).

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString, ns_string};
use objc2_ui_kit::UIPasteboard;

use crate::{ClipboardError, ClipboardImage, ClipboardMode, ClipboardService};

/// iOS's clipboard: text, and HTML with its text, both on the general
/// pasteboard every application shares. iOS has no selection clipboard,
/// so `ClipboardMode::Selection` holds nothing and takes nothing. Pictures
/// and files are not offered yet: a picture copied in another application
/// is not pasted, and one copied here is refused, as on a platform without
/// them.
#[derive(Debug, Default, Clone, Copy)]
pub struct UiKitClipboard;

fn general() -> Retained<UIPasteboard> {
    UIPasteboard::generalPasteboard()
}

impl ClipboardService for UiKitClipboard {
    fn is_system(&self) -> bool {
        true
    }

    fn text(&self, mode: ClipboardMode) -> Option<String> {
        if mode != ClipboardMode::Clipboard {
            return None;
        }
        // SAFETY: UIKit documents the pasteboard as usable from any thread;
        // `string` is unsafe only because objc2 cannot know that.
        unsafe { general().string() }.map(|text| text.to_string())
    }

    fn has_text(&self, mode: ClipboardMode) -> Option<bool> {
        if mode != ClipboardMode::Clipboard {
            return None;
        }
        // `hasStrings` says what kind of thing is there without handing it
        // over, so it shows no paste prompt (iOS 16 and later show one
        // for `string`). Without strings `text` is `None`, and so is this.
        // SAFETY: as `text`.
        unsafe { general().hasStrings() }.then_some(true)
    }

    fn set_text(&self, mode: ClipboardMode, text: &str) -> Result<(), ClipboardError> {
        if mode != ClipboardMode::Clipboard {
            return Err(ClipboardError::Unavailable);
        }
        // SAFETY: as `text`.
        unsafe { general().setString(Some(&NSString::from_str(text))) };
        Ok(())
    }

    fn html(&self) -> Option<String> {
        let data = general().dataForPasteboardType(ns_string!("public.html"))?;
        String::from_utf8(data.to_vec()).ok()
    }

    fn set_html(&self, html: &str, alt_text: &str) -> Result<(), ClipboardError> {
        // One item with both: an application that reads only text pastes
        // the text, as it does what a desktop copies.
        let html = NSData::with_bytes(html.as_bytes());
        let text = NSString::from_str(alt_text);
        let values: [&AnyObject; 2] = [&html, &text];
        let item = NSDictionary::<NSString, AnyObject>::from_slices(
            // The uniform type identifiers UIKit keeps them under.
            &[
                ns_string!("public.html"),
                ns_string!("public.utf8-plain-text"),
            ],
            &values,
        );
        // SAFETY: as `text`; each value is of its type's class (NSData for
        // HTML, NSString for text), as UIKit asks of an item.
        unsafe { general().setItems(&NSArray::from_slice(&[&*item])) };
        Ok(())
    }

    fn image(&self) -> Option<ClipboardImage> {
        None
    }

    fn set_image(&self, _: ClipboardImage) -> Result<(), ClipboardError> {
        Err(ClipboardError::Unavailable)
    }

    fn clear(&self, mode: ClipboardMode) -> Result<(), ClipboardError> {
        if mode != ClipboardMode::Clipboard {
            return Err(ClipboardError::Unavailable);
        }
        // SAFETY: as `text`.
        unsafe { general().setItems(&NSArray::new()) };
        Ok(())
    }
}
