#!/usr/bin/env bash
# Sources: README.md (what each step is for); docs/research/liquid-glass.md §10;
#   https://developer.apple.com/documentation/screencapturekit (the permission the snapshot needs);
#   crates/ljos_cli/src/render.rs (`ljos render`'s flags).
#
# Runs every scene in Apple's app (SwiftUI, this directory) and in Ljós
# (`ljos render`), light and dark, then diffs the two sets of pictures.
# On a Mac with macOS 26 only. Run on macOS 27 with Xcode 27 (PR #942's
# shots/pr-942-mac); the README names what is left to check.
#
#   ./run.sh                          every scene, light and dark
#   SCENES="stripes edge" ./run.sh    only some
#   TAG=reduce-transparency ./run.sh  a settings run: pictures go under out/<TAG>/
#   LOOKS=dark ./run.sh               one appearance only (default: light dark)
#   TINT=1 TAG=tinted ./run.sh        the Liquid Glass slider at Tinted (0 is Clear,
#                                     the default); Apple's app alone sees it, the
#                                     Mac's own setting is left as it is
#   LJOS=/path/to/ljos ./run.sh       a Ljós build elsewhere (default: target/release/ljos)
#   LJOS_LIQUID_GLASS=0 ./run.sh      any LJOS_* setting is passed to Ljós as set
#
# Output: out/<TAG>/apple/*.png, out/<TAG>/ljos/*.png, out/<TAG>/diff/*.png and
# out/<TAG>/report.md (also printed).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
tag="${TAG:-default}"
out="${OUT:-$here/out/$tag}"
scenes="${SCENES:-stripes edge ramp colors container sizes variants controls heights}"
looks="${LOOKS:-light dark}"
tint="${TINT:-0}"
settle="${SETTLE_MS:-1500}"

if [[ "$(uname -s)" != "Darwin" ]]; then
    echo "run.sh needs macOS 26: it runs Apple's glass." >&2
    exit 1
fi

# An LJOS that was set is used or refused, never swapped for another ljos.
if [[ -n "${LJOS:-}" ]]; then
    if [[ ! -x "$LJOS" ]]; then
        echo "LJOS=$LJOS is not an executable file" >&2
        exit 1
    fi
    ljos="$LJOS"
else
    ljos="$root/target/release/ljos"
    if [[ ! -x "$ljos" ]]; then
        ljos="$(command -v ljos || true)"
    fi
fi
if [[ -z "$ljos" ]]; then
    echo "no ljos binary: run 'mise run build --release' (README step 2) or set LJOS=" >&2
    exit 1
fi

echo "== building Apple's reference app" >&2
swift build -c release --package-path "$here" >&2
apple="$(swift build -c release --package-path "$here" --show-bin-path)/glass-reference"

mkdir -p "$out/apple" "$out/ljos" "$out/diff"

# The window size and QML file of a scene, from the one table all three share.
scene_info() {
    python3 -c '
import json, sys
scenes = {k: v for k, v in json.load(open(sys.argv[1])).items() if not k.startswith("_")}
s = scenes.get(sys.argv[2])
if s is None:
    known = ", ".join(sorted(scenes))
    sys.exit("no scene %r in scenes.json; it has: %s" % (sys.argv[2], known))
print(s["size"][0], s["size"][1], s["entry"])
' "$here/scenes.json" "$1"
}

# A misspelt SCENES fails here, before anything is built.
for s in $scenes; do
    scene_info "$s" >/dev/null
done

# DECISION: nothing on the Mac is changed and no window takes focus. Apple's
# app takes the appearance with --appearance and the Liquid Glass slider as
# the NSUserDefaults argument -NSGlassTintAmount (both for itself alone), and
# draws its active look without being activated (main.swift, SceneWindow).
# `ljos render` has no system appearance at all: each pass renders a copy of
# scenes/ with Glass.ljos's `dark` and `tinted` and the controls' MacOSTheme.dark
# and MacOSTheme.glassLook written in. `--example` makes render compile against the running engine,
# which knows the dialect styles (Ljos.Controls.macOS) the table does not.
for look in $looks; do
    sdir="$out/scenes-$look"
    rm -rf "$sdir"
    cp -R "$here/scenes" "$sdir"
    if [[ "$look" == "dark" ]]; then
        sed -i '' 's/readonly property bool dark: false/readonly property bool dark: true/' "$sdir/Glass.ljos"
        sed -i '' 's/MacOSTheme.dark = false/MacOSTheme.dark = true/' "$sdir"/*.ljos
    fi
    if [[ "$tint" == "1" ]]; then
        sed -i '' 's/readonly property bool tinted: false/readonly property bool tinted: true/' "$sdir/Glass.ljos"
        sed -i '' 's/MacOSTheme.glassLook = 0/MacOSTheme.glassLook = 1/' "$sdir"/*.ljos
    fi
    for s in $scenes; do
        read -r w h entry < <(scene_info "$s")
        echo "== $s ($look): Apple" >&2
        "$apple" --scene "$s" --appearance "$look" --snapshot "$out/apple/$s-$look.png" -NSGlassTintAmount "$tint" \
            >"$out/apple/$s-$look.log" 2>&1 || { echo "   Apple's $s failed; see $out/apple/$s-$look.log" >&2; }
        echo "== $s ($look): Ljós" >&2
        "$ljos" render "$sdir" --entry "$entry" --size "${w}x${h}" --settle "$settle" \
            --system-fonts --example liquid-glass-reference --out "$out/ljos/$s-$look.png" \
            >"$out/ljos/$s-$look.log" 2>&1 || { echo "   Ljós's $s failed; see $out/ljos/$s-$look.log" >&2; }
    done
done

echo "== the control sizes each app printed (§10.12)" >&2
grep -h "SIZE " "$out"/apple/heights-*.log "$out"/ljos/heights-*.log 2>/dev/null || true

echo "== diffing" >&2
python3 "$here/diff.py" "$out/apple" "$out/ljos" --out "$out/diff" --md "$out/report.md"
echo "report: $out/report.md" >&2
