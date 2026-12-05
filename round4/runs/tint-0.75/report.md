# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 5.19 | 59.81 | 12880 |
| outside it | 0.18 | 23.48 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.75/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.44 | 0.36 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 43.35 | 44.29 | §10.5, §10.6 |
| … rms residual (levels) | 4.83 | 5.07 | how straight the line is |
| label flip (grey beneath) | never: all light | never: all light | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.65 | 62.61 | 12880 |
| outside it | 0.11 | 14.22 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.75/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.37 | 0.37 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 158.17 | 160.40 | §10.5, §10.6 |
| … rms residual (levels) | 1.19 | 2.03 | how straight the line is |
| label flip (grey beneath) | never: all dark | never: all dark | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.81 | 19.12 | 29336 |
| outside it | 0.15 | 23.59 | 90664 |
| inside: medium | 4.81 | 19.12 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.75/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.61 | 0.54 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.40 | 1.51 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.84 | 51.23 | 29336 |
| outside it | 0.14 | 38.80 | 90664 |
| inside: medium | 2.84 | 51.23 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.75/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.68 | 0.68 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.83 | 1.86 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.50 | 27.25 | 15968 |
| outside it | 0.31 | 25.78 | 104032 |
| inside: 20-left | 3.47 | 24.73 | 3992 |
| inside: 20-right | 3.50 | 27.25 | 3992 |
| inside: 4-left | 3.51 | 24.73 | 3992 |
| inside: 4-right | 3.53 | 27.25 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.75/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.20 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 12.73 | 21.99 | §10.9 |
| spacing 20 (merges): verdict | not bridged | partly bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 8 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 6.12 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.06 | 0.08 | §10.1 |
| 20-left: effective blur σ px | 2.99 | 2.86 | §10.1 |
| 20-left: mean luminance inside | 98.18 | 90.15 | §10.5, §10.6 |
| 20-left: mean RGB inside | (98, 98, 98) | (90, 90, 91) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -6.53 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.75 | 38.38 | 15968 |
| outside it | 0.19 | 48.81 | 104032 |
| inside: 20-left | 1.72 | 36.66 | 3992 |
| inside: 20-right | 1.75 | 38.38 | 3992 |
| inside: 4-left | 1.74 | 36.66 | 3992 |
| inside: 4-right | 1.80 | 38.38 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.75/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.18 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 14.36 | 19.46 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 3.55 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.05 | 0.08 | §10.1 |
| 20-left: effective blur σ px | 3.12 | 2.89 | §10.1 |
| 20-left: mean luminance inside | 210.37 | 211.50 | §10.5, §10.6 |
| 20-left: mean RGB inside | (210, 210, 210) | (211, 211, 211) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.02 | -3.81 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.90 | 22.57 | 29336 |
| outside it | 0.01 | 15.82 | 90664 |
| inside: medium | 1.90 | 22.57 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.75/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 42 | 43 | §10.2 |
| peak lift over the middle, levels | 59.38 | 63.89 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | 0.45 | §10.3: 0 means none |
| mean luminance in the middle | 31.27 | 30.23 | §10.5 |
| mean RGB in the middle | (31, 31, 31) | (30, 30, 32) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.80 | 47.87 | 29336 |
| outside it | 0.02 | 41.27 | 90664 |
| inside: medium | 1.80 | 47.87 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.75/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 26 | 27 | §10.2 |
| peak lift over the middle, levels | 54.31 | 57.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.00 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 160.00 | 164.00 | §10.5 |
| mean RGB in the middle | (160, 160, 160) | (164, 164, 164) | §10.5 |

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.84 | 35.67 | 36696 |
| outside it | 0.16 | 36.69 | 155304 |
| inside: small (mini button) | 3.33 | 14.44 | 1488 |
| inside: medium (toolbar group) | 3.46 | 26.89 | 6984 |
| inside: large (sheet panel) | 2.66 | 35.67 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.75/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.06 | 0.08 | §10.1 |
| small (mini button): effective blur σ px | 3.00 | 2.86 | §10.1 |
| small (mini button): mean luminance inside | 97.31 | 90.11 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (97, 97, 97) | (90, 90, 91) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.48 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.06 | 0.08 | §10.1 |
| medium (toolbar group): effective blur σ px | 2.99 | 2.86 | §10.1 |
| medium (toolbar group): mean luminance inside | 98.13 | 90.12 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (98, 98, 98) | (90, 90, 91) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -5.47 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | -0.16 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 90.96 | 85.23 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (91, 91, 91) | (85, 85, 87) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -6.38 | -7.25 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -4.00 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -1.50 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.69 | 47.47 | 36696 |
| outside it | 0.13 | 39.69 | 155304 |
| inside: small (mini button) | 1.91 | 20.57 | 1488 |
| inside: medium (toolbar group) | 1.60 | 38.38 | 6984 |
| inside: large (sheet panel) | 0.40 | 47.47 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.75/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.05 | 0.08 | §10.1 |
| small (mini button): effective blur σ px | 3.13 | 2.88 | §10.1 |
| small (mini button): mean luminance inside | 208.37 | 211.58 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (208, 208, 208) | (212, 212, 212) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.05 | 0.08 | §10.1 |
| medium (toolbar group): effective blur σ px | 3.12 | 2.89 | §10.1 |
| medium (toolbar group): mean luminance inside | 210.30 | 211.50 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (210, 210, 210) | (212, 212, 212) | §10.5, §10.10 |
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
| inside the glass | 2.70 | 37.15 | 29336 |
| outside it | 0.07 | 36.31 | 90664 |
| inside: medium | 2.70 | 37.15 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.75/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 90.97 | 85.23 | §10.5, §10.6 |
| medium: mean RGB inside | (91, 91, 91) | (85, 85, 87) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -21.39 | -9.00 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -5.50 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -2.63 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.64 | 49.27 | 29336 |
| outside it | 0.08 | 45.85 | 90664 |
| inside: medium | 0.64 | 49.27 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.75/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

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
| inside the glass | 3.21 | 39.81 | 54000 |
| outside it | 0.65 | 31.15 | 66000 |
| inside: regular | 1.95 | 35.54 | 13500 |
| inside: clear | 5.38 | 38.21 | 13500 |
| inside: tint blue | 3.40 | 39.81 | 13500 |
| inside: interactive (at rest) | 2.09 | 35.54 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.75/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.01 | 0.02 | §10.1 |
| regular: effective blur σ px | 3.91 | 3.68 | §10.1 |
| regular: mean luminance inside | 92.09 | 95.07 | §10.5, §10.6 |
| regular: mean RGB inside | (92, 92, 92) | (95, 95, 96) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.26 | 0.26 | §10.1 |
| clear: effective blur σ px | 2.08 | 2.10 | §10.1 |
| clear: mean luminance inside | 154.04 | 154.96 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (155, 155, 155) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -8.50 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -1.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 119.50 | 117.95 | §10.5, §10.6 |
| tint blue: mean RGB inside | (11, 149, 253) | (14, 146, 245) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.01 | 0.02 | §10.1 |
| interactive (at rest): effective blur σ px | 3.91 | 3.68 | §10.1 |
| interactive (at rest): mean luminance inside | 92.03 | 95.07 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (92, 92, 92) | (95, 95, 96) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.06 | 45.56 | 54000 |
| outside it | 0.53 | 47.42 | 66000 |
| inside: regular | 1.34 | 44.42 | 13500 |
| inside: clear | 5.44 | 38.58 | 13500 |
| inside: tint blue | 4.03 | 45.56 | 13500 |
| inside: interactive (at rest) | 1.44 | 44.42 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.75/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.01 | 0.02 | §10.1 |
| regular: effective blur σ px | 3.73 | 3.48 | §10.1 |
| regular: mean luminance inside | 210.55 | 207.99 | §10.5, §10.6 |
| regular: mean RGB inside | (211, 211, 211) | (208, 208, 208) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.26 | 0.26 | §10.1 |
| clear: effective blur σ px | 2.08 | 2.10 | §10.1 |
| clear: mean luminance inside | 154.04 | 154.96 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (155, 155, 155) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 100.60 | 105.19 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 125, 237) | (16, 126, 232) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.79 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.01 | 0.02 | §10.1 |
| interactive (at rest): effective blur σ px | 3.73 | 3.48 | §10.1 |
| interactive (at rest): mean luminance inside | 210.55 | 207.99 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (211, 211, 211) | (208, 208, 208) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

