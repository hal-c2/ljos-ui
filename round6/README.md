# Round 6: PR #942 at 4350ae205 on a Mac

`tools/liquid-glass-reference` at 4350ae205, unchanged, on macOS 27 with Xcode 27 and a Retina display. `run.sh` ran at
`TINT=0` (Clear), `1` (Tinted), `0.25`, `0.5` and `0.75`, every scene, light and dark. Apple's app gets
`-NSGlassTintAmount`, and `ljos render` gets `LJOS_GLASS_TINT`. Nothing on the Mac was changed.

- `montage/<scene>.png`: Clear light, Clear dark, Tinted light, Tinted dark. Each row is Apple | Ljós | ΔE×8.
- `rim-2x.png`: the left and top edges at 2x, ×8. Apple's kit picture against Ljós grabbed at 2x
  (`scripts/GrabEdge.qml` through `ljos run --headless`); the grabs are in `grabs/`.
- `container-gap-zoom-{clear,tinted}.png`: x 180–220, ×8. The columns are light Apple | Ljós, then dark Apple | Ljós;
  the top row is spacing 20, the bottom row spacing 4.
- `controls-{buttons,popup,switch,segments,toolbar}-{light,dark}.png`: Apple 2x, then Ljós rendered at scale 2
  (`scripts/Scaled2x.ljos`), then the kit's Ljós at 1x. Logical geometry comes from `scripts/GeoCtl.ljos`.
- `colors-tint-0.5-light.png`: the colors scene at tint 0.5 in light: Apple, Ljós round 5, Ljós round 6.
- `variants-clear-{light,dark}.png`: the `.clear` variant, Apple 2x | Ljós.
- `heights-diffs.png`: the heights scene's diffs (Clear light, Clear dark, Tinted light, Tinted dark).
- `tints-sizes-{light,dark}.png`, `tints.md`: the five tints. `dE.md`: ΔE, round 5 against round 6.
- `runs/<pass>/`: `apple/`, `ljos/`, `diff/` and `report.md`; Clear and Tinted also have `measure.txt` and `items.txt`.
