# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.94 | 65.51 | 12880 |
| outside it | 0.09 | 25.05 | 107120 |

Diff picture: `r13/runs/tint-0.5/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.59 | 0.56 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 51.72 | 52.86 | §10.5, §10.6 |
| … rms residual (levels) | 6.50 | 7.91 | how straight the line is |
| label flip (grey beneath) | never: all light | never: all light | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.08 | 76.95 | 12880 |
| outside it | 0.10 | 16.38 | 107120 |

Diff picture: `r13/runs/tint-0.5/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.46 | 0.46 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 135.90 | 136.61 | §10.5, §10.6 |
| … rms residual (levels) | 1.27 | 2.56 | how straight the line is |
| label flip (grey beneath) | never: all dark | never: all dark | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.32 | 26.15 | 29336 |
| outside it | 0.30 | 22.37 | 90664 |
| inside: medium | 2.32 | 26.15 | 29336 |

Diff picture: `r13/runs/tint-0.5/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.80 | 0.81 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.37 | 1.46 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.45 | 52.71 | 29336 |
| outside it | 0.23 | 39.65 | 90664 |
| inside: medium | 3.45 | 52.71 | 29336 |

Diff picture: `r13/runs/tint-0.5/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.81 | 0.77 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.76 | 1.68 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.11 | 37.84 | 15968 |
| outside it | 0.21 | 29.96 | 104032 |
| inside: 20-left | 4.06 | 24.76 | 3992 |
| inside: 20-right | 4.16 | 37.84 | 3992 |
| inside: 4-left | 4.09 | 25.60 | 3992 |
| inside: 4-right | 4.13 | 37.49 | 3992 |

Diff picture: `r13/runs/tint-0.5/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.14 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 13.09 | 15.67 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 2 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 2.01 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.18 | 0.26 | §10.1 |
| 20-left: effective blur σ px | 2.36 | 2.08 | §10.1 |
| 20-left: mean luminance inside | 116.04 | 112.85 | §10.5, §10.6 |
| 20-left: mean RGB inside | (115, 115, 115) | (112, 112, 112) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -1.78 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.07 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.35 | 39.54 | 15968 |
| outside it | 0.14 | 56.62 | 104032 |
| inside: 20-left | 2.34 | 38.30 | 3992 |
| inside: 20-right | 2.32 | 39.54 | 3992 |
| inside: 4-left | 2.40 | 37.94 | 3992 |
| inside: 4-right | 2.34 | 39.54 | 3992 |

Diff picture: `r13/runs/tint-0.5/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.14 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 14.60 | 14.77 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 1.31 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.12 | 0.17 | §10.1 |
| 20-left: effective blur σ px | 2.61 | 2.41 | §10.1 |
| 20-left: mean luminance inside | 206.08 | 205.05 | §10.5, §10.6 |
| 20-left: mean RGB inside | (206, 206, 206) | (204, 204, 204) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.02 | -1.20 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## controls (dark)

Pictures: Apple 960x720 (scale 2), Ljós 960x720 (scale 2); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.69 | 101.09 | 172800 |

Diff picture: `r13/runs/tint-0.5/diff/controls-dark.diff.png` (Apple | Ljós | ΔE·8).

## controls (light)

Pictures: Apple 960x720 (scale 2), Ljós 960x720 (scale 2); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.76 | 102.16 | 172800 |

Diff picture: `r13/runs/tint-0.5/diff/controls-light.diff.png` (Apple | Ljós | ΔE·8).

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.09 | 21.66 | 29336 |
| outside it | 0.07 | 18.49 | 90664 |
| inside: medium | 1.09 | 21.66 | 29336 |

Diff picture: `r13/runs/tint-0.5/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 37 | 37 | §10.2 |
| peak lift over the middle, levels | 73.58 | 59.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.01 | -0.72 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 32.00 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (32, 32, 32) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.09 | 43.19 | 29336 |
| outside it | 0.05 | 39.63 | 90664 |
| inside: medium | 1.09 | 43.19 | 29336 |

Diff picture: `r13/runs/tint-0.5/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 25 | 24 | §10.2 |
| peak lift over the middle, levels | 68.35 | 66.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.01 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 136.00 | 138.00 | §10.5 |
| mean RGB in the middle | (136, 136, 136) | (138, 138, 138) | §10.5 |

## heights (dark)

Pictures: Apple 800x400 (scale 2), Ljós 800x400 (scale 2); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.57 | 65.92 | 80000 |

Diff picture: `r13/runs/tint-0.5/diff/heights-dark.diff.png` (Apple | Ljós | ΔE·8).

## heights (light)

Pictures: Apple 800x400 (scale 2), Ljós 800x400 (scale 2); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.67 | 84.67 | 80000 |

Diff picture: `r13/runs/tint-0.5/diff/heights-light.diff.png` (Apple | Ljós | ΔE·8).

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 1280x600 (scale 2); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.93 | 42.85 | 36696 |
| outside it | 0.23 | 38.14 | 155304 |
| inside: small (mini button) | 4.58 | 23.56 | 1488 |
| inside: medium (toolbar group) | 4.11 | 37.46 | 6984 |
| inside: large (sheet panel) | 1.25 | 42.85 | 28224 |

Diff picture: `r13/runs/tint-0.5/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.18 | 0.26 | §10.1 |
| small (mini button): effective blur σ px | 2.37 | 2.08 | §10.1 |
| small (mini button): mean luminance inside | 115.02 | 112.89 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (115, 115, 115) | (113, 113, 113) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | 0.00 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.18 | 0.26 | §10.1 |
| medium (toolbar group): effective blur σ px | 2.36 | 2.08 | §10.1 |
| medium (toolbar group): mean luminance inside | 115.90 | 112.86 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (116, 116, 116) | (113, 113, 113) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -1.48 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 115.44 | 117.07 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (115, 116, 115) | (117, 117, 118) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -5.95 | -2.38 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -1.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -0.50 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 1280x600 (scale 2); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.07 | 49.51 | 36696 |
| outside it | 0.16 | 39.69 | 155304 |
| inside: small (mini button) | 2.52 | 21.59 | 1488 |
| inside: medium (toolbar group) | 2.18 | 39.54 | 6984 |
| inside: large (sheet panel) | 0.72 | 49.51 | 28224 |

Diff picture: `r13/runs/tint-0.5/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.12 | 0.17 | §10.1 |
| small (mini button): effective blur σ px | 2.62 | 2.41 | §10.1 |
| small (mini button): mean luminance inside | 204.24 | 205.08 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (204, 204, 204) | (205, 205, 205) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | 0.00 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.12 | 0.17 | §10.1 |
| medium (toolbar group): effective blur σ px | 2.61 | 2.41 | §10.1 |
| medium (toolbar group): mean luminance inside | 206.04 | 205.06 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (206, 206, 206) | (205, 205, 205) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -0.98 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 203.24 | 201.85 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (203, 203, 203) | (202, 202, 202) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -3.12 | -1.62 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -0.88 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.12 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.07 | 42.71 | 29336 |
| outside it | 0.20 | 38.14 | 90664 |
| inside: medium | 1.07 | 42.71 | 29336 |

Diff picture: `r13/runs/tint-0.5/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 115.95 | 117.08 | §10.5, §10.6 |
| medium: mean RGB inside | (116, 116, 116) | (117, 117, 118) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -20.56 | -2.88 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -1.75 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -0.88 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.44 | 48.78 | 29336 |
| outside it | 0.17 | 43.78 | 90664 |
| inside: medium | 0.44 | 48.78 | 29336 |

Diff picture: `r13/runs/tint-0.5/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 202.11 | 202.00 | §10.5, §10.6 |
| medium: mean RGB inside | (202, 202, 202) | (202, 202, 202) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -17.09 | -2.13 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -1.25 | §10.8 |
| medium: darkening 17-24 px | -1.62 | -0.50 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.40 | 50.27 | 54000 |
| outside it | 0.29 | 36.47 | 66000 |
| inside: regular | 3.10 | 42.68 | 13500 |
| inside: clear | 5.32 | 50.27 | 13500 |
| inside: tint blue | 1.98 | 46.61 | 13500 |
| inside: interactive (at rest) | 3.22 | 42.68 | 13500 |

Diff picture: `r13/runs/tint-0.5/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.03 | 0.04 | §10.1 |
| regular: effective blur σ px | 3.36 | 3.26 | §10.1 |
| regular: mean luminance inside | 116.05 | 121.27 | §10.5, §10.6 |
| regular: mean RGB inside | (116, 116, 116) | (121, 121, 122) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.53 | 0.46 | §10.1 |
| clear: effective blur σ px | 1.44 | 1.58 | §10.1 |
| clear: mean luminance inside | 153.91 | 153.78 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (154, 154, 154) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | 0.00 | §10.8 |
| clear: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 121.85 | 120.35 | §10.5, §10.6 |
| tint blue: mean RGB inside | (16, 151, 252) | (16, 149, 248) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.03 | 0.04 | §10.1 |
| interactive (at rest): effective blur σ px | 3.35 | 3.26 | §10.1 |
| interactive (at rest): mean luminance inside | 116.00 | 121.27 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (116, 116, 116) | (121, 121, 122) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 800x600 (scale 2); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.66 | 61.19 | 54000 |
| outside it | 0.35 | 50.97 | 66000 |
| inside: regular | 1.72 | 55.65 | 13500 |
| inside: clear | 5.40 | 61.19 | 13500 |
| inside: tint blue | 1.65 | 53.83 | 13500 |
| inside: interactive (at rest) | 1.88 | 57.02 | 13500 |

Diff picture: `r13/runs/tint-0.5/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.04 | 0.04 | §10.1 |
| regular: effective blur σ px | 3.30 | 3.19 | §10.1 |
| regular: mean luminance inside | 201.33 | 200.92 | §10.5, §10.6 |
| regular: mean RGB inside | (201, 201, 201) | (201, 201, 201) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.00 | -1.88 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.53 | 0.46 | §10.1 |
| clear: effective blur σ px | 1.44 | 1.58 | §10.1 |
| clear: mean luminance inside | 153.91 | 153.78 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (154, 154, 154) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | 0.00 | §10.8 |
| clear: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.01 | 0.00 | §10.1 |
| tint blue: effective blur σ px | 4.05 | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 98.79 | 100.99 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 123, 234) | (10, 122, 232) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.79 | -1.88 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.04 | 0.04 | §10.1 |
| interactive (at rest): effective blur σ px | 3.30 | 3.19 | §10.1 |
| interactive (at rest): mean luminance inside | 201.31 | 200.92 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (201, 201, 201) | (201, 201, 201) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.00 | -1.88 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

