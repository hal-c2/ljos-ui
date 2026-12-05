//! SF Symbols as the icon theme on macOS: what `icon.name` shows there
//! (`ljos_controls::set_icon_theme`), as on Qt's cocoa platform.
//!
//! Sources: Apple's NSImage reference
//! (developer.apple.com/documentation/appkit/nsimage,
//! `imageWithSystemSymbolName:accessibilityDescription:`) and
//! NSBitmapImageRep's and NSGraphicsContext's; Qt 6.12's
//! `IconImage { name: "sidebar.left" }` on this platform, measured (a
//! symbol's name gives its picture, an unknown name none).
//!
//! DECISION: the names are SF Symbols' own. Qt also takes freedesktop
//! names there (`"edit-copy"` shows a picture); Ljós has no table from
//! those to symbols yet, so such a name shows nothing.

use objc2::AnyThread;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSDeviceRGBColorSpace, NSGraphicsContext, NSImage,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

/// Makes `icon.name` show the SF Symbol of that name, from now on.
pub(crate) fn install(engine: &ljos_engine::Engine) {
    ljos_controls::set_icon_theme(engine, draw);
}

/// The symbol `name` as a PNG `side` pixels square: black on transparent,
/// as large as fits and in the middle, keeping its shape; `None` for a
/// name that is no symbol.
fn draw(name: &str, side: u32) -> Option<Vec<u8>> {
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

#[cfg(test)]
mod tests {
    use super::draw;

    /// Whether each pixel of a PNG of `side` pixels square is inked.
    fn inked(png: &[u8], side: usize) -> Vec<bool> {
        let mut reader = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .expect("a PNG");
        let mut buf = vec![0; reader.output_buffer_size().expect("sized")];
        let frame = reader.next_frame(&mut buf).expect("a frame");
        assert_eq!((frame.width as usize, frame.height as usize), (side, side));
        assert_eq!(frame.color_type, png::ColorType::Rgba);
        buf.chunks(4).map(|p| p[3] > 128).collect()
    }

    #[test]
    fn a_symbol_is_drawn_and_a_name_that_is_none_is_not() {
        let png = draw("gearshape", 60).expect("gearshape is a symbol");
        let inked = inked(&png, 60).into_iter().filter(|&i| i).count();
        // A gear covers a good part of its square, and not all of it.
        assert!((600..3000).contains(&inked), "{inked} pixels inked");
        assert!(draw("no.such.symbol.anywhere", 60).is_none());
    }

    #[test]
    fn a_wide_symbol_keeps_its_shape_in_the_middle() {
        let png = draw("sidebar.left", 60).expect("sidebar.left is a symbol");
        let inked = inked(&png, 60);
        let rows: Vec<usize> = (0..60)
            .filter(|&y| (0..60).any(|x| inked[y * 60 + x]))
            .collect();
        let (top, bottom) = (rows[0], rows[rows.len() - 1]);
        // Wider than tall: it fills the width and sits mid-height.
        assert!(bottom - top < 56, "rows {top}..{bottom}");
        assert!(top.abs_diff(59 - bottom) <= 2, "rows {top}..{bottom}");
    }
}
