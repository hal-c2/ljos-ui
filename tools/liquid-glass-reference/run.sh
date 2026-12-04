#!/usr/bin/env bash
# Sources: README.md (what each step is for); docs/research/liquid-glass.md §10;
#   https://developer.apple.com/documentation/screencapturekit (the permission the snapshot needs);
#   crates/ljos_cli/src/render.rs (`ljos render`'s flags).
#
# Runs every scene in Apple's app (SwiftUI, this directory) and in Ljós
# (`ljos render`), light and dark, then diffs the two sets of pictures.
# On a Mac with macOS 26 only. Written, not yet run: the README names what is
# least likely to work first time.
#
#   ./run.sh                          every scene, light and dark
#   SCENES="stripes edge" ./run.sh    only some
#   TAG=reduce-transparency ./run.sh  a settings run: pictures go under out/<TAG>/
#   FLIP_SYSTEM=0 LABEL=tinted ./run.sh   one pass in the appearance the Mac is in now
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
flip="${FLIP_SYSTEM:-1}"
label="${LABEL:-system}"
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
print(s["size"][0], s["size"][1], s["qml"])
' "$here/scenes.json" "$1"
}

# A misspelt SCENES fails here, before anything is built.
for s in $scenes; do
    scene_info "$s" >/dev/null
done

# DECISION: the appearance is flipped in System Settings (through System
# Events), not by a flag on each app, so both apps see the same thing: Apple's
# app follows it with `--appearance system`, and Ljós's macOS style reads it as
# a Mac app does. It is put back when the script ends.
original_dark="$(osascript -e 'tell application "System Events" to tell appearance preferences to get dark mode' 2>/dev/null || echo false)"
set_dark() {
    osascript -e "tell application \"System Events\" to tell appearance preferences to set dark mode to $1" >/dev/null
    sleep 2  # the system settles before a window is made
}
restore() {
    if [[ "$flip" == "1" ]]; then
        set_dark "$original_dark" || true
    fi
}
trap restore EXIT

if [[ "$flip" == "1" ]]; then
    passes="light dark"
else
    passes="$label"
fi

for look in $passes; do
    if [[ "$flip" == "1" ]]; then
        if [[ "$look" == "dark" ]]; then set_dark true; else set_dark false; fi
    fi
    for s in $scenes; do
        read -r w h qml < <(scene_info "$s")
        echo "== $s ($look): Apple" >&2
        "$apple" --scene "$s" --appearance system --snapshot "$out/apple/$s-$look.png" \
            >"$out/apple/$s-$look.log" 2>&1 || { echo "   Apple's $s failed; see $out/apple/$s-$look.log" >&2; }
        echo "== $s ($look): Ljós" >&2
        "$ljos" render "$here/scenes" --entry "$qml" --size "${w}x${h}" --settle "$settle" \
            --system-fonts --out "$out/ljos/$s-$look.png" \
            >"$out/ljos/$s-$look.log" 2>&1 || { echo "   Ljós's $s failed; see $out/ljos/$s-$look.log" >&2; }
    done
done

echo "== the control sizes each app printed (§10.12)" >&2
grep -h "SIZE " "$out"/apple/heights-*.log "$out"/ljos/heights-*.log 2>/dev/null || true

echo "== diffing" >&2
python3 "$here/diff.py" "$out/apple" "$out/ljos" --out "$out/diff" --md "$out/report.md"
echo "report: $out/report.md" >&2
