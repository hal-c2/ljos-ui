#!/usr/bin/env bash
# Lane MAC-942's driver: run.sh's passes without flipping System Settings.
# Apple's app takes --appearance light|dark; Ljós renders a copy of scenes/
# whose Glass.qml says dark: true (and MacOSTheme.dark for the controls).
set -euo pipefail
here="$HOME/ljos-mac-check/ljos-ui-942/tools/liquid-glass-reference"
ljos="$here/../../target/release/ljos"
out="${OUT:?}"
scenes="${SCENES:-stripes edge ramp colors container sizes variants controls heights}"
looks="${LOOKS:-light dark}"
apple="$(swift build -c release --package-path "$here" --show-bin-path)/glass-reference"
mkdir -p "$out/apple" "$out/ljos" "$out/diff"
for look in $looks; do
  sdir="$out/scenes-$look"; rm -rf "$sdir"; cp -R "$here/scenes" "$sdir"
  if [[ $look == dark ]]; then
    sed -i '' 's/readonly property bool dark: false/readonly property bool dark: true/' "$sdir/Glass.qml"
    sed -i '' 's/MacOSTheme.dark = false/MacOSTheme.dark = true/' "$sdir"/*.qml
  fi
  if [[ "${TINTED:-0}" == 1 ]]; then  # §5: Tinted adds 0.20 to the fill alpha
    tf="${TINTED_FILL:-0.20}"; sed -i '' "s/readonly property real fillAlpha: (dark ? tierFillDark : tierFillLight)/readonly property real fillAlpha: (dark ? tierFillDark : tierFillLight) + $tf/" "$sdir/Glass.qml"
    grep -q "+ ${TINTED_FILL:-0.20}" "$sdir/Glass.qml" || { echo "tinted sed missed" >&2; exit 1; }
  fi
  for s in $scenes; do
    read -r w h qml < <(python3 -c 'import json,sys; s=json.load(open(sys.argv[1]))[sys.argv[2]]; print(s["size"][0], s["size"][1], s["qml"])' "$here/scenes.json" "$s")
    if [[ "${SKIP_APPLE:-0}" != 1 ]]; then
      "$apple" --scene "$s" --appearance "$look" --snapshot "$out/apple/$s-$look.png" -NSGlassTintAmount "${TINT:-0}" >"$out/apple/$s-$look.log" 2>&1 || echo "apple $s $look failed" >&2
    fi
    "$ljos" render "$sdir" --entry "$qml" --size "${w}x${h}" --settle 1500 --system-fonts --example liquid-glass-reference --out "$out/ljos/$s-$look.png" >"$out/ljos/$s-$look.log" 2>&1 || echo "ljos $s $look failed: $(grep -o '"error":"[^"]*' "$out/ljos/$s-$look.log")" >&2
  done
done
grep -h "SIZE " "$out"/apple/heights-*.log "$out"/ljos/heights-*.log 2>/dev/null || true
python3 "$here/diff.py" "$out/apple" "$out/ljos" --out "$out/diff" --md "$out/report.md" > /dev/null
echo "report: $out/report.md"
