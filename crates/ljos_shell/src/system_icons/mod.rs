//! SF Symbols as the icon theme on macOS and iOS: what `icon.name` shows
//! there (`ljos_controls::set_icon_theme`), as on Qt's cocoa platform.
//! AppKit draws them on macOS (`appkit.rs`), UIKit on iOS (`uikit.rs`).
//!
//! Sources: Qt 6.12's `IconImage { name: "sidebar.left" }` on macOS,
//! measured (a symbol's name gives its picture, an unknown name none).
//!
//! A name is an SF Symbol's, or a freedesktop icon name, which Qt there
//! answers with a symbol too (`"edit-copy"` is `doc.on.doc`): the table
//! is in `freedesktop.rs`. A symbol's own name comes first. Qt's iOS
//! platform was not measured; it draws the same symbols, so the same
//! names are taken there.

#[cfg(target_os = "macos")]
mod appkit;
mod freedesktop;
#[cfg(target_os = "ios")]
mod uikit;

#[cfg(target_os = "macos")]
use appkit::draw_symbol;
#[cfg(target_os = "ios")]
use uikit::draw_symbol;

/// Makes `icon.name` show the SF Symbol of that name, from now on.
pub(crate) fn install(engine: &ljos_engine::Engine) {
    ljos_controls::set_icon_theme(engine, draw);
}

/// The symbol `name`, or the one for the freedesktop icon `name`, as a
/// PNG `side` pixels square: black on transparent, as large as fits and
/// in the middle, keeping its shape; `None` for a name that is neither.
fn draw(name: &str, side: u32) -> Option<Vec<u8>> {
    draw_symbol(name, side)
        .or_else(|| freedesktop::symbol(name).and_then(|symbol| draw_symbol(symbol, side)))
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

    /// Qt's cocoa platform answers the freedesktop names with SF Symbols;
    /// the pairs are those its pictures matched (`freedesktop.rs`).
    #[test]
    fn a_freedesktop_name_is_drawn_as_its_symbol() {
        for (name, symbol) in [
            ("edit-copy", "doc.on.doc"),
            ("document-open", "arrow.up.right"),
            ("media-playback-start", "arrowtriangle.right"),
        ] {
            let png = draw(name, 40).unwrap_or_else(|| panic!("{name} is drawn"));
            assert_eq!(Some(png), draw(symbol, 40), "{name} is {symbol}");
        }
        // A name of neither kind is still none.
        assert!(draw("edit-copy-sideways", 40).is_none());
    }

    #[test]
    fn the_freedesktop_table_is_sorted() {
        let names: Vec<&str> = super::freedesktop::SYMBOLS
            .iter()
            .map(|(n, _)| *n)
            .collect();
        assert!(names.windows(2).all(|w| w[0] < w[1]));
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
