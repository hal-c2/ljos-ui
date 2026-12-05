# Round 4: PR #942 at 3e6ecd4c6 on a Mac

`tools/liquid-glass-reference` at 3e6ecd4c6, `run.sh` unchanged on macOS 27, Xcode 27, a Retina
display: Clear (`OUT=… ./run.sh`) and Tinted (`TINT=1`). The intermediate tints 0.25, 0.5 and
0.75 (`scripts/run-tint.sh`) give Apple's app `-NSGlassTintAmount T` and write `tintAmount: T` into
a copy of `Glass.ljos`; they cover the glass scenes, not the controls (`ljos render` reads no
`LJOS_GLASS_TINT`). Nothing on the Mac was changed.

- `montage/<scene>.png`: Clear light, Clear dark, Tinted light, Tinted dark; each Apple | Ljós | ΔE×8.
- `rim-2x.png`: the left edge over the white band and the top edge, ×8: Apple at 2x, Ljós grabbed
  at 2x (`scripts/Grab2x.qml` through `ljos run --headless`), Ljós as the kit renders it (1x).
  The 2x grabs are `runs/clear/ljos/edge-*-2x.png`.
- `container-gap-zoom-{clear,tinted}.png`: x 180–220 of the container scene, ×8; columns light
  Apple | Ljós, dark Apple | Ljós; top row spacing 20, bottom row spacing 4.
- `controls-{popup,switch,segments,toolbar}-{light,dark}.png`: Apple 2x | Ljós 1x, ×2.
- `tints-sizes-{light,dark}.png`: the sizes scene at tint 0, 0.25, 0.5, 0.75, 1; Apple above, Ljós below.
- `tints.md`: the glass numbers at each tint (scripts/tints4.py).
- `runs/<pass>/`: `apple/`, `ljos/`, `diff/`, `report.md` (diff.py), and for Clear and Tinted
  `measure.txt`, `items.txt`, `boxes.txt` (round 3's scripts).
