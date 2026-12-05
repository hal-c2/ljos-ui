# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.83 | 60.67 | 12880 |
| outside it | 0.19 | 27.99 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.29 | 0.29 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 42.91 | 41.47 | §10.5, §10.6 |
| … rms residual (levels) | 3.24 | 4.02 | how straight the line is |
| label flip (grey beneath) | never: all light | never: all light | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.48 | 63.08 | 12880 |
| outside it | 0.11 | 13.64 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.28 | 0.30 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 180.45 | 178.54 | §10.5, §10.6 |
| … rms residual (levels) | 1.08 | 1.70 | how straight the line is |
| label flip (grey beneath) | never: all dark | never: all dark | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.72 | 19.24 | 29336 |
| outside it | 0.16 | 26.76 | 90664 |
| inside: medium | 2.72 | 19.24 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.44 | 0.43 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.53 | 1.50 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.53 | 49.06 | 29336 |
| outside it | 0.14 | 38.19 | 90664 |
| inside: medium | 2.53 | 49.06 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.56 | 0.55 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.98 | 1.84 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.35 | 32.05 | 15968 |
| outside it | 0.32 | 29.98 | 104032 |
| inside: 20-left | 1.28 | 27.31 | 3992 |
| inside: 20-right | 1.38 | 32.05 | 3992 |
| inside: 4-left | 1.33 | 29.95 | 3992 |
| inside: 4-right | 1.41 | 32.05 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.23 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 12.80 | 22.74 | §10.9 |
| spacing 20 (merges): verdict | not bridged | partly bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 8 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 6.12 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| 20-left: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| 20-left: mean luminance inside | 82.78 | 82.11 | §10.5, §10.6 |
| 20-left: mean RGB inside | (83, 83, 83) | (82, 82, 83) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.45 | -6.53 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.92 | 36.69 | 15968 |
| outside it | 0.20 | 48.52 | 104032 |
| inside: 20-left | 0.84 | 32.68 | 3992 |
| inside: 20-right | 0.97 | 36.69 | 3992 |
| inside: 4-left | 0.86 | 32.68 | 3992 |
| inside: 4-right | 0.99 | 36.69 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.18 | 0.18 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 15.79 | 19.77 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 6 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 3.55 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| 20-left: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| 20-left: mean luminance inside | 216.84 | 216.00 | §10.5, §10.6 |
| 20-left: mean RGB inside | (217, 217, 217) | (216, 216, 216) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.47 | -3.81 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## controls (dark)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.82 | 118.04 | 172800 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/controls-dark.diff.png` (Apple | Ljós | ΔE·8).

## controls (light)

Pictures: Apple 960x720 (scale 2), Ljós 480x360 (scale 1); compared at 480x360.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 0.97 | 104.79 | 172800 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/controls-light.diff.png` (Apple | Ljós | ΔE·8).

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.99 | 22.14 | 29336 |
| outside it | 0.01 | 15.97 | 90664 |
| inside: medium | 1.99 | 22.14 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 50 | 40 | §10.2 |
| peak lift over the middle, levels | 45.71 | 61.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.01 | -0.21 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 30.11 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (30, 30, 31) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.50 | 50.75 | 29336 |
| outside it | 0.02 | 44.64 | 90664 |
| inside: medium | 0.50 | 50.75 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 29 | 26 | §10.2 |
| peak lift over the middle, levels | 38.93 | 50.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 184.00 | 184.00 | §10.5 |
| mean RGB in the middle | (184, 184, 184) | (184, 184, 184) | §10.5 |

## heights (dark)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 2.49 | 70.17 | 80000 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/heights-dark.diff.png` (Apple | Ljós | ΔE·8).

## heights (light)

Pictures: Apple 800x400 (scale 2), Ljós 400x200 (scale 1); compared at 400x200.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | - | - | 0 |
| outside it | 2.20 | 98.78 | 80000 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/heights-light.diff.png` (Apple | Ljós | ΔE·8).

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.20 | 33.97 | 36696 |
| outside it | 0.17 | 38.64 | 155304 |
| inside: small (mini button) | 1.82 | 18.55 | 1488 |
| inside: medium (toolbar group) | 1.24 | 29.77 | 6984 |
| inside: large (sheet panel) | 1.16 | 33.97 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| small (mini button): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| small (mini button): mean luminance inside | 81.98 | 82.12 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (82, 82, 82) | (82, 82, 83) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.59 | -0.48 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium (toolbar group): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium (toolbar group): mean luminance inside | 82.71 | 82.11 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (83, 83, 83) | (82, 82, 83) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.68 | -5.47 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | -0.16 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 75.99 | 74.11 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (76, 76, 76) | (74, 74, 75) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -6.69 | -7.25 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -4.00 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -1.50 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.62 | 45.32 | 36696 |
| outside it | 0.14 | 38.12 | 155304 |
| inside: small (mini button) | 1.08 | 18.92 | 1488 |
| inside: medium (toolbar group) | 0.77 | 37.11 | 6984 |
| inside: large (sheet panel) | 0.56 | 45.32 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| small (mini button): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| small (mini button): mean luminance inside | 214.76 | 216.00 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (215, 215, 215) | (216, 216, 216) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 2.84 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium (toolbar group): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium (toolbar group): mean luminance inside | 216.77 | 216.00 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (217, 217, 217) | (216, 216, 216) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 1.29 | -3.08 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 224.00 | 223.00 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (224, 224, 224) | (223, 223, 223) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -2.50 | -4.50 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -2.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.63 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.18 | 35.34 | 29336 |
| outside it | 0.07 | 38.25 | 90664 |
| inside: medium | 1.18 | 35.34 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 76.00 | 74.11 | §10.5, §10.6 |
| medium: mean RGB inside | (76, 76, 76) | (74, 74, 75) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -22.07 | -9.00 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -5.50 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -2.63 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.34 | 47.21 | 29336 |
| outside it | 0.09 | 44.72 | 90664 |
| inside: medium | 0.34 | 47.21 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 223.00 | 223.00 | §10.5, §10.6 |
| medium: mean RGB inside | (223, 223, 223) | (223, 223, 223) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -16.81 | -5.75 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -3.25 | §10.8 |
| medium: darkening 17-24 px | -1.62 | -1.25 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.85 | 40.42 | 54000 |
| outside it | 0.66 | 33.08 | 66000 |
| inside: regular | 3.14 | 35.32 | 13500 |
| inside: clear | 0.73 | 36.44 | 13500 |
| inside: tint blue | 4.29 | 40.42 | 13500 |
| inside: interactive (at rest) | 3.23 | 35.32 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| regular: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| regular: mean luminance inside | 76.00 | 82.11 | §10.5, §10.6 |
| regular: mean RGB inside | (76, 76, 76) | (82, 82, 83) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.59 | -8.50 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| clear: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| clear: mean luminance inside | 154.00 | 154.00 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (154, 154, 154) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -8.50 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -1.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 118.22 | 118.52 | §10.5, §10.6 |
| tint blue: mean RGB inside | (8, 148, 254) | (14, 147, 246) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.59 | -8.50 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| interactive (at rest): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| interactive (at rest): mean luminance inside | 76.00 | 82.11 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (76, 76, 76) | (82, 82, 83) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.59 | -8.50 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.75 | 45.72 | 54000 |
| outside it | 0.54 | 46.64 | 66000 |
| inside: regular | 1.45 | 41.43 | 13500 |
| inside: clear | 0.76 | 37.23 | 13500 |
| inside: tint blue | 3.28 | 45.72 | 13500 |
| inside: interactive (at rest) | 1.52 | 41.43 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tinted/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| regular: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| regular: mean luminance inside | 220.00 | 216.00 | §10.5, §10.6 |
| regular: mean RGB inside | (220, 220, 220) | (216, 216, 216) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -1.75 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| clear: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| clear: mean luminance inside | 154.00 | 154.00 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (154, 154, 154) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 102.02 | 101.94 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 127, 241) | (11, 123, 232) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.80 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| interactive (at rest): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| interactive (at rest): mean luminance inside | 220.00 | 216.00 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (220, 220, 220) | (216, 216, 216) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -1.75 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

