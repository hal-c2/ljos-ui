# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 11.91 | 100.00 | 12880 |
| outside it | 0.12 | 28.48 | 107120 |

Diff picture: `runs/clear/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.59 | 0.85 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 50.71 | 1.43 | §10.5, §10.6 |
| … rms residual (levels) | 6.39 | 0.31 | how straight the line is |
| label flip (grey beneath) | never: all light | 122 (between 117 and 127; light text below, dark above) | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 12.57 | 100.00 | 12880 |
| outside it | 0.11 | 19.76 | 107120 |

Diff picture: `runs/clear/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.58 | 0.87 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 105.12 | 41.19 | §10.5, §10.6 |
| … rms residual (levels) | 1.07 | 0.46 | how straight the line is |
| label flip (grey beneath) | never: all dark | 122 (between 117 and 127; light text below, dark above) | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 8.13 | 46.78 | 29336 |
| outside it | 0.41 | 22.53 | 90664 |
| inside: medium | 8.13 | 46.78 | 29336 |

Diff picture: `runs/clear/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.90 | 0.98 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.52 | 1.14 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 7.92 | 46.62 | 29336 |
| outside it | 0.26 | 27.51 | 90664 |
| inside: medium | 7.92 | 46.62 | 29336 |

Diff picture: `runs/clear/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 1.00 | 1.13 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.74 | 1.29 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 21.64 | 51.73 | 15968 |
| outside it | 0.44 | 71.12 | 104032 |
| inside: 20-left | 21.58 | 39.47 | 3992 |
| inside: 20-right | 21.78 | 49.46 | 3992 |
| inside: 4-left | 21.59 | 51.73 | 3992 |
| inside: 4-right | 21.60 | 49.46 | 3992 |

Diff picture: `runs/clear/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.82 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 13.92 | 103.09 | §10.9 |
| spacing 20 (merges): verdict | not bridged | bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 35 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 4.02 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.46 | 0.00 | §10.1 |
| 20-left: effective blur σ px | 1.59 | ≥ 4.14 (stripes gone) | §10.1 |
| 20-left: mean luminance inside | 99.71 | 90.83 | §10.5, §10.6 |
| 20-left: mean RGB inside | (98, 98, 98) | (91, 91, 91) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -3.72 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.07 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 14.97 | 55.48 | 15968 |
| outside it | 0.43 | 85.63 | 104032 |
| inside: 20-left | 15.34 | 39.31 | 3992 |
| inside: 20-right | 14.72 | 55.48 | 3992 |
| inside: 4-left | 15.13 | 29.67 | 3992 |
| inside: 4-right | 14.70 | 29.33 | 3992 |

Diff picture: `runs/clear/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.82 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 15.41 | 102.33 | §10.9 |
| spacing 20 (merges): verdict | not bridged | bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 0 | 34 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 4.02 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.36 | 0.00 | §10.1 |
| 20-left: effective blur σ px | 1.81 | ≥ 4.14 (stripes gone) | §10.1 |
| 20-left: mean luminance inside | 200.48 | 171.00 | §10.5, §10.6 |
| 20-left: mean RGB inside | (199, 199, 199) | (171, 171, 171) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -3.72 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.07 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## controls (dark)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 4.29 | 135.66 | 172800 |

Diff picture: `runs/clear/diff/controls-dark.diff.png` (Apple | Ljós | ΔE·8).

## controls (light)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 4.77 | 136.72 | 172800 |

Diff picture: `runs/clear/diff/controls-light.diff.png` (Apple | Ljós | ΔE·8).

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 11.49 | 44.76 | 29336 |
| outside it | 0.08 | 31.66 | 90664 |
| inside: medium | 11.49 | 44.76 | 29336 |

Diff picture: `runs/clear/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 40 | 8 | §10.2 |
| peak lift over the middle, levels | 60.92 | 156.95 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | 0.12 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 8.11 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (8, 8, 9) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 10.12 | 49.33 | 29336 |
| outside it | 0.05 | 42.31 | 90664 |
| inside: medium | 10.12 | 49.33 | 29336 |

Diff picture: `runs/clear/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 22 | 9 | §10.2 |
| peak lift over the middle, levels | 77.01 | 152.44 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.01 | -0.01 | §10.3: 0 means none |
| mean luminance in the middle | 103.00 | 79.00 | §10.5 |
| mean RGB in the middle | (103, 103, 103) | (79, 79, 79) | §10.5 |

## heights (dark)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 1.15 | 70.17 | 80000 |

Diff picture: `runs/clear/diff/heights-dark.diff.png` (Apple | Ljós | ΔE·8).

## heights (light)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 1.48 | 98.78 | 80000 |

Diff picture: `runs/clear/diff/heights-light.diff.png` (Apple | Ljós | ΔE·8).

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 19.53 | 51.04 | 36696 |
| outside it | 0.14 | 31.12 | 155304 |
| inside: small (mini button) | 19.42 | 46.92 | 1488 |
| inside: medium (toolbar group) | 21.71 | 51.04 | 6984 |
| inside: large (sheet panel) | 19.00 | 27.18 | 28224 |

Diff picture: `runs/clear/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.45 | 0.06 | §10.1 |
| small (mini button): effective blur σ px | 1.60 | 3.05 | §10.1 |
| small (mini button): mean luminance inside | 98.79 | 106.85 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (99, 99, 99) | (107, 107, 107) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.46 | 0.00 | §10.1 |
| medium (toolbar group): effective blur σ px | 1.59 | ≥ 4.14 (stripes gone) | §10.1 |
| medium (toolbar group): mean luminance inside | 99.66 | 90.65 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (100, 100, 100) | (91, 91, 91) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -2.99 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 122.00 | 73.11 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (122, 122, 122) | (73, 73, 74) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -5.13 | -8.62 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -3.88 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -0.75 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 7.82 | 38.91 | 36696 |
| outside it | 0.18 | 31.09 | 155304 |
| inside: small (mini button) | 16.95 | 38.91 | 1488 |
| inside: medium (toolbar group) | 15.14 | 29.33 | 6984 |
| inside: large (sheet panel) | 5.53 | 37.94 | 28224 |

Diff picture: `runs/clear/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.36 | 0.06 | §10.1 |
| small (mini button): effective blur σ px | 1.82 | 3.05 | §10.1 |
| small (mini button): mean luminance inside | 198.69 | 149.73 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (199, 199, 199) | (150, 150, 150) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.36 | 0.00 | §10.1 |
| medium (toolbar group): effective blur σ px | 1.81 | ≥ 4.14 (stripes gone) | §10.1 |
| medium (toolbar group): mean luminance inside | 200.44 | 171.00 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (200, 200, 200) | (171, 171, 171) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -2.99 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 188.00 | 202.00 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (188, 188, 188) | (202, 202, 202) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -2.25 | -8.62 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -3.88 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.75 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 11.97 | 33.91 | 29336 |
| outside it | 0.26 | 33.54 | 90664 |
| inside: medium | 11.97 | 33.91 | 29336 |

Diff picture: `runs/clear/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 122.05 | 90.56 | §10.5, §10.6 |
| medium: mean RGB inside | (122, 122, 122) | (90, 90, 91) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -20.28 | -7.00 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -1.12 | §10.8 |
| medium: darkening 17-24 px | -2.50 | 0.00 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 5.71 | 38.00 | 29336 |
| outside it | 0.18 | 36.46 | 90664 |
| inside: medium | 5.71 | 38.00 | 29336 |

Diff picture: `runs/clear/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 187.14 | 171.00 | §10.5, §10.6 |
| medium: mean RGB inside | (187, 187, 187) | (171, 171, 171) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -17.09 | -7.00 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -1.12 | §10.8 |
| medium: darkening 17-24 px | -1.62 | 0.00 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 25.32 | 100.00 | 54000 |
| outside it | 0.37 | 35.02 | 66000 |
| inside: regular | 10.65 | 100.00 | 13500 |
| inside: clear | 34.16 | 100.00 | 13500 |
| inside: tint blue | 45.64 | 97.97 | 13500 |
| inside: interactive (at rest) | 10.85 | 99.18 | 13500 |

Diff picture: `runs/clear/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.09 | 0.00 | §10.1 |
| regular: effective blur σ px | 2.78 | ≥ 4.14 (stripes gone) | §10.1 |
| regular: mean luminance inside | 118.80 | 90.56 | §10.5, §10.6 |
| regular: mean RGB inside | (119, 119, 119) | (90, 90, 91) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.84 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.84 | 0.10 | §10.1 |
| clear: effective blur σ px | 0.76 | 2.75 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 3.36 | - | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 146.21 | 103.81 | §10.5, §10.6 |
| clear: mean RGB inside | (146, 146, 146) | (104, 104, 104) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.01 | 0.00 | §10.1 |
| tint blue: effective blur σ px | 3.92 | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 122.07 | 90.34 | §10.5, §10.6 |
| tint blue: mean RGB inside | (17, 150, 252) | (66, 96, 125) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.84 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.09 | 0.00 | §10.1 |
| interactive (at rest): effective blur σ px | 2.78 | ≥ 4.14 (stripes gone) | §10.1 |
| interactive (at rest): mean luminance inside | 118.76 | 90.56 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (119, 119, 119) | (90, 90, 91) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.84 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 25.34 | 72.79 | 54000 |
| outside it | 0.55 | 68.37 | 66000 |
| inside: regular | 6.63 | 36.15 | 13500 |
| inside: clear | 33.62 | 63.80 | 13500 |
| inside: tint blue | 54.43 | 72.79 | 13500 |
| inside: interactive (at rest) | 6.67 | 36.37 | 13500 |

Diff picture: `runs/clear/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.10 | 0.00 | §10.1 |
| regular: effective blur σ px | 2.70 | ≥ 4.14 (stripes gone) | §10.1 |
| regular: mean luminance inside | 188.92 | 171.00 | §10.5, §10.6 |
| regular: mean RGB inside | (189, 189, 189) | (171, 171, 171) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.84 | 0.10 | §10.1 |
| clear: effective blur σ px | 0.76 | 2.74 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 3.36 | - | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 146.21 | 154.00 | §10.5, §10.6 |
| clear: mean RGB inside | (146, 146, 146) | (154, 154, 154) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.02 | 0.00 | §10.1 |
| tint blue: effective blur σ px | 3.57 | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 96.43 | 169.47 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 120, 229) | (145, 176, 200) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.79 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.10 | 0.00 | §10.1 |
| interactive (at rest): effective blur σ px | 2.70 | ≥ 4.14 (stripes gone) | §10.1 |
| interactive (at rest): mean luminance inside | 188.90 | 171.00 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (189, 189, 189) | (171, 171, 171) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

