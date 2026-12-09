# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.11 | 59.38 | 12880 |
| outside it | 0.10 | 29.06 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.44 | 0.40 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 43.35 | 45.72 | §10.5, §10.6 |
| … rms residual (levels) | 4.83 | 5.60 | how straight the line is |
| label flip (grey beneath) | never: all light | never: all light | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.71 | 62.61 | 12880 |
| outside it | 0.09 | 14.48 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.37 | 0.38 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 158.17 | 158.19 | §10.5, §10.6 |
| … rms residual (levels) | 1.19 | 2.07 | how straight the line is |
| label flip (grey beneath) | never: all dark | never: all dark | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.55 | 21.07 | 29336 |
| outside it | 0.31 | 26.83 | 90664 |
| inside: medium | 2.55 | 21.07 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.61 | 0.60 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.40 | 1.51 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.42 | 51.23 | 29336 |
| outside it | 0.23 | 39.65 | 90664 |
| inside: medium | 3.42 | 51.23 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.68 | 0.64 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.83 | 1.71 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.58 | 33.97 | 15968 |
| outside it | 0.22 | 36.57 | 104032 |
| inside: 20-left | 2.48 | 27.06 | 3992 |
| inside: 20-right | 2.62 | 33.97 | 3992 |
| inside: 4-left | 2.53 | 27.06 | 3992 |
| inside: 4-right | 2.67 | 33.97 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.14 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 12.73 | 17.13 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 2 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 2.08 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.06 | 0.11 | §10.1 |
| 20-left: effective blur σ px | 2.99 | 2.69 | §10.1 |
| 20-left: mean luminance inside | 98.18 | 95.15 | §10.5, §10.6 |
| 20-left: mean RGB inside | (98, 98, 98) | (95, 95, 96) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -1.88 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.15 | 39.11 | 15968 |
| outside it | 0.14 | 57.35 | 104032 |
| inside: 20-left | 1.11 | 37.02 | 3992 |
| inside: 20-right | 1.15 | 39.11 | 3992 |
| inside: 4-left | 1.15 | 37.02 | 3992 |
| inside: 4-right | 1.21 | 39.11 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.14 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 14.36 | 15.89 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 1.39 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.05 | 0.06 | §10.1 |
| 20-left: effective blur σ px | 3.12 | 3.05 | §10.1 |
| 20-left: mean luminance inside | 210.37 | 209.25 | §10.5, §10.6 |
| 20-left: mean RGB inside | (210, 210, 210) | (209, 209, 209) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.02 | -1.28 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## controls (dark)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.64 | 95.27 | 172800 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/controls-dark.diff.png` (Apple | Ljós | ΔE·8).

## controls (light)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.69 | 98.11 | 172800 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/controls-light.diff.png` (Apple | Ljós | ΔE·8).

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.53 | 23.01 | 29336 |
| outside it | 0.06 | 16.44 | 90664 |
| inside: medium | 1.53 | 23.01 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 42 | 41 | §10.2 |
| peak lift over the middle, levels | 59.38 | 58.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | 0.02 | §10.3: 0 means none |
| mean luminance in the middle | 31.27 | 31.11 | §10.5 |
| mean RGB in the middle | (31, 31, 31) | (31, 31, 32) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.07 | 47.87 | 29336 |
| outside it | 0.05 | 41.27 | 90664 |
| inside: medium | 1.07 | 47.87 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 26 | 24 | §10.2 |
| peak lift over the middle, levels | 54.34 | 64.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.00 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 160.00 | 162.00 | §10.5 |
| mean RGB in the middle | (160, 160, 160) | (162, 162, 162) | §10.5 |

## heights (dark)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.51 | 54.79 | 80000 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/heights-dark.diff.png` (Apple | Ljós | ΔE·8).

## heights (light)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.70 | 70.07 | 80000 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/heights-light.diff.png` (Apple | Ljós | ΔE·8).

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.70 | 39.63 | 36696 |
| outside it | 0.23 | 41.22 | 155304 |
| inside: small (mini button) | 2.85 | 18.96 | 1488 |
| inside: medium (toolbar group) | 2.51 | 33.58 | 6984 |
| inside: large (sheet panel) | 1.44 | 39.63 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.06 | 0.11 | §10.1 |
| small (mini button): effective blur σ px | 3.00 | 2.69 | §10.1 |
| small (mini button): mean luminance inside | 97.31 | 95.15 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (97, 97, 97) | (95, 95, 96) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | 0.00 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.06 | 0.11 | §10.1 |
| medium (toolbar group): effective blur σ px | 2.99 | 2.69 | §10.1 |
| medium (toolbar group): mean luminance inside | 98.13 | 95.13 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (98, 98, 98) | (95, 95, 96) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -1.57 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 90.96 | 93.11 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (91, 91, 91) | (93, 93, 94) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -6.38 | -2.38 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -1.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -0.50 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.70 | 47.84 | 36696 |
| outside it | 0.17 | 40.10 | 155304 |
| inside: small (mini button) | 1.21 | 20.55 | 1488 |
| inside: medium (toolbar group) | 0.96 | 39.11 | 6984 |
| inside: large (sheet panel) | 0.60 | 47.84 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.05 | 0.06 | §10.1 |
| small (mini button): effective blur σ px | 3.13 | 3.05 | §10.1 |
| small (mini button): mean luminance inside | 208.37 | 209.25 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (208, 208, 208) | (209, 209, 209) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | 0.00 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.05 | 0.06 | §10.1 |
| medium (toolbar group): effective blur σ px | 3.12 | 3.05 | §10.1 |
| medium (toolbar group): mean luminance inside | 210.30 | 209.25 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (210, 210, 210) | (209, 209, 209) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -1.05 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 214.00 | 213.00 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (214, 214, 214) | (213, 213, 213) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -3.12 | -1.75 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -0.88 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.25 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.41 | 41.41 | 29336 |
| outside it | 0.19 | 40.83 | 90664 |
| inside: medium | 1.41 | 41.41 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 90.97 | 93.11 | §10.5, §10.6 |
| medium: mean RGB inside | (91, 91, 91) | (93, 93, 94) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -21.39 | -2.88 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -1.88 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -0.88 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.46 | 49.57 | 29336 |
| outside it | 0.15 | 46.65 | 90664 |
| inside: medium | 0.46 | 49.57 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 213.22 | 213.00 | §10.5, §10.6 |
| medium: mean RGB inside | (213, 213, 213) | (213, 213, 213) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -16.04 | -2.13 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -1.25 | §10.8 |
| medium: darkening 17-24 px | -1.62 | -0.50 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.86 | 45.88 | 54000 |
| outside it | 0.30 | 37.10 | 66000 |
| inside: regular | 2.54 | 38.68 | 13500 |
| inside: clear | 3.26 | 45.88 | 13500 |
| inside: tint blue | 2.96 | 43.13 | 13500 |
| inside: interactive (at rest) | 2.69 | 38.68 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.01 | 0.01 | §10.1 |
| regular: effective blur σ px | 3.91 | 3.79 | §10.1 |
| regular: mean luminance inside | 92.09 | 96.59 | §10.5, §10.6 |
| regular: mean RGB inside | (92, 92, 92) | (97, 97, 97) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.26 | 0.24 | §10.1 |
| clear: effective blur σ px | 2.08 | 2.17 | §10.1 |
| clear: mean luminance inside | 154.04 | 153.59 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (154, 154, 154) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | 0.00 | §10.8 |
| clear: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 119.50 | 118.63 | §10.5, §10.6 |
| tint blue: mean RGB inside | (11, 149, 253) | (14, 147, 247) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.01 | 0.01 | §10.1 |
| interactive (at rest): effective blur σ px | 3.91 | 3.79 | §10.1 |
| interactive (at rest): mean luminance inside | 92.03 | 96.59 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (92, 92, 92) | (97, 97, 97) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.84 | -2.75 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.90 | 45.88 | 54000 |
| outside it | 0.34 | 46.96 | 66000 |
| inside: regular | 0.93 | 45.15 | 13500 |
| inside: clear | 3.30 | 45.88 | 13500 |
| inside: tint blue | 2.32 | 45.27 | 13500 |
| inside: interactive (at rest) | 1.05 | 45.15 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tint-0.75/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.01 | 0.01 | §10.1 |
| regular: effective blur σ px | 3.73 | 3.73 | §10.1 |
| regular: mean luminance inside | 210.55 | 210.00 | §10.5, §10.6 |
| regular: mean RGB inside | (211, 211, 211) | (210, 210, 210) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.00 | -2.00 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.26 | 0.24 | §10.1 |
| clear: effective blur σ px | 2.08 | 2.17 | §10.1 |
| clear: mean luminance inside | 154.04 | 153.59 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (154, 154, 154) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | 0.00 | §10.8 |
| clear: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 100.60 | 101.50 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 125, 237) | (10, 123, 232) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.79 | -2.00 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.01 | 0.01 | §10.1 |
| interactive (at rest): effective blur σ px | 3.73 | 3.73 | §10.1 |
| interactive (at rest): mean luminance inside | 210.55 | 210.00 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (211, 211, 211) | (210, 210, 210) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.00 | -2.00 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

