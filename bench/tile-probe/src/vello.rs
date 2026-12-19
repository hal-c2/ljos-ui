//! vello_cpu without std drawing the face's ops a band at a time: the
//! other choice E7 weighs. Only what the face uses is drawn; opacity is
//! folded into the paint (the face has no group that needs a layer).

use alloc::sync::Arc;
use alloc::vec::Vec;

use ljos_render::kurbo::{Affine, Cap, Join, Rect, RoundedRect, RoundedRectRadii, Shape, Stroke};
use ljos_render::{
    Brush, ClipId, DrawOp, FillRule, FrameSnapshot, GradientGeometry, ImageHandle, Paint,
    PathStyle, PixelRect, Rgba, ShapeStyle, Spread,
};
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::peniko::{
    ColorStop, ColorStops, Extend, Fill, Gradient, ImageAlphaType, ImageQuality, ImageSampler,
    LinearGradientPosition, RadialGradientPosition,
};
use vello_cpu::{Image, ImageSource, PaintType, PixelMetadata, Pixmap, RenderContext, Resources};

use super::{Baked, Draw, SIDE, bands};

pub struct Vello {
    ctx: Option<RenderContext>,
    resources: Resources,
    target: Option<Pixmap>,
    glyphs: Baked,
    /// Pictures and glyph masks as vello_cpu holds them, made once.
    pixmaps: Vec<(u64, Arc<Pixmap>)>,
}

impl Vello {
    pub fn new() -> Self {
        Self {
            ctx: None,
            resources: Resources::new(),
            target: None,
            glyphs: Baked::new(),
            pixmaps: Vec::new(),
        }
    }

    fn pixmap(&mut self, key: u64, make: impl FnOnce() -> Pixmap) -> Arc<Pixmap> {
        if let Some((_, p)) = self.pixmaps.iter().find(|(k, _)| *k == key) {
            return Arc::clone(p);
        }
        let p = Arc::new(make());
        self.pixmaps.push((key, Arc::clone(&p)));
        p
    }

    fn part(&mut self, snap: &FrameSnapshot, part: PixelRect, band: &mut [u16], band_y: u32) {
        let (w, h) = (part.width as u16, part.height as u16);
        let mut ctx = match self.ctx.take() {
            Some(mut c) => {
                c.reset_and_resize(w, h);
                c
            }
            None => RenderContext::new(w, h),
        };
        let base = Affine::translate((-f64::from(part.x), -f64::from(part.y)))
            * Affine::translate(-snap.viewport.origin().to_vec2());
        for item in &snap.items {
            let Some(list) = &item.list else { continue };
            let pushed = self.clip(&mut ctx, snap, base, item.clip);
            let at = base * item.world;
            for op in list.ops() {
                self.op(&mut ctx, at, item.opacity, op);
            }
            for _ in 0..pushed {
                ctx.pop_clip();
            }
        }
        ctx.flush();
        let mut target = match self.target.take() {
            Some(mut t) => {
                t.resize(w, h);
                t
            }
            None => Pixmap::new(w, h),
        };
        ctx.render(&mut target, &mut self.resources);
        for (row, line) in target
            .data_as_u8_slice()
            .chunks_exact(usize::from(w) * 4)
            .enumerate()
        {
            let y = (part.y - band_y) as usize + row;
            let out = &mut band[y * SIDE as usize + part.x as usize..][..usize::from(w)];
            // Over black, as the panel's own background.
            for (o, px) in out.iter_mut().zip(line.as_chunks::<4>().0) {
                let q = |c: u8, steps: u32| (u32::from(c) * steps + 127) / 255;
                *o = ((q(px[0], 31) << 11) | (q(px[1], 63) << 5) | q(px[2], 31)) as u16;
            }
        }
        self.ctx = Some(ctx);
        self.target = Some(target);
    }

    fn clip(
        &mut self,
        ctx: &mut RenderContext,
        snap: &FrameSnapshot,
        base: Affine,
        clip: Option<ClipId>,
    ) -> usize {
        let mut chain = Vec::new();
        let mut at = clip;
        while let Some(id) = at {
            let c = snap.clip(id);
            chain.push(id);
            at = c.parent;
        }
        for id in chain.iter().rev() {
            let c = snap.clip(*id);
            ctx.set_transform(base * c.transform);
            ctx.push_clip_path(&rounded(c.rect, c.radii).to_path(0.1));
        }
        chain.len()
    }

    fn op(&mut self, ctx: &mut RenderContext, at: Affine, opacity: f32, op: &DrawOp) {
        ctx.set_transform(at);
        ctx.reset_paint_transform();
        ctx.set_fill_rule(Fill::NonZero);
        match op {
            DrawOp::Rect {
                rect,
                radii,
                fill,
                border,
                ..
            } => {
                let outer = rounded(*rect, *radii);
                match border {
                    Some(b) if b.width > 0.0 => {
                        let w = f64::from(b.width);
                        let inner = rounded(rect.inset(-w), radii.map(|r| (r - b.width).max(0.0)));
                        if set_paint(ctx, fill, opacity) {
                            ctx.fill_path(&inner.to_path(0.1));
                        }
                        if set_paint(ctx, &b.paint, opacity) {
                            let mut ring = outer.to_path(0.1);
                            ring.extend(inner.to_path(0.1));
                            ctx.set_fill_rule(Fill::EvenOdd);
                            ctx.fill_path(&ring);
                        }
                    }
                    _ => {
                        if set_paint(ctx, fill, opacity) {
                            ctx.fill_path(&outer.to_path(0.1));
                        }
                    }
                }
            }
            DrawOp::Shadow {
                rect,
                radii,
                blur,
                spread,
                color,
            } => {
                ctx.set_paint(color_of(color.with_opacity(opacity)));
                let grown = rect.inset(f64::from(*spread));
                let radius = radii.iter().copied().fold(0.0_f32, f32::max) + spread;
                ctx.fill_blurred_rounded_rect(&grown, radius, (*blur / 2.0).max(0.0), false);
            }
            DrawOp::Path { path, style, paint } => {
                if !set_paint(ctx, paint, opacity) {
                    return;
                }
                match style {
                    PathStyle::Fill => ctx.fill_path(path),
                    PathStyle::FillEvenOdd => {
                        ctx.set_fill_rule(Fill::EvenOdd);
                        ctx.fill_path(path);
                    }
                    PathStyle::Stroke { width } => {
                        ctx.set_stroke(
                            Stroke::new(f64::from(*width))
                                .with_join(Join::Round)
                                .with_caps(Cap::Butt),
                        );
                        ctx.stroke_path(path);
                    }
                }
            }
            DrawOp::Shape { path, style, brush } => {
                if !set_brush(ctx, brush, opacity) {
                    return;
                }
                match style {
                    ShapeStyle::Fill(rule) => {
                        ctx.set_fill_rule(match rule {
                            FillRule::NonZero => Fill::NonZero,
                            FillRule::EvenOdd => Fill::EvenOdd,
                        });
                        ctx.fill_path(path);
                    }
                    ShapeStyle::Stroke(s) => {
                        ctx.set_stroke((**s).clone());
                        ctx.stroke_path(path);
                    }
                }
            }
            DrawOp::Image {
                image,
                src,
                dst,
                smooth,
                opacity: own,
                ..
            } => {
                let pixmap = self.pixmap(image.id(), || pixmap_of(image));
                ctx.set_paint(Image {
                    image: ImageSource::Pixmap(pixmap),
                    sampler: ImageSampler {
                        x_extend: Extend::Pad,
                        y_extend: Extend::Pad,
                        quality: if *smooth {
                            ImageQuality::Medium
                        } else {
                            ImageQuality::Low
                        },
                        alpha: opacity * own,
                    },
                });
                let sx = dst.width() / src.width();
                let sy = dst.height() / src.height();
                ctx.set_paint_transform(
                    Affine::translate(dst.origin().to_vec2())
                        * Affine::scale_non_uniform(sx, sy)
                        * Affine::translate(-src.origin().to_vec2()),
                );
                ctx.fill_rect(dst);
            }
            DrawOp::Glyphs {
                run, origin, paint, ..
            } => {
                let color = match paint {
                    Paint::Solid(c) => c.with_opacity(opacity),
                    _ => return,
                };
                let size = run.font_size;
                // Glyphs land on whole device pixels, as the masks were
                // baked at a whole-pixel phase.
                ctx.set_transform(Affine::IDENTITY);
                for g in &run.glyphs {
                    let Some(mask) = self.glyphs.get(g.id, size) else {
                        continue;
                    };
                    let (mw, mh, left, top) = (mask.width, mask.height, mask.left, mask.top);
                    let key = (1 << 63)
                        | (u64::from(g.id) << 40)
                        | (u64::from(size.to_bits()) << 8)
                        | u64::from(color.to_premul_u8()[3]);
                    let coverage = mask.coverage.clone();
                    let pixmap = self.pixmap(key, || {
                        let c = color.to_premul_u8();
                        let mut data = Vec::with_capacity(coverage.len() * 4);
                        for a in &coverage {
                            for ch in c {
                                data.push(((u32::from(ch) * u32::from(*a) + 127) / 255) as u8);
                            }
                        }
                        Pixmap::from_parts(
                            data,
                            mw as u16,
                            mh as u16,
                            PixelMetadata::new(ImageAlphaType::AlphaPremultiplied, true),
                        )
                    });
                    let p = at
                        * (origin.to_point()
                            + ljos_render::kurbo::Vec2::new(f64::from(g.x), f64::from(g.y)));
                    let x = whole(p.x) + f64::from(left);
                    let y = whole(p.y) + f64::from(top);
                    ctx.set_paint(Image {
                        image: ImageSource::Pixmap(pixmap),
                        sampler: ImageSampler {
                            x_extend: Extend::Pad,
                            y_extend: Extend::Pad,
                            quality: ImageQuality::Low,
                            alpha: 1.0,
                        },
                    });
                    ctx.set_paint_transform(Affine::translate((x, y)));
                    ctx.fill_rect(&Rect::new(x, y, x + f64::from(mw), y + f64::from(mh)));
                }
            }
            _ => {}
        }
    }
}

impl Draw for Vello {
    fn draw(&mut self, snap: &FrameSnapshot, damage: &[PixelRect], band: &mut [u16]) {
        for (area, parts) in bands(damage) {
            for p in parts {
                self.part(snap, p, band, area.y);
            }
            core::hint::black_box(&band);
        }
    }
}

fn rounded(rect: Rect, radii: [f32; 4]) -> RoundedRect {
    RoundedRect::from_rect(
        rect,
        RoundedRectRadii::new(
            f64::from(radii[0]),
            f64::from(radii[1]),
            f64::from(radii[2]),
            f64::from(radii[3]),
        ),
    )
}

fn color_of(c: Rgba) -> AlphaColor<Srgb> {
    AlphaColor::new(c.to_straight())
}

fn stops(stops: &[ljos_render::GradientStop], opacity: f32) -> ColorStops {
    let s: Vec<ColorStop> = stops
        .iter()
        .map(|s| ColorStop::from((s.offset, color_of(s.color.with_opacity(opacity)))))
        .collect();
    ColorStops::from(s.as_slice())
}

fn set_paint(ctx: &mut RenderContext, paint: &Paint, opacity: f32) -> bool {
    match paint {
        Paint::Solid(c) => ctx.set_paint(color_of(c.with_opacity(opacity))),
        Paint::LinearGradient(g) => ctx.set_paint(PaintType::Gradient(Gradient {
            kind: LinearGradientPosition {
                start: g.start,
                end: g.end,
            }
            .into(),
            stops: stops(&g.stops, opacity),
            extend: Extend::Pad,
            ..Default::default()
        })),
        Paint::Image(_) => return false,
    }
    true
}

fn set_brush(ctx: &mut RenderContext, brush: &Brush, opacity: f32) -> bool {
    match brush {
        Brush::Solid(c) => ctx.set_paint(color_of(c.with_opacity(opacity))),
        Brush::Gradient(g) => {
            let kind = match g.geometry {
                GradientGeometry::Linear { start, end } => {
                    LinearGradientPosition { start, end }.into()
                }
                GradientGeometry::Radial {
                    focal,
                    focal_radius,
                    center,
                    radius,
                } => RadialGradientPosition {
                    start_center: focal,
                    start_radius: focal_radius.max(0.0) as f32,
                    end_center: center,
                    end_radius: radius.max(0.0) as f32,
                }
                .into(),
                GradientGeometry::Conical { .. } => return false,
            };
            ctx.set_paint(PaintType::Gradient(Gradient {
                kind,
                stops: stops(&g.stops, opacity),
                extend: match g.spread {
                    Spread::Pad => Extend::Pad,
                    Spread::Reflect => Extend::Reflect,
                    Spread::Repeat => Extend::Repeat,
                },
                ..Default::default()
            }));
            ctx.set_paint_transform(g.transform);
        }
        Brush::Image(_) => return false,
    }
    true
}

fn pixmap_of(image: &ImageHandle) -> Pixmap {
    Pixmap::from_parts(
        image.data().to_vec(),
        image.width() as u16,
        image.height() as u16,
        PixelMetadata::new(ImageAlphaType::AlphaPremultiplied, !image.is_opaque()),
    )
}

/// The nearest whole pixel, halves away from zero, as `f64::round`, which
/// needs std. A glyph's pen is within the frame, far inside `i64`.
fn whole(v: f64) -> f64 {
    if v < 0.0 {
        -((0.5 - v) as i64 as f64)
    } else {
        (v + 0.5) as i64 as f64
    }
}
