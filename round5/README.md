# Round 5: PR #942 at cfedced1e on a Mac

`tools/liquid-glass-reference` at cfedced1e on macOS 27 with Xcode 27 and a Retina display. `run.sh` runs at
`TINT=0` (Clear), `1` (Tinted), `0.25`, `0.5` and `0.75`, every scene, light and dark. Apple's app gets
`-NSGlassTintAmount`, and `ljos render` gets `LJOS_GLASS_TINT`. Nothing on the Mac was changed.

**`scenes/Glass.ljos` does not compile at cfedced1e** (`38:16: + needs numbers or a string, and this is a number
or undefined`): every Ljós glass scene fails. These runs use the one-line fix in `scripts/glass-ljos-compile-fix.diff`
(`?? 0` on the knots, the same numbers), applied to a local copy only.

- `montage/<scene>.png`: Clear light, Clear dark, Tinted light, Tinted dark. Each row is Apple | Ljós | ΔE×8.
- `rim-2x.png`: the left and top edges at 2x, ×8. Apple's kit picture against Ljós grabbed at 2x
  (`scripts/GrabEdge.qml` through `ljos run --headless`). The grabs are `grabs/edge-*-2x.png`.
- `controls-{popup,switch,segments,toolbar}-{light,dark}.png`: Apple 2x, then Ljós rendered at scale 2
  (`scripts/Scaled2x.ljos`, `grabs/controls-*-scaled2x.png`), then Ljós as the kit renders it (1x).
  `ljos run --example liquid-glass-reference` cannot load `Ljos.Controls.macOS`, so it gives no 2x grab of the controls.
  The controls' logical geometry comes from `scripts/GeoCtl.ljos`.
- `container-gap-zoom-{clear,tinted}.png`: x 180–220 of the container scene, ×8. The columns are light Apple | Ljós,
  then dark Apple | Ljós. The top row is spacing 20, the bottom row spacing 4.
- `tints-sizes-{light,dark}.png`: the sizes scene at tint 0, 0.25, 0.5, 0.75 and 1, Apple above and Ljós below.
- `tints.md`: the glass numbers at each tint (`scripts/tints4.py`). `dE.md`: ΔE, round 4 against round 5.
- `runs/<pass>/`: `apple/`, `ljos/`, `diff/` and `report.md` (from `diff.py`); Clear and Tinted also have
  `measure.txt` and `items.txt`.
