#!/usr/bin/env bash
# ljosonly.sh <out> <tint> <apple-dir> [scenes...]: run.sh's Ljós half against saved Apple pictures.
set -euo pipefail
repo=~/ljos-mac-check/ljos-ui-942; here=$repo/tools/liquid-glass-reference
out=$1; tint=$2; apple=$3; shift 3
scenes="${*:-stripes edge ramp colors container sizes variants controls heights}"
mkdir -p "$out/ljos" "$out/apple"
for look in light dark; do
  sdir="$out/scenes-$look"; rm -rf "$sdir"; cp -R "$here/scenes" "$sdir"
  if [[ $look == dark ]]; then
    sed -i '' 's/readonly property bool dark: false/readonly property bool dark: true/' "$sdir/Glass.ljos"
    sed -i '' 's/MacOSTheme.dark = false/MacOSTheme.dark = true/' "$sdir"/*.ljos
  fi
  sed -i '' "s/readonly property real tintAmount: tinted ? 1 : 0/readonly property real tintAmount: $tint/" "$sdir/Glass.ljos"
  for s in $scenes; do
    read -r w h entry < <(python3 -c 'import json,sys;s=json.load(open(sys.argv[1]))[sys.argv[2]];print(s["size"][0],s["size"][1],s["entry"])' "$here/scenes.json" "$s")
    cp "$apple/$s-$look.png" "$out/apple/"
    LJOS_GLASS_TINT="$tint" $repo/target/release/ljos render "$sdir" --entry "$entry" --size "${w}x${h}" --scale "${SCALE:-1}" --settle 1500 \
      --system-fonts --example liquid-glass-reference --out "$out/ljos/$s-$look.png" >"$out/ljos/$s-$look.log" 2>&1 || echo "ljos $s failed" >&2
  done
done
python3 $here/diff.py "$out/apple" "$out/ljos" --out "$out/diff" --md "$out/report.md" >/dev/null
