# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 7.47 | 100.00 | 12880 |
| outside it | 0.11 | 18.93 | 107120 |

Diff picture: `runs/clear-proposed/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.59 | 0.72 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 50.71 | 40.57 | §10.5, §10.6 |
| … rms residual (levels) | 6.39 | 3.28 | how straight the line is |
| label flip (grey beneath) | never: all light | 122 (between 117 and 127; light text below, dark above) | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 6.40 | 100.00 | 12880 |
| outside it | 0.10 | 10.93 | 107120 |

Diff picture: `runs/clear-proposed/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.58 | 0.60 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 105.12 | 107.53 | §10.5, §10.6 |
| … rms residual (levels) | 1.07 | 0.24 | how straight the line is |
| label flip (grey beneath) | never: all dark | 122 (between 117 and 127; light text below, dark above) | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 10.52 | 25.76 | 29336 |
| outside it | 0.29 | 18.96 | 90664 |
| inside: medium | 10.52 | 25.76 | 29336 |

Diff picture: `runs/clear-proposed/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.90 | 0.88 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.52 | 1.22 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.65 | 46.72 | 29336 |
| outside it | 0.14 | 20.90 | 90664 |
| inside: medium | 4.65 | 46.72 | 29336 |

Diff picture: `runs/clear-proposed/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 1.00 | 0.97 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.74 | 1.62 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 14.19 | 60.85 | 15968 |
| outside it | 0.38 | 60.56 | 104032 |
| inside: 20-left | 13.69 | 57.88 | 3992 |
| inside: 20-right | 14.65 | 59.00 | 3992 |
| inside: 4-left | 13.87 | 60.85 | 3992 |
| inside: 4-right | 14.55 | 59.00 | 3992 |

Diff picture: `runs/clear-proposed/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.77 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 13.92 | 77.68 | §10.9 |
| spacing 20 (merges): verdict | not bridged | bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 35 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 4.06 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.46 | 0.30 | §10.1 |
| 20-left: effective blur σ px | 1.59 | 1.99 | §10.1 |
| 20-left: mean luminance inside | 99.71 | 124.56 | §10.5, §10.6 |
| 20-left: mean RGB inside | (98, 98, 98) | (123, 123, 124) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -3.81 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 9.31 | 40.85 | 15968 |
| outside it | 0.38 | 78.79 | 104032 |
| inside: 20-left | 9.47 | 39.52 | 3992 |
| inside: 20-right | 9.14 | 40.85 | 3992 |
| inside: 4-left | 9.42 | 39.52 | 3992 |
| inside: 4-right | 9.22 | 39.63 | 3992 |

Diff picture: `runs/clear-proposed/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.82 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 15.41 | 80.28 | §10.9 |
| spacing 20 (merges): verdict | not bridged | bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 0 | 34 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 4.06 | §10.9 |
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
| outside it | 4.40 | 135.66 | 172800 |

Diff picture: `runs/clear-proposed/diff/controls-dark.diff.png` (Apple | Ljós | ΔE·8).

## controls (light)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 4.87 | 136.72 | 172800 |

Diff picture: `runs/clear-proposed/diff/controls-light.diff.png` (Apple | Ljós | ΔE·8).

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.30 | 25.96 | 29336 |
| outside it | 0.05 | 19.88 | 90664 |
| inside: medium | 2.30 | 25.96 | 29336 |

Diff picture: `runs/clear-proposed/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 40 | 9 | §10.2 |
| peak lift over the middle, levels | 60.92 | 74.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | 0.14 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 35.11 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (35, 35, 36) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.94 | 33.15 | 29336 |
| outside it | 0.02 | 30.24 | 90664 |
| inside: medium | 0.94 | 33.15 | 29336 |

Diff picture: `runs/clear-proposed/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 22 | 9 | §10.2 |
| peak lift over the middle, levels | 77.01 | 63.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.01 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 103.00 | 103.00 | §10.5 |
| mean RGB in the middle | (103, 103, 103) | (103, 103, 103) | §10.5 |

## heights (dark)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 1.24 | 70.17 | 80000 |

Diff picture: `runs/clear-proposed/diff/heights-dark.diff.png` (Apple | Ljós | ΔE·8).

## heights (light)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 1.55 | 98.78 | 80000 |

Diff picture: `runs/clear-proposed/diff/heights-light.diff.png` (Apple | Ljós | ΔE·8).

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.26 | 62.53 | 36696 |
| outside it | 0.21 | 35.67 | 155304 |
| inside: small (mini button) | 15.66 | 62.53 | 1488 |
| inside: medium (toolbar group) | 13.41 | 58.63 | 6984 |
| inside: large (sheet panel) | 1.40 | 25.24 | 28224 |

Diff picture: `runs/clear-proposed/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.45 | 0.32 | §10.1 |
| small (mini button): effective blur σ px | 1.60 | 1.92 | §10.1 |
| small (mini button): mean luminance inside | 98.79 | 133.01 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (99, 99, 99) | (133, 133, 133) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.46 | 0.30 | §10.1 |
| medium (toolbar group): effective blur σ px | 1.59 | 1.99 | §10.1 |
| medium (toolbar group): mean luminance inside | 99.66 | 124.56 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (100, 100, 100) | (124, 124, 125) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -3.08 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 122.00 | 124.11 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (122, 122, 122) | (124, 124, 125) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -5.13 | -4.50 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -2.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -0.63 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.70 | 39.56 | 36696 |
| outside it | 0.14 | 32.62 | 155304 |
| inside: small (mini button) | 9.54 | 37.33 | 1488 |
| inside: medium (toolbar group) | 8.76 | 39.56 | 6984 |
| inside: large (sheet panel) | 2.14 | 30.84 | 28224 |

Diff picture: `runs/clear-proposed/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.36 | 0.26 | §10.1 |
| small (mini button): effective blur σ px | 1.82 | 2.10 | §10.1 |
| small (mini button): mean luminance inside | 198.69 | 183.42 | §10.5, §10.6 |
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
| inside the glass | 1.38 | 27.32 | 29336 |
| outside it | 0.19 | 35.29 | 90664 |
| inside: medium | 1.38 | 27.32 | 29336 |

Diff picture: `runs/clear-proposed/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 122.05 | 124.11 | §10.5, §10.6 |
| medium: mean RGB inside | (122, 122, 122) | (124, 124, 125) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -20.28 | -5.75 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -3.25 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -1.25 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.94 | 33.69 | 29336 |
| outside it | 0.09 | 32.73 | 90664 |
| inside: medium | 1.94 | 33.69 | 29336 |

Diff picture: `runs/clear-proposed/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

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
| inside the glass | 22.28 | 100.00 | 54000 |
| outside it | 0.36 | 30.14 | 66000 |
| inside: regular | 10.52 | 100.00 | 13500 |
| inside: clear | 17.47 | 100.00 | 13500 |
| inside: tint blue | 50.40 | 97.89 | 13500 |
| inside: interactive (at rest) | 10.73 | 99.45 | 13500 |

Diff picture: `runs/clear-proposed/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.09 | 0.30 | §10.1 |
| regular: effective blur σ px | 2.78 | 1.99 | §10.1 |
| regular: mean luminance inside | 118.80 | 124.56 | §10.5, §10.6 |
| regular: mean RGB inside | (119, 119, 119) | (124, 124, 125) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.84 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.84 | 0.70 | §10.1 |
| clear: effective blur σ px | 0.76 | 1.07 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 3.36 | 15.48 | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 146.21 | 137.00 | §10.5, §10.6 |
| clear: mean RGB inside | (146, 146, 146) | (137, 137, 137) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.01 | 0.28 | §10.1 |
| tint blue: effective blur σ px | 3.92 | 2.03 | §10.1 |
| tint blue: mean luminance inside | 122.07 | 122.91 | §10.5, §10.6 |
| tint blue: mean RGB inside | (17, 150, 252) | (100, 130, 146) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.84 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.09 | 0.30 | §10.1 |
| interactive (at rest): effective blur σ px | 2.78 | 1.99 | §10.1 |
| interactive (at rest): mean luminance inside | 118.76 | 124.56 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (119, 119, 119) | (124, 124, 125) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.84 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 22.92 | 93.50 | 54000 |
| outside it | 0.54 | 65.49 | 66000 |
| inside: regular | 7.88 | 34.53 | 13500 |
| inside: clear | 17.37 | 93.50 | 13500 |
| inside: tint blue | 58.47 | 88.68 | 13500 |
| inside: interactive (at rest) | 7.94 | 41.33 | 13500 |

Diff picture: `runs/clear-proposed/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.10 | 0.26 | §10.1 |
| regular: effective blur σ px | 2.70 | 2.09 | §10.1 |
| regular: mean luminance inside | 188.92 | 182.00 | §10.5, §10.6 |
| regular: mean RGB inside | (189, 189, 189) | (182, 182, 182) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.84 | 0.73 | §10.1 |
| clear: effective blur σ px | 0.76 | 1.00 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 3.36 | 8.65 | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 146.21 | 158.00 | §10.5, §10.6 |
| clear: mean RGB inside | (146, 146, 146) | (158, 158, 158) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.02 | 0.25 | §10.1 |
| tint blue: effective blur σ px | 3.57 | 2.13 | §10.1 |
| tint blue: mean luminance inside | 96.43 | 181.66 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 120, 229) | (162, 187, 206) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.79 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.10 | 0.26 | §10.1 |
| interactive (at rest): effective blur σ px | 2.70 | 2.09 | §10.1 |
| interactive (at rest): mean luminance inside | 188.90 | 182.00 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (189, 189, 189) | (182, 182, 182) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

