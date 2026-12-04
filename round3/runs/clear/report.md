# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 6.11 | 57.62 | 12880 |
| outside it | 0.11 | 18.93 | 107120 |

Diff picture: `runs/clear/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.59 | 0.44 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 50.71 | 55.62 | §10.5, §10.6 |
| … rms residual (levels) | 6.39 | 8.43 | how straight the line is |
| label flip (grey beneath) | never: all light | never: all light | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.19 | 65.20 | 12880 |
| outside it | 0.11 | 11.67 | 107120 |

Diff picture: `runs/clear/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.58 | 0.61 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 105.12 | 106.93 | §10.5, §10.6 |
| … rms residual (levels) | 1.07 | 0.26 | how straight the line is |
| label flip (grey beneath) | never: all dark | never: all dark | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 7.36 | 26.43 | 29336 |
| outside it | 0.29 | 18.96 | 90664 |
| inside: medium | 7.36 | 26.43 | 29336 |

Diff picture: `runs/clear/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.90 | 0.80 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.52 | 1.80 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.95 | 37.07 | 29336 |
| outside it | 0.14 | 29.90 | 90664 |
| inside: medium | 4.95 | 37.07 | 29336 |

Diff picture: `runs/clear/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 1.00 | 0.97 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.74 | 1.59 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 15.44 | 39.10 | 15968 |
| outside it | 0.20 | 36.63 | 104032 |
| inside: 20-left | 15.23 | 39.10 | 3992 |
| inside: 20-right | 15.67 | 35.92 | 3992 |
| inside: 4-left | 15.31 | 39.10 | 3992 |
| inside: 4-right | 15.57 | 35.92 | 3992 |

Diff picture: `runs/clear/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.18 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 13.92 | 19.77 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 6 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 3.55 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.46 | 0.16 | §10.1 |
| 20-left: effective blur σ px | 1.59 | 2.42 | §10.1 |
| 20-left: mean luminance inside | 99.71 | 107.62 | §10.5, §10.6 |
| 20-left: mean RGB inside | (98, 98, 98) | (107, 107, 108) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -3.81 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 7.75 | 33.66 | 15968 |
| outside it | 0.19 | 36.51 | 104032 |
| inside: 20-left | 7.84 | 31.26 | 3992 |
| inside: 20-right | 7.60 | 33.66 | 3992 |
| inside: 4-left | 7.82 | 31.26 | 3992 |
| inside: 4-right | 7.72 | 33.66 | 3992 |

Diff picture: `runs/clear/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.18 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 15.41 | 17.64 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 3.55 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.36 | 0.26 | §10.1 |
| 20-left: effective blur σ px | 1.81 | 2.09 | §10.1 |
| 20-left: mean luminance inside | 200.48 | 182.00 | §10.5, §10.6 |
| 20-left: mean RGB inside | (199, 199, 199) | (181, 181, 181) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -3.81 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## controls (dark)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 4.11 | 131.21 | 172800 |

Diff picture: `runs/clear/diff/controls-dark.diff.png` (Apple | Ljós | ΔE·8).

## controls (light)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 4.63 | 132.02 | 172800 |

Diff picture: `runs/clear/diff/controls-light.diff.png` (Apple | Ljós | ΔE·8).

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.32 | 23.41 | 29336 |
| outside it | 0.04 | 16.29 | 90664 |
| inside: medium | 1.32 | 23.41 | 29336 |

Diff picture: `runs/clear/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 40 | 50 | §10.2 |
| peak lift over the middle, levels | 60.92 | 21.00 | §10.2 |
| peak at px inside the edge | 0 | 5 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | 0.28 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 33.11 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (33, 33, 34) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.42 | 36.85 | 29336 |
| outside it | 0.02 | 30.09 | 90664 |
| inside: medium | 0.42 | 36.85 | 29336 |

Diff picture: `runs/clear/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 22 | 30 | §10.2 |
| peak lift over the middle, levels | 77.01 | 34.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.01 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 103.00 | 103.00 | §10.5 |
| mean RGB in the middle | (103, 103, 103) | (103, 103, 103) | §10.5 |

## heights (dark)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.82 | 70.17 | 80000 |

Diff picture: `runs/clear/diff/heights-dark.diff.png` (Apple | Ljós | ΔE·8).

## heights (light)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 1.25 | 98.78 | 80000 |

Diff picture: `runs/clear/diff/heights-light.diff.png` (Apple | Ljós | ΔE·8).

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 5.55 | 41.58 | 36696 |
| outside it | 0.21 | 35.67 | 155304 |
| inside: small (mini button) | 14.72 | 41.58 | 1488 |
| inside: medium (toolbar group) | 15.30 | 38.28 | 6984 |
| inside: large (sheet panel) | 2.65 | 33.12 | 28224 |

Diff picture: `runs/clear/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.45 | 0.18 | §10.1 |
| small (mini button): effective blur σ px | 1.60 | 2.37 | §10.1 |
| small (mini button): mean luminance inside | 98.79 | 114.75 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (99, 99, 99) | (115, 115, 115) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.46 | 0.16 | §10.1 |
| medium (toolbar group): effective blur σ px | 1.59 | 2.43 | §10.1 |
| medium (toolbar group): mean luminance inside | 99.66 | 107.62 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (100, 100, 100) | (108, 108, 108) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -3.08 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 122.00 | 115.00 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (122, 122, 122) | (115, 115, 115) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -5.12 | -4.50 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -2.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -0.63 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.31 | 43.43 | 36696 |
| outside it | 0.14 | 36.08 | 155304 |
| inside: small (mini button) | 7.21 | 29.83 | 1488 |
| inside: medium (toolbar group) | 7.54 | 32.53 | 6984 |
| inside: large (sheet panel) | 2.05 | 43.43 | 28224 |

Diff picture: `runs/clear/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.36 | 0.26 | §10.1 |
| small (mini button): effective blur σ px | 1.82 | 2.10 | §10.1 |
| small (mini button): mean luminance inside | 198.69 | 183.29 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (199, 199, 199) | (183, 183, 183) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.36 | 0.26 | §10.1 |
| medium (toolbar group): effective blur σ px | 1.81 | 2.09 | §10.1 |
| medium (toolbar group): mean luminance inside | 200.44 | 182.00 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (200, 200, 200) | (182, 182, 182) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -3.08 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 188.00 | 182.00 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (188, 188, 188) | (182, 182, 182) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -2.25 | -4.50 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -2.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.63 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.71 | 34.85 | 29336 |
| outside it | 0.19 | 35.29 | 90664 |
| inside: medium | 2.71 | 34.85 | 29336 |

Diff picture: `runs/clear/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 122.05 | 115.00 | §10.5, §10.6 |
| medium: mean RGB inside | (122, 122, 122) | (115, 115, 115) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -20.28 | -5.75 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -3.25 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -1.25 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.82 | 45.86 | 29336 |
| outside it | 0.09 | 41.35 | 90664 |
| inside: medium | 1.82 | 45.86 | 29336 |

Diff picture: `runs/clear/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 187.14 | 182.00 | §10.5, §10.6 |
| medium: mean RGB inside | (187, 187, 187) | (182, 182, 182) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -17.09 | -5.75 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -3.25 | §10.8 |
| medium: darkening 17-24 px | -1.62 | -1.25 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 6.90 | 87.75 | 54000 |
| outside it | 0.35 | 29.48 | 66000 |
| inside: regular | 4.33 | 32.93 | 13500 |
| inside: clear | 17.02 | 87.75 | 13500 |
| inside: tint blue | 1.92 | 32.48 | 13500 |
| inside: interactive (at rest) | 4.34 | 32.93 | 13500 |

Diff picture: `runs/clear/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.09 | 0.03 | §10.1 |
| regular: effective blur σ px | 2.78 | 3.31 | §10.1 |
| regular: mean luminance inside | 118.80 | 113.89 | §10.5, §10.6 |
| regular: mean RGB inside | (119, 119, 119) | (114, 114, 115) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.84 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.84 | 0.71 | §10.1 |
| clear: effective blur σ px | 0.76 | 1.06 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 3.36 | 2.66 | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 146.21 | 150.78 | §10.5, §10.6 |
| clear: mean RGB inside | (146, 146, 146) | (151, 151, 151) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.01 | 0.00 | §10.1 |
| tint blue: effective blur σ px | 3.92 | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 122.07 | 119.63 | §10.5, §10.6 |
| tint blue: mean RGB inside | (17, 150, 252) | (15, 148, 248) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.84 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.09 | 0.03 | §10.1 |
| interactive (at rest): effective blur σ px | 2.78 | 3.31 | §10.1 |
| interactive (at rest): mean luminance inside | 118.76 | 113.89 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (119, 119, 119) | (114, 114, 115) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.84 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 6.76 | 87.75 | 54000 |
| outside it | 0.53 | 44.77 | 66000 |
| inside: regular | 3.93 | 42.01 | 13500 |
| inside: clear | 17.09 | 87.75 | 13500 |
| inside: tint blue | 2.00 | 40.15 | 13500 |
| inside: interactive (at rest) | 4.03 | 42.45 | 13500 |

Diff picture: `runs/clear/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.10 | 0.07 | §10.1 |
| regular: effective blur σ px | 2.70 | 2.97 | §10.1 |
| regular: mean luminance inside | 188.92 | 182.00 | §10.5, §10.6 |
| regular: mean RGB inside | (189, 189, 189) | (182, 182, 182) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.84 | 0.71 | §10.1 |
| clear: effective blur σ px | 0.76 | 1.06 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 3.36 | 2.66 | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 146.21 | 150.78 | §10.5, §10.6 |
| clear: mean RGB inside | (146, 146, 146) | (151, 151, 151) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.02 | 0.00 | §10.1 |
| tint blue: effective blur σ px | 3.57 | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 96.43 | 100.22 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 120, 229) | (9, 121, 230) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.79 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.10 | 0.07 | §10.1 |
| interactive (at rest): effective blur σ px | 2.70 | 2.97 | §10.1 |
| interactive (at rest): mean luminance inside | 188.90 | 182.00 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (189, 189, 189) | (182, 182, 182) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

