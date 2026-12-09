# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.15 | 60.67 | 12880 |
| outside it | 0.11 | 33.57 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.29 | 0.29 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 42.91 | 41.46 | §10.5, §10.6 |
| … rms residual (levels) | 3.24 | 4.04 | how straight the line is |
| label flip (grey beneath) | never: all light | never: all light | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.64 | 63.08 | 12880 |
| outside it | 0.09 | 14.67 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.28 | 0.30 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 180.45 | 178.54 | §10.5, §10.6 |
| … rms residual (levels) | 1.08 | 1.69 | how straight the line is |
| label flip (grey beneath) | never: all dark | never: all dark | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.55 | 20.55 | 29336 |
| outside it | 0.32 | 30.01 | 90664 |
| inside: medium | 2.55 | 20.55 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.44 | 0.45 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.53 | 1.56 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.68 | 49.06 | 29336 |
| outside it | 0.23 | 38.95 | 90664 |
| inside: medium | 2.68 | 49.06 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.56 | 0.54 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.98 | 1.81 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.44 | 35.03 | 15968 |
| outside it | 0.23 | 34.74 | 104032 |
| inside: 20-left | 1.36 | 29.64 | 3992 |
| inside: 20-right | 1.46 | 35.03 | 3992 |
| inside: 4-left | 1.43 | 32.53 | 3992 |
| inside: 4-right | 1.51 | 35.03 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.14 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 12.80 | 16.90 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 2 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 2.08 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| 20-left: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| 20-left: mean luminance inside | 82.78 | 82.11 | §10.5, §10.6 |
| 20-left: mean RGB inside | (83, 83, 83) | (82, 82, 83) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.45 | -1.88 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.95 | 37.43 | 15968 |
| outside it | 0.15 | 56.84 | 104032 |
| inside: 20-left | 0.86 | 33.03 | 3992 |
| inside: 20-right | 1.00 | 37.43 | 3992 |
| inside: 4-left | 0.90 | 33.03 | 3992 |
| inside: 4-right | 1.04 | 37.43 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.18 | 0.14 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 15.79 | 16.05 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 6 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 1.39 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| 20-left: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| 20-left: mean luminance inside | 216.84 | 216.00 | §10.5, §10.6 |
| 20-left: mean RGB inside | (217, 217, 217) | (216, 216, 216) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.47 | -1.28 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## controls (dark)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.62 | 91.68 | 172800 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/controls-dark.diff.png` (Apple | Ljós | ΔE·8).

## controls (light)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.77 | 98.28 | 172800 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/controls-light.diff.png` (Apple | Ljós | ΔE·8).

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.98 | 24.88 | 29336 |
| outside it | 0.06 | 16.44 | 90664 |
| inside: medium | 1.98 | 24.88 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 50 | 40 | §10.2 |
| peak lift over the middle, levels | 45.71 | 72.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.01 | -0.10 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 30.11 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (30, 30, 31) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.54 | 51.24 | 29336 |
| outside it | 0.05 | 45.45 | 90664 |
| inside: medium | 0.54 | 51.24 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 29 | 25 | §10.2 |
| peak lift over the middle, levels | 38.93 | 58.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 184.00 | 184.00 | §10.5 |
| mean RGB in the middle | (184, 184, 184) | (184, 184, 184) | §10.5 |

## heights (dark)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.49 | 57.47 | 80000 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/heights-dark.diff.png` (Apple | Ljós | ΔE·8).

## heights (light)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.85 | 68.77 | 80000 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/heights-light.diff.png` (Apple | Ljós | ΔE·8).

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.51 | 37.02 | 36696 |
| outside it | 0.23 | 43.17 | 155304 |
| inside: small (mini button) | 2.03 | 20.86 | 1488 |
| inside: medium (toolbar group) | 1.34 | 32.17 | 6984 |
| inside: large (sheet panel) | 1.52 | 37.02 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| small (mini button): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| small (mini button): mean luminance inside | 81.98 | 82.12 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (82, 82, 82) | (82, 82, 83) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.59 | 0.00 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium (toolbar group): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium (toolbar group): mean luminance inside | 82.71 | 82.11 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (83, 83, 83) | (82, 82, 83) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.68 | -1.57 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 75.99 | 76.23 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (76, 76, 76) | (76, 76, 78) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -6.69 | -2.38 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -1.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -0.50 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.64 | 45.68 | 36696 |
| outside it | 0.18 | 38.53 | 155304 |
| inside: small (mini button) | 1.14 | 21.00 | 1488 |
| inside: medium (toolbar group) | 0.79 | 37.85 | 6984 |
| inside: large (sheet panel) | 0.58 | 45.68 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| small (mini button): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| small (mini button): mean luminance inside | 214.76 | 216.00 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (215, 215, 215) | (216, 216, 216) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 2.84 | 0.00 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium (toolbar group): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium (toolbar group): mean luminance inside | 216.77 | 216.00 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (217, 217, 217) | (216, 216, 216) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 1.29 | -1.05 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 224.00 | 223.00 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (224, 224, 224) | (223, 223, 223) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -2.50 | -1.75 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -0.88 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.25 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.50 | 38.34 | 29336 |
| outside it | 0.19 | 42.78 | 90664 |
| inside: medium | 1.50 | 38.34 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 76.00 | 76.23 | §10.5, §10.6 |
| medium: mean RGB inside | (76, 76, 76) | (76, 76, 78) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -22.07 | -2.88 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -1.88 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -0.88 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.35 | 47.51 | 29336 |
| outside it | 0.16 | 45.52 | 90664 |
| inside: medium | 0.35 | 47.51 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 223.00 | 223.00 | §10.5, §10.6 |
| medium: mean RGB inside | (223, 223, 223) | (223, 223, 223) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -16.81 | -2.13 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -1.25 | §10.8 |
| medium: darkening 17-24 px | -1.62 | -0.50 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.18 | 43.17 | 54000 |
| outside it | 0.30 | 39.02 | 66000 |
| inside: regular | 2.02 | 36.48 | 13500 |
| inside: clear | 0.71 | 38.39 | 13500 |
| inside: tint blue | 3.88 | 43.17 | 13500 |
| inside: interactive (at rest) | 2.11 | 36.48 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| regular: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| regular: mean luminance inside | 76.00 | 79.11 | §10.5, §10.6 |
| regular: mean RGB inside | (76, 76, 76) | (79, 79, 80) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.59 | -2.75 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| clear: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| clear: mean luminance inside | 154.00 | 154.00 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (154, 154, 154) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | 0.00 | §10.8 |
| clear: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 118.22 | 117.63 | §10.5, §10.6 |
| tint blue: mean RGB inside | (8, 148, 254) | (13, 146, 246) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.59 | -2.75 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| interactive (at rest): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| interactive (at rest): mean luminance inside | 76.00 | 79.11 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (76, 76, 76) | (79, 79, 80) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.59 | -2.75 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -0.25 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.38 | 46.13 | 54000 |
| outside it | 0.36 | 47.86 | 66000 |
| inside: regular | 0.67 | 42.35 | 13500 |
| inside: clear | 0.73 | 38.39 | 13500 |
| inside: tint blue | 3.36 | 46.13 | 13500 |
| inside: interactive (at rest) | 0.78 | 42.35 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r10/runs/tinted/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| regular: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| regular: mean luminance inside | 220.00 | 220.00 | §10.5, §10.6 |
| regular: mean RGB inside | (220, 220, 220) | (220, 220, 220) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -1.75 | -2.00 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| clear: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| clear: mean luminance inside | 154.00 | 154.00 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (154, 154, 154) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | 0.00 | §10.8 |
| clear: darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 102.02 | 101.94 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 127, 241) | (11, 123, 232) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.80 | -2.00 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| interactive (at rest): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| interactive (at rest): mean luminance inside | 220.00 | 220.00 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (220, 220, 220) | (220, 220, 220) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -1.75 | -2.00 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.12 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

