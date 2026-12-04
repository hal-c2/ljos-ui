# PR #942 on a Mac: Apple's Liquid Glass beside Ljós's

Lane MAC-942. `tools/liquid-glass-reference` at 176e7d21e, run on macOS 27.0.1
(26A434), Xcode 27.0 (Swift 6.4), a Retina display. Apple's pictures are SwiftUI's
own `glassEffect`, taken with ScreenCaptureKit; Ljós's are `ljos render` of the
matching QML. `diff.py` compares them at logical pixels.

- `montage/<scene>-clear.png`, `montage/<scene>-tinted.png`: per scene, light and
  dark, the PR as it is ("now") and with the proposed numbers; each row is
  Apple | Ljós | ΔE×8.
- `runs/clear/` (the Liquid Glass slider at Clear, the system default) and
  `runs/tinted/` (slider at Tinted): `apple/`, `ljos/`, `diff/`, `report.md`
  (diff.py), `measure.txt` (scripts/measure.py: blur from colour-bar edges, lens
  and rim profiles, shadow, corner). `runs/*-proposed/` is Ljós with the patches
  applied, against the same Apple pictures.
- `patches/0001-*.patch`: the kit made to run (QML that compiles, no focus
  taken, no System Settings flipped). `patches/0002-*.patch`: the numbers, in
  `Ljos.Controls.LiquidGlass`, the kit's `Glass.qml` and §5 of the research.
  Both apply with `git am` on 176e7d21e.
- `scripts/`: the driver used (`run-mac.sh`), the measurements, and the lens,
  rim and shadow sweeps of Ljós's renderer fitted to Apple's profiles.
