# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 14.60 | 100.00 | 12880 |
| outside it | 0.16 | 41.69 | 107120 |

Diff picture: `runs/tinted/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.29 | 0.66 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 42.91 | 9.07 | §10.5, §10.6 |
| … rms residual (levels) | 3.24 | 0.31 | how straight the line is |
| label flip (grey beneath) | never: all light | 153 (between 148 and 158; light text below, dark above) | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 16.43 | 100.00 | 12880 |
| outside it | 0.10 | 11.18 | 107120 |

Diff picture: `runs/tinted/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.28 | 0.68 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 180.45 | 89.39 | §10.5, §10.6 |
| … rms residual (levels) | 1.08 | 0.48 | how straight the line is |
| label flip (grey beneath) | never: all dark | 122 (between 117 and 127; light text below, dark above) | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 15.04 | 41.29 | 29336 |
| outside it | 0.43 | 27.25 | 90664 |
| inside: medium | 15.04 | 41.29 | 29336 |

Diff picture: `runs/tinted/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.44 | 0.70 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.53 | 1.06 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 13.67 | 33.26 | 29336 |
| outside it | 0.26 | 30.12 | 90664 |
| inside: medium | 13.67 | 33.26 | 29336 |

Diff picture: `runs/tinted/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.56 | 0.81 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.98 | 1.20 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.22 | 46.68 | 15968 |
| outside it | 0.44 | 68.12 | 104032 |
| inside: 20-left | 3.97 | 42.22 | 3992 |
| inside: 20-right | 4.27 | 46.68 | 3992 |
| inside: 4-left | 4.34 | 44.16 | 3992 |
| inside: 4-right | 4.28 | 46.68 | 3992 |

Diff picture: `runs/tinted/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.82 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 12.80 | 103.27 | §10.9 |
| spacing 20 (merges): verdict | not bridged | bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 36 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 4.02 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| 20-left: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| 20-left: mean luminance inside | 82.78 | 73.11 | §10.5, §10.6 |
| 20-left: mean RGB inside | (83, 83, 83) | (73, 73, 74) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.45 | -3.72 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.07 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 7.89 | 59.09 | 15968 |
| outside it | 0.43 | 89.53 | 104032 |
| inside: 20-left | 8.12 | 33.42 | 3992 |
| inside: 20-right | 7.82 | 59.09 | 3992 |
| inside: 4-left | 7.94 | 21.88 | 3992 |
| inside: 4-right | 7.69 | 28.50 | 3992 |

Diff picture: `runs/tinted/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.18 | 0.82 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 15.79 | 102.11 | §10.9 |
| spacing 20 (merges): verdict | not bridged | bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 6 | 33 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 4.02 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| 20-left: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| 20-left: mean luminance inside | 216.84 | 194.00 | §10.5, §10.6 |
| 20-left: mean RGB inside | (217, 217, 217) | (194, 194, 194) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.47 | -3.72 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.07 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 9.98 | 45.87 | 29336 |
| outside it | 0.08 | 27.32 | 90664 |
| inside: medium | 9.98 | 45.87 | 29336 |

Diff picture: `runs/tinted/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 50 | 8 | §10.2 |
| peak lift over the middle, levels | 45.71 | 123.70 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.01 | 0.08 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 14.11 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (14, 14, 15) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 20.59 | 48.39 | 29336 |
| outside it | 0.05 | 42.73 | 90664 |
| inside: medium | 20.59 | 48.39 | 29336 |

Diff picture: `runs/tinted/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 29 | 9 | §10.2 |
| peak lift over the middle, levels | 38.93 | 110.18 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | -0.01 | §10.3: 0 means none |
| mean luminance in the middle | 184.00 | 128.00 | §10.5 |
| mean RGB in the middle | (184, 184, 184) | (128, 128, 128) | §10.5 |

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 7.53 | 40.36 | 36696 |
| outside it | 0.15 | 36.93 | 155304 |
| inside: small (mini button) | 5.74 | 40.36 | 1488 |
| inside: medium (toolbar group) | 4.11 | 35.42 | 6984 |
| inside: large (sheet panel) | 8.47 | 29.38 | 28224 |

Diff picture: `runs/tinted/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.00 | 0.04 | §10.1 |
| small (mini button): effective blur σ px | ≥ 4.14 (stripes gone) | 3.19 | §10.1 |
| small (mini button): mean luminance inside | 81.98 | 89.15 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (82, 82, 82) | (89, 89, 90) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.59 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium (toolbar group): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium (toolbar group): mean luminance inside | 82.71 | 73.11 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (83, 83, 83) | (73, 73, 74) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.68 | -2.99 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 75.99 | 55.11 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (76, 76, 76) | (55, 55, 56) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -6.68 | -8.62 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -3.88 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -0.75 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.96 | 39.01 | 36696 |
| outside it | 0.18 | 34.44 | 155304 |
| inside: small (mini button) | 14.73 | 24.53 | 1488 |
| inside: medium (toolbar group) | 8.02 | 28.92 | 6984 |
| inside: large (sheet panel) | 1.09 | 39.01 | 28224 |

Diff picture: `runs/tinted/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.00 | 0.05 | §10.1 |
| small (mini button): effective blur σ px | ≥ 4.14 (stripes gone) | 3.16 | §10.1 |
| small (mini button): mean luminance inside | 214.76 | 173.17 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (215, 215, 215) | (173, 173, 173) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 2.84 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium (toolbar group): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium (toolbar group): mean luminance inside | 216.77 | 194.00 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (217, 217, 217) | (194, 194, 194) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 1.29 | -2.99 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 224.00 | 226.00 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (224, 224, 224) | (226, 226, 226) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -2.50 | -8.62 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -3.88 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.75 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.03 | 37.28 | 29336 |
| outside it | 0.26 | 38.95 | 90664 |
| inside: medium | 2.03 | 37.28 | 29336 |

Diff picture: `runs/tinted/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 76.00 | 73.11 | §10.5, §10.6 |
| medium: mean RGB inside | (76, 76, 76) | (73, 73, 74) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -22.07 | -7.00 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -1.12 | §10.8 |
| medium: darkening 17-24 px | -2.50 | 0.00 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 10.07 | 38.77 | 29336 |
| outside it | 0.17 | 39.87 | 90664 |
| inside: medium | 10.07 | 38.77 | 29336 |

Diff picture: `runs/tinted/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 223.00 | 194.00 | §10.5, §10.6 |
| medium: mean RGB inside | (223, 223, 223) | (194, 194, 194) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -16.81 | -7.00 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -1.12 | §10.8 |
| medium: darkening 17-24 px | -1.62 | 0.00 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 22.35 | 100.00 | 54000 |
| outside it | 0.40 | 39.47 | 66000 |
| inside: regular | 2.99 | 100.00 | 13500 |
| inside: clear | 28.51 | 98.96 | 13500 |
| inside: tint blue | 54.62 | 98.02 | 13500 |
| inside: interactive (at rest) | 3.29 | 99.45 | 13500 |

Diff picture: `runs/tinted/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| regular: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| regular: mean luminance inside | 76.00 | 73.11 | §10.5, §10.6 |
| regular: mean RGB inside | (76, 76, 76) | (73, 73, 74) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.59 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.00 | 0.07 | §10.1 |
| clear: effective blur σ px | ≥ 4.14 (stripes gone) | 2.93 | §10.1 |
| clear: mean luminance inside | 154.00 | 81.61 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (82, 82, 82) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 118.22 | 72.82 | §10.5, §10.6 |
| tint blue: mean RGB inside | (8, 148, 254) | (55, 77, 98) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.59 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| interactive (at rest): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| interactive (at rest): mean luminance inside | 76.00 | 73.11 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (76, 76, 76) | (73, 73, 74) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.59 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 22.62 | 79.58 | 54000 |
| outside it | 0.56 | 68.98 | 66000 |
| inside: regular | 8.82 | 34.18 | 13500 |
| inside: clear | 10.86 | 40.34 | 13500 |
| inside: tint blue | 61.95 | 79.58 | 13500 |
| inside: interactive (at rest) | 8.83 | 34.18 | 13500 |

Diff picture: `runs/tinted/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| regular: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| regular: mean luminance inside | 220.00 | 194.00 | §10.5, §10.6 |
| regular: mean RGB inside | (220, 220, 220) | (194, 194, 194) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -1.75 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.00 | 0.07 | §10.1 |
| clear: effective blur σ px | ≥ 4.14 (stripes gone) | 2.93 | §10.1 |
| clear: mean luminance inside | 154.00 | 182.50 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (182, 182, 182) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 102.02 | 193.36 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 127, 241) | (176, 198, 215) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.80 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| interactive (at rest): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| interactive (at rest): mean luminance inside | 220.00 | 194.00 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (220, 220, 220) | (194, 194, 194) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -1.75 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

