# Round 9: PR #942 at 9cdb38a38 on a Mac

`tools/liquid-glass-reference` at 9cdb38a38 on macOS 27 with Xcode 27 and a Retina display. Ljós now draws at 2x
(`ljos render --scale 2`, run.sh's default), as Apple's window does. `run.sh` ran at `TINT=0`, `1`, `0.25`, `0.5` and
`0.75`, every scene, light and dark. Apple's app could not capture this time (ScreenCaptureKit: "Failed to start
stream due to audio/video capture failure", the display asleep); its side is unchanged since round 8, so every
`runs/<pass>/apple/` here is round 8's, and `diff/` and `report.md` compare round 9's Ljós against it. Nothing on the
Mac was changed.

- `montage/<scene>.png`: Clear light, Clear dark, Tinted light, Tinted dark. Each row is Apple | Ljós | ΔE×8.
- `fold-clear-light.png`: `.clear` at 2x: Apple | Ljós round 8 (1x) | Ljós round 9.
- `container-light.png`, `container-dark.png`: the container scene at 2x: Apple | round 8 | round 9.
- `yellow-gr-<pass>-<look>.png`: g − r across the yellow and green bars (x 100–200): Apple, round 8, round 9.
- `runs/<pass>/`: the five passes (apple, ljos, diff, report.md).
- `scripts/`: `fit.py` (`.clear`'s profile fit against the variants scene), `fitreg.py` (the regular lens on the
  container), `cross.py` (stripe crossings through the fold), `tailsweep.sh` (the frost tail × spill sweep through
  `ljosonly.sh`), `yellow.py` (the yellow bar), `rampsplit.py` (ramp pills: glass body against the "A" label),
  `colour.py` (the material's colour offline, with saturation in other spaces), `montage9.py`.
