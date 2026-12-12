//! An SF Symbol drawn by AppKit (macOS).
//!
//! Sources: Apple's NSImage reference
//! (developer.apple.com/documentation/appkit/nsimage,
//! `imageWithSystemSymbolName:accessibilityDescription:`) and
//! NSBitmapImageRep's and NSGraphicsContext's.

use objc2::AnyThread;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSDeviceRGBColorSpace, NSGraphicsContext, NSImage,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

/// The symbol `name` as a PNG `side` pixels square, as `super::draw`
/// says; `None` for a name that is no symbol.
pub(super) fn draw_symbol(name: &str, side: u32) -> Option<Vec<u8>> {
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        None,
    )?;
    let natural = image.size();
    if side == 0 || natural.width <= 0.0 || natural.height <= 0.0 {
        return None;
    }
    let side_px = side as isize;
    // SAFETY: no planes are given, so the rep allocates its own; the
    // colour space is AppKit's constant.
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            side_px,
            side_px,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )
    }?;
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
    let side = f64::from(side);
    let scale = (side / natural.width).min(side / natural.height);
    let (w, h) = (natural.width * scale, natural.height * scale);
    let rect = NSRect::new(
        NSPoint::new((side - w) / 2.0, (side - h) / 2.0),
        NSSize::new(w, h),
    );
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    image.drawInRect(rect);
    context.flushGraphics();
    NSGraphicsContext::restoreGraphicsState_class();
    // SAFETY: an empty dictionary is of every dictionary's type.
    let png = unsafe {
        rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    Some(png.to_vec())
}
