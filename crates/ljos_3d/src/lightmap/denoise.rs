//! Non-local means, as `Lightmapper.denoiseSigma` asks: each texel the
//! mean of those near it whose neighbourhoods look like its own, so noise
//! goes and the edges of shadows stay.

/// Texels compared round each one, each way.
const SEARCH: i32 = 5;
/// The neighbourhoods compared, each way from their centre.
const PATCH: i32 = 1;

/// `texels` (rows of `width`, linear light, the fourth channel 1 where a
/// surface covers the texel) smoothed; `sigma` is the noise's on a scale
/// of 0 to 255 for 0 to 1 of light. A texel is the mean only of those of
/// its own chart, `charts` saying which each is in: two charts side by
/// side in the map need not be side by side in the scene. Texels no
/// surface covers, and the rings filled round the charts (alpha below 1),
/// are neither read nor changed.
pub(crate) fn denoise(
    texels: &[[f32; 4]],
    charts: &[u32],
    width: u32,
    height: u32,
    sigma: f32,
) -> Vec<[f32; 4]> {
    if sigma <= 0.0 {
        return texels.to_vec();
    }
    let (w, h) = (width as i32, height as i32);
    let chart = |x: i32, y: i32| charts[(y * w + x) as usize];
    let at_in = |x: i32, y: i32, own: u32| -> Option<&[f32; 4]> {
        if x < 0 || y < 0 || x >= w || y >= h {
            return None;
        }
        let i = (y * w + x) as usize;
        (texels[i][3] >= 1.0 && charts[i] == own).then_some(&texels[i])
    };
    let s = sigma / 255.0;
    // Buades, Coll and Morel's weights for a 3×3 patch: the expected
    // distance of two noisy patches (2σ²) forgiven, then a filter of 0.4σ.
    let forgiven = 2.0 * s * s;
    let filter = (0.4 * s).powi(2).max(1e-12);
    let mut out = texels.to_vec();
    for y in 0..h {
        for x in 0..w {
            if texels[(y * w + x) as usize][3] < 1.0 {
                continue;
            }
            let own = chart(x, y);
            let at = |x, y| at_in(x, y, own);
            let mut sum = [0.0f32; 3];
            let mut weights = 0.0f32;
            for dy in -SEARCH..=SEARCH {
                for dx in -SEARCH..=SEARCH {
                    let Some(other) = at(x + dx, y + dy) else {
                        continue;
                    };
                    let mut distance = 0.0;
                    let mut compared = 0;
                    for py in -PATCH..=PATCH {
                        for px in -PATCH..=PATCH {
                            if let (Some(a), Some(b)) =
                                (at(x + px, y + py), at(x + dx + px, y + dy + py))
                            {
                                for c in 0..3 {
                                    distance += (a[c] - b[c]).powi(2);
                                }
                                compared += 3;
                            }
                        }
                    }
                    let d = distance / compared.max(1) as f32;
                    let weight = (-(d - forgiven).max(0.0) / filter).exp();
                    for c in 0..3 {
                        sum[c] += other[c] * weight;
                    }
                    weights += weight;
                }
            }
            let o = &mut out[(y * w + x) as usize];
            for c in 0..3 {
                o[c] = sum[c] / weights;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(i: u32) -> f32 {
        let mut x = i.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277_803_737);
        ((x >> 22) ^ x) as f32 / u32::MAX as f32 - 0.5
    }

    #[test]
    fn noise_goes_and_an_edge_stays() {
        let (w, h) = (32u32, 32u32);
        // Half dark, half lit, with noise over both.
        let clean = |x: u32| if x < w / 2 { 0.1 } else { 0.8 };
        let noisy: Vec<[f32; 4]> = (0..w * h)
            .map(|i| {
                let v = clean(i % w) + 0.06 * noise(i);
                [v, v, v, 1.0]
            })
            .collect();
        let smooth = denoise(&noisy, &vec![0; (w * h) as usize], w, h, 8.0);
        let error = |t: &[[f32; 4]]| -> f32 {
            (0..w * h)
                .map(|i| (t[i as usize][0] - clean(i % w)).powi(2))
                .sum::<f32>()
        };
        assert!(
            error(&smooth) < error(&noisy) * 0.3,
            "{} against {}",
            error(&smooth),
            error(&noisy)
        );
        // Beside the edge each side keeps its own light.
        let row = 16 * w;
        assert!((smooth[(row + w / 2 - 1) as usize][0] - 0.1).abs() < 0.05);
        assert!((smooth[(row + w / 2) as usize][0] - 0.8).abs() < 0.05);
    }

    #[test]
    fn another_chart_is_not_read() {
        let texels = vec![[0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0]];
        let out = denoise(&texels, &[0, 1], 2, 1, 255.0);
        assert_eq!(out, texels);
    }

    #[test]
    fn texels_no_surface_covers_are_left_alone() {
        let texels = vec![[1.0, 1.0, 1.0, 1.0], [5.0, 5.0, 5.0, 0.0]];
        let out = denoise(&texels, &[0, 0], 2, 1, 8.0);
        assert_eq!(out[1], [5.0, 5.0, 5.0, 0.0]);
        assert_eq!(out[0][0], 1.0);
    }
}
