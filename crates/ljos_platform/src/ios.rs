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
        // `hasStrings`, which `has_text` asks, looks at every item, but
        // `string` reads only the first: with a picture first and text
        // after it, Paste would be offered and paste nothing. `strings`
        // reads every item that has text, in order, so the first of them
        // is what a single-item copy pastes and what `hasStrings` saw.
        // Empty text is skipped: there is nothing in it to paste.
        //
        // A pasteboard without text is a clipboard that answered "no
        // text", not one with nothing to say: `None` would let the editors
        // paste what was copied in the application before. Asking
        // `hasStrings` first also leaves `strings`, which may show the
        // paste prompt, unread when there is nothing to paste.
        // SAFETY: UIKit documents the pasteboard as usable from any thread;
        // `hasStrings` and `strings` are unsafe only because objc2 cannot
        // know that.
        let board = general();
        if !unsafe { board.hasStrings() } {
            return Some(String::new());
        }
        let first = unsafe { board.strings() }.and_then(|strings| {
            strings
                .to_vec()
                .into_iter()
                .find(|text| text.length() > 0)
                .map(|text| text.to_string())
        });
        // Another application may have copied something else since
        // `hasStrings` answered.
        Some(first.unwrap_or_default())
    }

    fn has_text(&self, mode: ClipboardMode) -> Option<bool> {
        if mode != ClipboardMode::Clipboard {
            return None;
        }
        // `hasStrings` says what kind of thing is there without handing it
        // over, so it shows no paste prompt (iOS 16 and later show one
        // for `strings`). Without strings the general pasteboard is still
        // there and holds no text: `Some(false)`, as `text` is `Some("")`.
        // `hasStrings` counts an empty string too, which `set_text` never
        // leaves there; another application's would still offer a Paste
        // that pastes nothing, since telling it apart takes a read.
        // SAFETY: as `text`.
        Some(unsafe { general().hasStrings() })
    }

    fn set_text(&self, mode: ClipboardMode, text: &str) -> Result<(), ClipboardError> {
        if mode != ClipboardMode::Clipboard {
            return Err(ClipboardError::Unavailable);
        }
        // Copying nothing empties the pasteboard: an empty string there
        // is one `hasStrings` counts, and Paste would be offered for it.
        // SAFETY: as `text`.
        unsafe {
            if text.is_empty() {
                general().setItems(&NSArray::new());
            } else {
                general().setString(Some(&NSString::from_str(text)));
            }
        }
        Ok(())
    }

    fn html(&self) -> Option<String> {
        // Any item may carry the HTML, not only the first: another
        // application may put it after a picture or a link. Asking only
        // the items that have it keeps every answer an `NSData`.
        let board = general();
        let html = ns_string!("public.html");
        let items = board.itemSetWithPasteboardTypes(&NSArray::from_slice(&[html]))?;
        let data = board.dataForPasteboardType_inItemSet(html, Some(&items))?;
        data.to_vec()
            .into_iter()
            .find_map(|data| String::from_utf8(data.to_vec()).ok())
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

#[cfg(test)]
mod tests {
    use super::*;

    // What iOS has no answer for is refused before UIKit is asked, so
    // these hold without a pasteboard.

    #[test]
    fn ios_has_no_selection_clipboard() {
        let board = UiKitClipboard;
        assert_eq!(board.text(ClipboardMode::Selection), None);
        assert_eq!(board.has_text(ClipboardMode::Selection), None);
        assert_eq!(
            board.set_text(ClipboardMode::Selection, "a"),
            Err(ClipboardError::Unavailable)
        );
        assert_eq!(
            board.clear(ClipboardMode::Selection),
            Err(ClipboardError::Unavailable)
        );
    }

    #[test]
    fn pictures_are_not_offered_yet() {
        let board = UiKitClipboard;
        assert_eq!(board.image(), None);
        let picture = ClipboardImage {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 0xff],
        };
        assert_eq!(board.set_image(picture), Err(ClipboardError::Unavailable));
    }

    // One test: the general pasteboard is the simulator's, one for every
    // test, so steps in tests of their own would race. It needs a
    // simulator and runs as an application, which reads what it put there
    // without asking the user (`mise run ios:test`, #1002).
    #[test]
    fn the_general_pasteboard_holds_what_was_copied() {
        let board = UiKitClipboard;
        let clip = ClipboardMode::Clipboard;
        board.set_text(clip, "hello").unwrap();
        assert_eq!(board.has_text(clip), Some(true));
        assert_eq!(board.text(clip).as_deref(), Some("hello"));

        // Copying nothing leaves nothing to paste.
        board.set_text(clip, "").unwrap();
        assert_eq!(board.has_text(clip), Some(false));
        assert_eq!(board.text(clip).as_deref(), Some(""));

        board.set_html("<b>bold</b>", "bold").unwrap();
        assert_eq!(board.html().as_deref(), Some("<b>bold</b>"));
        assert_eq!(board.text(clip).as_deref(), Some("bold"));

        board.clear(clip).unwrap();
        assert_eq!(board.has_text(clip), Some(false));
        assert_eq!(board.text(clip).as_deref(), Some(""));
        assert_eq!(board.html(), None);

        // A write to the selection, which iOS has not, leaves it be.
        board.set_text(clip, "kept").unwrap();
        let _ = board.set_text(ClipboardMode::Selection, "x");
        assert_eq!(board.text(clip).as_deref(), Some("kept"));
        board.clear(clip).unwrap();
    }
}
