# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.47 | 60.24 | 12880 |
| outside it | 0.14 | 30.09 | 107120 |

Diff picture: `runs/tinted/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.29 | 0.26 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 42.91 | 44.91 | §10.5, §10.6 |
| … rms residual (levels) | 3.24 | 4.84 | how straight the line is |
| label flip (grey beneath) | never: all light | never: all light | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.34 | 64.56 | 12880 |
| outside it | 0.11 | 14.55 | 107120 |

Diff picture: `runs/tinted/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.28 | 0.29 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 180.45 | 185.32 | §10.5, §10.6 |
| … rms residual (levels) | 1.08 | 0.22 | how straight the line is |
| label flip (grey beneath) | never: all dark | never: all dark | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.67 | 18.30 | 29336 |
| outside it | 0.31 | 28.60 | 90664 |
| inside: medium | 3.67 | 18.30 | 29336 |

Diff picture: `runs/tinted/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.44 | 0.44 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.53 | 1.71 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 7.00 | 49.06 | 29336 |
| outside it | 0.14 | 38.19 | 90664 |
| inside: medium | 7.00 | 49.06 | 29336 |

Diff picture: `runs/tinted/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.56 | 0.47 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.98 | 1.62 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 5.11 | 28.63 | 15968 |
| outside it | 0.20 | 31.60 | 104032 |
| inside: 20-left | 5.04 | 21.10 | 3992 |
| inside: 20-right | 5.18 | 28.63 | 3992 |
| inside: 4-left | 5.08 | 25.43 | 3992 |
| inside: 4-right | 5.13 | 28.63 | 3992 |

Diff picture: `runs/tinted/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.18 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 12.80 | 19.78 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 8 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 3.55 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.00 | 0.09 | §10.1 |
| 20-left: effective blur σ px | ≥ 4.14 (stripes gone) | 2.81 | §10.1 |
| 20-left: mean luminance inside | 82.78 | 71.22 | §10.5, §10.6 |
| 20-left: mean RGB inside | (83, 83, 83) | (71, 71, 72) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.45 | -3.81 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.58 | 36.69 | 15968 |
| outside it | 0.20 | 42.58 | 104032 |
| inside: 20-left | 4.60 | 32.33 | 3992 |
| inside: 20-right | 4.56 | 36.69 | 3992 |
| inside: 4-left | 4.59 | 32.33 | 3992 |
| inside: 4-right | 4.55 | 36.69 | 3992 |

Diff picture: `runs/tinted/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.18 | 0.18 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 15.79 | 18.91 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 6 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 3.55 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.00 | 0.13 | §10.1 |
| 20-left: effective blur σ px | ≥ 4.14 (stripes gone) | 2.59 | §10.1 |
| 20-left: mean luminance inside | 216.84 | 220.00 | §10.5, §10.6 |
| 20-left: mean RGB inside | (217, 217, 217) | (219, 219, 219) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.47 | -3.81 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## controls (dark)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 4.61 | 131.21 | 172800 |

Diff picture: `runs/tinted/diff/controls-dark.diff.png` (Apple | Ljós | ΔE·8).

## controls (light)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 4.97 | 132.02 | 172800 |

Diff picture: `runs/tinted/diff/controls-light.diff.png` (Apple | Ljós | ΔE·8).

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.54 | 22.57 | 29336 |
| outside it | 0.04 | 15.82 | 90664 |
| inside: medium | 2.54 | 22.57 | 29336 |

Diff picture: `runs/tinted/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 50 | 42 | §10.2 |
| peak lift over the middle, levels | 45.71 | 11.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.01 | -0.33 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 31.11 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (31, 31, 32) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.10 | 50.10 | 29336 |
| outside it | 0.02 | 44.11 | 90664 |
| inside: medium | 1.10 | 50.10 | 29336 |

Diff picture: `runs/tinted/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 29 | 25 | §10.2 |
| peak lift over the middle, levels | 38.93 | 16.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 184.00 | 182.00 | §10.5 |
| mean RGB in the middle | (184, 184, 184) | (182, 182, 182) | §10.5 |

## heights (dark)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 2.39 | 70.17 | 80000 |

Diff picture: `runs/tinted/diff/heights-dark.diff.png` (Apple | Ljós | ΔE·8).

## heights (light)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 2.15 | 98.78 | 80000 |

Diff picture: `runs/tinted/diff/heights-light.diff.png` (Apple | Ljós | ΔE·8).

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.82 | 28.77 | 36696 |
| outside it | 0.21 | 41.47 | 155304 |
| inside: small (mini button) | 4.58 | 14.18 | 1488 |
| inside: medium (toolbar group) | 5.21 | 24.53 | 6984 |
| inside: large (sheet panel) | 0.83 | 28.77 | 28224 |

Diff picture: `runs/tinted/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.00 | 0.10 | §10.1 |
| small (mini button): effective blur σ px | ≥ 4.14 (stripes gone) | 2.73 | §10.1 |
| small (mini button): mean luminance inside | 81.98 | 78.12 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (82, 82, 82) | (78, 78, 79) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.59 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.00 | 0.09 | §10.1 |
| medium (toolbar group): effective blur σ px | ≥ 4.14 (stripes gone) | 2.81 | §10.1 |
| medium (toolbar group): mean luminance inside | 82.71 | 71.22 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (83, 83, 83) | (71, 71, 73) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.68 | -3.08 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 75.99 | 75.11 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (76, 76, 76) | (75, 75, 76) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -6.68 | -4.50 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -2.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -0.63 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.02 | 45.32 | 36696 |
| outside it | 0.14 | 38.12 | 155304 |
| inside: small (mini button) | 4.46 | 16.80 | 1488 |
| inside: medium (toolbar group) | 4.55 | 37.11 | 6984 |
| inside: large (sheet panel) | 1.27 | 45.32 | 28224 |

Diff picture: `runs/tinted/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.00 | 0.12 | §10.1 |
| small (mini button): effective blur σ px | ≥ 4.14 (stripes gone) | 2.62 | §10.1 |
| small (mini button): mean luminance inside | 214.76 | 221.00 | §10.5, §10.6 |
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
| inside the glass | 0.83 | 30.00 | 29336 |
| outside it | 0.19 | 40.69 | 90664 |
| inside: medium | 0.83 | 30.00 | 29336 |

Diff picture: `runs/tinted/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 76.00 | 75.11 | §10.5, §10.6 |
| medium: mean RGB inside | (76, 76, 76) | (75, 75, 76) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -22.07 | -5.75 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -3.25 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -1.25 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.00 | 47.21 | 29336 |
| outside it | 0.09 | 44.72 | 90664 |
| inside: medium | 1.00 | 47.21 | 29336 |

Diff picture: `runs/tinted/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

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
| inside the glass | 5.91 | 36.40 | 54000 |
| outside it | 0.38 | 36.23 | 66000 |
| inside: regular | 1.33 | 29.91 | 13500 |
| inside: clear | 17.28 | 36.40 | 13500 |
| inside: tint blue | 3.61 | 33.45 | 13500 |
| inside: interactive (at rest) | 1.41 | 34.94 | 13500 |

Diff picture: `runs/tinted/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.00 | 0.02 | §10.1 |
| regular: effective blur σ px | ≥ 4.14 (stripes gone) | 3.65 | §10.1 |
| regular: mean luminance inside | 76.00 | 74.86 | §10.5, §10.6 |
| regular: mean RGB inside | (76, 76, 76) | (75, 75, 76) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.59 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.00 | 0.45 | §10.1 |
| clear: effective blur σ px | ≥ 4.14 (stripes gone) | 1.60 | §10.1 |
| clear: mean luminance inside | 154.00 | 188.59 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (189, 189, 189) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 118.22 | 117.63 | §10.5, §10.6 |
| tint blue: mean RGB inside | (8, 148, 254) | (13, 146, 246) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.59 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.00 | 0.02 | §10.1 |
| interactive (at rest): effective blur σ px | ≥ 4.14 (stripes gone) | 3.65 | §10.1 |
| interactive (at rest): mean luminance inside | 76.00 | 74.86 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (76, 76, 76) | (75, 75, 76) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.59 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 5.85 | 48.58 | 54000 |
| outside it | 0.54 | 46.04 | 66000 |
| inside: regular | 1.45 | 41.43 | 13500 |
| inside: clear | 17.38 | 48.58 | 13500 |
| inside: tint blue | 3.05 | 39.23 | 13500 |
| inside: interactive (at rest) | 1.54 | 41.43 | 13500 |

Diff picture: `runs/tinted/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.00 | 0.03 | §10.1 |
| regular: effective blur σ px | ≥ 4.14 (stripes gone) | 3.33 | §10.1 |
| regular: mean luminance inside | 220.00 | 219.98 | §10.5, §10.6 |
| regular: mean RGB inside | (220, 220, 220) | (220, 220, 220) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -1.75 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.00 | 0.45 | §10.1 |
| clear: effective blur σ px | ≥ 4.14 (stripes gone) | 1.60 | §10.1 |
| clear: mean luminance inside | 154.00 | 188.59 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (189, 189, 189) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 102.02 | 101.97 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 127, 241) | (11, 123, 232) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.80 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.00 | 0.03 | §10.1 |
| interactive (at rest): effective blur σ px | ≥ 4.14 (stripes gone) | 3.33 | §10.1 |
| interactive (at rest): mean luminance inside | 220.00 | 219.98 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (220, 220, 220) | (220, 220, 220) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -1.75 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

