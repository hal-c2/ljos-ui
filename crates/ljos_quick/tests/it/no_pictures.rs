//! A build without a picture reader's feature refuses a picture of that
//! format by name, told by its bytes as ever, so the error says what is
//! missing rather than calling the file corrupt
//! (docs/research/14-tree-shaking.md S5b). PNG is always read.
#![cfg_attr(
    all(
        feature = "svg",
        feature = "jpeg",
        feature = "webp",
        feature = "gif",
        feature = "tiff"
    ),
    allow(dead_code, unused_imports)
)]

use crate::common;

use common::*;
use ljos_engine::{Engine, LogLevel};
use ljos_quick::{ImageStore, image_status};

/// What showing `bytes` registered as `name` warns, after checking that
/// the Image is in error.
fn refused(name: &str, bytes: Vec<u8>) -> Vec<String> {
    let e = engine();
    ImageStore::of(&e).register_resource(&format!("file:///{name}"), bytes);
    let root = load(
        &e,
        &format!(
            r#"
import QtQuick
Item {{
    Image {{ objectName: "picture"; source: "{name}" }}
}}
"#
        ),
    );
    let picture = find(&e, root, "picture");
    assert_eq!(num(&e, picture, "status") as i32, image_status::ERROR);
    warnings(&e)
}

fn warnings(e: &Engine) -> Vec<String> {
    e.take_log()
        .into_iter()
        .filter(|l| l.level >= LogLevel::Warning)
        .map(|l| l.message)
        .collect()
}

fn says(name: &str, format: &str, feature: &str) -> [String; 1] {
    [format!(
        "file:///Main.qml:4:5: QML Image: Error decoding: file:///{name}: this build reads no {format} pictures (the `{feature}` feature is off)"
    )]
}

#[test]
#[cfg(not(feature = "svg"))]
fn without_svg_a_drawing_is_refused_by_name() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"/>"#;
    assert_eq!(
        refused("logo.svg", svg.to_vec()),
        says("logo.svg", "SVG", "svg")
    );
}

#[test]
#[cfg(not(feature = "jpeg"))]
fn without_jpeg_a_photo_is_refused_by_its_bytes_whatever_its_name() {
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, 90)
        .encode(&[0; 4 * 2 * 3], 4, 2, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    // The name lies on purpose: the bytes tell the format.
    assert_eq!(
        refused("photo.png", jpeg),
        says("photo.png", "JPEG", "jpeg")
    );
}

#[test]
#[cfg(not(feature = "gif"))]
fn without_gif_an_animation_is_refused_by_name() {
    let mut gif = Vec::new();
    {
        let mut enc = gif::Encoder::new(&mut gif, 1, 1, &[0, 0, 0]).unwrap();
        let frame = gif::Frame {
            width: 1,
            height: 1,
            buffer: std::borrow::Cow::Owned(vec![0]),
            ..gif::Frame::default()
        };
        enc.write_frame(&frame).unwrap();
    }
    assert_eq!(refused("dot.gif", gif), says("dot.gif", "GIF", "gif"));
}

#[test]
#[cfg(not(feature = "tiff"))]
fn without_tiff_a_scan_is_refused_by_name() {
    // A little-endian TIFF header: what tells the format.
    let tiff = b"II*\0\x08\0\0\0\0\0".to_vec();
    assert_eq!(refused("scan.tif", tiff), says("scan.tif", "TIFF", "tiff"));
}

#[test]
#[cfg(not(feature = "webp"))]
fn without_webp_a_webp_is_refused_by_name() {
    let mut webp = b"RIFF\x1a\0\0\0WEBPVP8L\x0d\0\0\0\x2f\0\0\0".to_vec();
    webp.extend_from_slice(&[0; 10]);
    assert_eq!(
        refused("tile.webp", webp),
        says("tile.webp", "WebP", "webp")
    );
}

#[test]
fn a_png_is_read_whatever_the_build() {
    let mut png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png, 2, 1);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .unwrap()
            .write_image_data(&[255; 8])
            .unwrap();
    }
    let e = engine();
    ImageStore::of(&e).register_resource("file:///dot.png", png);
    let root = load(
        &e,
        r#"
import QtQuick
Item {
    Image { objectName: "picture"; source: "dot.png" }
}
"#,
    );
    let picture = find(&e, root, "picture");
    assert_eq!(num(&e, picture, "status") as i32, image_status::READY);
    assert!(warnings(&e).is_empty());
}
