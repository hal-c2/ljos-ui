#!/usr/bin/env bash
# tailsweep.sh TINT FROSTSCALE TAILSHARE TAILSCALE [scenes]: renders with the kit's frost set so; prints ΔE inside.
set -euo pipefail
tint=$1; fs=$2; w=$3; r=$4; tag=$([ "$tint" = 0 ] && echo clear || echo tinted)
out=$TMPDIR/r9/tsweep/$tag-$fs-$w-$r${INSIDE:+-in}-s${SPILLM:-1}-w${SPILLW:-1}; rm -rf "$out"
here=~/ljos-mac-check/ljos-ui-942/tools/liquid-glass-reference
bak=$TMPDIR/r9/tsweep.Glass.bak; cp "$here/scenes/Glass.ljos" "$bak"
trap 'cp "$bak" "$here/scenes/Glass.ljos"' EXIT
sed -i '' "s/readonly property real frostScale: 1\$/readonly property real frostScale: $fs/; s/readonly property real tailShare: 0\$/readonly property real tailShare: $w/; s/readonly property real tailScale: 2\$/readonly property real tailScale: $r/" "$here/scenes/Glass.ljos"
sed -i '' "s/^    spill: variant ? 0 : darkMaterial ? at(0.375, 1, spillCurve) : at(0.66, 0.6, spillCurve)\$/    spill: Math.min(1, (variant ? 0 : darkMaterial ? at(0.375, 1, spillCurve) : at(0.66, 0.6, spillCurve)) * ${SPILLM:-1})/" "$here/scenes/Glass.ljos"
sed -i '' "s/^    spillWidth: \(.*\)\$/    spillWidth: (\1) * ${SPILLW:-1}/" "$here/scenes/Glass.ljos"
${INSIDE:+env LJOS_FROST_INSIDE=1} $TMPDIR/r9/scripts/ljosonly.sh "$out" "$tint" "$TMPDIR/r10/runs/$tag/apple" ${5:-colors edge} 2>/dev/null || true
printf "%s fs=%s w=%s r=%s in=%s spill×%s width×%s:" $tag $fs $w $r "${INSIDE:-0}" "${SPILLM:-1}" "${SPILLW:-1}"
for s in ${5:-colors edge}; do for l in light dark; do
  printf " %s/%s %s" $s $l "$(awk "/^## $s \($l\)/{f=1} f&&/^Diff/{exit} f" "$out/report.md" | grep -o "inside the glass | [0-9.]*" | grep -o "[0-9.]*$")"
done; done; echo
