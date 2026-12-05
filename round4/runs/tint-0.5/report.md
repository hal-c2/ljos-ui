# Liquid Glass: Apple against Ljós

ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture
(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.

## ramp (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 9.25 | 59.33 | 12880 |
| outside it | 0.16 | 16.83 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.5/diff/ramp-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.59 | 0.43 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 51.72 | 47.07 | §10.5, §10.6 |
| … rms residual (levels) | 6.50 | 6.08 | how straight the line is |
| label flip (grey beneath) | never: all light | never: all light | §10.7 |

## ramp (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.11 | 62.48 | 12880 |
| outside it | 0.11 | 14.02 | 107120 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.5/diff/ramp-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| glass grey = gain · beneath + offset: gain | 0.46 | 0.44 | §10.5, §10.6 |
| … offset (levels; brightness and fill) | 135.90 | 142.23 | §10.5, §10.6 |
| … rms residual (levels) | 1.27 | 2.39 | how straight the line is |
| label flip (grey beneath) | never: all dark | never: all dark | §10.7 |

## colors (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 10.66 | 22.55 | 29336 |
| outside it | 0.14 | 19.16 | 90664 |
| inside: medium | 10.66 | 22.55 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.5/diff/colors-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.80 | 0.65 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.37 | 1.52 | §10.6: update §5 'Saturation' |

## colors (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.29 | 52.71 | 29336 |
| outside it | 0.14 | 38.80 | 90664 |
| inside: medium | 3.29 | 52.71 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.5/diff/colors-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| chroma kept (glass / beneath), bars inside | 0.81 | 0.80 | §10.6 (fill also lowers it) |
| chroma / the ramp's gain: the saturation | 1.76 | 1.84 | §10.6: update §5 'Saturation' |

## container (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 8.77 | 27.39 | 15968 |
| outside it | 0.31 | 26.44 | 104032 |
| inside: 20-left | 8.77 | 23.32 | 3992 |
| inside: 20-right | 8.74 | 26.70 | 3992 |
| inside: 4-left | 8.78 | 23.32 | 3992 |
| inside: 4-right | 8.77 | 27.39 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.5/diff/container-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.18 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 13.09 | 21.51 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 7 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 6.12 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.18 | 0.20 | §10.1 |
| 20-left: effective blur σ px | 2.36 | 2.29 | §10.1 |
| 20-left: mean luminance inside | 116.04 | 93.64 | §10.5, §10.6 |
| 20-left: mean RGB inside | (115, 115, 115) | (93, 93, 93) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.00 | -6.53 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## container (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 2.99 | 38.80 | 15968 |
| outside it | 0.19 | 46.92 | 104032 |
| inside: 20-left | 2.97 | 38.65 | 3992 |
| inside: 20-right | 2.96 | 38.80 | 3992 |
| inside: 4-left | 3.01 | 38.65 | 3992 |
| inside: 4-right | 3.04 | 38.80 | 3992 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.5/diff/container-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| spacing 20 (merges): share of the gap's height that is glass | 0.14 | 0.18 | §10.9 |
| spacing 20 (merges): gap mean change from the stripes | 14.60 | 18.94 | §10.9 |
| spacing 20 (merges): verdict | not bridged | not bridged | §10.9 |
| spacing 20 (merges): glass rows at the gap's middle column (of 44) | 2 | 0 | §10.9 |
| spacing 4 (stays apart): share of the gap's height that is glass | 0.00 | 0.00 | §10.9 |
| spacing 4 (stays apart): gap mean change from the stripes | 0.00 | 3.55 | §10.9 |
| spacing 4 (stays apart): verdict | not bridged | not bridged | §10.9 |
| spacing 4 (stays apart): glass rows at the gap's middle column (of 44) | 0 | 0 | §10.9 |
| 20-left: stripe contrast kept | 0.12 | 0.17 | §10.1 |
| 20-left: effective blur σ px | 2.61 | 2.38 | §10.1 |
| 20-left: mean luminance inside | 206.08 | 208.50 | §10.5, §10.6 |
| 20-left: mean RGB inside | (206, 206, 206) | (208, 208, 208) | §10.5, §10.10 |
| 20-left: darkening 1-8 px outside the left edge | 0.02 | -3.81 | §10.8 |
| 20-left: darkening 9-16 px | 0.00 | -0.08 | §10.8 |
| 20-left: darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## edge (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.68 | 22.24 | 29336 |
| outside it | 0.01 | 15.77 | 90664 |
| inside: medium | 1.68 | 22.24 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.5/diff/edge-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 37 | 44 | §10.2 |
| peak lift over the middle, levels | 73.58 | 63.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | 0.01 | 0.04 | §10.3: 0 means none |
| mean luminance in the middle | 33.30 | 31.11 | §10.5 |
| mean RGB in the middle | (33, 33, 33) | (31, 31, 32) | §10.5 |

## edge (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 3.34 | 44.66 | 29336 |
| outside it | 0.02 | 37.43 | 90664 |
| inside: medium | 3.34 | 44.66 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.5/diff/edge-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| lens reach px (light above 10 % of the peak) | 25 | 26 | §10.2 |
| peak lift over the middle, levels | 68.38 | 64.00 | §10.2 |
| peak at px inside the edge | 0 | 0 | §10.2 |
| R minus B lift centroid px (dispersion) | -0.01 | 0.00 | §10.3: 0 means none |
| mean luminance in the middle | 136.00 | 144.00 | §10.5 |
| mean RGB in the middle | (136, 136, 136) | (144, 144, 144) | §10.5 |

## sizes (dark)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 7.59 | 35.54 | 36696 |
| outside it | 0.16 | 33.61 | 155304 |
| inside: small (mini button) | 8.32 | 26.55 | 1488 |
| inside: medium (toolbar group) | 8.84 | 27.03 | 6984 |
| inside: large (sheet panel) | 7.25 | 35.54 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.5/diff/sizes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.18 | 0.20 | §10.1 |
| small (mini button): effective blur σ px | 2.37 | 2.29 | §10.1 |
| small (mini button): mean luminance inside | 115.02 | 93.56 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (115, 115, 115) | (94, 94, 94) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.48 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.18 | 0.20 | §10.1 |
| medium (toolbar group): effective blur σ px | 2.36 | 2.29 | §10.1 |
| medium (toolbar group): mean luminance inside | 115.90 | 93.59 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (116, 116, 116) | (94, 94, 94) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -5.47 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | -0.16 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 115.44 | 97.11 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (115, 116, 115) | (97, 97, 98) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -5.95 | -7.25 | §10.8 |
| large (sheet panel): darkening 9-16 px | -4.62 | -4.00 | §10.8 |
| large (sheet panel): darkening 17-24 px | -2.13 | -1.50 | §10.8 |

## sizes (light)

Pictures: Apple 1280x600 (scale 2), Ljós 640x300 (scale 1); compared at 640x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.42 | 48.78 | 36696 |
| outside it | 0.13 | 39.69 | 155304 |
| inside: small (mini button) | 3.05 | 21.66 | 1488 |
| inside: medium (toolbar group) | 2.80 | 38.80 | 6984 |
| inside: large (sheet panel) | 0.99 | 48.78 | 28224 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.5/diff/sizes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| small (mini button): stripe contrast kept | 0.12 | 0.17 | §10.1 |
| small (mini button): effective blur σ px | 2.62 | 2.38 | §10.1 |
| small (mini button): mean luminance inside | 204.24 | 208.50 | §10.5, §10.6 |
| small (mini button): mean RGB inside | (204, 204, 204) | (208, 208, 208) | §10.5, §10.10 |
| small (mini button): darkening 1-8 px outside the left edge | 1.31 | -0.12 | §10.8 |
| small (mini button): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| small (mini button): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): stripe contrast kept | 0.12 | 0.17 | §10.1 |
| medium (toolbar group): effective blur σ px | 2.61 | 2.38 | §10.1 |
| medium (toolbar group): mean luminance inside | 206.04 | 208.50 | §10.5, §10.6 |
| medium (toolbar group): mean RGB inside | (206, 206, 206) | (208, 208, 208) | §10.5, §10.10 |
| medium (toolbar group): darkening 1-8 px outside the left edge | 0.62 | -3.08 | §10.8 |
| medium (toolbar group): darkening 9-16 px | 0.00 | 0.00 | §10.8 |
| medium (toolbar group): darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| large (sheet panel): stripe contrast kept | 0.00 | 0.00 | §10.1 |
| large (sheet panel): effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| large (sheet panel): mean luminance inside | 203.24 | 205.00 | §10.5, §10.6 |
| large (sheet panel): mean RGB inside | (203, 203, 203) | (205, 205, 205) | §10.5, §10.10 |
| large (sheet panel): darkening 1-8 px outside the left edge | -3.12 | -4.50 | §10.8 |
| large (sheet panel): darkening 9-16 px | -3.00 | -2.25 | §10.8 |
| large (sheet panel): darkening 17-24 px | -1.38 | -0.63 | §10.8 |

## stripes (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 7.42 | 35.78 | 29336 |
| outside it | 0.07 | 33.61 | 90664 |
| inside: medium | 7.42 | 35.78 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.5/diff/stripes-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 115.95 | 97.11 | §10.5, §10.6 |
| medium: mean RGB inside | (116, 116, 116) | (97, 97, 98) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -20.55 | -9.00 | §10.8 |
| medium: darkening 9-16 px | -5.25 | -5.50 | §10.8 |
| medium: darkening 17-24 px | -2.50 | -2.63 | §10.8 |

## stripes (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 1.37 | 48.06 | 29336 |
| outside it | 0.09 | 42.98 | 90664 |
| inside: medium | 1.37 | 48.06 | 29336 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.5/diff/stripes-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| medium: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| medium: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| medium: mean luminance inside | 202.11 | 205.00 | §10.5, §10.6 |
| medium: mean RGB inside | (202, 202, 202) | (205, 205, 205) | §10.5, §10.10 |
| medium: darkening 1-8 px outside the left edge | -17.09 | -5.75 | §10.8 |
| medium: darkening 9-16 px | -3.50 | -3.25 | §10.8 |
| medium: darkening 17-24 px | -1.62 | -1.25 | §10.8 |

## variants (dark)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 5.21 | 57.09 | 54000 |
| outside it | 0.64 | 30.07 | 66000 |
| inside: regular | 3.60 | 35.75 | 13500 |
| inside: clear | 10.51 | 57.09 | 13500 |
| inside: tint blue | 3.15 | 37.54 | 13500 |
| inside: interactive (at rest) | 3.59 | 35.75 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.5/diff/variants-dark.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.03 | 0.04 | §10.1 |
| regular: effective blur σ px | 3.36 | 3.25 | §10.1 |
| regular: mean luminance inside | 116.05 | 106.95 | §10.5, §10.6 |
| regular: mean RGB inside | (116, 116, 116) | (107, 107, 107) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| regular: darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.53 | 0.51 | §10.1 |
| clear: effective blur σ px | 1.44 | 1.47 | §10.1 |
| clear: mean luminance inside | 153.91 | 156.63 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (157, 157, 157) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -8.50 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -1.00 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.00 | 0.00 | §10.1 |
| tint blue: effective blur σ px | ≥ 4.14 (stripes gone) | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 121.85 | 117.30 | §10.5, §10.6 |
| tint blue: mean RGB inside | (16, 151, 252) | (15, 145, 243) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| tint blue: darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.03 | 0.04 | §10.1 |
| interactive (at rest): effective blur σ px | 3.35 | 3.25 | §10.1 |
| interactive (at rest): mean luminance inside | 116.00 | 106.95 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (116, 116, 116) | (107, 107, 107) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.84 | -8.50 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.62 | -1.00 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

## variants (light)

Pictures: Apple 800x600 (scale 2), Ljós 400x300 (scale 1); compared at 400x300.

| where | mean ΔE | max ΔE | pixels |
|---|---|---|---|
| inside the glass | 4.93 | 58.35 | 54000 |
| outside it | 0.53 | 48.50 | 66000 |
| inside: regular | 1.88 | 45.72 | 13500 |
| inside: clear | 10.59 | 58.35 | 13500 |
| inside: tint blue | 5.25 | 48.25 | 13500 |
| inside: interactive (at rest) | 2.00 | 45.72 | 13500 |

Diff picture: `/Users/olafurarason/.cache/hal-c2-dev/elixir/tmp/t/b0ae511d/r5/runs/tint-0.5/diff/variants-light.diff.png` (Apple | Ljós | ΔE·8).

| measure | Apple | Ljós | spec |
|---|---|---|---|
| regular: stripe contrast kept | 0.04 | 0.05 | §10.1 |
| regular: effective blur σ px | 3.30 | 3.10 | §10.1 |
| regular: mean luminance inside | 201.33 | 200.49 | §10.5, §10.6 |
| regular: mean RGB inside | (201, 201, 201) | (201, 201, 201) | §10.5, §10.10 |
| regular: darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| regular: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| regular: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| clear: stripe contrast kept | 0.53 | 0.51 | §10.1 |
| clear: effective blur σ px | 1.44 | 1.47 | §10.1 |
| clear: mean luminance inside | 153.91 | 156.63 | §10.5, §10.6 |
| clear: mean RGB inside | (154, 154, 154) | (157, 157, 157) | §10.5, §10.10 |
| clear: darkening 1-8 px outside the left edge | 0.00 | -5.25 | §10.8 |
| clear: darkening 9-16 px | 0.00 | -0.38 | §10.8 |
| clear: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| tint blue: stripe contrast kept | 0.01 | 0.00 | §10.1 |
| tint blue: effective blur σ px | 4.05 | ≥ 4.14 (stripes gone) | §10.1 |
| tint blue: mean luminance inside | 98.79 | 108.36 | §10.5, §10.6 |
| tint blue: mean RGB inside | (0, 123, 234) | (22, 128, 232) | §10.5, §10.10 |
| tint blue: darkening 1-8 px outside the left edge | 1.79 | -5.25 | §10.8 |
| tint blue: darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| tint blue: darkening 17-24 px | 0.00 | 0.00 | §10.8 |
| interactive (at rest): stripe contrast kept | 0.04 | 0.05 | §10.1 |
| interactive (at rest): effective blur σ px | 3.30 | 3.10 | §10.1 |
| interactive (at rest): mean luminance inside | 201.31 | 200.49 | §10.5, §10.6 |
| interactive (at rest): mean RGB inside | (201, 201, 201) | (201, 201, 201) | §10.5, §10.10 |
| interactive (at rest): darkening 1-8 px outside the left edge | -2.00 | -5.25 | §10.8 |
| interactive (at rest): darkening 9-16 px | -0.48 | -0.38 | §10.8 |
| interactive (at rest): darkening 17-24 px | 0.00 | 0.00 | §10.8 |

