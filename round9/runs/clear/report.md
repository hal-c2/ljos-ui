# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.69 | 65.51 | 12880 |
| outside it | 0.09 | 25.40 | 107120 |

Diff picture: `r13/runs/clear/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.59 | 0.57 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 50.71 | 53.29 | §10.5, §10.6 |
| … rms residual (levels) | 6.39 | 8.07 | how straight the line is |
| label flip (grey beneath) | never: all light | never: all light | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.07 | 76.35 | 12880 |
| outside it | 0.10 | 16.95 | 107120 |

Diff picture: `r13/runs/clear/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.58 | 0.58 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 105.12 | 106.08 | §10.5, §10.6 |
| … rms residual (levels) | 1.07 | 3.08 | how straight the line is |
| label flip (grey beneath) | never: all dark | never: all dark | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.95 | 24.94 | 29336 |
| outside it | 0.30 | 21.25 | 90664 |
| inside: medium | 2.95 | 24.94 | 29336 |

Diff picture: `r13/runs/clear/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.90 | 0.89 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.52 | 1.54 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.48 | 47.06 | 29336 |
| outside it | 0.23 | 37.80 | 90664 |
| inside: medium | 3.48 | 47.06 | 29336 |

Diff picture: `r13/runs/clear/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 1.00 | 0.97 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.74 | 1.68 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.24 | 45.75 | 15968 |
| outside it | 0.22 | 35.35 | 104032 |
| inside: 20-left | 2.16 | 32.12 | 3992 |
| inside: 20-right | 2.32 | 45.75 | 3992 |
| inside: 4-left | 2.23 | 34.45 | 3992 |
| inside: 4-right | 2.26 | 36.92 | 3992 |

Diff picture: `r13/runs/clear/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.14 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 13.92 | 14.66 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 2 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 2.01 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.46 | 0.46 | §10.1 |
| 20-left: effective blur σ px | 1.59 | 1.58 | §10.1 |
| 20-left: mean luminance inside | 99.71 | 98.83 | §10.5, §10.6 |
| 20-left: mean RGB inside | (98, 98, 98) | (97, 97, 97) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -1.78 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.07 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.63 | 38.69 | 15968 |
| outside it | 0.14 | 48.15 | 104032 |
| inside: 20-left | 1.59 | 38.18 | 3992 |
| inside: 20-right | 1.64 | 38.69 | 3992 |
| inside: 4-left | 1.66 | 38.18 | 3992 |
| inside: 4-right | 1.62 | 38.69 | 3992 |

Diff picture: `r13/runs/clear/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.14 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 15.41 | 13.35 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 1.31 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.36 | 0.37 | §10.1 |
| 20-left: effective blur σ px | 1.81 | 1.80 | §10.1 |
| 20-left: mean luminance inside | 200.48 | 200.27 | §10.5, §10.6 |
| 20-left: mean RGB inside | (199, 199, 199) | (199, 199, 199) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -1.20 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## controls (dark)

Pictures: Apple 960x720 (scale 2), Ljós 960x720 (scale 2); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.67 | 101.09 | 172800 |

Diff picture: `r13/runs/clear/diff/controls-dark.diff.png` (Apple | Ljós | ΔE·8).

## controls (light)

Pictures: Apple 960x720 (scale 2), Ljós 960x720 (scale 2); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.77 | 106.89 | 172800 |

Diff picture: `r13/runs/clear/diff/controls-light.diff.png` (Apple | Ljós | ΔE·8).

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.41 | 21.66 | 29336 |
| outside it | 0.07 | 18.03 | 90664 |
| inside: medium | 1.41 | 21.66 | 29336 |

Diff picture: `r13/runs/clear/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 40 | 33 | §10.2 |
| peak lift over the middle, levels | 60.92 | 57.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | 0.53 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 32.11 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (32, 32, 33) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.63 | 37.58 | 29336 |
| outside it | 0.05 | 34.08 | 90664 |
| inside: medium | 0.63 | 37.58 | 29336 |

Diff picture: `r13/runs/clear/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 22 | 20 | §10.2 |
| peak lift over the middle, levels | 77.01 | 70.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.01 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 103.00 | 104.00 | §10.5 |
| mean RGB in the middle | (103, 103, 103) | (104, 104, 104) | §10.5 |

## heights (dark)

Pictures: Apple 800x400 (scale 2), Ljós 800x400 (scale 2); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.50 | 73.22 | 80000 |

Diff picture: `r13/runs/clear/diff/heights-dark.diff.png` (Apple | Ljós | ΔE·8).

## heights (light)

Pictures: Apple 800x400 (scale 2), Ljós 800x400 (scale 2); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.63 | 89.01 | 80000 |

Diff picture: `r13/runs/clear/diff/heights-light.diff.png` (Apple | Ljós | ΔE·8).

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 1280x600 (scale 2); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.01 | 50.71 | 36696 |
| outside it | 0.23 | 37.75 | 155304 |
| inside: small (mini button) | 2.92 | 50.71 | 1488 |
| inside: medium (toolbar group) | 1.71 | 36.51 | 6984 |
| inside: large (sheet panel) | 0.74 | 41.04 | 28224 |

Diff picture: `r13/runs/clear/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.45 | 0.46 | §10.1 |
| small (mini button): effective blur σ px | 1.60 | 1.58 | §10.1 |
| small (mini button): mean luminance inside | 98.79 | 98.83 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (99, 99, 99) | (99, 99, 99) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | 0.00 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.46 | 0.46 | §10.1 |
| medium (toolbar group): effective blur σ px | 1.59 | 1.58 | §10.1 |
| medium (toolbar group): mean luminance inside | 99.66 | 98.82 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (100, 100, 100) | (99, 99, 99) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -1.48 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 122.00 | 121.47 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (122, 122, 122) | (121, 121, 122) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -5.13 | -2.38 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -1.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -0.50 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 1280x600 (scale 2); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.90 | 48.54 | 36696 |
| outside it | 0.17 | 38.12 | 155304 |
| inside: small (mini button) | 1.90 | 33.76 | 1488 |
| inside: medium (toolbar group) | 1.23 | 38.69 | 6984 |
| inside: large (sheet panel) | 0.76 | 48.54 | 28224 |

Diff picture: `r13/runs/clear/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.36 | 0.37 | §10.1 |
| small (mini button): effective blur σ px | 1.82 | 1.80 | §10.1 |
| small (mini button): mean luminance inside | 198.69 | 200.34 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (199, 199, 199) | (200, 200, 200) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | 0.00 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.36 | 0.37 | §10.1 |
| medium (toolbar group): effective blur σ px | 1.81 | 1.80 | §10.1 |
| medium (toolbar group): mean luminance inside | 200.44 | 200.28 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (200, 200, 200) | (200, 200, 200) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -0.98 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 188.00 | 186.50 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (188, 188, 188) | (186, 186, 186) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -2.25 | -1.62 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -0.88 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.12 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.98 | 43.27 | 29336 |
| outside it | 0.20 | 37.99 | 90664 |
| inside: medium | 0.98 | 43.27 | 29336 |

Diff picture: `r13/runs/clear/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 122.05 | 121.11 | §10.5, §10.6 |
| medium: mean RGB inside | (122, 122, 122) | (121, 121, 122) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -20.28 | -2.88 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -1.75 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -0.88 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.65 | 50.95 | 29336 |
| outside it | 0.17 | 44.16 | 90664 |
| inside: medium | 0.65 | 50.95 | 29336 |

Diff picture: `r13/runs/clear/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 187.14 | 186.38 | §10.5, §10.6 |
| medium: mean RGB inside | (187, 187, 187) | (186, 186, 186) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -17.09 | -2.13 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -1.25 | §10.8 |
| medium: darkening 17-24 px | -1.62 | -0.50 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.35 | 79.60 | 54000 |
| outside it | 0.29 | 38.25 | 66000 |
| inside: regular | 3.80 | 43.36 | 13500 |
| inside: clear | 3.59 | 79.60 | 13500 |
| inside: tint blue | 2.12 | 46.75 | 13500 |
| inside: interactive (at rest) | 3.87 | 43.36 | 13500 |

Diff picture: `r13/runs/clear/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.09 | 0.10 | §10.1 |
| regular: effective blur σ px | 2.78 | 2.73 | §10.1 |
| regular: mean luminance inside | 118.80 | 120.73 | §10.5, §10.6 |
| regular: mean RGB inside | (119, 119, 119) | (121, 121, 121) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.84 | 0.84 | §10.1 |
| clear: effective blur σ px | 0.76 | 0.76 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 3.36 | 3.36 | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 146.21 | 146.28 | §10.5, §10.6 |
| clear: mean RGB inside | (146, 146, 146) | (146, 146, 146) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | 0.00 | §10.8 |
| clear: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.01 | 0.00 | §10.1 |
| tint blue: effective blur σ px | 3.92 | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 122.07 | 120.35 | §10.5, §10.6 |
| tint blue: mean RGB inside | (17, 150, 252) | (16, 149, 248) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.09 | 0.10 | §10.1 |
| interactive (at rest): effective blur σ px | 2.78 | 2.73 | §10.1 |
| interactive (at rest): mean luminance inside | 118.76 | 120.73 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (119, 119, 119) | (121, 121, 121) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.34 | 79.60 | 54000 |
| outside it | 0.35 | 51.28 | 66000 |
| inside: regular | 3.54 | 54.48 | 13500 |
| inside: clear | 3.66 | 79.60 | 13500 |
| inside: tint blue | 2.47 | 53.38 | 13500 |
| inside: interactive (at rest) | 3.68 | 59.34 | 13500 |

Diff picture: `r13/runs/clear/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.10 | 0.11 | §10.1 |
| regular: effective blur σ px | 2.70 | 2.67 | §10.1 |
| regular: mean luminance inside | 188.92 | 189.47 | §10.5, §10.6 |
| regular: mean RGB inside | (189, 189, 189) | (189, 189, 189) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.00 | -1.88 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.84 | 0.84 | §10.1 |
| clear: effective blur σ px | 0.76 | 0.76 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 3.36 | 3.36 | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 146.21 | 146.28 | §10.5, §10.6 |
| clear: mean RGB inside | (146, 146, 146) | (146, 146, 146) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | 0.00 | §10.8 |
| clear: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.02 | 0.01 | §10.1 |
| tint blue: effective blur σ px | 3.57 | 4.04 | §10.1 |
| tint blue: mean luminance inside | 96.43 | 100.22 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 120, 229) | (9, 121, 230) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.79 | -1.88 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.10 | 0.11 | §10.1 |
| interactive (at rest): effective blur σ px | 2.70 | 2.67 | §10.1 |
| interactive (at rest): mean luminance inside | 188.90 | 189.47 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (189, 189, 189) | (189, 189, 189) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.00 | -1.88 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

