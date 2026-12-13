//! Draws Lottie frames with ThorVG for the conformance gate.
//!
//! It reads a plan from standard input, one picture per line:
//!
//! ```text
//! <lottie.json>\t<frame>\t<width>\t<height>\t<out.png>
//! ```
//!
//! `frame` is the composition's own frame number (the one `ip` and `op` use);
//! ThorVG counts from the in point, so the tool subtracts it. Each picture is
//! written as straight-alpha RGBA on a transparent background. A line that
//! cannot be drawn prints `error\t<out.png>\t<why>` and the run goes on, so one
//! broken file costs one picture, not the run.

use std::ffi::CString;
use std::fs::File;
use std::io::{BufRead, BufWriter, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};
use dotlottie_rs::{ColorSpace, Player};

struct Line<'a> {
    file: &'a str,
    frame: f32,
    width: u32,
    height: u32,
    out: &'a str,
}

fn parse(line: &str) -> Result<Line<'_>> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [file, frame, width, height, out] = fields[..] else {
        bail!("expected 5 tab-separated fields, got {}", fields.len());
    };
    Ok(Line {
        file,
        frame: frame.parse().context("frame")?,
        width: width.parse().context("width")?,
        height: height.parse().context("height")?,
        out,
    })
}

/// The in point, which ThorVG's frame numbers start from.
fn in_point(json: &str) -> f32 {
    // A full parse would pull in a JSON crate for one number; the key is
    // top-level and the first `"ip"` in every exporter's output, but layers
    // have their own, so look only before the layer list.
    let head = json.split("\"layers\"").next().unwrap_or(json);
    head.split("\"ip\"")
        .nth(1)
        .and_then(|rest| {
            let rest = rest.trim_start().strip_prefix(':')?.trim_start();
            let end = rest
                .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | 'e' | 'E' | '+')))
                .unwrap_or(rest.len());
            rest[..end].parse().ok()
        })
        .unwrap_or(0.0)
}

fn draw(line: &Line<'_>) -> Result<()> {
    let json = std::fs::read_to_string(line.file).with_context(|| line.file.to_owned())?;
    let data = CString::new(json.as_bytes()).context("the file holds a NUL byte")?;
    let mut buffer = vec![0u32; (line.width * line.height) as usize];
    let mut player = Player::new();
    player
        .set_sw_target(
            &mut buffer,
            line.width,
            line.width,
            line.height,
            ColorSpace::ABGR8888S,
        )
        .map_err(|e| anyhow::anyhow!("set_sw_target: {e:?}"))?;
    player
        .load_animation_data(&data)
        .map_err(|e| anyhow::anyhow!("load: {e:?}"))?;
    let last = (player.total_frames() - 1.0).max(0.0);
    let frame = (line.frame - in_point(&json)).clamp(0.0, last);
    // ThorVG refuses to move to the frame it already shows, so the first
    // frame of a file is drawn where loading left the player.
    if (player.current_frame() - frame).abs() > f32::EPSILON {
        player
            .set_frame(frame)
            .map_err(|e| anyhow::anyhow!("set_frame({frame}): {e:?}"))?;
    }
    player
        .render()
        .map_err(|e| anyhow::anyhow!("render: {e:?}"))?;
    drop(player);

    // ABGR8888 is R, G, B, A in memory on a little-endian word.
    let bytes: Vec<u8> = buffer.iter().flat_map(|px| px.to_le_bytes()).collect();
    write_png(Path::new(line.out), line.width, line.height, &bytes)
}

fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = File::create(path).with_context(|| path.display().to_string())?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgba)?;
    Ok(())
}

fn main() -> Result<()> {
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let (mut drawn, mut failed) = (0usize, 0usize);
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let result = parse(&line).and_then(|l| draw(&l).map(|()| l.out.to_owned()));
        match result {
            Ok(path) => {
                drawn += 1;
                writeln!(out, "ok\t{path}")?;
            }
            Err(e) => {
                failed += 1;
                let target = line.rsplit('\t').next().unwrap_or(&line);
                writeln!(out, "error\t{target}\t{e:#}")?;
            }
        }
    }
    writeln!(out, "drawn {drawn}, failed {failed}")?;
    Ok(())
}
