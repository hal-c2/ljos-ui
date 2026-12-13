// The composite pass of a blend group (crates/ljos_render/src/blend.rs):
// the group, drawn into a layer of its own, mixed with a copy of what lay
// beneath it by the group's mode and laid over it, source-over.
//
// Sources: W3C, Compositing and Blending Level 1, §5.1 (the general
// formula), §5.8 and §5.9 (the modes), §9.1.1 (plus-lighter). The
// functions follow `BlendMode::mix` and `BlendMode::composite` line by
// line; a change to one is a change to both.
//
// Bindings:
//   0: `Blend`, from `blend::blend_uniforms`;
//   1: the layer the group was drawn into, of the target's size,
//      premultiplied;
//   2: the copy of the target beneath the group, from `origin` on,
//      premultiplied.
// The pass draws three vertices with no buffers, scissored to the group,
// and replaces what is there: its output is the whole result.

struct Blend {
    // Where the copy starts, in the target's pixels.
    origin: vec2<f32>,
    mode: u32,
    _pad: u32,
}

@group(0) @binding(0) var<uniform> blend: Blend;
@group(0) @binding(1) var layer: texture_2d<f32>;
@group(0) @binding(2) var beneath: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
}

fn screen(b: vec3<f32>, s: vec3<f32>) -> vec3<f32> {
    return b + s - b * s;
}

fn hard_light(b: vec3<f32>, s: vec3<f32>) -> vec3<f32> {
    return select(screen(b, 2.0 * s - 1.0), b * 2.0 * s, s <= vec3<f32>(0.5));
}

fn color_dodge(b: f32, s: f32) -> f32 {
    if b <= 0.0 {
        return 0.0;
    }
    if s >= 1.0 {
        return 1.0;
    }
    return min(1.0, b / (1.0 - s));
}

fn color_burn(b: f32, s: f32) -> f32 {
    if b >= 1.0 {
        return 1.0;
    }
    if s <= 0.0 {
        return 0.0;
    }
    return 1.0 - min(1.0, (1.0 - b) / s);
}

fn soft_light(b: f32, s: f32) -> f32 {
    if s <= 0.5 {
        return b - (1.0 - 2.0 * s) * b * (1.0 - b);
    }
    var d = sqrt(b);
    if b <= 0.25 {
        d = ((16.0 * b - 12.0) * b + 4.0) * b;
    }
    return b + (2.0 * s - 1.0) * (d - b);
}

fn lum(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.3, 0.59, 0.11));
}

fn clip_color(c_in: vec3<f32>) -> vec3<f32> {
    var c = c_in;
    let l = lum(c);
    let n = min(min(c.r, c.g), c.b);
    let x = max(max(c.r, c.g), c.b);
    if n < 0.0 {
        c = l + (c - l) * l / (l - n);
    }
    if x > 1.0 {
        c = l + (c - l) * (1.0 - l) / (x - l);
    }
    return c;
}

fn set_lum(c: vec3<f32>, l: f32) -> vec3<f32> {
    return clip_color(c + (l - lum(c)));
}

fn sat(c: vec3<f32>) -> f32 {
    return max(max(c.r, c.g), c.b) - min(min(c.r, c.g), c.b);
}

fn set_sat(c: vec3<f32>, s: f32) -> vec3<f32> {
    let lo = min(min(c.r, c.g), c.b);
    let hi = max(max(c.r, c.g), c.b);
    if hi <= lo {
        return vec3<f32>(0.0);
    }
    // Each channel scaled from the smallest to the largest: the largest
    // becomes `s`, the smallest 0, the middle one its share of the way.
    return (c - lo) * s / (hi - lo);
}

fn mix_by(mode: u32, b: vec3<f32>, s: vec3<f32>) -> vec3<f32> {
    switch mode {
        case 1u: { return b * s; }
        case 2u: { return screen(b, s); }
        case 3u: { return hard_light(s, b); }
        case 4u: { return min(b, s); }
        case 5u: { return max(b, s); }
        case 6u: {
            return vec3<f32>(color_dodge(b.r, s.r), color_dodge(b.g, s.g), color_dodge(b.b, s.b));
        }
        case 7u: {
            return vec3<f32>(color_burn(b.r, s.r), color_burn(b.g, s.g), color_burn(b.b, s.b));
        }
        case 8u: { return hard_light(b, s); }
        case 9u: {
            return vec3<f32>(soft_light(b.r, s.r), soft_light(b.g, s.g), soft_light(b.b, s.b));
        }
        case 10u: { return abs(b - s); }
        case 11u: { return b + s - 2.0 * b * s; }
        case 12u: { return set_lum(set_sat(s, sat(b)), lum(b)); }
        case 13u: { return set_lum(set_sat(b, sat(s)), lum(b)); }
        case 14u: { return set_lum(s, lum(b)); }
        case 15u: { return set_lum(b, lum(s)); }
        default: { return s; }
    }
}

fn straight(c: vec4<f32>) -> vec3<f32> {
    if c.a <= 0.0 {
        return vec3<f32>(0.0);
    }
    return clamp(c.rgb / c.a, vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(p.xy);
    let src = textureLoad(layer, at, 0);
    let dst = textureLoad(beneath, at - vec2<i32>(blend.origin), 0);
    if blend.mode == 16u {
        return min(src + dst, vec4<f32>(1.0));
    }
    let mixed = mix_by(blend.mode, straight(dst), straight(src));
    let rgb = src.rgb * (1.0 - dst.a) + dst.rgb * (1.0 - src.a) + src.a * dst.a * mixed;
    return vec4<f32>(rgb, src.a + dst.a - src.a * dst.a);
}
