# Round 3: PR #942 at 9daa375a9 on a Mac

`tools/liquid-glass-reference` at 9daa375a9, run unchanged with `run.sh` on macOS 27.0.1,
Xcode 27, a Retina display: the slider at Clear (`OUT=… ./run.sh`) and at Tinted (`TINT=1`).

- `montage/<scene>.png`: four rows per scene (Clear light, Clear dark, Tinted light, Tinted dark),
  each Apple | Ljós | ΔE×8.
- `edge-spike.png`: the glass's left edge over the white band, ×4 (Apple at 2x device pixels,
  Ljós at 1x).
- `controls-layout.png`: the controls scene, light, ×4, with Apple's tops and edges drawn on both.
- `runs/{clear,tinted}/`: `apple/`, `ljos/`, `diff/`, `report.md` (diff.py), `measure.txt`
  (scripts/measure.py), `items.txt` (scripts/items.py: the items the Linux comparison names),
  `boxes.txt` (scripts/boxes.py: control boxes in the controls scene).

Ljós's 36 pictures are byte-identical to 86a3cdc24's; Apple's re-captures are within 2 levels
of round 1's.
