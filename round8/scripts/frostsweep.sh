#!/usr/bin/env bash
# frostsweep.sh TINT MULT [scenes]: renders colors and edge with the kit's frost times MULT, light and dark, against saved Apple pictures; prints ΔE inside.
set -euo pipefail
tint=$1; m=$2; tag=$([ "$tint" = 0 ] && echo clear || echo tinted)
out=$TMPDIR/r9/fsweep/$tag-$m; rm -rf "$out"
here=~/ljos-mac-check/ljos-ui-942/tools/liquid-glass-reference
cp "$here/scenes/Glass.ljos" "$TMPDIR/r9/fsweep.Glass.bak"
sed -i '' "s/\* (1 + 0.8 \* along(blurCurve))))/* (1 + 0.8 * along(blurCurve)) * $m))/" "$here/scenes/Glass.ljos"
grep -q "blurCurve)) \* $m))" "$here/scenes/Glass.ljos" || { cp "$TMPDIR/r9/fsweep.Glass.bak" "$here/scenes/Glass.ljos"; echo "sed missed" >&2; exit 1; }
$TMPDIR/r9/scripts/ljosonly.sh "$out" "$tint" "$TMPDIR/r9/runs/$tag/apple" ${3:-colors edge} || true
cp "$TMPDIR/r9/fsweep.Glass.bak" "$here/scenes/Glass.ljos"
for s in ${3:-colors edge}; do for l in light dark; do
  printf "%s m=%s %s %s: " $tag $m $s $l; awk "/^## $s \($l\)/{f=1} f&&/^Diff/{exit} f" "$out/report.md" | grep -o "inside the glass | [0-9.]*" | tr '\n' ' '; echo
done; done
