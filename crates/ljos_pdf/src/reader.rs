//! What an `Image` shows a page of a document with: `ljos_quick` works out
//! which page and how large, and this draws it.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use hayro::hayro_interpret::util::TransformExt as _;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu;
use ljos_quick::{Document, DocumentReader};

pub(crate) struct Reader;

/// The passwords documents opened with, by URL: an image of a page is drawn
/// on any thread, from the file alone, and its request is a key in a cache
/// that no password belongs in. A password is only ever right for its file.
static PASSWORDS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// Says what the document at `url` was opened with. An empty password is how
/// any other document opens, and takes nothing to remember.
pub(crate) fn remember_password(url: &str, password: &str) {
    let mut known = PASSWORDS.lock().unwrap_or_else(PoisonError::into_inner);
    if password.is_empty() {
        known.remove(url);
    } else {
        known.insert(url.to_owned(), password.to_owned());
    }
}

fn password(url: &str) -> String {
    let known = PASSWORDS.lock().unwrap_or_else(PoisonError::into_inner);
    known.get(url).cloned().unwrap_or_default()
}

struct Pages(Pdf);

impl DocumentReader for Reader {
    fn open(&self, url: &str, bytes: &[u8]) -> Option<Box<dyn Document>> {
        let pdf = Pdf::new_with_password(bytes.to_vec(), &password(url)).ok()?;
        Some(Box::new(Pages(pdf)))
    }
}

impl Document for Pages {
    fn pages(&self) -> u32 {
        u32::try_from(self.0.pages().len()).unwrap_or(u32::MAX)
    }

    fn size(&self, page: u32) -> (f64, f64) {
        self.0
            .pages()
            .get(page as usize)
            .map_or((0.0, 0.0), |page| {
                let (w, h) = page.render_dimensions();
                (f64::from(w), f64::from(h))
            })
    }

    fn draw(&self, page: u32, width: u32, height: u32) -> Option<Vec<u8>> {
        let page = self.0.pages().get(page as usize)?;
        // As many pixels a side as the rasteriser takes.
        let (width, height) = (u16::try_from(width).ok()?, u16::try_from(height).ok()?);
        let (w, h) = page.render_dimensions();
        let mut ctx = vello_cpu::RenderContext::new(width, height);
        let transform = hayro::kurbo::Affine::scale_non_uniform(
            f64::from(width) / f64::from(w),
            f64::from(height) / f64::from(h),
        ) * page.initial_transform(true).to_kurbo();
        hayro::render_into(
            page,
            &hayro::RenderCache::new(),
            &hayro::hayro_interpret::InterpreterSettings::default(),
            &hayro::RenderSettings::default(),
            &mut ctx,
            transform,
        );
        ctx.flush();
        let mut pixmap = vello_cpu::Pixmap::new(width, height);
        ctx.render_with(
            &mut pixmap,
            &mut vello_cpu::Resources::default(),
            vello_cpu::RasterizerSettings {
                target_init: vello_cpu::TargetInit::Clear(
                    vello_cpu::color::palette::css::TRANSPARENT,
                ),
                ..Default::default()
            },
        );
        // vello_cpu keeps premultiplied RGBA, as an `ImageHandle` does.
        Some(pixmap.data_as_u8_slice().to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PDF document with a page of each size in points, each filled red
    /// over its left half.
    fn pdf(pages: &[(u32, u32)]) -> Vec<u8> {
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            String::new(),
        ];
        let mut kids = Vec::new();
        for (i, (w, h)) in pages.iter().enumerate() {
            kids.push(format!("{} 0 R", 3 + 2 * i));
            objects.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents {} 0 R >>",
                4 + 2 * i
            ));
            let paint = format!("1 0 0 rg 0 0 {} {h} re f", w / 2);
            objects.push(format!(
                "<< /Length {} >>\nstream\n{paint}\nendstream",
                paint.len()
            ));
        }
        objects[1] = format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            pages.len()
        );
        document(&objects, "")
    }

    /// A PDF document of these objects, numbered from 1, with `trailer`
    /// added to its trailer's entries.
    fn document(objects: &[String], trailer: &str) -> Vec<u8> {
        let mut out = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        for (i, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out += &format!("{} 0 obj\n{body}\nendobj\n", i + 1);
        }
        let xref = out.len();
        out += &format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
        for at in offsets {
            out += &format!("{at:010} 00000 n \n");
        }
        let trailer = trailer.replace("{xref}", &xref.to_string());
        out += &format!(
            "trailer\n<< /Size {} /Root 1 0 R {trailer} >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        );
        out.into_bytes()
    }

    /// The pages of `bytes`, once each is drawn at its own size on a thread
    /// that has longer for it than a document of a few objects ever takes: a
    /// reader that goes round a loop in the document fails this rather than
    /// hanging. None for a document that is refused.
    fn pages_in_time(bytes: Vec<u8>) -> Option<u32> {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let pages = Reader.open("a.pdf", &bytes).map(|document| {
                for page in 0..document.pages() {
                    let (w, h) = document.size(page);
                    document.draw(page, w as u32, h as u32);
                }
                document.pages()
            });
            let _ = tx.send(pages);
        });
        rx.recv_timeout(std::time::Duration::from_secs(20))
            .expect("the document is read, or refused, in time")
    }

    /// A page of 40 by 20 points whose content is `content`, with
    /// `resources`; objects from 5 on are `more`.
    fn page_document(content: &str, resources: &str, more: &[String]) -> Vec<u8> {
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 20] /Resources {resources} \
                 /Contents 4 0 R >>"
            ),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
        ];
        objects.extend_from_slice(more);
        document(&objects, "")
    }

    #[test]
    fn a_page_tree_that_is_its_own_kid_is_read_in_time() {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [2 0 R 3 0 R] /Count 2 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 20] >>".to_owned(),
        ];
        if let Some(pages) = pages_in_time(document(&objects, "")) {
            assert_eq!(pages, 1);
        }
    }

    #[test]
    fn a_cross_reference_section_that_follows_itself_is_read_in_time() {
        let bytes = document(
            &[
                "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 20] >>".to_owned(),
            ],
            "/Prev {xref}",
        );
        let _ = pages_in_time(bytes);
    }

    #[test]
    fn a_stream_whose_length_is_wrong_is_read_in_time() {
        for length in ["-1", "0", "99999999", "4 0 R"] {
            let content = "0 0 1 rg 0 0 20 20 re f";
            let objects = [
                "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 20] /Contents 4 0 R >>".to_owned(),
                format!("<< /Length {length} >>\nstream\n{content}\nendstream"),
            ];
            let _ = pages_in_time(document(&objects, ""));
        }
    }

    #[test]
    fn a_form_that_draws_itself_twice_is_drawn_in_time() {
        let form = "/F0 Do /F0 Do";
        let bytes = page_document(
            "/F0 Do",
            "<< /XObject << /F0 5 0 R >> >>",
            &[format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 40 20] \
                 /Resources << /XObject << /F0 5 0 R >> >> /Length {} >>\nstream\n{form}\nendstream",
                form.len()
            )],
        );
        let _ = pages_in_time(bytes);
    }

    #[test]
    fn a_page_is_its_size_in_points_and_drawn_over_nothing() {
        let bytes = pdf(&[(40, 20), (10, 30)]);
        let opened = Reader.open("a.pdf", &bytes).unwrap();
        assert_eq!(opened.pages(), 2);
        assert_eq!(opened.size(0), (40.0, 20.0));
        assert_eq!(opened.size(1), (10.0, 30.0));
        let px = opened.draw(0, 40, 20).unwrap();
        let at = |x: usize, y: usize| &px[(y * 40 + x) * 4..][..4];
        assert_eq!(at(5, 10), [255, 0, 0, 255]);
        assert_eq!(at(35, 10), [0, 0, 0, 0]);
    }

    #[test]
    fn a_page_is_stretched_to_the_pixels_asked_for() {
        let opened = Reader.open("a.pdf", &pdf(&[(40, 20)])).unwrap();
        let px = opened.draw(0, 80, 10).unwrap();
        let at = |x: usize, y: usize| &px[(y * 80 + x) * 4..][..4];
        assert_eq!(px.len(), 80 * 10 * 4);
        assert_eq!(at(35, 5), [255, 0, 0, 255]);
        assert_eq!(at(45, 5), [0, 0, 0, 0]);
    }

    #[test]
    fn a_page_there_is_not_or_too_long_a_side_is_not_drawn() {
        let opened = Reader.open("a.pdf", &pdf(&[(40, 20)])).unwrap();
        assert_eq!(opened.draw(1, 40, 20), None);
        assert_eq!(opened.draw(0, 70_000, 1), None);
    }

    #[test]
    fn a_broken_document_does_not_open() {
        assert!(Reader.open("a.pdf", b"%PDF-1.4\nnothing").is_none());
    }
}
