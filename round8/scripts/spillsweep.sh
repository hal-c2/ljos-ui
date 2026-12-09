#!/usr/bin/env bash
# spillsweep.sh TINT MULT: colors and edge with the kit's spill times MULT.
set -euo pipefail
tint=$1; m=$2; tag=$([ "$tint" = 0 ] && echo clear || echo tinted)
out=$TMPDIR/r9/ssweep/$tag-$m; rm -rf "$out"
here=~/ljos-mac-check/ljos-ui-942/tools/liquid-glass-reference
cp "$here/scenes/Glass.ljos" "$TMPDIR/r9/ssweep.Glass.bak"
sed -i '' "s/^    spill: variant ? 0 : darkMaterial ? at(0.375, 1, spillCurve) : at(0.66, 0.6, spillCurve)\$/    spill: (variant ? 0 : darkMaterial ? at(0.375, 1, spillCurve) : at(0.66, 0.6, spillCurve)) * $m/" "$here/scenes/Glass.ljos"
grep -q "spillCurve)) \* $m" "$here/scenes/Glass.ljos" || { cp "$TMPDIR/r9/ssweep.Glass.bak" "$here/scenes/Glass.ljos"; echo "sed missed" >&2; exit 1; }
$TMPDIR/r9/scripts/ljosonly.sh "$out" "$tint" "$TMPDIR/r9/runs/$tag/apple" colors edge || true
cp "$TMPDIR/r9/ssweep.Glass.bak" "$here/scenes/Glass.ljos"
for s in colors edge; do for l in light dark; do
  printf "%s m=%s %s %s: " $tag $m $s $l; awk "/^## $s \($l\)/{f=1} f&&/^Diff/{exit} f" "$out/report.md" | grep -o "inside the glass | [0-9.]*" | tr '\n' ' '; echo
done; done
