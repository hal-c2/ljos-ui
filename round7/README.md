# Round 7: PR #942 at df7e86635 on a Mac

`tools/liquid-glass-reference` at df7e86635, unchanged, on macOS 27 with Xcode 27 and a Retina display. `run.sh` ran at
`TINT=0`, `1`, `0.25`, `0.5` and `0.75`, every scene, light and dark. Nothing on the Mac was changed.

- `montage/<scene>.png`: Clear light, Clear dark, Tinted light, Tinted dark. Each row is Apple | Ljós | ΔE×8.
- `colors-light-tints.png`: the colors scene in light at 0.25, 0.5 and 0.75: Apple, Ljós round 6, Ljós round 7.
- `colors-dark-blue-tints.png`: the #6666cc bar under dark glass at every tint: Apple, round 6, round 7.
- `variants-clear-{light,dark}.png`: `.clear`, Apple 2x | round 6 | round 7.
- `regular-lens-test-light.png`: regular glass with its own lens, and with `.clear`'s lens profile (a copy of
  `Glass.ljos` whose edge, lensing and lensFalloff are Clear's; renders in `grabs/lens/`), against Apple.
- `container-gap-zoom-{clear,tinted}.png`: x 180–220, ×8. The columns are light Apple | Ljós, then dark Apple | Ljós;
  the top row is spacing 20, the bottom row spacing 4.
- `heights-diffs.png`: the five control sizes, Apple | Ljós | ΔE×8.
- `controls-*.png`: Apple 2x, then Ljós rendered at scale 2 (`scripts/Scaled2x.ljos`), then the kit's Ljós at 1x.
- `rim-2x.png`: the left and top edges at 2x, ×8.
- `switch-window-vs-kit.png`: `Switch` in the kit against `QtQuick.Controls.macOS`'s `Switch` in a window.
- `tints-sizes-*.png`, `tints.md`, `dE.md` (round 6 against round 7), `runs/<pass>/`.
- `scripts/lens7.py` and `lens7b.py`: the lens-profile measurements. `scripts/RowY.ljos`: `Row` and a child's `y`.
