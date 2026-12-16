//! What a device links to show text from a bake: open it, find a face,
//! lay text out (wrapped, elided, aligned) and hand each glyph's mask to a
//! renderer. Built for a target with no operating system, its `.text` and
//! `.rodata` are the code size of the baked text path
//! (docs/research/16-small-devices.md, "Baked glyphs"):
//!
//! ```text
//! cargo build -p ljos_glyphs --example device --no-default-features \
//!     --target riscv32imac-unknown-none-elf --profile small \
//!     --config 'profile.small.panic="abort"'
//! llvm-size -A <target>/riscv32imac-unknown-none-elf/small/examples/device
//! ```
//!
//! The bake is not in the program: a device maps it from its own flash
//! partition, so it is read here from an address the optimiser cannot see
//! through, and its size is the baker's report. On a host the example
//! only says how to build it.

#![cfg_attr(target_os = "none", no_std, no_main)]

#[cfg(not(target_os = "none"))]
fn main() {
    println!(
        "build for riscv32imac-unknown-none-elf without default features to measure the baked text path"
    );
}

#[cfg(target_os = "none")]
mod device {
    use core::alloc::{GlobalAlloc, Layout as AllocLayout};
    use core::cell::UnsafeCell;
    use core::hint::black_box;
    use core::panic::PanicInfo;
    use core::sync::atomic::{AtomicUsize, Ordering};

    use ljos_glyphs::{Align, Bake, Elide, Params, StyleKey, Wrap, lay_out};

    /// The heap a layout borrows from, bumped and never given back: the
    /// smallest allocator, so the measured code is the text path's.
    const HEAP: usize = 16 * 1024;

    struct Bump {
        memory: UnsafeCell<[u8; HEAP]>,
        next: AtomicUsize,
    }

    // SAFETY: memory is handed out once, by an atomic bump of `next`.
    unsafe impl Sync for Bump {}

    // SAFETY: each block is inside `memory`, aligned, and never handed out
    // twice.
    unsafe impl GlobalAlloc for Bump {
        unsafe fn alloc(&self, layout: AllocLayout) -> *mut u8 {
            let base = self.memory.get() as usize;
            let mut at = self.next.load(Ordering::Relaxed);
            loop {
                let start = (base + at).next_multiple_of(layout.align()) - base;
                let end = start + layout.size();
                if end > HEAP {
                    return core::ptr::null_mut();
                }
                match self
                    .next
                    .compare_exchange(at, end, Ordering::Relaxed, Ordering::Relaxed)
                {
                    Ok(_) => return (base + start) as *mut u8,
                    Err(now) => at = now,
                }
            }
        }

        unsafe fn dealloc(&self, _: *mut u8, _: AllocLayout) {}
    }

    #[global_allocator]
    static ALLOC: Bump = Bump {
        memory: UnsafeCell::new([0; HEAP]),
        next: AtomicUsize::new(0),
    };

    #[panic_handler]
    fn panic(_: &PanicInfo<'_>) -> ! {
        loop {
            core::hint::spin_loop();
        }
    }

    /// Where a device's flash maps the bake, and how long it is: opaque to
    /// the optimiser, as a partition table read at boot is.
    fn bake_bytes() -> &'static [u8] {
        let at = black_box(0x4200_0000_usize) as *const u8;
        let len = black_box(64 * 1024_usize);
        // SAFETY: never run; the program exists to be measured.
        unsafe { core::slice::from_raw_parts(at, len) }
    }

    /// Blend one glyph into a renderer's target: here, only its coverage
    /// is read, which is all a renderer takes from the bake.
    fn draw(text: &str, key: &StyleKey<'_>, params: &Params) -> u32 {
        let Ok(bake) = Bake::open(bake_bytes()) else {
            return 0;
        };
        let Some(face) = bake.find(key).or_else(|| bake.nearest(key)) else {
            return 0;
        };
        let layout = lay_out(&face, text, params);
        let mut ink = layout.missing;
        for mask in layout.masks() {
            for y in 0..mask.height {
                for x in 0..mask.width {
                    ink = ink.wrapping_add(u32::from(mask.at(x, y)));
                }
            }
            ink = ink.wrapping_add(mask.x as u32 ^ mask.y as u32);
        }
        ink
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn _start() -> ! {
        let key = StyleKey {
            family: "",
            weight: 400,
            italic: false,
            size_64: black_box(16 * 64),
        };
        let params = Params {
            width_64: Some(black_box(200 * 64)),
            wrap: black_box(Wrap::WordOrAnywhere),
            elide: black_box(Elide::Right),
            max_lines: black_box(3),
            align: black_box(Align::Center),
            ..Params::default()
        };
        let text = black_box("12:45 Meeting moved to room B-204");
        black_box(draw(text, &key, &params));
        loop {
            core::hint::spin_loop();
        }
    }
}
