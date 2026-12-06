# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.03 | 59.38 | 12880 |
| outside it | 0.18 | 23.48 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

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
| inside the glass | 3.74 | 62.61 | 12880 |
| outside it | 0.11 | 14.22 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.37 | 0.37 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 158.17 | 160.39 | §10.5, §10.6 |
| … rms residual (levels) | 1.19 | 2.01 | how straight the line is |
| label flip (grey beneath) | never: all dark | never: all dark | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.81 | 21.44 | 29336 |
| outside it | 0.15 | 23.59 | 90664 |
| inside: medium | 2.81 | 21.44 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.61 | 0.59 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.40 | 1.49 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.84 | 51.23 | 29336 |
| outside it | 0.14 | 38.80 | 90664 |
| inside: medium | 2.84 | 51.23 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.68 | 0.67 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.83 | 1.83 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.81 | 32.83 | 15968 |
| outside it | 0.32 | 30.86 | 104032 |
| inside: 20-left | 2.72 | 26.30 | 3992 |
| inside: 20-right | 2.85 | 32.83 | 3992 |
| inside: 4-left | 2.76 | 26.30 | 3992 |
| inside: 4-right | 2.90 | 32.83 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.20 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 12.73 | 22.70 | §10.9 |
| spacing 20 (merges): verdict | not bridged | partly bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 8 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 6.12 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.06 | 0.11 | §10.1 |
| 20-left: effective blur σ px | 2.99 | 2.67 | §10.1 |
| 20-left: mean luminance inside | 98.18 | 94.41 | §10.5, §10.6 |
| 20-left: mean RGB inside | (98, 98, 98) | (94, 94, 95) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -6.53 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.62 | 38.38 | 15968 |
| outside it | 0.19 | 49.93 | 104032 |
| inside: 20-left | 1.59 | 36.66 | 3992 |
| inside: 20-right | 1.61 | 38.38 | 3992 |
| inside: 4-left | 1.61 | 36.66 | 3992 |
| inside: 4-right | 1.67 | 38.38 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.18 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 14.36 | 19.55 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 3.55 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.05 | 0.07 | §10.1 |
| 20-left: effective blur σ px | 3.12 | 2.90 | §10.1 |
| 20-left: mean luminance inside | 210.37 | 211.00 | §10.5, §10.6 |
| 20-left: mean RGB inside | (210, 210, 210) | (211, 211, 211) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.02 | -3.81 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## controls (dark)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.75 | 95.34 | 172800 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/controls-dark.diff.png` (Apple | Ljós | ΔE·8).

## controls (light)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.87 | 100.78 | 172800 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/controls-light.diff.png` (Apple | Ljós | ΔE·8).

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.50 | 22.70 | 29336 |
| outside it | 0.01 | 15.97 | 90664 |
| inside: medium | 1.50 | 22.70 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 42 | 41 | §10.2 |
| peak lift over the middle, levels | 59.38 | 58.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 31.27 | 31.11 | §10.5 |
| mean RGB in the middle | (31, 31, 31) | (31, 31, 32) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.54 | 49.02 | 29336 |
| outside it | 0.02 | 42.09 | 90664 |
| inside: medium | 3.54 | 49.02 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 26 | 24 | §10.2 |
| peak lift over the middle, levels | 54.34 | 61.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.00 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 160.00 | 169.00 | §10.5 |
| mean RGB in the middle | (160, 160, 160) | (169, 169, 169) | §10.5 |

## heights (dark)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 1.65 | 70.17 | 80000 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/heights-dark.diff.png` (Apple | Ljós | ΔE·8).

## heights (light)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 1.81 | 98.78 | 80000 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/heights-light.diff.png` (Apple | Ljós | ΔE·8).

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.04 | 39.60 | 36696 |
| outside it | 0.17 | 36.69 | 155304 |
| inside: small (mini button) | 3.07 | 18.55 | 1488 |
| inside: medium (toolbar group) | 2.77 | 32.80 | 6984 |
| inside: large (sheet panel) | 1.81 | 39.60 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.06 | 0.11 | §10.1 |
| small (mini button): effective blur σ px | 3.00 | 2.67 | §10.1 |
| small (mini button): mean luminance inside | 97.31 | 94.44 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (97, 97, 97) | (94, 94, 95) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.48 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.06 | 0.11 | §10.1 |
| medium (toolbar group): effective blur σ px | 2.99 | 2.67 | §10.1 |
| medium (toolbar group): mean luminance inside | 98.13 | 94.38 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (98, 98, 98) | (94, 94, 95) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -5.47 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | -0.16 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 90.96 | 94.11 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (91, 91, 91) | (94, 94, 95) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -6.38 | -7.25 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -4.00 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -1.50 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.68 | 47.47 | 36696 |
| outside it | 0.13 | 39.69 | 155304 |
| inside: small (mini button) | 1.77 | 22.32 | 1488 |
| inside: medium (toolbar group) | 1.44 | 38.38 | 6984 |
| inside: large (sheet panel) | 0.43 | 47.47 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.05 | 0.07 | §10.1 |
| small (mini button): effective blur σ px | 3.13 | 2.91 | §10.1 |
| small (mini button): mean luminance inside | 208.37 | 211.04 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (208, 208, 208) | (211, 211, 211) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.05 | 0.07 | §10.1 |
| medium (toolbar group): effective blur σ px | 3.12 | 2.90 | §10.1 |
| medium (toolbar group): mean luminance inside | 210.30 | 211.00 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (210, 210, 210) | (211, 211, 211) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -3.08 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 214.00 | 214.00 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (214, 214, 214) | (214, 214, 214) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -3.12 | -4.50 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -2.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.63 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.77 | 41.41 | 29336 |
| outside it | 0.07 | 36.31 | 90664 |
| inside: medium | 1.77 | 41.41 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 90.97 | 94.11 | §10.5, §10.6 |
| medium: mean RGB inside | (91, 91, 91) | (94, 94, 95) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -21.39 | -9.00 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -5.50 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -2.63 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.66 | 49.27 | 29336 |
| outside it | 0.08 | 45.85 | 90664 |
| inside: medium | 0.66 | 49.27 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 213.22 | 214.00 | §10.5, §10.6 |
| medium: mean RGB inside | (213, 213, 213) | (214, 214, 214) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -16.04 | -5.75 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -3.25 | §10.8 |
| medium: darkening 17-24 px | -1.62 | -1.25 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.36 | 42.39 | 54000 |
| outside it | 0.46 | 31.15 | 66000 |
| inside: regular | 2.71 | 38.21 | 13500 |
| inside: clear | 4.91 | 41.20 | 13500 |
| inside: tint blue | 2.96 | 42.39 | 13500 |
| inside: interactive (at rest) | 2.86 | 38.21 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.01 | 0.01 | §10.1 |
| regular: effective blur σ px | 3.91 | 3.75 | §10.1 |
| regular: mean luminance inside | 92.09 | 97.06 | §10.5, §10.6 |
| regular: mean RGB inside | (92, 92, 92) | (97, 97, 98) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.26 | 0.25 | §10.1 |
| clear: effective blur σ px | 2.08 | 2.13 | §10.1 |
| clear: mean luminance inside | 154.04 | 154.96 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (155, 155, 155) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | 0.00 | §10.8 |
| clear: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 119.50 | 118.63 | §10.5, §10.6 |
| tint blue: mean RGB inside | (11, 149, 253) | (14, 147, 247) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.01 | 0.01 | §10.1 |
| interactive (at rest): effective blur σ px | 3.91 | 3.75 | §10.1 |
| interactive (at rest): mean luminance inside | 92.03 | 97.06 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (92, 92, 92) | (97, 97, 98) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.42 | 45.56 | 54000 |
| outside it | 0.42 | 46.84 | 66000 |
| inside: regular | 1.09 | 44.42 | 13500 |
| inside: clear | 4.96 | 41.20 | 13500 |
| inside: tint blue | 2.42 | 45.56 | 13500 |
| inside: interactive (at rest) | 1.22 | 44.42 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r6/runs/tint-0.75/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.01 | 0.02 | §10.1 |
| regular: effective blur σ px | 3.73 | 3.62 | §10.1 |
| regular: mean luminance inside | 210.55 | 211.50 | §10.5, §10.6 |
| regular: mean RGB inside | (211, 211, 211) | (212, 212, 212) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.26 | 0.25 | §10.1 |
| clear: effective blur σ px | 2.08 | 2.13 | §10.1 |
| clear: mean luminance inside | 154.04 | 154.96 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (155, 155, 155) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | 0.00 | §10.8 |
| clear: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 100.60 | 101.79 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 125, 237) | (10, 123, 232) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.79 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.01 | 0.02 | §10.1 |
| interactive (at rest): effective blur σ px | 3.73 | 3.62 | §10.1 |
| interactive (at rest): mean luminance inside | 210.55 | 211.50 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (211, 211, 211) | (212, 212, 212) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

