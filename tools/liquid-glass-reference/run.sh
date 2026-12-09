#!/usr/bin/env bash
# Sources: README.md (what each step is for); docs/research/liquid-glass.md §10;
#   https://developer.apple.com/documentation/screencapturekit (the permission the snapshot needs);
#   crates/ljos_cli/src/render.rs (`ljos render`'s flags).
#
# Runs every scene in Apple's app (SwiftUI, this directory) and in Ljós
# (`ljos render`, or a real `ljos run` window for a titled scene), light and
# dark, then diffs the two sets of pictures.
# On a Mac with macOS 26 only. Run on macOS 27 with Xcode 27 (PR #942's
# shots/pr-942-mac); the README names what is left to check.
#
#   ./run.sh                          every scene, light and dark
#   SCENES="stripes edge" ./run.sh    only some
#   TAG=reduce-transparency ./run.sh  a settings run: pictures go under out/<TAG>/
#   LOOKS=dark ./run.sh               one appearance only (default: light dark)
#   TINT=1 TAG=tinted ./run.sh        the Liquid Glass slider at Tinted (0 is Clear,
#                                     the default; any number between is a tint
#                                     between). Apple's app alone sees it, the
#                                     Mac's own setting is left as it is; Ljós
#                                     takes it as LJOS_GLASS_TINT
#   LJOS=/path/to/ljos ./run.sh       a Ljós build elsewhere (default: target/release/ljos)
#
# `ljos render` reads the glass settings the shell does, LJOS_LIQUID_GLASS,
# LJOS_GLASS_LOOK and LJOS_GLASS_TINT (HostPrefs::from_environment); TINT sets
# the tint for both apps, over an LJOS_GLASS_TINT of the caller's. No other
# setting reaches it: the scenes set their own appearance.
#
# Output: out/<TAG>/apple/*.png, out/<TAG>/ljos/*.png, out/<TAG>/diff/*.png and
# out/<TAG>/report.md (also printed).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
tag="${TAG:-default}"
out="${OUT:-$here/out/$tag}"
scenes="${SCENES:-stripes edge ramp colors container sizes variants controls heights hues sidebar}"
looks="${LOOKS:-light dark}"
tint="${TINT:-0}"
if ! python3 -c 'import sys; t = float(sys.argv[1]); sys.exit(not 0 <= t <= 1)' "$tint" 2>/dev/null; then
    echo "TINT=$tint is not a number from 0 to 1" >&2
    exit 1
fi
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
bin="$(swift build -c release --package-path "$here" --show-bin-path)"
apple="$bin/glass-reference"
activelook="$bin/libActiveLook.dylib"

mkdir -p "$out/apple" "$out/ljos" "$out/diff"

# The window size, QML file and window kind of a scene, from the one table all
# three share.
scene_info() {
    python3 -c '
import json, sys
scenes = {k: v for k, v in json.load(open(sys.argv[1])).items() if not k.startswith("_")}
s = scenes.get(sys.argv[2])
if s is None:
    known = ", ".join(sorted(scenes))
    sys.exit("no scene %r in scenes.json; it has: %s" % (sys.argv[2], known))
print(s["size"][0], s["size"][1], s["entry"], s.get("window", "borderless"))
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
# scenes/ with Glass.ljos's `dark` and the controls' MacOSTheme.dark written in.
# The tint reaches the controls as LJOS_GLASS_TINT, the system's, and Glass.ljos
# (the primitive, which copies its numbers rather than read the style's) as its
# `tintAmount` written in. `--example` makes render compile against the running
# engine, which knows the dialect styles (Ljos.Controls.macOS) the table does not.
# Ljós draws at 2x, as Apple's window does on a Retina display, and diff.py
# box-filters both to the scene's size: a 1x render puts each thin stripe
# and edge on whole pixels where Apple's is averaged from two.
scale="${LJOS_SCALE:-2}"

# A titled scene's Ljós picture: `ljos run` opens it in a real window, and
# Apple's app takes that window as the screen shows it over the colour bars
# (--window-of), as it takes its own. DECISION: a real window, because what a
# titled scene measures is the window system's (its glass backdrop, title bar
# and traffic lights) and `ljos render` draws none of it. ActiveLook, loaded
# into ljos, gives the window the active look without activating it (as
# SceneWindow does for Apple's) and the Liquid Glass slider at TINT. The
# window opens unfocused at the bottom right for about three seconds; its
# standard input is held open until the picture is taken, and closing it
# quits the run (--quit-with-stdin). Only the PID taken here is ever killed.
ljos_window() {
    local file="$1" png="$2" log="$3" fifo="$out/.ljos-stdin" pid ok=1
    rm -f "$fifo"
    mkfifo "$fifo"
    DYLD_INSERT_LIBRARIES="$activelook" ACTIVE_LOOK_GLASS_TINT="$tint" LJOS_GLASS_TINT="$tint" \
        "$ljos" run "$file" --quit-with-stdin <"$fifo" >"$log" 2>&1 &
    pid=$!
    exec 9>"$fifo"
    for try in 1 2; do
        caffeinate -u -t 2
        if "$apple" --window-of "$pid" --snapshot "$png" >>"$log" 2>&1; then
            ok=0
            break
        fi
    done
    exec 9>&-
    for _ in 1 2 3 4 5 6 7 8 9 10; do
        kill -0 "$pid" 2>/dev/null || break
        sleep 0.5
    done
    if kill -0 "$pid" 2>/dev/null; then
        kill "$pid"
    fi
    wait "$pid" 2>/dev/null || true
    rm -f "$fifo"
    return "$ok"
}

# A capture that fails says so on stderr, and the run then ends non-zero
# after the diff, which reports that scene's picture as missing.
failed=()

for look in $looks; do
    sdir="$out/scenes-$look"
    rm -rf "$sdir"
    cp -R "$here/scenes" "$sdir"
    if [[ "$look" == "dark" ]]; then
        sed -i '' 's/readonly property bool dark: false/readonly property bool dark: true/' "$sdir/Glass.ljos" "$sdir/SidebarScene.qml"
        sed -i '' 's/MacOSTheme.dark = false/MacOSTheme.dark = true/' "$sdir"/*.ljos
    fi
    sed -i '' "s/readonly property real tintAmount: tinted ? 1 : 0/readonly property real tintAmount: $tint/" "$sdir/Glass.ljos"
    grep -q "tintAmount: $tint\$" "$sdir/Glass.ljos" || { echo "Glass.ljos's tintAmount line moved; fix run.sh" >&2; exit 1; }
    for s in $scenes; do
        read -r w h entry chrome < <(scene_info "$s")
        # A failed capture must leave no picture: the last run's, left in
        # place, would be diffed as this run's (a TINT=1 run reporting TINT=0).
        rm -f "$out/apple/$s-$look.png" "$out/ljos/$s-$look.png"
        echo "== $s ($look): Apple" >&2
        # DECISION: wake the display (no input) before each capture, and try
        # twice. Behind a locked screen macOS turns the display off whatever
        # `caffeinate -dimsu` asserts, and ScreenCaptureKit then fails to
        # start its stream; awake, it captures a locked session's window.
        for try in 1 2; do
            caffeinate -u -t 2
            "$apple" --scene "$s" --appearance "$look" --snapshot "$out/apple/$s-$look.png" -NSGlassTintAmount "$tint" \
                >"$out/apple/$s-$look.log" 2>&1 && break
            if [[ $try == 2 ]]; then
                echo "   Apple's $s failed; see $out/apple/$s-$look.log" >&2
                failed+=("Apple's $s-$look")
            fi
        done
        echo "== $s ($look): Ljós" >&2
        if [[ "$chrome" == "titled" ]]; then
            if ! ljos_window "$sdir/$entry" "$out/ljos/$s-$look.png" "$out/ljos/$s-$look.log"; then
                echo "   Ljós's $s failed; see $out/ljos/$s-$look.log" >&2
                failed+=("Ljós's $s-$look")
            fi
            continue
        fi
        LJOS_GLASS_TINT="$tint" "$ljos" render "$sdir" --entry "$entry" --size "${w}x${h}" --scale "$scale" \
            --settle "$settle" --system-fonts --example liquid-glass-reference --out "$out/ljos/$s-$look.png" \
            >"$out/ljos/$s-$look.log" 2>&1 || {
            echo "   Ljós's $s failed; see $out/ljos/$s-$look.log" >&2
            failed+=("Ljós's $s-$look")
        }
    done
done

echo "== the control sizes each app printed (§10.12)" >&2
grep -h "SIZE " "$out"/apple/heights-*.log "$out"/ljos/heights-*.log 2>/dev/null || true

echo "== diffing" >&2
python3 "$here/diff.py" "$out/apple" "$out/ljos" --out "$out/diff" --md "$out/report.md"
echo "report: $out/report.md" >&2
if ((${#failed[@]})); then
    echo "== ${#failed[@]} capture(s) failed, so their pictures are missing from the report:" >&2
    printf '   %s\n' "${failed[@]}" >&2
    exit 1
fi
