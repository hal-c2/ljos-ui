//! The GLSL of the GL painter's own programs: the backdrops' blur and
//! glass (src/gl_backdrop.rs) and a blend group's composite
//! (src/gl_blend.rs).
//!
//! ljos_render has the shaders in WGSL, one source for wgpu, R's tests and
//! GL. naga translates them as the shell is built (build/glsl.rs, run by
//! build.rs), so a program that draws with GL alone carries no shader
//! translator.

/// The GLSL of one program and how its resources are bound.
#[derive(Debug)]
pub(crate) struct Text {
    pub(crate) vertex: &'static str,
    pub(crate) fragment: &'static str,
    /// Each uniform block's name and the buffer binding it takes.
    pub(crate) blocks: &'static [(&'static str, u32)],
    /// The combined samplers and the texture unit each reads.
    pub(crate) samplers: &'static [(&'static str, u32)],
}

/// Every program in one version of GLSL.
#[derive(Debug)]
pub(crate) struct Texts {
    pub(crate) blur_down: Text,
    pub(crate) blur_up: Text,
    pub(crate) glass: Text,
    pub(crate) blend: Text,
}

include!(concat!(env!("OUT_DIR"), "/glsl.rs"));

/// The programs for the GL that draws: ES 3.00 on GLES, 3.30 on desktop
/// GL.
pub(crate) fn texts(es: bool) -> &'static Texts {
    if es { &ES } else { &DESKTOP }
}

#[cfg(test)]
#[path = "../build/glsl.rs"]
mod glsl;

#[cfg(test)]
mod tests {
    use super::*;

    fn sources() -> glsl::Sources<'static> {
        glsl::Sources {
            blur: ljos_render::BLUR_WGSL,
            glass: ljos_render::GLASS_WGSL,
            blend: ljos_render::BLEND_WGSL,
        }
    }

    fn all(es: bool) -> [(&'static str, &'static Text); 4] {
        let t = texts(es);
        [
            ("blur_down", &t.blur_down),
            ("blur_up", &t.blur_up),
            ("glass", &t.glass),
            ("blend", &t.blend),
        ]
    }

    #[test]
    fn the_programs_carried_are_what_naga_writes_from_the_wgsl_now() {
        let owned = |bound: &[(&str, u32)]| -> Vec<(String, u32)> {
            bound.iter().map(|&(n, at)| (n.to_owned(), at)).collect()
        };
        for es in [true, false] {
            let written = glsl::texts(&sources(), es).expect("translates");
            for ((name, carried), (of, written)) in all(es).into_iter().zip(written) {
                assert_eq!(name, of);
                assert_eq!(carried.vertex, written.vertex, "{name}, es {es}");
                assert_eq!(carried.fragment, written.fragment, "{name}, es {es}");
                assert_eq!(owned(carried.blocks), written.blocks, "{name}, es {es}");
                assert_eq!(owned(carried.samplers), written.samplers, "{name}, es {es}");
            }
        }
    }

    #[test]
    fn two_builds_write_the_same_programs() {
        let once = glsl::rust(&sources()).expect("translates");
        assert_eq!(once, glsl::rust(&sources()).expect("translates"));
    }

    #[test]
    fn every_bound_block_and_sampler_is_in_its_programs_text() {
        for es in [false, true] {
            for (program, text) in all(es) {
                assert!(!text.blocks.is_empty(), "{program}, es {es}: no blocks");
                for (name, _) in text.blocks.iter().chain(text.samplers) {
                    assert!(
                        text.vertex.contains(name) || text.fragment.contains(name),
                        "{program}, es {es}: {name} is in neither shader's text"
                    );
                }
            }
        }
    }

    #[test]
    fn the_glass_counts_rows_from_the_top() {
        let es = "#version 300 es\n\nprecision highp float;\nprecision highp int;\n\nstruct V { vec4 position; };\nvoid main() {\n    V v = V(gl_FragCoord);\n}\n";
        let out = glsl::from_top(es);
        let declared = out
            .find("uniform highp float ljos_target_height;")
            .expect("declared");
        assert!(declared > out.find("precision highp int;").expect("kept"));
        assert!(declared < out.find("struct V").expect("kept"));
        assert!(out.contains(
            "V(vec4(gl_FragCoord.x, ljos_target_height - gl_FragCoord.y, gl_FragCoord.zw))"
        ));
    }

    #[test]
    fn each_program_reads_from_the_bindings_the_painter_fills() {
        let slots = |bound: &[(&str, u32)]| {
            let mut slots: Vec<u32> = bound.iter().map(|b| b.1).collect();
            slots.sort_unstable();
            slots
        };
        for es in [true, false] {
            let t = texts(es);
            for blur in [&t.blur_down, &t.blur_up] {
                assert_eq!(slots(blur.blocks), [0], "{:?}", blur.blocks);
                assert_eq!(slots(blur.samplers), [0], "{:?}", blur.samplers);
                assert!(blur.fragment.contains(blur.blocks[0].0));
                assert!(blur.fragment.contains(blur.samplers[0].0));
                assert!(blur.vertex.contains("gl_Position.yz = vec2(-gl_Position.y"));
            }
            let g = &t.glass;
            assert_eq!(slots(g.blocks), [0, 1], "{:?}", g.blocks);
            // The blurred picture on unit 0, the sharp one on unit 1, the
            // wider gaussian on 2.
            assert_eq!(slots(g.samplers), [0, 1, 2], "{:?}", g.samplers);
            assert!(g.fragment.contains(TARGET_HEIGHT));
            // Drawn onto the window as B0 placed it: not flipped.
            assert!(!g.vertex.contains("gl_Position.yz = vec2(-gl_Position.y"));
            assert_eq!(slots(t.blend.blocks), [0], "{:?}", t.blend.blocks);
            assert_eq!(slots(t.blend.samplers), [0, 1], "{:?}", t.blend.samplers);
            let head = if es {
                "#version 300 es"
            } else {
                "#version 330"
            };
            for (name, text) in all(es) {
                assert!(text.vertex.starts_with(head), "{name}");
                assert!(text.fragment.starts_with(head), "{name}");
            }
        }
    }
}
