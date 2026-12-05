# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 5.72 | 58.87 | 12880 |
| outside it | 0.17 | 16.83 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.25/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.59 | 0.50 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 51.23 | 49.82 | §10.5, §10.6 |
| … rms residual (levels) | 6.44 | 7.08 | how straight the line is |
| label flip (grey beneath) | never: all light | never: all light | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.73 | 62.58 | 12880 |
| outside it | 0.11 | 13.32 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.25/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.52 | 0.50 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 120.58 | 124.08 | §10.5, §10.6 |
| … rms residual (levels) | 1.18 | 2.70 | how straight the line is |
| label flip (grey beneath) | never: all dark | never: all dark | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 6.83 | 19.36 | 29336 |
| outside it | 0.14 | 18.35 | 90664 |
| inside: medium | 6.83 | 19.36 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.25/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.85 | 0.76 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.44 | 1.52 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.61 | 50.43 | 29336 |
| outside it | 0.14 | 38.20 | 90664 |
| inside: medium | 3.61 | 50.43 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.25/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.90 | 0.90 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.74 | 1.79 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 6.48 | 36.48 | 15968 |
| outside it | 0.31 | 28.64 | 104032 |
| inside: 20-left | 6.33 | 32.10 | 3992 |
| inside: 20-right | 6.55 | 35.92 | 3992 |
| inside: 4-left | 6.43 | 31.72 | 3992 |
| inside: 4-right | 6.64 | 36.48 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.25/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.18 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 13.47 | 21.68 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 6 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 6.12 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.31 | 0.34 | §10.1 |
| 20-left: effective blur σ px | 1.95 | 1.88 | §10.1 |
| 20-left: mean luminance inside | 107.87 | 94.25 | §10.5, §10.6 |
| 20-left: mean RGB inside | (106, 106, 106) | (93, 93, 94) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -6.53 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.67 | 37.96 | 15968 |
| outside it | 0.19 | 45.11 | 104032 |
| inside: 20-left | 3.62 | 37.85 | 3992 |
| inside: 20-right | 3.62 | 37.96 | 3992 |
| inside: 4-left | 3.69 | 37.85 | 3992 |
| inside: 4-right | 3.74 | 37.96 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.25/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.18 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 14.94 | 18.20 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 3.55 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.22 | 0.28 | §10.1 |
| 20-left: effective blur σ px | 2.20 | 2.04 | §10.1 |
| 20-left: mean luminance inside | 203.84 | 205.50 | §10.5, §10.6 |
| 20-left: mean RGB inside | (203, 203, 203) | (204, 204, 204) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -3.81 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.60 | 22.53 | 29336 |
| outside it | 0.01 | 15.77 | 90664 |
| inside: medium | 1.60 | 22.53 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.25/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 37 | 45 | §10.2 |
| peak lift over the middle, levels | 68.30 | 59.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.00 | 0.14 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 31.11 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (31, 31, 32) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.98 | 41.19 | 29336 |
| outside it | 0.02 | 34.23 | 90664 |
| inside: medium | 1.98 | 41.19 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.25/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 22 | 26 | §10.2 |
| peak lift over the middle, levels | 74.41 | 70.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.00 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 120.00 | 124.00 | §10.5 |
| mean RGB in the middle | (120, 120, 120) | (124, 124, 124) | §10.5 |

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.41 | 36.82 | 36696 |
| outside it | 0.16 | 33.61 | 155304 |
| inside: small (mini button) | 6.42 | 36.23 | 1488 |
| inside: medium (toolbar group) | 6.24 | 36.82 | 6984 |
| inside: large (sheet panel) | 3.84 | 36.72 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.25/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.30 | 0.34 | §10.1 |
| small (mini button): effective blur σ px | 1.96 | 1.88 | §10.1 |
| small (mini button): mean luminance inside | 106.97 | 94.11 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (107, 107, 107) | (94, 94, 95) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.48 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.31 | 0.34 | §10.1 |
| medium (toolbar group): effective blur σ px | 1.95 | 1.88 | §10.1 |
| medium (toolbar group): mean luminance inside | 107.81 | 94.17 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (108, 108, 108) | (94, 94, 95) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -5.47 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | -0.16 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 118.97 | 109.00 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (119, 119, 119) | (109, 109, 109) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -5.17 | -7.25 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -4.00 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -1.50 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.24 | 46.61 | 36696 |
| outside it | 0.14 | 37.69 | 155304 |
| inside: small (mini button) | 3.60 | 24.96 | 1488 |
| inside: medium (toolbar group) | 3.33 | 38.38 | 6984 |
| inside: large (sheet panel) | 0.61 | 46.61 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.25/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.22 | 0.28 | §10.1 |
| small (mini button): effective blur σ px | 2.21 | 2.04 | §10.1 |
| small (mini button): mean luminance inside | 201.97 | 205.50 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (202, 202, 202) | (206, 206, 206) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.22 | 0.28 | §10.1 |
| medium (toolbar group): effective blur σ px | 2.20 | 2.04 | §10.1 |
| medium (toolbar group): mean luminance inside | 203.80 | 205.50 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (204, 204, 204) | (205, 205, 205) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -3.08 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 195.54 | 195.76 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (196, 196, 196) | (196, 196, 196) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -2.25 | -4.50 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -2.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.63 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.88 | 38.77 | 29336 |
| outside it | 0.07 | 33.23 | 90664 |
| inside: medium | 3.88 | 38.77 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.25/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 118.95 | 109.00 | §10.5, §10.6 |
| medium: mean RGB inside | (119, 119, 119) | (109, 109, 109) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -20.41 | -9.00 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -5.50 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -2.63 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 0.77 | 49.27 | 29336 |
| outside it | 0.09 | 43.36 | 90664 |
| inside: medium | 0.77 | 49.27 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.25/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 195.01 | 196.00 | §10.5, §10.6 |
| medium: mean RGB inside | (195, 195, 195) | (196, 196, 196) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -17.09 | -5.75 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -3.25 | §10.8 |
| medium: darkening 17-24 px | -1.62 | -1.25 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 5.92 | 77.04 | 54000 |
| outside it | 0.64 | 30.07 | 66000 |
| inside: regular | 2.86 | 38.80 | 13500 |
| inside: clear | 13.92 | 77.04 | 13500 |
| inside: tint blue | 3.98 | 37.16 | 13500 |
| inside: interactive (at rest) | 2.93 | 38.80 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.25/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.06 | 0.08 | §10.1 |
| regular: effective blur σ px | 3.04 | 2.89 | §10.1 |
| regular: mean luminance inside | 117.46 | 117.11 | §10.5, §10.6 |
| regular: mean RGB inside | (117, 117, 117) | (117, 117, 118) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.70 | 0.77 | §10.1 |
| clear: effective blur σ px | 1.07 | 0.92 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 12.05 | 10.02 | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 153.82 | 157.80 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (158, 158, 158) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -8.50 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -1.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.01 | 0.00 | §10.1 |
| tint blue: effective blur σ px | 4.06 | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 122.00 | 116.90 | §10.5, §10.6 |
| tint blue: mean RGB inside | (16, 151, 252) | (16, 144, 241) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.06 | 0.08 | §10.1 |
| interactive (at rest): effective blur σ px | 3.04 | 2.89 | §10.1 |
| interactive (at rest): mean luminance inside | 117.42 | 117.11 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (117, 117, 117) | (117, 117, 118) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 6.82 | 78.66 | 54000 |
| outside it | 0.53 | 50.01 | 66000 |
| inside: regular | 2.86 | 47.03 | 13500 |
| inside: clear | 14.00 | 78.66 | 13500 |
| inside: tint blue | 7.48 | 49.79 | 13500 |
| inside: interactive (at rest) | 2.95 | 47.03 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.25/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.06 | 0.08 | §10.1 |
| regular: effective blur σ px | 2.99 | 2.83 | §10.1 |
| regular: mean luminance inside | 195.34 | 193.48 | §10.5, §10.6 |
| regular: mean RGB inside | (195, 195, 195) | (194, 194, 194) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.70 | 0.77 | §10.1 |
| clear: effective blur σ px | 1.07 | 0.92 | §10.1 |
| clear: 3rd harmonic / gaussian's prediction | 12.05 | 10.02 | §10.1: about 1 means gaussian |
| clear: mean luminance inside | 153.82 | 157.80 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (158, 158, 158) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.01 | 0.00 | §10.1 |
| tint blue: effective blur σ px | 3.79 | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 97.63 | 111.92 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 121, 231) | (28, 132, 232) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.79 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.06 | 0.08 | §10.1 |
| interactive (at rest): effective blur σ px | 2.99 | 2.83 | §10.1 |
| interactive (at rest): mean luminance inside | 195.32 | 193.48 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (195, 195, 195) | (194, 194, 194) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

