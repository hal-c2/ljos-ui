# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 8.83 | 100.00 | 12880 |
| outside it | 0.14 | 30.09 | 107120 |

Diff picture: `runs/tinted-proposed/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.29 | 0.42 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 42.91 | 36.49 | §10.5, §10.6 |
| … rms residual (levels) | 3.24 | 1.88 | how straight the line is |
| label flip (grey beneath) | never: all light | 122 (between 117 and 127; light text below, dark above) | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 6.14 | 100.00 | 12880 |
| outside it | 0.10 | 9.66 | 107120 |

Diff picture: `runs/tinted-proposed/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.28 | 0.28 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 180.45 | 185.36 | §10.5, §10.6 |
| … rms residual (levels) | 1.08 | 0.31 | how straight the line is |
| label flip (grey beneath) | never: all dark | 122 (between 117 and 127; light text below, dark above) | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 8.16 | 20.88 | 29336 |
| outside it | 0.31 | 28.60 | 90664 |
| inside: medium | 8.16 | 20.88 | 29336 |

Diff picture: `runs/tinted-proposed/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.44 | 0.48 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.53 | 1.15 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 6.83 | 35.00 | 29336 |
| outside it | 0.14 | 29.86 | 90664 |
| inside: medium | 6.83 | 35.00 | 29336 |

Diff picture: `runs/tinted-proposed/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.56 | 0.47 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.98 | 1.66 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 7.44 | 41.75 | 15968 |
| outside it | 0.40 | 64.67 | 104032 |
| inside: 20-left | 7.39 | 41.75 | 3992 |
| inside: 20-right | 7.50 | 38.72 | 3992 |
| inside: 4-left | 7.41 | 31.03 | 3992 |
| inside: 4-right | 7.44 | 38.72 | 3992 |

Diff picture: `runs/tinted-proposed/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.82 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 12.80 | 88.86 | §10.9 |
| spacing 20 (merges): verdict | not bridged | bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 36 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 4.06 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.00 | 0.16 | §10.1 |
| 20-left: effective blur σ px | ≥ 4.14 (stripes gone) | 2.44 | §10.1 |
| 20-left: mean luminance inside | 82.78 | 80.23 | §10.5, §10.6 |
| 20-left: mean RGB inside | (83, 83, 83) | (79, 79, 81) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.45 | -3.81 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.90 | 56.92 | 15968 |
| outside it | 0.41 | 89.88 | 104032 |
| inside: 20-left | 4.89 | 32.68 | 3992 |
| inside: 20-right | 4.95 | 56.92 | 3992 |
| inside: 4-left | 4.84 | 21.88 | 3992 |
| inside: 4-right | 4.90 | 26.57 | 3992 |

Diff picture: `runs/tinted-proposed/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.18 | 0.82 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 15.79 | 91.23 | §10.9 |
| spacing 20 (merges): verdict | not bridged | bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 6 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 4.06 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.00 | 0.13 | §10.1 |
| 20-left: effective blur σ px | ≥ 4.14 (stripes gone) | 2.59 | §10.1 |
| 20-left: mean luminance inside | 216.84 | 220.00 | §10.5, §10.6 |
| 20-left: mean RGB inside | (217, 217, 217) | (219, 219, 219) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.47 | -3.81 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.65 | 19.22 | 29336 |
| outside it | 0.04 | 13.91 | 90664 |
| inside: medium | 2.65 | 19.22 | 29336 |

Diff picture: `runs/tinted-proposed/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 50 | 9 | §10.2 |
| peak lift over the middle, levels | 45.71 | 46.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.01 | -0.13 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 32.11 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (32, 32, 33) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.39 | 42.31 | 29336 |
| outside it | 0.02 | 38.40 | 90664 |
| inside: medium | 1.39 | 42.31 | 29336 |

Diff picture: `runs/tinted-proposed/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 29 | 10 | §10.2 |
| peak lift over the middle, levels | 38.93 | 30.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 184.00 | 182.00 | §10.5 |
| mean RGB in the middle | (184, 184, 184) | (182, 182, 182) | §10.5 |

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.73 | 29.24 | 36696 |
| outside it | 0.21 | 41.47 | 155304 |
| inside: small (mini button) | 8.36 | 24.77 | 1488 |
| inside: medium (toolbar group) | 7.48 | 29.24 | 6984 |
| inside: large (sheet panel) | 2.55 | 23.19 | 28224 |

Diff picture: `runs/tinted-proposed/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.00 | 0.18 | §10.1 |
| small (mini button): effective blur σ px | ≥ 4.14 (stripes gone) | 2.34 | §10.1 |
| small (mini button): mean luminance inside | 81.98 | 88.75 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (82, 82, 82) | (89, 89, 90) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.59 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.00 | 0.16 | §10.1 |
| medium (toolbar group): effective blur σ px | ≥ 4.14 (stripes gone) | 2.44 | §10.1 |
| medium (toolbar group): mean luminance inside | 82.71 | 80.23 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (83, 83, 83) | (80, 80, 82) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.68 | -3.08 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 75.99 | 80.23 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (76, 76, 76) | (80, 80, 82) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -6.68 | -4.50 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -2.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -0.63 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.21 | 37.46 | 36696 |
| outside it | 0.14 | 33.19 | 155304 |
| inside: small (mini button) | 4.90 | 20.10 | 1488 |
| inside: medium (toolbar group) | 4.92 | 25.99 | 6984 |
| inside: large (sheet panel) | 1.40 | 37.46 | 28224 |

Diff picture: `runs/tinted-proposed/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.00 | 0.12 | §10.1 |
| small (mini button): effective blur σ px | ≥ 4.14 (stripes gone) | 2.62 | §10.1 |
| small (mini button): mean luminance inside | 214.76 | 221.02 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (215, 215, 215) | (221, 221, 221) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 2.84 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.00 | 0.13 | §10.1 |
| medium (toolbar group): effective blur σ px | ≥ 4.14 (stripes gone) | 2.59 | §10.1 |
| medium (toolbar group): mean luminance inside | 216.77 | 220.00 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (217, 217, 217) | (220, 220, 220) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 1.29 | -3.08 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 224.00 | 220.00 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (224, 224, 224) | (220, 220, 220) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -2.50 | -4.50 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -2.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.63 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.49 | 22.97 | 29336 |
| outside it | 0.19 | 40.69 | 90664 |
| inside: medium | 2.49 | 22.97 | 29336 |

Diff picture: `runs/tinted-proposed/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 76.00 | 80.23 | §10.5, §10.6 |
| medium: mean RGB inside | (76, 76, 76) | (80, 80, 82) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -22.07 | -5.75 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -3.25 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -1.25 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.16 | 39.86 | 29336 |
| outside it | 0.09 | 39.46 | 90664 |
| inside: medium | 1.16 | 39.86 | 29336 |

Diff picture: `runs/tinted-proposed/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 223.00 | 220.00 | §10.5, §10.6 |
| medium: mean RGB inside | (223, 223, 223) | (220, 220, 220) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -16.81 | -5.75 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -3.25 | §10.8 |
| medium: darkening 17-24 px | -1.62 | -1.25 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 25.19 | 100.00 | 54000 |
| outside it | 0.39 | 36.23 | 66000 |
| inside: regular | 7.94 | 100.00 | 13500 |
| inside: clear | 24.33 | 98.96 | 13500 |
| inside: tint blue | 60.31 | 98.10 | 13500 |
| inside: interactive (at rest) | 8.19 | 99.45 | 13500 |

Diff picture: `runs/tinted-proposed/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.00 | 0.16 | §10.1 |
| regular: effective blur σ px | ≥ 4.14 (stripes gone) | 2.44 | §10.1 |
| regular: mean luminance inside | 76.00 | 80.23 | §10.5, §10.6 |
| regular: mean RGB inside | (76, 76, 76) | (80, 80, 82) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.59 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.00 | 0.45 | §10.1 |
| clear: effective blur σ px | ≥ 4.14 (stripes gone) | 1.62 | §10.1 |
| clear: mean luminance inside | 154.00 | 97.61 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (98, 98, 98) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.15 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | 2.46 | §10.1 |
| tint blue: mean luminance inside | 118.22 | 79.38 | §10.5, §10.6 |
| tint blue: mean RGB inside | (8, 148, 254) | (67, 83, 93) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.59 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.00 | 0.16 | §10.1 |
| interactive (at rest): effective blur σ px | ≥ 4.14 (stripes gone) | 2.44 | §10.1 |
| interactive (at rest): mean luminance inside | 76.00 | 80.23 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (76, 76, 76) | (80, 80, 82) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.59 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 24.52 | 92.92 | 54000 |
| outside it | 0.56 | 67.04 | 66000 |
| inside: regular | 4.91 | 33.77 | 13500 |
| inside: clear | 18.48 | 52.13 | 13500 |
| inside: tint blue | 69.72 | 92.92 | 13500 |
| inside: interactive (at rest) | 4.98 | 36.85 | 13500 |

Diff picture: `runs/tinted-proposed/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.00 | 0.13 | §10.1 |
| regular: effective blur σ px | ≥ 4.14 (stripes gone) | 2.59 | §10.1 |
| regular: mean luminance inside | 220.00 | 220.00 | §10.5, §10.6 |
| regular: mean RGB inside | (220, 220, 220) | (220, 220, 220) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -1.75 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.00 | 0.42 | §10.1 |
| clear: effective blur σ px | ≥ 4.14 (stripes gone) | 1.69 | §10.1 |
| clear: mean luminance inside | 154.00 | 200.00 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (200, 200, 200) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.12 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | 2.62 | §10.1 |
| tint blue: mean luminance inside | 102.02 | 219.44 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 127, 241) | (210, 222, 231) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.80 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.00 | 0.13 | §10.1 |
| interactive (at rest): effective blur σ px | ≥ 4.14 (stripes gone) | 2.59 | §10.1 |
| interactive (at rest): mean luminance inside | 220.00 | 220.00 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (220, 220, 220) | (220, 220, 220) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -1.75 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

