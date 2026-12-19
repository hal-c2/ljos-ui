//! The probe behind E7's choice of renderer (docs/research/16-small-devices.md):
//! a 480 by 480 watch face drawn into 16-bit tiles by T (`own`) or by
//! vello_cpu without std (`vello`), never both in one device build.
//!
//! On `riscv32imac-unknown-none-elf` it is a program with no operating
//! system whose code and constant data are what the renderer weighs on a
//! device (`.text` and `.rodata`, against a build with neither renderer).
//! On the host it prints each renderer's heap high-water mark and time, for
//! the whole frame and for the frame where only the seconds dot moved.
//!
//! Text comes as alpha masks baked ahead of time, as a device has it: no
//! font is read, so the glyphs are placeholders of the right size and ink.

#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]
// Each build has one renderer, or none, so parts go unused in the others.
#![allow(dead_code)]

extern crate alloc;

use alloc::sync::Arc;
use alloc::vec::Vec;
use core::alloc::{GlobalAlloc, Layout};
use core::sync::atomic::{AtomicUsize, Ordering};

use ljos_render::kurbo::{Affine, BezPath, Rect, RoundedRect, Shape, Vec2};
use ljos_render::peniko::{Blob, FontData};
use ljos_render::{
    AlphaMask, FillRule, FrameSnapshot, GlyphMask, GlyphMasks, GlyphRun, PixelRect,
    PositionedGlyph, frame_damage,
};

#[path = "../../../crates/ljos_render/tests/it/dial.rs"]
mod dial;

#[cfg(feature = "vello")]
mod vello;

/// Counts the bytes held and the most ever held at once.
struct Counting<A>(A);

static HELD: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl<A: GlobalAlloc> GlobalAlloc for Counting<A> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { self.0.alloc(layout) };
        if !p.is_null() {
            let now = HELD.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
            PEAK.fetch_max(now, Ordering::Relaxed);
        }
        p
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { self.0.dealloc(ptr, layout) };
        HELD.fetch_sub(layout.size(), Ordering::Relaxed);
    }
}

#[cfg(not(target_os = "none"))]
#[global_allocator]
static ALLOC: Counting<std::alloc::System> = Counting(std::alloc::System);

#[cfg(target_os = "none")]
#[global_allocator]
static ALLOC: Counting<Bump> = Counting(Bump);

/// A heap that never frees, over a static array: enough to link and run
/// one frame, and no allocator's code in the sizes measured.
#[cfg(target_os = "none")]
struct Bump;

#[cfg(target_os = "none")]
const HEAP: usize = 1 << 20;

#[cfg(target_os = "none")]
static mut ARENA: [u8; HEAP] = [0; HEAP];

#[cfg(target_os = "none")]
static NEXT: AtomicUsize = AtomicUsize::new(0);

#[cfg(target_os = "none")]
unsafe impl GlobalAlloc for Bump {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let base = core::ptr::addr_of_mut!(ARENA).cast::<u8>();
        let mut at = NEXT.load(Ordering::Relaxed);
        loop {
            let start = (base as usize + at).next_multiple_of(layout.align()) - base as usize;
            let end = start + layout.size();
            if end > HEAP {
                return core::ptr::null_mut();
            }
            match NEXT.compare_exchange(at, end, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => return unsafe { base.add(start) },
                Err(seen) => at = seen,
            }
        }
    }

    unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
}

/// The runtime's locks (`ljos_runtime::sync`) take a critical section
/// without std, which the host of a device supplies, as its board would by
/// masking interrupts. The probe runs on one thread with no interrupts, so
/// entering one has nothing to do: what it costs a board is not the
/// renderer's.
struct OneThread;
critical_section::set_impl!(OneThread);
// SAFETY: one thread and no interrupt handlers touch the guarded data.
unsafe impl critical_section::Impl for OneThread {
    unsafe fn acquire() -> critical_section::RawRestoreState {}
    unsafe fn release(_: critical_section::RawRestoreState) {}
}

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop();
    }
}

/// The face's three lines of text, in placeholder glyphs `1..=11`.
fn text() -> Vec<(Arc<GlyphRun>, Vec2)> {
    let font = FontData::new(Blob::new(Arc::new(Vec::<u8>::new())), 0);
    let line = |n: u32, size: f32, at: Vec2| {
        let glyphs = (0..n)
            .map(|i| PositionedGlyph {
                id: 1 + i % 11,
                x: i as f32 * size * 0.6,
                y: 0.0,
            })
            .collect();
        let s = f64::from(size);
        let bounds = Rect::new(-s, -1.5 * s, f64::from(n) * s, s);
        (
            Arc::new(GlyphRun::new(font.clone(), size, glyphs, 0.0, bounds)),
            at,
        )
    };
    alloc::vec![
        line(5, 64.0, Vec2::new(150.0, 200.0)),
        line(6, 18.0, Vec2::new(205.0, 120.0)),
        line(11, 17.0, Vec2::new(212.0, 338.0)),
    ]
}

/// The placeholder glyph `id` at `size` pixels: a ring as tall as a digit,
/// its width depending on the glyph.
fn glyph_outline(id: u32, size: f64) -> BezPath {
    let w = size * (0.36 + 0.02 * f64::from(id % 5));
    let outer = RoundedRect::new(size * 0.06, -size * 0.72, size * 0.06 + w, 0.0, size * 0.14);
    let stem = (size * 0.09).max(1.0);
    let inner = RoundedRect::new(
        outer.rect().x0 + stem,
        outer.rect().y0 + stem,
        outer.rect().x1 - stem,
        outer.rect().y1 - stem,
        size * 0.06,
    );
    let mut p = outer.to_path(0.1);
    p.extend(inner.to_path(0.1));
    p
}

/// Masks baked for the sizes the face uses, at a whole-pixel phase: a
/// device keeps one mask a glyph and size.
pub struct Baked {
    masks: Vec<(u32, u32, AlphaMask)>,
}

impl Default for Baked {
    fn default() -> Self {
        Self::new()
    }
}

impl Baked {
    pub fn new() -> Self {
        let mut masks = Vec::new();
        for size in [64_u32, 18, 17] {
            for id in 1..=11 {
                let path = glyph_outline(id, f64::from(size));
                let mask = AlphaMask::of_path(&path, Affine::IDENTITY, FillRule::EvenOdd);
                masks.push((id, size, mask));
            }
        }
        Self { masks }
    }

    pub fn get(&self, id: u32, size_px: f32) -> Option<&AlphaMask> {
        let size = (size_px + 0.5) as u32;
        self.masks
            .iter()
            .find(|(i, s, _)| *i == id && *s == size)
            .map(|(_, _, m)| m)
    }
}

impl GlyphMasks for Baked {
    fn mask(
        &mut self,
        _: &GlyphRun,
        glyph: u32,
        size_px: f32,
        _: [f32; 2],
    ) -> Option<GlyphMask<'_>> {
        self.get(glyph, size_px).map(|m| m.as_glyph([0, 0]))
    }
}

/// The face before and after the seconds dot moves, and the pixels that
/// differ.
pub struct Frames {
    pub before: Arc<FrameSnapshot>,
    pub now: Arc<FrameSnapshot>,
    pub damage: Vec<PixelRect>,
}

pub const SIDE: u32 = 480;

pub fn frames() -> Frames {
    let mut face = dial::dial(&text(), dial::icon());
    let before = face.tree.compose(dial::Dial::viewport(), 1);
    face.set_seconds(7);
    let now = face.tree.compose(dial::Dial::viewport(), 2);
    let damage = frame_damage(&before, &now, 1.0, SIDE, SIDE);
    Frames {
        before,
        now,
        damage,
    }
}

/// Lines a band holds: what the panel is sent at a time.
pub const BAND_LINES: u32 = 16;

/// Draws `damage` of `snap` with the renderer the build has, a band of
/// lines at a time, into `band`.
pub trait Draw {
    fn draw(&mut self, snap: &FrameSnapshot, damage: &[PixelRect], band: &mut [u16]);
}

/// Neither renderer: what the scene and compose weigh alone.
pub struct Nothing;

impl Draw for Nothing {
    fn draw(&mut self, snap: &FrameSnapshot, _: &[PixelRect], band: &mut [u16]) {
        band[0] = snap.items.len() as u16;
    }
}

/// Each band of lines the damage meets, and the damage within it.
pub fn bands(damage: &[PixelRect]) -> impl Iterator<Item = (PixelRect, Vec<PixelRect>)> + '_ {
    (0..SIDE).step_by(BAND_LINES as usize).filter_map(move |y| {
        let band = PixelRect {
            x: 0,
            y,
            width: SIDE,
            height: BAND_LINES.min(SIDE - y),
        };
        let parts: Vec<PixelRect> = damage
            .iter()
            .filter_map(|d| {
                let y0 = d.y.max(band.y);
                let y1 = (d.y + d.height).min(band.y + band.height);
                (y1 > y0).then_some(PixelRect {
                    x: d.x,
                    y: y0,
                    width: d.width,
                    height: y1 - y0,
                })
            })
            .collect();
        (!parts.is_empty()).then_some((band, parts))
    })
}

#[cfg(feature = "own")]
pub mod own {
    use super::*;
    use ljos_render::{FrameView, Rgb565Target, TileRenderer};

    pub struct Own(pub TileRenderer<Baked>);

    impl Default for Own {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Own {
        pub fn new() -> Self {
            Self(TileRenderer::new(Baked::new()))
        }
    }

    impl Draw for Own {
        fn draw(&mut self, snap: &FrameSnapshot, damage: &[PixelRect], band: &mut [u16]) {
            let view = FrameView::new(snap, 1.0);
            for (area, parts) in bands(damage) {
                let mut target = Rgb565Target::new(band, SIDE as usize, area).expect("a band");
                self.0.render(&view, &parts, &mut target);
                core::hint::black_box(&band);
            }
        }
    }
}

#[cfg(target_os = "none")]
static mut BAND: [u16; (SIDE * BAND_LINES) as usize] = [0; (SIDE * BAND_LINES) as usize];

#[cfg(target_os = "none")]
#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let f = frames();
    // SAFETY: the only reference to the band, on the only thread.
    let band = unsafe { &mut *core::ptr::addr_of_mut!(BAND) };
    let whole = [PixelRect::whole(SIDE, SIDE)];
    #[cfg(feature = "own")]
    let mut r = own::Own::new();
    #[cfg(all(feature = "vello", not(feature = "own")))]
    let mut r = vello::Vello::new();
    #[cfg(not(any(feature = "own", feature = "vello")))]
    let mut r = Nothing;
    r.draw(&f.before, &whole, band);
    r.draw(&f.now, &f.damage, band);
    core::hint::black_box(band);
    loop {
        core::hint::spin_loop();
    }
}

#[cfg(not(target_os = "none"))]
fn main() {
    use std::time::Instant;

    let f = frames();
    let damaged: u64 = f.damage.iter().map(PixelRect::area).sum();
    println!(
        "damage when the seconds dot moves: {} rectangles, {damaged} pixels",
        f.damage.len()
    );
    let whole = [PixelRect::whole(SIDE, SIDE)];

    // Both renderers hold the baked masks in their heap below; a device keeps
    // them in flash, so this much of each high-water mark is not the
    // renderer's.
    let start = HELD.load(Ordering::Relaxed);
    let masks = Baked::new();
    let mask_bytes = HELD.load(Ordering::Relaxed) - start;
    drop(masks);
    println!("glyph masks, in each renderer's heap below: {mask_bytes} B");

    // The heap a fresh renderer reaches on its first frame, buffers and all,
    // and the median time of a frame once warm.
    fn measure<D: Draw>(
        name: &str,
        make: impl Fn() -> D,
        snap: &FrameSnapshot,
        damage: &[PixelRect],
        label: &str,
    ) {
        let mut band = std::vec![0_u16; (SIDE * BAND_LINES) as usize];
        let start = HELD.load(Ordering::Relaxed);
        PEAK.store(start, Ordering::Relaxed);
        let mut r = make();
        r.draw(snap, damage, &mut band);
        let peak = PEAK.load(Ordering::Relaxed) - start;
        let kept = HELD.load(Ordering::Relaxed) - start;
        let mut times = Vec::new();
        for _ in 0..21 {
            let t = Instant::now();
            r.draw(snap, damage, &mut band);
            times.push(t.elapsed());
        }
        times.sort();
        println!(
            "{name:>5} {label:>6}: heap high-water {peak:>7} B, kept {kept:>7} B, {:>9.3} ms",
            times[times.len() / 2].as_secs_f64() * 1e3
        );
    }

    #[cfg(feature = "own")]
    {
        measure("T", own::Own::new, &f.before, &whole, "frame");
        measure("T", own::Own::new, &f.now, &f.damage, "damage");
    }
    #[cfg(feature = "vello")]
    {
        measure("vello", vello::Vello::new, &f.before, &whole, "frame");
        measure("vello", vello::Vello::new, &f.now, &f.damage, "damage");
    }
    measure("none", || Nothing, &f.before, &whole, "frame");
}
