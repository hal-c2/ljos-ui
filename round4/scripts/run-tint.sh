#!/usr/bin/env bash
# Round 4: the glass scenes at an intermediate Liquid Glass amount T (0..1).
# Apple: -NSGlassTintAmount T for its own app only. Ljós: a copy of scenes/
# with Glass.ljos's tintAmount written as T (render reads no system).
set -euo pipefail
here="$HOME/ljos-mac-check/ljos-ui-942/tools/liquid-glass-reference"
ljos="$here/../../target/release/ljos"
t="${T:?}"; out="${OUT:?}"
scenes="${SCENES:-stripes edge ramp colors container sizes variants}"
looks="${LOOKS:-light dark}"
apple="$(swift build -c release --package-path "$here" --show-bin-path)/glass-reference"
mkdir -p "$out/apple" "$out/ljos" "$out/diff"
for look in $looks; do
  sdir="$out/scenes-$look"; rm -rf "$sdir"; cp -R "$here/scenes" "$sdir"
  [[ $look == dark ]] && sed -i '' 's/readonly property bool dark: false/readonly property bool dark: true/' "$sdir/Glass.ljos"
  sed -i '' "s/readonly property real tintAmount: tinted ? 1 : 0/readonly property real tintAmount: $t/" "$sdir/Glass.ljos"
  grep -q "tintAmount: $t\$" "$sdir/Glass.ljos" || { echo "tint sed missed" >&2; exit 1; }
  for s in $scenes; do
    read -r w h entry < <(python3 -c 'import json,sys; s=json.load(open(sys.argv[1]))[sys.argv[2]]; print(s["size"][0], s["size"][1], s["entry"])' "$here/scenes.json" "$s")
    "$apple" --scene "$s" --appearance "$look" --snapshot "$out/apple/$s-$look.png" -NSGlassTintAmount "$t" >"$out/apple/$s-$look.log" 2>&1 || echo "apple $s $look failed" >&2
    "$ljos" render "$sdir" --entry "$entry" --size "${w}x${h}" --settle 1500 --system-fonts --example liquid-glass-reference --out "$out/ljos/$s-$look.png" >"$out/ljos/$s-$look.log" 2>&1 || echo "ljos $s $look failed" >&2
  done
done
python3 "$here/diff.py" "$out/apple" "$out/ljos" --out "$out/diff" --md "$out/report.md" > /dev/null
echo "report: $out/report.md"
