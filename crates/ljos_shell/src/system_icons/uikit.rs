//! An SF Symbol drawn by UIKit (iOS).
//!
//! Sources: Apple's UIImage reference
//! (developer.apple.com/documentation/uikit/uiimage, `systemImageNamed:`)
//! and UIGraphicsImageRenderer's.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::AnyThread;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;
use objc2_ui_kit::{
    UIGraphicsImageRenderer, UIGraphicsImageRendererContext, UIGraphicsImageRendererFormat, UIImage,
};

/// The symbol `name` as a PNG `side` pixels square, as `super::draw`
/// says; `None` for a name that is no symbol.
pub(super) fn draw_symbol(name: &str, side: u32) -> Option<Vec<u8>> {
    let image = UIImage::systemImageNamed(&NSString::from_str(name))?;
    // SAFETY: `size` is unsafe only because objc2 cannot tell that a
    // UIImage may be asked it on any thread, which UIKit documents.
    let natural = unsafe { image.size() };
    if side == 0 || natural.width <= 0.0 || natural.height <= 0.0 {
        return None;
    }
    let side = f64::from(side);
    let scale = (side / natural.width).min(side / natural.height);
    let (w, h) = (natural.width * scale, natural.height * scale);
    let rect = CGRect::new(
        CGPoint::new((side - w) / 2.0, (side - h) / 2.0),
        CGSize::new(w, h),
    );
    // Scale 1: `side` points are `side` pixels, whatever the screen's.
    let format = UIGraphicsImageRendererFormat::preferredFormat();
    format.setScale(1.0);
    format.setOpaque(false);
    let renderer = UIGraphicsImageRenderer::initWithSize_format(
        UIGraphicsImageRenderer::alloc(),
        CGSize::new(side, side),
        &format,
    );
    let actions = RcBlock::new(move |_: NonNull<UIGraphicsImageRendererContext>| {
        image.drawInRect(rect);
    });
    // SAFETY: the block lives until the call returns, which runs it.
    let png = unsafe { renderer.PNGDataWithActions(RcBlock::as_ptr(&actions)) };
    Some(png.to_vec())
}
