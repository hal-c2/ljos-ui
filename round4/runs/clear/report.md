# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.23 | 58.01 | 12880 |
| outside it | 0.17 | 17.66 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.59 | 0.58 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 50.71 | 52.55 | §10.5, §10.6 |
| … rms residual (levels) | 6.39 | 8.09 | how straight the line is |
| label flip (grey beneath) | never: all light | never: all light | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.55 | 62.24 | 12880 |
| outside it | 0.11 | 12.77 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.58 | 0.57 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 105.12 | 105.80 | §10.5, §10.6 |
| … rms residual (levels) | 1.07 | 3.10 | how straight the line is |
| label flip (grey beneath) | never: all dark | never: all dark | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.20 | 24.17 | 29336 |
| outside it | 0.14 | 17.26 | 90664 |
| inside: medium | 4.20 | 24.17 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.90 | 0.87 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.52 | 1.52 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.14 | 46.24 | 29336 |
| outside it | 0.14 | 35.00 | 90664 |
| inside: medium | 4.14 | 46.24 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 1.00 | 0.99 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.74 | 1.72 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 5.64 | 52.22 | 15968 |
| outside it | 0.32 | 39.72 | 104032 |
| inside: 20-left | 5.42 | 51.87 | 3992 |
| inside: 20-right | 5.70 | 49.51 | 3992 |
| inside: 4-left | 5.58 | 52.22 | 3992 |
| inside: 4-right | 5.86 | 49.51 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.18 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 13.92 | 22.64 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 6 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 6.12 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.46 | 0.49 | §10.1 |
| 20-left: effective blur σ px | 1.59 | 1.51 | §10.1 |
| 20-left: mean luminance inside | 99.71 | 93.65 | §10.5, §10.6 |
| 20-left: mean RGB inside | (98, 98, 98) | (92, 92, 92) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -6.53 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.81 | 40.83 | 15968 |
| outside it | 0.19 | 42.82 | 104032 |
| inside: 20-left | 3.71 | 36.01 | 3992 |
| inside: 20-right | 3.77 | 40.75 | 3992 |
| inside: 4-left | 3.84 | 36.01 | 3992 |
| inside: 4-right | 3.94 | 40.83 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.18 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 15.41 | 17.39 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 3.55 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.36 | 0.39 | §10.1 |
| 20-left: effective blur σ px | 1.81 | 1.74 | §10.1 |
| 20-left: mean luminance inside | 200.48 | 202.25 | §10.5, §10.6 |
| 20-left: mean RGB inside | (199, 199, 199) | (201, 201, 201) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -3.81 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## controls (dark)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.78 | 126.54 | 172800 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/controls-dark.diff.png` (Apple | Ljós | ΔE·8).

## controls (light)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.94 | 113.73 | 172800 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/controls-light.diff.png` (Apple | Ljós | ΔE·8).

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.04 | 22.63 | 29336 |
| outside it | 0.01 | 15.82 | 90664 |
| inside: medium | 1.04 | 22.63 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 40 | 44 | §10.2 |
| peak lift over the middle, levels | 60.92 | 52.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | -0.40 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 32.00 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (32, 32, 32) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.86 | 36.85 | 29336 |
| outside it | 0.02 | 31.53 | 90664 |
| inside: medium | 0.86 | 36.85 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 22 | 27 | §10.2 |
| peak lift over the middle, levels | 77.04 | 75.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.01 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 103.00 | 104.00 | §10.5 |
| mean RGB in the middle | (103, 103, 103) | (104, 104, 104) | §10.5 |

## heights (dark)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.82 | 70.17 | 80000 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/heights-dark.diff.png` (Apple | Ljós | ΔE·8).

## heights (light)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 1.23 | 98.78 | 80000 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/heights-light.diff.png` (Apple | Ljós | ΔE·8).

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.01 | 51.87 | 36696 |
| outside it | 0.16 | 33.23 | 155304 |
| inside: small (mini button) | 5.97 | 51.87 | 1488 |
| inside: medium (toolbar group) | 5.04 | 50.10 | 6984 |
| inside: large (sheet panel) | 1.06 | 39.69 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.45 | 0.49 | §10.1 |
| small (mini button): effective blur σ px | 1.60 | 1.51 | §10.1 |
| small (mini button): mean luminance inside | 98.79 | 93.50 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (99, 99, 99) | (94, 94, 94) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.48 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.46 | 0.49 | §10.1 |
| medium (toolbar group): effective blur σ px | 1.59 | 1.51 | §10.1 |
| medium (toolbar group): mean luminance inside | 99.66 | 93.56 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (100, 100, 100) | (94, 94, 94) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -5.47 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | -0.16 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 122.00 | 120.11 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (122, 122, 122) | (120, 120, 121) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -5.12 | -7.25 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -4.00 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -1.50 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.33 | 47.82 | 36696 |
| outside it | 0.14 | 38.12 | 155304 |
| inside: small (mini button) | 3.65 | 35.26 | 1488 |
| inside: medium (toolbar group) | 3.18 | 40.45 | 6984 |
| inside: large (sheet panel) | 0.75 | 47.82 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.36 | 0.39 | §10.1 |
| small (mini button): effective blur σ px | 1.82 | 1.74 | §10.1 |
| small (mini button): mean luminance inside | 198.69 | 202.29 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (199, 199, 199) | (202, 202, 202) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.36 | 0.39 | §10.1 |
| medium (toolbar group): effective blur σ px | 1.81 | 1.74 | §10.1 |
| medium (toolbar group): mean luminance inside | 200.44 | 202.25 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (200, 200, 200) | (202, 202, 202) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -3.08 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 188.00 | 186.45 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (188, 188, 188) | (186, 186, 186) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -2.25 | -4.50 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -2.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.63 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.12 | 41.75 | 29336 |
| outside it | 0.07 | 34.38 | 90664 |
| inside: medium | 1.12 | 41.75 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 122.05 | 120.11 | §10.5, §10.6 |
| medium: mean RGB inside | (122, 122, 122) | (120, 120, 121) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -20.27 | -9.00 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -5.50 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -2.63 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.68 | 50.52 | 29336 |
| outside it | 0.09 | 43.36 | 90664 |
| inside: medium | 0.68 | 50.52 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 187.14 | 186.25 | §10.5, §10.6 |
| medium: mean RGB inside | (187, 187, 187) | (186, 186, 186) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -17.09 | -5.75 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -3.25 | §10.8 |
| medium: darkening 17-24 px | -1.62 | -1.25 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 7.80 | 87.75 | 54000 |
| outside it | 0.64 | 30.07 | 66000 |
| inside: regular | 5.58 | 42.98 | 13500 |
| inside: clear | 15.56 | 87.75 | 13500 |
| inside: tint blue | 4.45 | 36.99 | 13500 |
| inside: interactive (at rest) | 5.63 | 42.98 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.09 | 0.12 | §10.1 |
| regular: effective blur σ px | 2.78 | 2.62 | §10.1 |
| regular: mean luminance inside | 118.80 | 126.58 | §10.5, §10.6 |
| regular: mean RGB inside | (119, 119, 119) | (127, 127, 127) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.84 | 0.90 | §10.1 |
| clear: effective blur σ px | 0.76 | 0.59 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 3.36 | 2.96 | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 146.21 | 143.52 | §10.5, §10.6 |
| clear: mean RGB inside | (146, 146, 146) | (144, 144, 144) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -8.50 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -1.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.01 | 0.00 | §10.1 |
| tint blue: effective blur σ px | 3.92 | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 122.07 | 116.41 | §10.5, §10.6 |
| tint blue: mean RGB inside | (17, 150, 252) | (16, 144, 239) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.09 | 0.12 | §10.1 |
| interactive (at rest): effective blur σ px | 2.78 | 2.62 | §10.1 |
| interactive (at rest): mean luminance inside | 118.76 | 126.58 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (119, 119, 119) | (127, 127, 127) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 8.16 | 89.29 | 54000 |
| outside it | 0.53 | 51.37 | 66000 |
| inside: regular | 3.81 | 47.91 | 13500 |
| inside: clear | 15.64 | 89.29 | 13500 |
| inside: tint blue | 9.26 | 51.14 | 13500 |
| inside: interactive (at rest) | 3.92 | 48.35 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/clear/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.10 | 0.12 | §10.1 |
| regular: effective blur σ px | 2.70 | 2.61 | §10.1 |
| regular: mean luminance inside | 188.92 | 187.21 | §10.5, §10.6 |
| regular: mean RGB inside | (189, 189, 189) | (187, 187, 187) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.84 | 0.90 | §10.1 |
| clear: effective blur σ px | 0.76 | 0.59 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 3.36 | 2.96 | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 146.21 | 143.52 | §10.5, §10.6 |
| clear: mean RGB inside | (146, 146, 146) | (144, 144, 144) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.02 | 0.01 | §10.1 |
| tint blue: effective blur σ px | 3.57 | 3.96 | §10.1 |
| tint blue: mean luminance inside | 96.43 | 115.08 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 120, 229) | (33, 134, 233) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.79 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.10 | 0.12 | §10.1 |
| interactive (at rest): effective blur σ px | 2.70 | 2.61 | §10.1 |
| interactive (at rest): mean luminance inside | 188.90 | 187.21 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (189, 189, 189) | (187, 187, 187) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

