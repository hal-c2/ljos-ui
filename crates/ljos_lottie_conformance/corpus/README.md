# The Lottie conformance corpus

What `mise run lottie:conformance` draws and scores (`features/lottie/conformance.feature`).
Each `name.json` is checked at every frame it has a picture of, `name-NN.png` beside it, `NN`
the file's own frame number.

| Directory | Where it comes from | Licence |
|---|---|---|
| `lottiefiles/` | [LottieFiles/test-files](https://github.com/LottieFiles/test-files) `data/`, at commit `ba025450fad1441f4194a62c69e00f1d5913a533`: each file tests one feature of the format, and its pictures are After Effects' own renders, on a transparent background. Only the `.json` files and their pictures are kept; the `-meta.json`, `.svg` and `.aep` files are not. | MIT, [`lottiefiles/LICENSE`](lottiefiles/LICENSE) |
| `avatars/` | The two avatar animations of `features/lottie/avatars/`, byte for byte, with that directory's preview-GIF frames renamed `hal-c2-dance-NN.png` and `hal-c2-genie-NN.png` so the gate pairs them with their file. Its README says how the pictures were made. | MIT, [`avatars/LICENSE`](avatars/LICENSE) |

| File | What it is |
|---|---|
| `known.txt` | The baseline: one line per file known to be drawn wrong, its path, then why. `--update` writes it and keeps the reasons already written. |
| `schema.txt` | What the [Lottie 1.0.1 JSON schema](https://lottie.github.io/lottie-spec/1.0.1/) says of each file (`scripts/lottie_schema.py`); `--schema` writes it. |
| `tolerances.txt` | A file's own limits where the defaults are wrong for it: the least share of matching content pixels (default 0.9), then, if given, the most differing pixels that may touch (default 3), with a `#` line above saying why. |

Bigger sets, and files under licences this repository does not carry (LottieFiles' own
Lottie Simple License above all), are never committed: `--fetch` fetches Skia's skottie test
files at a pinned commit, draws their pictures with ThorVG and reports on them without
failing the run.
