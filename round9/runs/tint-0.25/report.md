# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.76 | 65.51 | 12880 |
| outside it | 0.09 | 25.05 | 107120 |

Diff picture: `r13/runs/tint-0.25/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.59 | 0.57 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 51.23 | 53.11 | §10.5, §10.6 |
| … rms residual (levels) | 6.44 | 7.99 | how straight the line is |
| label flip (grey beneath) | never: all light | never: all light | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.11 | 77.07 | 12880 |
| outside it | 0.10 | 16.68 | 107120 |

Diff picture: `r13/runs/tint-0.25/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.52 | 0.52 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 120.58 | 121.95 | §10.5, §10.6 |
| … rms residual (levels) | 1.18 | 2.75 | how straight the line is |
| label flip (grey beneath) | never: all dark | never: all dark | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.61 | 25.25 | 29336 |
| outside it | 0.30 | 21.57 | 90664 |
| inside: medium | 2.61 | 25.25 | 29336 |

Diff picture: `r13/runs/tint-0.25/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.85 | 0.85 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.44 | 1.50 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.52 | 51.00 | 29336 |
| outside it | 0.23 | 39.70 | 90664 |
| inside: medium | 3.52 | 51.00 | 29336 |

Diff picture: `r13/runs/tint-0.25/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.90 | 0.87 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.74 | 1.69 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.99 | 37.77 | 15968 |
| outside it | 0.21 | 28.56 | 104032 |
| inside: 20-left | 2.92 | 25.40 | 3992 |
| inside: 20-right | 3.06 | 37.77 | 3992 |
| inside: 4-left | 2.98 | 25.92 | 3992 |
| inside: 4-right | 3.01 | 37.77 | 3992 |

Diff picture: `r13/runs/tint-0.25/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.14 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 13.47 | 15.22 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 2 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 2.01 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.31 | 0.35 | §10.1 |
| 20-left: effective blur σ px | 1.95 | 1.83 | §10.1 |
| 20-left: mean luminance inside | 107.87 | 106.83 | §10.5, §10.6 |
| 20-left: mean RGB inside | (106, 106, 106) | (105, 105, 106) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -1.78 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.07 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.48 | 39.11 | 15968 |
| outside it | 0.14 | 52.65 | 104032 |
| inside: 20-left | 2.46 | 38.93 | 3992 |
| inside: 20-right | 2.45 | 39.11 | 3992 |
| inside: 4-left | 2.54 | 38.57 | 3992 |
| inside: 4-right | 2.47 | 39.11 | 3992 |

Diff picture: `r13/runs/tint-0.25/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.14 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 14.94 | 13.92 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 1.31 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.22 | 0.27 | §10.1 |
| 20-left: effective blur σ px | 2.20 | 2.07 | §10.1 |
| 20-left: mean luminance inside | 203.84 | 203.00 | §10.5, §10.6 |
| 20-left: mean RGB inside | (203, 203, 203) | (202, 202, 202) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -1.20 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## controls (dark)

Pictures: Apple 960x720 (scale 2), Ljós 960x720 (scale 2); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.68 | 101.09 | 172800 |

Diff picture: `r13/runs/tint-0.25/diff/controls-dark.diff.png` (Apple | Ljós | ΔE·8).

## controls (light)

Pictures: Apple 960x720 (scale 2), Ljós 960x720 (scale 2); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.76 | 104.16 | 172800 |

Diff picture: `r13/runs/tint-0.25/diff/controls-light.diff.png` (Apple | Ljós | ΔE·8).

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.43 | 21.66 | 29336 |
| outside it | 0.07 | 18.03 | 90664 |
| inside: medium | 1.43 | 21.66 | 29336 |

Diff picture: `r13/runs/tint-0.25/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 37 | 34 | §10.2 |
| peak lift over the middle, levels | 68.30 | 57.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | 0.51 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 32.11 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (32, 32, 33) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.11 | 40.94 | 29336 |
| outside it | 0.05 | 36.74 | 90664 |
| inside: medium | 1.11 | 40.94 | 29336 |

Diff picture: `r13/runs/tint-0.25/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 22 | 24 | §10.2 |
| peak lift over the middle, levels | 74.41 | 69.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.00 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 120.00 | 122.00 | §10.5 |
| mean RGB in the middle | (120, 120, 120) | (122, 122, 122) | §10.5 |

## heights (dark)

Pictures: Apple 800x400 (scale 2), Ljós 800x400 (scale 2); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.53 | 69.55 | 80000 |

Diff picture: `r13/runs/tint-0.25/diff/heights-dark.diff.png` (Apple | Ljós | ΔE·8).

## heights (light)

Pictures: Apple 800x400 (scale 2), Ljós 800x400 (scale 2); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.64 | 87.26 | 80000 |

Diff picture: `r13/runs/tint-0.25/diff/heights-light.diff.png` (Apple | Ljós | ΔE·8).

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 1280x600 (scale 2); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.28 | 40.91 | 36696 |
| outside it | 0.23 | 38.14 | 155304 |
| inside: small (mini button) | 3.52 | 35.60 | 1488 |
| inside: medium (toolbar group) | 2.79 | 37.39 | 6984 |
| inside: large (sheet panel) | 0.79 | 40.91 | 28224 |

Diff picture: `r13/runs/tint-0.25/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.30 | 0.35 | §10.1 |
| small (mini button): effective blur σ px | 1.96 | 1.83 | §10.1 |
| small (mini button): mean luminance inside | 106.97 | 106.84 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (107, 107, 107) | (107, 107, 107) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | 0.00 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.31 | 0.35 | §10.1 |
| medium (toolbar group): effective blur σ px | 1.95 | 1.83 | §10.1 |
| medium (toolbar group): mean luminance inside | 107.81 | 106.82 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (108, 108, 108) | (107, 107, 107) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -1.48 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 118.97 | 119.08 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (119, 119, 119) | (119, 119, 120) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -5.17 | -2.38 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -1.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -0.50 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 1280x600 (scale 2); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.10 | 47.34 | 36696 |
| outside it | 0.17 | 37.72 | 155304 |
| inside: small (mini button) | 2.65 | 24.96 | 1488 |
| inside: medium (toolbar group) | 2.21 | 39.11 | 6984 |
| inside: large (sheet panel) | 0.74 | 47.34 | 28224 |

Diff picture: `r13/runs/tint-0.25/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.22 | 0.27 | §10.1 |
| small (mini button): effective blur σ px | 2.21 | 2.07 | §10.1 |
| small (mini button): mean luminance inside | 201.97 | 203.03 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (202, 202, 202) | (203, 203, 203) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | 0.00 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.22 | 0.27 | §10.1 |
| medium (toolbar group): effective blur σ px | 2.20 | 2.07 | §10.1 |
| medium (toolbar group): mean luminance inside | 203.80 | 203.00 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (204, 204, 204) | (203, 203, 203) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -0.98 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 195.54 | 194.00 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (196, 196, 196) | (194, 194, 194) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -2.25 | -1.62 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -0.88 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.12 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.78 | 43.01 | 29336 |
| outside it | 0.20 | 37.75 | 90664 |
| inside: medium | 0.78 | 43.01 | 29336 |

Diff picture: `r13/runs/tint-0.25/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 118.95 | 119.07 | §10.5, §10.6 |
| medium: mean RGB inside | (119, 119, 119) | (119, 119, 120) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -20.41 | -2.88 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -1.75 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -0.88 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.58 | 49.65 | 29336 |
| outside it | 0.17 | 44.16 | 90664 |
| inside: medium | 0.58 | 49.65 | 29336 |

Diff picture: `r13/runs/tint-0.25/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 195.01 | 194.40 | §10.5, §10.6 |
| medium: mean RGB inside | (195, 195, 195) | (194, 194, 194) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -17.09 | -2.13 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -1.25 | §10.8 |
| medium: darkening 17-24 px | -1.62 | -0.50 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.23 | 62.36 | 54000 |
| outside it | 0.29 | 37.98 | 66000 |
| inside: regular | 3.28 | 42.63 | 13500 |
| inside: clear | 4.17 | 62.36 | 13500 |
| inside: tint blue | 2.07 | 46.61 | 13500 |
| inside: interactive (at rest) | 3.38 | 42.63 | 13500 |

Diff picture: `r13/runs/tint-0.25/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.06 | 0.06 | §10.1 |
| regular: effective blur σ px | 3.04 | 2.99 | §10.1 |
| regular: mean luminance inside | 117.46 | 121.33 | §10.5, §10.6 |
| regular: mean RGB inside | (117, 117, 117) | (121, 121, 122) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.70 | 0.69 | §10.1 |
| clear: effective blur σ px | 1.07 | 1.10 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 12.05 | - | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 153.82 | 153.55 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (154, 154, 154) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | 0.00 | §10.8 |
| clear: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.01 | 0.00 | §10.1 |
| tint blue: effective blur σ px | 4.06 | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 122.00 | 120.35 | §10.5, §10.6 |
| tint blue: mean RGB inside | (16, 151, 252) | (16, 149, 248) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.06 | 0.06 | §10.1 |
| interactive (at rest): effective blur σ px | 3.04 | 2.99 | §10.1 |
| interactive (at rest): mean luminance inside | 117.42 | 121.33 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (117, 117, 117) | (121, 121, 122) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.81 | 71.28 | 54000 |
| outside it | 0.35 | 50.90 | 66000 |
| inside: regular | 2.48 | 55.15 | 13500 |
| inside: clear | 4.25 | 71.28 | 13500 |
| inside: tint blue | 1.87 | 53.38 | 13500 |
| inside: interactive (at rest) | 2.62 | 57.18 | 13500 |

Diff picture: `r13/runs/tint-0.25/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.06 | 0.07 | §10.1 |
| regular: effective blur σ px | 2.99 | 2.91 | §10.1 |
| regular: mean luminance inside | 195.34 | 195.42 | §10.5, §10.6 |
| regular: mean RGB inside | (195, 195, 195) | (195, 195, 195) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.00 | -1.88 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.70 | 0.69 | §10.1 |
| clear: effective blur σ px | 1.07 | 1.10 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 12.05 | - | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 153.82 | 153.55 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (154, 154, 154) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | 0.00 | §10.8 |
| clear: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.01 | 0.00 | §10.1 |
| tint blue: effective blur σ px | 3.79 | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 97.63 | 100.47 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 121, 231) | (10, 122, 231) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.79 | -1.88 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.06 | 0.07 | §10.1 |
| interactive (at rest): effective blur σ px | 2.99 | 2.91 | §10.1 |
| interactive (at rest): mean luminance inside | 195.32 | 195.42 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (195, 195, 195) | (195, 195, 195) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.00 | -1.88 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

