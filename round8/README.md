# Round 8: PR #942 at 50c674584 on a Mac

`tools/liquid-glass-reference` at 50c674584, unchanged, on macOS 27 with Xcode 27 and a Retina display. `run.sh` ran at
`TINT=0`, `1`, `0.25`, `0.5` and `0.75`, every scene, light and dark. Nothing else on the Mac was changed.

- `montage/<scene>.png`: Clear light, Clear dark, Tinted light, Tinted dark. Each row is Apple | Ljós | ΔE×8.
- `rim-2x.png`: the edge scene's left edge at 2x, ×8: Apple | Ljós, light then dark. The Ljós grabs are in `grabs/`
  (`scripts/GrabEdge.qml` through `ljos run --headless`).
- `variants-clear-light.png`: `.clear`, Apple 2x | Ljós.
- `runs/<pass>/`: the five passes (apple, ljos, diff, report.md).
- `scripts/`: `rim5.py` (the rim), `shadow9.py` (the small glass's shadow fit), `barsigma.py` (the frost's width from
  the colour bars), `frostsweep.sh`, `spillsweep.sh`, `foldsweep.sh` (kit sweeps against saved Apple pictures through
  `ljosonly.sh`).
