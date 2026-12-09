// The glass of a BackdropEffect (ARCHITECTURE.md section 7.1.1): the
// composite pass that reads the blurred picture of what lies beneath and
// draws the material over the target.
//
// Sources, for what it should look like (no implementation of it was read):
// Apple's Human Interface Guidelines, "Materials"; the SwiftUI
// `glassEffect(_:in:)` and `GlassEffectContainer` pages; WWDC25 sessions 219
// and 323 (their prose on lensing, highlights and merging); Microsoft's
// "Acrylic material" page (grain); the signed distance of a rounded box and
// the polynomial smooth minimum as standard geometry.
//
// It is `glass_cpu` and `shade` in crates/ljos_render/src/backdrop.rs, step
// for step: that is the reference this is held to, and a change to one is
// a change to the other. `Glass` is `glass_uniforms`, member for member.
//
// Bindings:
//   0: `Glass`, from `backdrop::glass_uniforms`;
//   1: the blurred picture of what lies beneath, premultiplied, covering
//      `Glass::captured` (any 1×1 texture for the opaque tier);
//   2: a linear sampler that clamps at the edges;
//   3: `Quad`, from `backdrop::quad_uniforms`: where to draw;
//   4: the sharp picture of what lies beneath, covering the same; read only
//      where the clarity is above 0 (the blurred one serves when nothing is
//      blurred);
//   5: the frost's wider gaussian, covering the same; read only where
//      `frost.x` is above 0 (the blurred one serves otherwise).
// Blend premultiplied source-over: one, one minus source alpha. Draw six
// vertices, no buffers.

struct Glass {
    // Device pixel to the item's coordinates: x = dot(xyz, (px, py, 1)).
    to_local_x: vec4<f32>,
    to_local_y: vec4<f32>,
    // The item's directions on the screen: (a, c, b, d) of the linear part.
    to_device_linear: vec4<f32>,
    // The captured picture: x, y, width, height, device pixels.
    captured: vec4<f32>,
    // smooth (item units), device pixels per item unit, shape count, tier
    // (0 full, 1 blur only, 2 opaque).
    params0: vec4<f32>,
    // blur (device px), saturation, brightness, noise.
    params1: vec4<f32>,
    // lensing (device px; negative reads inward), edge (device px),
    // dispersion, rim.
    params2: vec4<f32>,
    // light direction x, y, highlight, opacity.
    params3: vec4<f32>,
    // rim width (device px), the rim's opposite side, tone knee, tone slope.
    params4: vec4<f32>,
    // spill, its width (device px), clarity, tone width.
    params5: vec4<f32>,
    // rim spike, its width (device px), the sharp picture's tap spread
    // (device px), the lens's fall-off.
    params6: vec4<f32>,
    // the chroma's share of the tone curve's scale (`Material::tone_chroma`).
    params7: vec4<f32>,
    // highlight centre x, y (item units), its radius (item units), border
    // width (device px).
    highlight: vec4<f32>,
    // Premultiplied colours.
    tint: vec4<f32>,
    fill: vec4<f32>,
    contrast_fill: vec4<f32>,
    opaque: vec4<f32>,
    border_color: vec4<f32>,
    // offset x, y and blur, item units; the sides' share.
    shadow: vec4<f32>,
    shadow_color: vec4<f32>,
    // The wider gaussian's share of the frost (`Material::tail`), the lens
    // profile's knot count, then the saturation luma's red and blue
    // weights (`Material::saturation_luma`; green is what is left).
    frost: vec4<f32>,
    // `LensProfile::knots`.
    lens_profile: array<vec4<f32>, 2>,
    // Per shape: rect (x0, y0, x1, y1), then radii (tl, tr, br, bl).
    shapes: array<vec4<f32>, 16>,
}

struct Quad {
    // Device pixels: x0, y0, x1, y1.
    rect: vec4<f32>,
    // The target's width and height in device pixels.
    viewport: vec4<f32>,
}

@group(0) @binding(0) var<uniform> glass: Glass;
@group(0) @binding(1) var beneath: texture_2d<f32>;
@group(0) @binding(2) var beneath_sampler: sampler;
@group(0) @binding(3) var<uniform> quad: Quad;
@group(0) @binding(4) var sharp: texture_2d<f32>;
@group(0) @binding(5) var wide: texture_2d<f32>;

// How much further red reads than green at full dispersion:
// `backdrop::DISPERSION`.
const DISPERSION: f32 = 0.35;
// `backdrop::RIM_REACH`.
const RIM_REACH: f32 = 7.0;
// `backdrop::LENS_ROUNDING`.
const LENS_ROUNDING: f32 = 1.05;

struct Varyings {
    @builtin(position) position: vec4<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> Varyings {
    // Two triangles: 0 1 2, 2 1 3 of the corners (x0,y0) (x1,y0) (x0,y1)
    // (x1,y1).
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    let t = corners[i];
    let p = mix(quad.rect.xy, quad.rect.zw, t);
    var out: Varyings;
    out.position = vec4<f32>(
        p.x / quad.viewport.x * 2.0 - 1.0,
        1.0 - p.y / quad.viewport.y * 2.0,
        0.0,
        1.0,
    );
    return out;
}

// ---------------------------------------------------------------------------
// The shape.

fn rounded_box_distance(p: vec2<f32>, rect: vec4<f32>, radii: vec4<f32>) -> f32 {
    let c = (rect.xy + rect.zw) * 0.5;
    let half_size = (rect.zw - rect.xy) * 0.5;
    let q = p - c;
    // tl, tr, br, bl by the quadrant q lies in.
    var radius: f32;
    if (q.x >= 0.0) {
        radius = select(radii.y, radii.z, q.y >= 0.0);
    } else {
        radius = select(radii.x, radii.w, q.y >= 0.0);
    }
    radius = clamp(radius, 0.0, max(min(half_size.x, half_size.y), 0.0));
    let d = abs(q) - half_size + vec2<f32>(radius);
    let outside = length(max(d, vec2<f32>(0.0)));
    let inside = min(max(d.x, d.y), 0.0);
    return outside + inside - radius;
}

fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    if (k <= 0.0) {
        return min(a, b);
    }
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

fn field_distance(p: vec2<f32>) -> f32 {
    return field_distance_rounded(p, 0.0);
}

// `Field::distance_rounded`: every corner rounded by at least `min_radius`
// (item units).
fn field_distance_rounded(p: vec2<f32>, min_radius: f32) -> f32 {
    let count = u32(glass.params0.z);
    let k = glass.params0.x;
    var d = 1e30;
    for (var i = 0u; i < count; i++) {
        let radii = max(glass.shapes[2u * i + 1u], vec4<f32>(min_radius));
        let sd = rounded_box_distance(p, glass.shapes[2u * i], radii);
        d = select(smooth_min(d, sd, k), sd, i == 0u);
    }
    return d;
}

// `Field::gradient`.
fn field_gradient(p: vec2<f32>) -> vec2<f32> {
    let h = 0.5;
    return vec2<f32>(
        field_distance(p + vec2<f32>(h, 0.0)) - field_distance(p - vec2<f32>(h, 0.0)),
        field_distance(p + vec2<f32>(0.0, h)) - field_distance(p - vec2<f32>(0.0, h)),
    ) / (2.0 * h);
}

fn field_normal(p: vec2<f32>) -> vec2<f32> {
    let n = field_gradient(p);
    let len = length(n);
    return select(vec2<f32>(0.0), n / len, len > 1e-9);
}

// `Field::normal_rounded`: the direction the lens bends along.
fn field_normal_rounded(p: vec2<f32>, min_radius: f32) -> vec2<f32> {
    let h = 0.5;
    let n = vec2<f32>(
        field_distance_rounded(p + vec2<f32>(h, 0.0), min_radius)
            - field_distance_rounded(p - vec2<f32>(h, 0.0), min_radius),
        field_distance_rounded(p + vec2<f32>(0.0, h), min_radius)
            - field_distance_rounded(p - vec2<f32>(0.0, h), min_radius),
    );
    let len = length(n);
    return select(vec2<f32>(0.0), n / len, len > 1e-9);
}

// `backdrop::MIN_SLOPE`.
const MIN_SLOPE: f32 = 0.05;

// `Field::edge_distance`: the field's value `d` at `p` over its slope,
// where a smooth union blends two shapes.
fn field_edge_distance(p: vec2<f32>, d: f32) -> f32 {
    if (glass.params0.x <= 0.0 || u32(glass.params0.z) < 2u) {
        return d;
    }
    return d / max(length(field_gradient(p)), MIN_SLOPE);
}

// `backdrop::NECK_DARK` and `NECK_LIT`.
const NECK_DARK: f32 = 0.1;
const NECK_LIT: f32 = 0.6;

// `backdrop::neck_light`: how much of the outline's light a point keeps,
// fading where a smooth union pinches two shapes into a neck.
fn neck_light(p: vec2<f32>) -> f32 {
    if (glass.params0.x <= 0.0 || u32(glass.params0.z) < 2u) {
        return 1.0;
    }
    let slope = length(field_gradient(p));
    return clamp((slope - NECK_DARK) / (NECK_LIT - NECK_DARK), 0.0, 1.0);
}

// ---------------------------------------------------------------------------
// Colour.

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

fn straight(p: vec4<f32>) -> vec3<f32> {
    return select(vec3<f32>(0.0), p.rgb / p.a, p.a > 0.0);
}

// `src` over `dst`, both premultiplied.
fn over(dst: vec4<f32>, src: vec4<f32>) -> vec4<f32> {
    return src + dst * (1.0 - src.a);
}

// `backdrop::tone`, on a luma; its width is already clamped.
fn tone(v: f32) -> f32 {
    let knee = glass.params4.z;
    let slope = glass.params4.w;
    let width = glass.params5.w;
    let lo = knee - width * 0.5;
    let hi = knee + width * 0.5;
    let x = max(v - lo, 0.0);
    let bend = v + (slope - 1.0) * x * x / (2.0 * width);
    let line = knee + (v - knee) * slope;
    return select(select(bend, v, v <= lo), line, v >= hi);
}

// `backdrop::rim_profile`.
fn rim_profile(t_in: f32) -> f32 {
    let t = max(t_in, 0.0);
    if (t >= RIM_REACH) {
        return 0.0;
    }
    let x = min(t / 1.4, 1.0);
    let core = 1.0 - x * x * (3.0 - 2.0 * x);
    let tail = 1.0 - t / RIM_REACH;
    return 0.75 * core + 0.25 * tail * tail;
}

fn colour(c_in: vec3<f32>) -> vec3<f32> {
    let saturation = glass.params1.y;
    let brightness = glass.params1.z;
    let w = vec3<f32>(glass.frost.z, 1.0 - glass.frost.z - glass.frost.w, glass.frost.w);
    let l = dot(c_in, w);
    var c = vec3<f32>(l) + (c_in - vec3<f32>(l)) * saturation;
    c = max(c + vec3<f32>(brightness), vec3<f32>(0.0));
    // The curve bends the luma and scales the channels by what it did, as
    // `backdrop::colour` says why.
    if (glass.params4.w < 1.0) {
        let lc = luma(c);
        if (lc > 0.0) {
            let k = tone(lc) / lc;
            // A ratio at or below 0 scales the chroma as the luma, as
            // `backdrop::colour` says why: pow of it is undefined.
            let kc = select(k, pow(k, glass.params7.x), k > 0.0);
            c = vec3<f32>(lc * k) + (c - vec3<f32>(lc)) * kc;
        }
    }
    // No clamp to white before the fill, as `backdrop::colour` says why.
    let tint = glass.tint;
    if (tint.a > 0.0) {
        let t = tint.rgb / tint.a;
        let shift = luma(c) - luma(t);
        let tinted = clamp(t + vec3<f32>(shift), vec3<f32>(0.0), vec3<f32>(1.0));
        c = c + (tinted - c) * tint.a;
    }
    return c;
}

// The blurred picture at a device point.
// `LensProfile::at`.
fn lens_knot(j: i32, n: i32) -> f32 {
    let k = clamp(j, 0, n - 1);
    return glass.lens_profile[k / 4][k % 4];
}

fn lens_profile_at(u: f32) -> f32 {
    let n = i32(glass.frost.y);
    if (n < 2) {
        return 1.0;
    }
    let t = clamp(u, 0.0, 1.0) * f32(n - 1);
    let i = min(i32(floor(t)), n - 2);
    let f = t - f32(i);
    let a = lens_knot(i - 1, n);
    let b = lens_knot(i, n);
    let c = lens_knot(i + 1, n);
    let d = lens_knot(i + 2, n);
    let f2 = f * f;
    return 0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f2
        + (3.0 * (b - c) + d - a) * f2 * f);
}

fn beneath_at(dev: vec2<f32>) -> vec4<f32> {
    let uv = (dev - glass.captured.xy) / glass.captured.zw;
    let near = textureSampleLevel(beneath, beneath_sampler, uv, 0.0);
    if (glass.frost.x <= 0.0) {
        return near;
    }
    let far = textureSampleLevel(wide, beneath_sampler, uv, 0.0);
    return mix(near, far, glass.frost.x);
}

// `backdrop::contrast`.
fn contrast(sharp_c: vec3<f32>, frosted: vec3<f32>) -> f32 {
    return clamp(2.0 * abs(luma(sharp_c) - luma(frosted)), 0.0, 1.0);
}

// `Blurred::sharp_at`: the sharp picture at a device point, softened by
// `backdrop::SHARP_SOFTNESS` through four bilinear taps `params6.z` device
// pixels off on each axis.
fn sharp_at(dev: vec2<f32>) -> vec4<f32> {
    let o = glass.params6.z;
    let size = glass.captured.zw;
    let uv = (dev - glass.captured.xy) / size;
    let a = textureSampleLevel(sharp, beneath_sampler, uv + vec2<f32>(-o, -o) / size, 0.0);
    let b = textureSampleLevel(sharp, beneath_sampler, uv + vec2<f32>(o, -o) / size, 0.0);
    let c = textureSampleLevel(sharp, beneath_sampler, uv + vec2<f32>(-o, o) / size, 0.0);
    let d = textureSampleLevel(sharp, beneath_sampler, uv + vec2<f32>(o, o) / size, 0.0);
    return (a + b + c + d) * 0.25;
}

// `Blurred::mixed`: the sharp picture `clarity` of the way, straight, and
// in `w` how much the two differ.
fn mixed(dev: vec2<f32>, clarity: f32) -> vec4<f32> {
    let frosted = straight(beneath_at(dev));
    if (clarity <= 0.0) {
        return vec4<f32>(frosted, 0.0);
    }
    let s = straight(sharp_at(dev));
    return vec4<f32>(mix(frosted, s, clarity), contrast(s, frosted));
}

// `backdrop::spike_cover`.
fn spike_cover(depth: f32, width: f32) -> f32 {
    let lo = max(depth - 0.5, 0.0);
    let hi = min(depth + 0.5, width);
    return clamp(hi - lo, 0.0, 1.0);
}

// `backdrop::grain`: the same hash, so R and the GPU draw the same grain.
fn grain(x: i32, y: i32) -> f32 {
    var h = (bitcast<u32>(x) * 0x8da6b343u) ^ (bitcast<u32>(y) * 0xd8163841u);
    h ^= h >> 13u;
    h *= 0x5bd1e995u;
    h ^= h >> 15u;
    return f32(h & 0xffffu) / 65535.0 - 0.5;
}

// ---------------------------------------------------------------------------

// `d_aa` is `Shading::d_aa`: the pixel-wide parts are measured from it,
// the wide bands from the field's value `d_px`.
fn shade(local: vec2<f32>, dev: vec2<f32>, d_px: f32, d_aa: f32) -> vec4<f32> {
    let tier = glass.params0.w;
    let full = tier < 0.5;
    let opaque_tier = tier > 1.5;
    let lens_px = glass.params2.x;
    let edge_px = glass.params2.y;
    let dispersion = glass.params2.z;
    let rim = glass.params2.w;
    let light = glass.params3.xy;
    let noise = glass.params1.w;

    var e = 0.0;
    if (edge_px > 0.0) {
        e = clamp(1.0 + d_px / edge_px, 0.0, 1.0);
    }
    // How deep in the rim line, in its widths.
    let rim_px = glass.params4.x;
    var depth = RIM_REACH;
    if (rim_px > 0.0) {
        depth = -d_aa / rim_px;
    }
    let rim_on = full && rim > 0.0 && depth < RIM_REACH;
    // How much of the edge spills in here.
    let spill_px = glass.params5.y;
    var spill = 0.0;
    if (full && spill_px > 0.0) {
        let k = clamp(1.0 + d_px / spill_px, 0.0, 1.0);
        spill = glass.params5.x * k * k;
    }
    var spike = 0.0;
    if (full && glass.params6.x > 0.0) {
        spike = glass.params6.x * spike_cover(-d_aa, glass.params6.y);
    }
    // Where two shapes blend into a neck the outline's light fades.
    var neck = 1.0;
    if (rim_on || spike > 0.0) {
        neck = neck_light(local);
    }
    spike = spike * neck;
    var normal = vec2<f32>(0.0);
    if (full && (e > 0.0 || rim_on || spill > 0.0 || spike > 0.0)) {
        let n = field_normal(local);
        let m = glass.to_device_linear;
        let on_screen = vec2<f32>(m.x * n.x + m.y * n.y, m.z * n.x + m.w * n.y);
        let len = length(on_screen);
        normal = select(vec2<f32>(0.0), on_screen / len, len > 1e-9);
    }

    var c: vec3<f32>;
    var busy = 0.0;
    let clarity = select(glass.params5.z, 0.0, opaque_tier);
    if (opaque_tier) {
        c = glass.opaque.rgb;
    } else {
        // `backdrop::shade`: the bend fades as `e` to the lens's fall-off;
        // pow is not defined at 0, and beyond the band there is none.
        var bend = 0.0;
        if (e > 0.0) {
            bend = lens_px * pow(e, glass.params6.w) * lens_profile_at(1.0 - e);
        }
        // Along the outline rounded by at least LENS_ROUNDING band widths.
        var along = normal;
        if (full && bend != 0.0) {
            let n = field_normal_rounded(local, LENS_ROUNDING * edge_px / max(glass.params0.y, 1e-6));
            let m = glass.to_device_linear;
            let on_screen = vec2<f32>(m.x * n.x + m.y * n.y, m.z * n.x + m.w * n.y);
            let len = length(on_screen);
            along = select(vec2<f32>(0.0), on_screen / len, len > 1e-9);
        }
        if (bend != 0.0 && dispersion > 0.0) {
            let spread = clamp(dispersion, 0.0, 1.0) * DISPERSION;
            let r = mixed(dev + along * (bend * (1.0 + spread)), clarity);
            let g = mixed(dev + along * bend, clarity);
            let b = mixed(dev + along * (bend * (1.0 - spread)), clarity);
            c = vec3<f32>(r.r, g.g, b.b);
            busy = g.w;
        } else {
            let m = mixed(dev + along * bend, clarity);
            c = m.rgb;
            busy = m.w;
        }
        if (spill > 0.0) {
            // The edge nearest this pixel: its light, not its hue.
            let rim_c = mixed(dev - normal * d_px, clarity).rgb;
            c = c + vec3<f32>((luma(rim_c) - luma(c)) * spill);
        }
        c = colour(c);
    }

    var p = over(vec4<f32>(c, 1.0), glass.fill);
    if (clarity > 0.0 && glass.contrast_fill.a > 0.0 && busy > 0.0) {
        p = over(p, glass.contrast_fill * busy);
    }
    // `backdrop::shade`: what went past white stops there after the fills.
    p = vec4<f32>(min(p.rgb, vec3<f32>(1.0)), p.a);
    if (noise > 0.0 && !opaque_tier) {
        let n = grain(i32(floor(dev.x)), i32(floor(dev.y))) * noise;
        p = vec4<f32>(clamp(p.rgb + vec3<f32>(n), vec3<f32>(0.0), vec3<f32>(1.0)), p.a);
    }
    if (rim_on) {
        let facing = dot(normal, light);
        // Products, not pow: pow of 0 is not defined in WGSL.
        let toward = max(facing, 0.0);
        let away = max(-facing, 0.0);
        let lit = toward * toward + glass.params4.y * away * away;
        // The line adds light, as `shade` says why.
        let lift = rim * rim_profile(depth) * lit * neck;
        p = vec4<f32>(min(p.rgb + vec3<f32>(lift), vec3<f32>(1.0)), p.a);
    }
    if (spike > 0.0 && !opaque_tier) {
        // The frosted picture a band's width beyond the edge.
        let beyond = straight(beneath_at(dev - normal * (d_px - edge_px)));
        p = vec4<f32>(min(p.rgb + beyond * spike, vec3<f32>(1.0)), p.a);
    }
    let highlight = glass.params3.z;
    if (full && highlight > 0.0) {
        let dist = length(local - glass.highlight.xy) / glass.highlight.z;
        let glow = highlight * exp(-(dist * dist) * 2.0) * 0.35;
        p = vec4<f32>(p.rgb + (vec3<f32>(1.0) - p.rgb) * glow, p.a);
    }
    let border_w = glass.highlight.w;
    if (border_w > 0.0) {
        let inner = clamp(d_aa + border_w + 0.5, 0.0, 1.0);
        p = over(p, glass.border_color * inner);
    }
    return p;
}

// The shadow's strength at `p`, item units, moved back by its offset.
fn shadow_alpha(p: vec2<f32>, blur: f32) -> f32 {
    let d = field_distance(p);
    var a: f32;
    if (blur <= 0.0) {
        a = clamp(0.5 - d, 0.0, 1.0);
    } else {
        let t = clamp((d + blur) / (2.0 * blur), 0.0, 1.0);
        a = 1.0 - t * t * (3.0 - 2.0 * t);
    }
    return a * shadow_sides(p);
}

// `backdrop::shadow_sides`.
fn shadow_sides(p: vec2<f32>) -> f32 {
    let sides = glass.shadow.w;
    let len = length(glass.shadow.xy);
    if (sides >= 1.0 || len <= 1e-9) {
        return 1.0;
    }
    let h = 0.5;
    let o = glass.shadow.xy / len;
    let along = clamp((field_distance(p + o * h) - field_distance(p - o * h)) / (2.0 * h), -1.0, 1.0);
    return pow(max(sides, 1e-6), 1.0 - along);
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4<f32> {
    // The pixel's centre, device pixels from the target's top left.
    let dev = in.position.xy;
    let local = vec2<f32>(
        dot(glass.to_local_x.xyz, vec3<f32>(dev, 1.0)),
        dot(glass.to_local_y.xyz, vec3<f32>(dev, 1.0)),
    );
    let scale = glass.params0.y;
    let opacity = glass.params3.w;
    let d = field_distance(local);
    let d_px = d * scale;
    // The slope is at most 1: a value of half a pixel or more is outside
    // either way.
    var d_aa = d_px;
    if (d_px < 0.5) {
        d_aa = field_edge_distance(local, d) * scale;
    }
    let coverage = clamp(0.5 - d_aa, 0.0, 1.0);
    var px = vec4<f32>(0.0);
    if (coverage > 0.0) {
        px = shade(local, dev, d_px, d_aa) * (coverage * opacity);
    }
    if (coverage < 1.0 && glass.shadow_color.a > 0.0) {
        let a = shadow_alpha(local - glass.shadow.xy, glass.shadow.z) * (1.0 - coverage);
        px = over(px, glass.shadow_color * (a * opacity));
    }
    return clamp(px, vec4<f32>(0.0), vec4<f32>(1.0));
}
