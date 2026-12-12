//! Drags from other applications on macOS, which winit 0.30 takes as file
//! names alone, with no position and no answer for the source.
//!
//! AppKit sends a drag to the deepest view under the pointer that is
//! registered for one of the types it carries, and to the window (whose
//! delegate is winit's) only when no view is. So the shell registers
//! each window's content view for the types it takes
//! ([`appkit::TAKEN`]) and gives the view's class the destination's
//! methods, which winit's view does not have: `draggingEntered:`,
//! `draggingUpdated:`, `draggingExited:` and `performDragOperation:`.
//! Adding methods leaves winit's own as they are, and works on whatever
//! class the content view has, so nothing here names a class of winit's.
//! Should a later winit give its view these methods itself, the shell's
//! are not added and the drag stays winit's, which is said once in the
//! log. The calls are on the main thread, the loop's, and are answered
//! as [`crate::native_drag`] says.

use std::cell::RefCell;
use std::collections::HashSet;
use std::ffi::CString;
use std::sync::Arc;

use egui_winit::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use egui_winit::winit::window::Window;
use ljos_platform::DragData;
use ljos_platform::drop_systems::appkit;
use objc2::encode::{Encode, Encoding};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, ProtocolObject, Sel};
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::{NSDraggingInfo, NSPasteboard, NSView};
use objc2_foundation::{NSArray, NSString, NSURL};

use crate::drags::{At, DragStep};
use crate::native_drag::{Follower, NO_ACTIONS, Read};

/// At most this much of one type is read, as on X11.
const MOST: usize = 8 << 20;

thread_local! {
    static FOLLOWER: RefCell<Option<Follower>> = const { RefCell::new(None) };
    /// The classes given the methods, and those that had their own.
    static HOOKED: RefCell<HashSet<usize>> = RefCell::new(HashSet::new());
}

/// Follows drags until [`Drags::stop`], and carries the application's
/// out ([`crate::appkit_drag_out`]).
pub(crate) struct Drags {
    pub(crate) out: crate::appkit_drag_out::Out,
}

pub(crate) fn start(post: Arc<dyn Fn(DragStep) + Send + Sync>) -> Option<Drags> {
    MainThreadMarker::new()?;
    let out = crate::appkit_drag_out::Out::new(Arc::clone(&post));
    FOLLOWER.with(|f| f.replace(Some(Follower::new(post))));
    Some(Drags { out })
}

impl Drags {
    /// `Err`: the window's drags stay winit's, and why.
    pub(crate) fn window_opened(&self, window: &Window) -> Result<(), String> {
        let Some(view) = view_of(window) else {
            return Ok(());
        };
        // SAFETY: winit's content view, alive while its window is, and
        // this is the main thread, which winit opens windows on.
        let view: &NSView = unsafe { &*view.cast::<NSView>() };
        hook(view.class())?;
        let types: Vec<Retained<NSString>> = appkit::TAKEN
            .iter()
            .map(|t| NSString::from_str(t))
            .collect();
        view.registerForDraggedTypes(&NSArray::from_retained_slice(&types));
        Ok(())
    }

    pub(crate) fn stop(self) {
        FOLLOWER.with(|f| f.replace(None));
    }
}

fn view_of(window: &Window) -> Option<*mut std::ffi::c_void> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::AppKit(h) => Some(h.ns_view.as_ptr()),
        _ => None,
    }
}

/// How a drag names `window`: its content view.
pub(crate) fn view_id(window: &Window) -> Option<usize> {
    view_of(window).map(|v| v as usize)
}

/// Gives `class` the destination's methods, once. `Err`: it has its
/// own, and drags over it stay winit's.
fn hook(class: &AnyClass) -> Result<(), String> {
    let key = class as *const AnyClass as usize;
    if HOOKED.with(|h| h.borrow().contains(&key)) {
        return Ok(());
    }
    let operation = || {
        encoding(&[
            usize::ENCODING,
            <&AnyObject>::ENCODING,
            Sel::ENCODING,
            <&AnyObject>::ENCODING,
        ])
    };
    let methods: [(Sel, Imp, CString); 4] = [
        // SAFETY (each): the function has the arguments and result the
        // encoding beside it says, which are the selector's.
        (
            sel!(draggingEntered:),
            unsafe { imp(entered as Operation) },
            operation(),
        ),
        (
            sel!(draggingUpdated:),
            unsafe { imp(updated as Operation) },
            operation(),
        ),
        (
            sel!(draggingExited:),
            unsafe { std::mem::transmute::<Exited, Imp>(exited as Exited) },
            encoding(&[
                Encoding::Void,
                <&AnyObject>::ENCODING,
                Sel::ENCODING,
                <&AnyObject>::ENCODING,
            ]),
        ),
        (
            sel!(performDragOperation:),
            unsafe { std::mem::transmute::<Perform, Imp>(perform as Perform) },
            encoding(&[
                Bool::ENCODING,
                <&AnyObject>::ENCODING,
                Sel::ENCODING,
                <&AnyObject>::ENCODING,
            ]),
        ),
    ];
    if methods.iter().any(|(sel, ..)| defines(class, *sel)) {
        return Err(format!(
            "{} takes drags itself: drags from other applications stay files alone",
            class.name().to_string_lossy()
        ));
    }
    for (sel, imp, types) in &methods {
        // SAFETY: a class registered with the runtime, on the main
        // thread, with an implementation that matches `types`.
        unsafe {
            objc2::ffi::class_addMethod(
                (class as *const AnyClass).cast_mut(),
                *sel,
                *imp,
                types.as_ptr(),
            );
        }
    }
    HOOKED.with(|h| h.borrow_mut().insert(key));
    Ok(())
}

/// Whether `class` itself, not one it inherits from, defines `sel`.
fn defines(class: &AnyClass, sel: Sel) -> bool {
    let inherited = class
        .superclass()
        .and_then(|s| s.instance_method(sel))
        .map(|m| m.implementation() as usize);
    class
        .instance_method(sel)
        .map(|m| m.implementation() as usize)
        != inherited
}

fn encoding(parts: &[Encoding]) -> CString {
    let text: String = parts.iter().map(ToString::to_string).collect();
    CString::new(text).expect("no NUL in an encoding")
}

type Operation =
    extern "C-unwind" fn(&AnyObject, Sel, &ProtocolObject<dyn NSDraggingInfo>) -> usize;
type Exited = extern "C-unwind" fn(&AnyObject, Sel, Option<&ProtocolObject<dyn NSDraggingInfo>>);
type Perform = extern "C-unwind" fn(&AnyObject, Sel, &ProtocolObject<dyn NSDraggingInfo>) -> Bool;

unsafe fn imp(f: Operation) -> Imp {
    // SAFETY: the caller's; an `Imp` is any method's function, called
    // with the arguments its encoding says.
    unsafe { std::mem::transmute::<Operation, Imp>(f) }
}

fn follow<R>(f: impl FnOnce(&mut Follower) -> R) -> Option<R> {
    FOLLOWER.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Where the drag is over `view`, in its points from the top left.
fn at(view: &NSView, info: &ProtocolObject<dyn NSDraggingInfo>) -> At {
    let p = view.convertPoint_fromView(info.draggingLocation(), None);
    let y = if view.isFlipped() {
        p.y
    } else {
        view.bounds().size.height - p.y
    };
    At::Logical(p.x, y)
}

fn as_view(this: &AnyObject) -> &NSView {
    // SAFETY: the methods are added to content views' classes alone,
    // which are views.
    unsafe { &*(this as *const AnyObject).cast::<NSView>() }
}

extern "C-unwind" fn entered(
    this: &AnyObject,
    _: Sel,
    info: &ProtocolObject<dyn NSDraggingInfo>,
) -> usize {
    let view = as_view(this);
    let mask = info.draggingSourceOperationMask().0 as u64;
    let actions = appkit::actions(mask).unwrap_or(NO_ACTIONS);
    let pasteboard = info.draggingPasteboard();
    let kinds = kinds(&pasteboard);
    let formats = DragData::formats_of(kinds.iter().filter_map(|k| appkit::mime_of(k)));
    let read: Read = Box::new(move || read(&pasteboard, &kinds));
    let target = this as *const AnyObject as usize;
    let answer = follow(|f| f.entered(target, at(view, info), formats, actions, read)).flatten();
    appkit::operation(answer, mask) as usize
}

extern "C-unwind" fn updated(
    this: &AnyObject,
    _: Sel,
    info: &ProtocolObject<dyn NSDraggingInfo>,
) -> usize {
    let mask = info.draggingSourceOperationMask().0 as u64;
    let actions = appkit::actions(mask).unwrap_or(NO_ACTIONS);
    let at = at(as_view(this), info);
    let answer = follow(|f| f.moved(at, actions)).flatten();
    appkit::operation(answer, mask) as usize
}

extern "C-unwind" fn exited(
    _this: &AnyObject,
    _: Sel,
    _info: Option<&ProtocolObject<dyn NSDraggingInfo>>,
) {
    follow(Follower::left);
}

extern "C-unwind" fn perform(
    _this: &AnyObject,
    _: Sel,
    _info: &ProtocolObject<dyn NSDraggingInfo>,
) -> Bool {
    Bool::new(follow(Follower::dropped).flatten().is_some())
}

/// The pasteboard's types, in the order its source gave them.
fn kinds(pasteboard: &NSPasteboard) -> Vec<String> {
    pasteboard
        .types()
        .map(|types| types.iter().map(|t| t.to_string()).collect())
        .unwrap_or_default()
}

/// Every type of the pasteboard a target could ask for, as
/// [`DragData::from_formats`] takes them. An address list is the address
/// of each of the pasteboard's items; text is read as a string, which
/// AppKit converts from any encoding; anything else is its bytes.
fn read(pasteboard: &NSPasteboard, kinds: &[String]) -> DragData {
    let mut formats: Vec<(String, Vec<u8>)> = Vec::new();
    for kind in kinds {
        // A dynamic type is what AppKit makes of a MIME type no type
        // declares, a custom format: the system says which.
        let mime = if kind.starts_with("dyn.") {
            mime_of_type(kind)
        } else {
            appkit::mime_of(kind).map(str::to_owned)
        };
        // Two types of one MIME type (`public.url` beside
        // `public.file-url`) say the same; the first is read.
        let Some(mime) = mime.filter(|m| formats.iter().all(|(f, _)| f != m)) else {
            continue;
        };
        let name = NSString::from_str(kind);
        let bytes = if mime == "text/uri-list" {
            // One address an item, a file's or another: Finder's files and
            // a browser's link can be dragged together.
            let items = pasteboard.pasteboardItems().unwrap_or_default();
            let lines: Vec<String> = items
                .iter()
                .filter_map(|item| {
                    ["public.file-url", "public.url"]
                        .into_iter()
                        .find_map(|k| item.stringForType(&NSString::from_str(k)))
                })
                .map(|s| s.to_string())
                .collect();
            (!lines.is_empty()).then(|| appkit::uri_list(lines, path_url).into_bytes())
        } else if mime == "text/html" {
            pasteboard
                .stringForType(&name)
                .map(|s| appkit::html_in(&s.to_string()).as_bytes().to_vec())
        } else if appkit::is_text(kind) {
            pasteboard
                .stringForType(&name)
                .map(|s| s.to_string().into_bytes())
        } else {
            pasteboard
                .dataForType(&name)
                .filter(|d| d.len() <= MOST)
                .map(|d| d.to_vec())
        };
        if let Some(bytes) = bytes.filter(|b| b.len() <= MOST) {
            formats.push((mime.to_owned(), bytes));
        }
    }
    DragData::from_formats(formats)
}

/// The type a MIME type goes on a pasteboard as, `+[UTType
/// typeWithMIMEType:]`: a declared one (`public.png`), else a dynamic
/// one (`dyn.…`) that says the MIME type. AppKit writes nothing for a
/// type that is not a type identifier, and a MIME type is not one.
/// Through the runtime: AppKit loads UniformTypeIdentifiers itself.
pub(crate) fn type_of_mime(mime: &str) -> Option<String> {
    let class = AnyClass::get(c"UTType")?;
    // SAFETY: `+typeWithMIMEType:` takes a string and returns a type or
    // nil; `-identifier` a string.
    let ty: Option<Retained<AnyObject>> =
        unsafe { msg_send![class, typeWithMIMEType: &*NSString::from_str(mime)] };
    let id: Retained<NSString> = unsafe { msg_send![&*ty?, identifier] };
    Some(id.to_string())
}

/// The MIME type a pasteboard type says, `-[UTType preferredMIMEType]`:
/// `None` for one that says none.
fn mime_of_type(kind: &str) -> Option<String> {
    let class = AnyClass::get(c"UTType")?;
    // SAFETY: `+typeWithIdentifier:` takes a string and returns a type or
    // nil; `-preferredMIMEType` a string or nil.
    let ty: Option<Retained<AnyObject>> =
        unsafe { msg_send![class, typeWithIdentifier: &*NSString::from_str(kind)] };
    let mime: Option<Retained<NSString>> = unsafe { msg_send![&*ty?, preferredMIMEType] };
    Some(mime?.to_string())
}

/// The path URL of a file reference URL, `-[NSURL filePathURL]`: `None`
/// when it names no file that is there.
fn path_url(reference: &str) -> Option<String> {
    let url = NSURL::URLWithString(&NSString::from_str(reference))?;
    Some(url.filePathURL()?.absoluteString()?.to_string())
}

/// What a drag carries in and out on a real pasteboard (a private one of
/// the test's own, so nothing on the Mac changes), the part of a drag
/// between applications that needs no pointer.
#[cfg(test)]
mod tests {
    use objc2::runtime::ProtocolObject;
    use objc2_app_kit::{NSPasteboard, NSPasteboardItem, NSPasteboardWriting};
    use objc2_foundation::{NSArray, NSString, NSURL};

    use super::{kinds, read};
    use crate::appkit_drag_out::pasteboard_item;
    use ljos_platform::DragData;
    use ljos_platform::drop_systems::appkit;

    /// A pasteboard of its own holding `items`, as a source puts them on
    /// the drag pasteboard.
    fn holding(
        items: &[objc2::rc::Retained<NSPasteboardItem>],
    ) -> objc2::rc::Retained<NSPasteboard> {
        let pasteboard = NSPasteboard::pasteboardWithUniqueName();
        pasteboard.clearContents();
        let writers: Vec<&ProtocolObject<dyn NSPasteboardWriting>> = items
            .iter()
            .map(|i| ProtocolObject::from_ref(&**i))
            .collect();
        assert!(pasteboard.writeObjects(&NSArray::from_slice(&writers)));
        pasteboard
    }

    fn item(kinds: &[(&str, &str)]) -> objc2::rc::Retained<NSPasteboardItem> {
        let owned: Vec<(String, String)> = kinds
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        pasteboard_item(&owned)
    }

    fn taken(pasteboard: &NSPasteboard) -> DragData {
        let read_back = read(pasteboard, &kinds(pasteboard));
        // A unique pasteboard lasts until it is released.
        // SAFETY: `-[NSPasteboard releaseGlobally]` takes nothing.
        let () = unsafe { objc2::msg_send![pasteboard, releaseGlobally] };
        read_back
    }

    #[test]
    fn what_a_ljos_drag_carries_out_is_what_a_ljos_window_takes_in() {
        // HTML that names no charset goes out told it is UTF-8; HTML that
        // names one goes as it is. Both come back as they left.
        for html in ["<b>x</b>", "<meta charset=\"utf-8\"><b>x</b>"] {
            let data = DragData {
                urls: vec![
                    "file:///tmp/a%20b.txt".to_owned(),
                    "https://example.com/page?q=1".to_owned(),
                ],
                text: Some("héllo".to_owned()),
                html: Some(html.to_owned()),
                other: vec![("application/x-ljos-test".to_owned(), "payload".to_owned())],
            };
            let items: Vec<_> = appkit::items(&data)
                .iter()
                .map(|k| pasteboard_item(k))
                .collect();
            assert_eq!(taken(&holding(&items)), data);
        }
    }

    #[test]
    fn a_browsers_link_carries_its_address_and_text() {
        // A link as a browser drags it: the address, its title, and the
        // address again as text.
        let pasteboard = holding(&[item(&[
            ("public.url", "https://example.com/page"),
            ("public.url-name", "Example"),
            ("public.utf8-plain-text", "https://example.com/page"),
        ])]);
        let data = taken(&pasteboard);
        assert_eq!(data.urls, vec!["https://example.com/page"]);
        assert_eq!(data.text.as_deref(), Some("https://example.com/page"));
        assert_eq!(
            data.other,
            vec![("public.url-name".to_owned(), "Example".to_owned())]
        );
    }

    #[test]
    fn finders_files_arrive_as_their_paths() {
        // Finder drags each file as an item with a file reference URL.
        let dir = tempfile::tempdir().expect("a directory");
        let paths = [dir.path().join("one.txt"), dir.path().join("two words.txt")];
        let items: Vec<_> = paths
            .iter()
            .map(|path| {
                std::fs::write(path, "x").expect("a file");
                let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
                let reference = url
                    .fileReferenceURL()
                    .and_then(|r| r.absoluteString())
                    .expect("a file reference URL")
                    .to_string();
                assert!(appkit::is_file_reference(&reference), "{reference}");
                item(&[("public.file-url", &reference)])
            })
            .collect();
        let data = taken(&holding(&items));
        // The paths as the system names them: /var is /private/var.
        let expected: Vec<String> = paths
            .iter()
            .map(|p| {
                let real = std::fs::canonicalize(p).expect("the file");
                NSURL::fileURLWithPath(&NSString::from_str(&real.to_string_lossy()))
                    .absoluteString()
                    .expect("its URL")
                    .to_string()
            })
            .collect();
        assert_eq!(data.urls, expected);
    }
}
