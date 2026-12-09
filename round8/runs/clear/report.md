# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.55 | 57.62 | 12880 |
| outside it | 0.08 | 22.41 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.59 | 0.58 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 50.71 | 52.51 | §10.5, §10.6 |
| … rms residual (levels) | 6.39 | 8.07 | how straight the line is |
| label flip (grey beneath) | never: all light | never: all light | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.75 | 62.24 | 12880 |
| outside it | 0.09 | 14.33 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.58 | 0.58 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 105.12 | 105.76 | §10.5, §10.6 |
| … rms residual (levels) | 1.07 | 3.10 | how straight the line is |
| label flip (grey beneath) | never: all dark | never: all dark | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.23 | 25.42 | 29336 |
| outside it | 0.30 | 20.44 | 90664 |
| inside: medium | 3.23 | 25.42 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.90 | 0.90 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.52 | 1.56 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.97 | 47.74 | 29336 |
| outside it | 0.23 | 35.26 | 90664 |
| inside: medium | 3.97 | 47.74 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 1.00 | 0.99 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.74 | 1.71 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.67 | 52.22 | 15968 |
| outside it | 0.23 | 40.99 | 104032 |
| inside: 20-left | 3.50 | 51.84 | 3992 |
| inside: 20-right | 3.68 | 49.55 | 3992 |
| inside: 4-left | 3.67 | 52.22 | 3992 |
| inside: 4-right | 3.85 | 49.57 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.16 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 13.92 | 18.08 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 2 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 2.08 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.46 | 0.46 | §10.1 |
| 20-left: effective blur σ px | 1.59 | 1.58 | §10.1 |
| 20-left: mean luminance inside | 99.71 | 98.67 | §10.5, §10.6 |
| 20-left: mean RGB inside | (98, 98, 98) | (97, 97, 97) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -1.88 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.55 | 40.70 | 15968 |
| outside it | 0.15 | 52.46 | 104032 |
| inside: 20-left | 2.44 | 40.70 | 3992 |
| inside: 20-right | 2.50 | 37.85 | 3992 |
| inside: 4-left | 2.57 | 40.70 | 3992 |
| inside: 4-right | 2.68 | 38.14 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.14 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 15.41 | 14.58 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 1.39 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.36 | 0.37 | §10.1 |
| 20-left: effective blur σ px | 1.81 | 1.79 | §10.1 |
| 20-left: mean luminance inside | 200.48 | 200.25 | §10.5, §10.6 |
| 20-left: mean RGB inside | (199, 199, 199) | (199, 199, 199) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -1.28 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## controls (dark)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.64 | 100.45 | 172800 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/controls-dark.diff.png` (Apple | Ljós | ΔE·8).

## controls (light)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.68 | 102.15 | 172800 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/controls-light.diff.png` (Apple | Ljós | ΔE·8).

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.32 | 22.97 | 29336 |
| outside it | 0.06 | 16.29 | 90664 |
| inside: medium | 1.32 | 22.97 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 40 | 40 | §10.2 |
| peak lift over the middle, levels | 60.92 | 60.89 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | 0.31 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 32.11 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (32, 32, 33) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.68 | 37.25 | 29336 |
| outside it | 0.05 | 30.67 | 90664 |
| inside: medium | 0.68 | 37.25 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 22 | 21 | §10.2 |
| peak lift over the middle, levels | 77.01 | 78.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.01 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 103.00 | 104.00 | §10.5 |
| mean RGB in the middle | (103, 103, 103) | (104, 104, 104) | §10.5 |

## heights (dark)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.49 | 56.61 | 80000 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/heights-dark.diff.png` (Apple | Ljós | ΔE·8).

## heights (light)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.59 | 74.99 | 80000 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/heights-light.diff.png` (Apple | Ljós | ΔE·8).

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.37 | 51.46 | 36696 |
| outside it | 0.23 | 37.75 | 155304 |
| inside: small (mini button) | 3.81 | 51.46 | 1488 |
| inside: medium (toolbar group) | 2.65 | 49.61 | 6984 |
| inside: large (sheet panel) | 0.93 | 41.98 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.45 | 0.46 | §10.1 |
| small (mini button): effective blur σ px | 1.60 | 1.58 | §10.1 |
| small (mini button): mean luminance inside | 98.79 | 98.57 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (99, 99, 99) | (99, 99, 99) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | 0.00 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.46 | 0.46 | §10.1 |
| medium (toolbar group): effective blur σ px | 1.59 | 1.58 | §10.1 |
| medium (toolbar group): mean luminance inside | 99.66 | 98.59 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (100, 100, 100) | (99, 99, 99) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -1.57 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 122.00 | 121.11 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (122, 122, 122) | (121, 121, 122) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -5.13 | -2.38 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -1.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -0.50 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.05 | 48.18 | 36696 |
| outside it | 0.17 | 38.53 | 155304 |
| inside: small (mini button) | 2.47 | 33.76 | 1488 |
| inside: medium (toolbar group) | 1.85 | 38.69 | 6984 |
| inside: large (sheet panel) | 0.78 | 48.18 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.36 | 0.37 | §10.1 |
| small (mini button): effective blur σ px | 1.82 | 1.79 | §10.1 |
| small (mini button): mean luminance inside | 198.69 | 200.29 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (199, 199, 199) | (200, 200, 200) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | 0.00 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.36 | 0.37 | §10.1 |
| medium (toolbar group): effective blur σ px | 1.81 | 1.79 | §10.1 |
| medium (toolbar group): mean luminance inside | 200.44 | 200.25 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (200, 200, 200) | (200, 200, 200) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -1.05 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 188.00 | 186.48 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (188, 188, 188) | (186, 186, 186) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -2.25 | -1.75 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -0.88 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.25 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.99 | 44.06 | 29336 |
| outside it | 0.19 | 37.37 | 90664 |
| inside: medium | 0.99 | 44.06 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 122.05 | 121.11 | §10.5, §10.6 |
| medium: mean RGB inside | (122, 122, 122) | (121, 121, 122) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -20.28 | -2.88 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -1.88 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -0.88 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.71 | 50.81 | 29336 |
| outside it | 0.17 | 44.16 | 90664 |
| inside: medium | 0.71 | 50.81 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 187.14 | 186.25 | §10.5, §10.6 |
| medium: mean RGB inside | (187, 187, 187) | (186, 186, 186) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -17.09 | -2.13 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -1.25 | §10.8 |
| medium: darkening 17-24 px | -1.62 | -0.50 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.93 | 87.26 | 54000 |
| outside it | 0.29 | 38.67 | 66000 |
| inside: regular | 3.71 | 43.36 | 13500 |
| inside: clear | 6.21 | 87.26 | 13500 |
| inside: tint blue | 2.05 | 41.75 | 13500 |
| inside: interactive (at rest) | 3.76 | 43.36 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.09 | 0.10 | §10.1 |
| regular: effective blur σ px | 2.78 | 2.74 | §10.1 |
| regular: mean luminance inside | 118.80 | 120.66 | §10.5, §10.6 |
| regular: mean RGB inside | (119, 119, 119) | (121, 121, 121) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.84 | 0.85 | §10.1 |
| clear: effective blur σ px | 0.76 | 0.73 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 3.36 | 3.33 | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 146.21 | 147.92 | §10.5, §10.6 |
| clear: mean RGB inside | (146, 146, 146) | (148, 148, 148) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | 0.00 | §10.8 |
| clear: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.01 | 0.00 | §10.1 |
| tint blue: effective blur σ px | 3.92 | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 122.07 | 120.15 | §10.5, §10.6 |
| tint blue: mean RGB inside | (17, 150, 252) | (16, 149, 248) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.09 | 0.10 | §10.1 |
| interactive (at rest): effective blur σ px | 2.78 | 2.74 | §10.1 |
| interactive (at rest): mean luminance inside | 118.76 | 120.66 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (119, 119, 119) | (121, 121, 121) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.87 | 89.42 | 54000 |
| outside it | 0.35 | 48.02 | 66000 |
| inside: regular | 3.38 | 48.64 | 13500 |
| inside: clear | 6.24 | 89.42 | 13500 |
| inside: tint blue | 2.35 | 47.02 | 13500 |
| inside: interactive (at rest) | 3.51 | 49.08 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/clear/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.10 | 0.11 | §10.1 |
| regular: effective blur σ px | 2.70 | 2.68 | §10.1 |
| regular: mean luminance inside | 188.92 | 189.50 | §10.5, §10.6 |
| regular: mean RGB inside | (189, 189, 189) | (189, 189, 189) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.00 | -2.00 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.84 | 0.85 | §10.1 |
| clear: effective blur σ px | 0.76 | 0.73 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 3.36 | 3.33 | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 146.21 | 147.92 | §10.5, §10.6 |
| clear: mean RGB inside | (146, 146, 146) | (148, 148, 148) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | 0.00 | §10.8 |
| clear: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.02 | 0.01 | §10.1 |
| tint blue: effective blur σ px | 3.57 | 4.04 | §10.1 |
| tint blue: mean luminance inside | 96.43 | 100.22 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 120, 229) | (9, 121, 230) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.79 | -2.00 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.10 | 0.11 | §10.1 |
| interactive (at rest): effective blur σ px | 2.70 | 2.68 | §10.1 |
| interactive (at rest): mean luminance inside | 188.90 | 189.50 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (189, 189, 189) | (189, 189, 189) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.00 | -2.00 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

