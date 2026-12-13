# The Lottie conformance corpus

What `mise run lottie:conformance` draws and scores (`features/lottie/conformance.feature`).
Each `name.json` is checked at every frame it has a picture of, `name-NN.png` beside it, `NN`
the file's own frame number.

| Directory | Where it comes from | Licence |
|---|---|---|
| `lottiefiles/` | [LottieFiles/test-files](https://github.com/LottieFiles/test-files) `data/`, at commit `ba025450fad1441f4194a62c69e00f1d5913a533`: each file tests one feature of the format, and its pictures are After Effects' own renders, on a transparent background. Only the `.json` files and their pictures are kept; the `-meta.json`, `.svg` and `.aep` files are not. | MIT, [`lottiefiles/LICENSE`](lottiefiles/LICENSE) |
| `avatars/` | The two avatar animations of `features/lottie/avatars/`, byte for byte, with that directory's preview-GIF frames renamed `hal-c2-dance-NN.png` and `hal-c2-genie-NN.png` so the gate pairs them with their file. Its README says how the pictures were made. `hal-c2-cat-playing.json` is the cat on HAL-C2's dashboard (`apps/desktop-ljos/examples/dashboard/cat-playing.json` in [hal-c2](https://github.com/hal-c2/hal-c2), byte for byte), its pictures drawn by lottie-web 5.13.0's SVG renderer in headless Chromium on a transparent background: ThorVG leaves out part of a pixel row under its half-transparent strokes. | MIT, [`avatars/LICENSE`](avatars/LICENSE) |
| `skottie/` | [Skia](https://skia.googlesource.com/skia) `resources/skottie/`, at commit `9e3b622a92d5ae04a2a156ea4d31a4ba4cde409f`: the files Skia tests its Lottie player with, and the two pictures under `images/` they name (`image_0.png`, which some name too, is not in Skia's tree either). | BSD-3-Clause, [`skottie/LICENSE`](skottie/LICENSE) |
| `lottie-spec/` | The [Lottie Animation Community's specification](https://github.com/lottie/lottie-spec), at commit `4b55957472f8`: `docs/static/examples/` as `examples/` and `tests/animations/valid/` as `valid/`. `valid/local-image.json` names `images/triangle.png`, which the specification does not carry either. | The specification is under the Community Specification License 1.0, [`lottie-spec/Community_Specification_License-v1.md`](lottie-spec/Community_Specification_License-v1.md); its sample files under MIT, [`lottie-spec/LICENSE.md`](lottie-spec/LICENSE.md) |
| `lottie-web/` | [airbnb/lottie-web](https://github.com/airbnb/lottie-web) `test/animations/`, at commit `bede03d2`: its top-level animations and `footage/` with the images and data file its `data.json` names. | MIT, [`lottie-web/LICENSE.md`](lottie-web/LICENSE.md) |
| `dotlottie/` | [LottieFiles/dotlottie-rs](https://github.com/LottieFiles/dotlottie-rs) `dotlottie-rs/assets/animations/`, at commit `6f18dbddd4cb3cb4a7b29d8b7d734650f4792b92`: its plain Lottie files as `lottie/`, and from each `.lottie` archive a directory of its name with the animations (`a/` or `animations/`) and the images (`i/` or `images/`) it holds. The archives' manifests, themes, state machines, sounds and fonts are left out: the gate draws animations. A space in a file's name is an underscore here, since a list line ends a name at its first space. | MIT, [`dotlottie/LICENSE`](dotlottie/LICENSE) |
| `reductions/` | Written for this gate: each file is the smallest animation that draws like a real file drawn wrong once, its pictures drawn as the cat's are, by lottie-web 5.13.0. `eyelid-matte.json` is the cat of HAL-C2's dashboard reduced to its eyes, an eyelid drawn through each eye by an alpha track matte under a parent null. | MIT, the repository's [`LICENSE`](../../../LICENSE) |

| File | What it is |
|---|---|
| `known.txt` | The baseline: one line per file known to be drawn wrong, its path, then why: its cause first (one word: `text`, `effects`, `modifiers`, `paths`, `expressions`, `mattes`, the lane that owns it, or `schema` and `no-reference`), then what is wrong. Each source directory keeps its own, naming files from that directory, grouped under a `# <cause>` line per cause, so work on one source or one cause never touches another's lines; the one at the top names the files of `lottiefiles/` and `avatars/`. `--update` writes each line to the list it was read from, a new one to its own directory's, and keeps the reasons already written. |
| `schema.txt` | What the [Lottie 1.0.1 JSON schema](https://lottie.github.io/lottie-spec/1.0.1/) says of each file (`scripts/lottie_schema.py`); `--schema` writes it. A file the schema finds invalid fails even when it is drawn right; its known line says `schema:`, and when it is then drawn wrong too it is a new failure. |
| `tolerances.txt` | A file's own limits where the defaults are wrong for it: the least share of matching content pixels (default 0.9), then, if given, the most differing pixels that may touch (default 3), with a `#` line above saying why. Like `known.txt`, a source directory may keep its own. |
| `references.txt` | In a source directory: the files whose pictures are ThorVG's, not lottie-web's, and why lottie-web cannot draw them right. |

## Where the pictures come from

`lottiefiles/` carries After Effects' own renders and `avatars/` the frames of the
avatars' preview GIFs. The other sources carry none of their own, so their pictures are
lottie-web's, version 5.13.0, its SVG renderer in headless Chromium
([`../reference/render.mjs`](../reference/render.mjs), pinned in
[`../reference/package.json`](../reference/package.json)), with nothing fetched while it
draws: a file that asks for a web font is drawn with the font fontconfig picks for it
(Liberation Sans for Arial on the machine that drew these), so text pictures are that
machine's. An image is found beside the file (`u` + `p`), or by name in the `i/` or `images/`
of the dotLottie archive the file sits in; an image on the web, or not on disk, draws
nothing (`lottie-spec/valid/local-image.json` names one it does not carry). Where
lottie-web cannot draw a file, or draws it against the format, ThorVG draws it (dotlottie-rs
0.1.61, `../oracle/`), and the directory's `references.txt` says why. Each file is drawn at
the frame after its first (its first, if it has one frame), its middle frame and its last,
256 pixels on its longer side.
`mise run lottie:conformance --references` draws the pictures a file lacks the same way.
Nothing is fetched when the gate runs.

Not carried: dotlottie-rs's `lottie/external_assets.json` and `lottie/gif_external.json`,
fixtures for its asset-resolver tests whose images (one on the web, `textures/blue.png`,
`red_blue.gif`) the host supplies and the repository does not carry: alone they draw
nothing but missing images. And animations under LottieFiles' Lottie Simple License (the free animations of
lottiefiles.com), a licence this repository does not carry. The dotLottie samples above are
dotlottie-rs's, under its MIT licence; neither their archives' manifests nor the repository
put any of them under another.
