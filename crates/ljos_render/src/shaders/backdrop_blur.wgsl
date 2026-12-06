// The blur behind a BackdropEffect (ARCHITECTURE.md section 7.1.1): the
// dual filter, a halving pass and a doubling pass, run `BlurPlan::levels`
// times each way.
//
// Sources: the dual filter ("dual kawase") as Marius Bjørge describes it in
// "Bandwidth-Efficient Rendering", SIGGRAPH 2015 (the talk's slides: the tap
// pattern and weights); crates/ljos_render/src/backdrop.rs, `blur_plan`,
// which says how many levels and what offset. No implementation was read.
//
// Bindings, the same in both passes:
//   0: `Pass`, from `backdrop::blur_pass_uniforms`;
//   1: the picture read, premultiplied;
//   2: a linear sampler that clamps at the edges.
// The target is the next level: half the source's size going down, twice
// it going up. Draw three vertices, no buffers.

struct Pass {
    // Half a pixel of the target, in the source's texture coordinates.
    half_pixel: vec2<f32>,
    // How far the taps spread, in those half pixels (`BlurPlan::offset`).
    offset: f32,
    _pad: f32,
}

@group(0) @binding(0) var<uniform> pass_: Pass;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var source_sampler: sampler;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// One triangle that covers the target: (0,0), (2,0), (0,2) in uv.
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> Varyings {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var out: Varyings;
    out.position = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.uv = uv;
    return out;
}

fn tap(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(source, source_sampler, uv, 0.0);
}

// Going down: the centre four times and the four diagonal corners, each a
// bilinear read that averages four source pixels.
@fragment
fn fs_down(in: Varyings) -> @location(0) vec4<f32> {
    let d = pass_.half_pixel * pass_.offset;
    var sum = tap(in.uv) * 4.0;
    sum += tap(in.uv - d);
    sum += tap(in.uv + d);
    sum += tap(in.uv + vec2<f32>(d.x, -d.y));
    sum += tap(in.uv - vec2<f32>(d.x, -d.y));
    return sum / 8.0;
}

// Going up: four reads on the axes two half pixels out, and four diagonal
// reads one half pixel out weighed twice: a tent that hides the blocks the
// halvings left.
@fragment
fn fs_up(in: Varyings) -> @location(0) vec4<f32> {
    let d = pass_.half_pixel * pass_.offset;
    var sum = tap(in.uv + vec2<f32>(-d.x * 2.0, 0.0));
    sum += tap(in.uv + vec2<f32>(d.x * 2.0, 0.0));
    sum += tap(in.uv + vec2<f32>(0.0, -d.y * 2.0));
    sum += tap(in.uv + vec2<f32>(0.0, d.y * 2.0));
    sum += tap(in.uv + vec2<f32>(-d.x, -d.y)) * 2.0;
    sum += tap(in.uv + vec2<f32>(d.x, -d.y)) * 2.0;
    sum += tap(in.uv + vec2<f32>(-d.x, d.y)) * 2.0;
    sum += tap(in.uv + vec2<f32>(d.x, d.y)) * 2.0;
    return sum / 12.0;
}
