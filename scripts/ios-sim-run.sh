#!/usr/bin/env bash
# ios-sim-run.sh <binary> [args…]: cargo's runner for aarch64-apple-ios-sim
# (ios:test sets CARGO_TARGET_AARCH64_APPLE_IOS_SIM_RUNNER to this). It runs
# a test binary in the booted simulator, or the one LJOS_IOS_SIMULATOR
# names, with the same arguments, and exits with its status.
#
# The binary runs from a bundle of its own, installed and signed ad hoc: a
# process without a bundle identifier that reads the pasteboard waits for
# the user to allow the paste, and with no one to ask it waits forever
# (#1002). One with an identifier reads what it put there itself without
# asking.
set -euo pipefail
bin="$1"
shift
name="$(basename "$bin")"
# A bundle identifier is letters, digits, hyphens and dots; a binary is
# named <crate>-<hash>, with underscores.
id="org.ljos.test.$(printf '%s' "$name" | tr -c 'A-Za-z0-9.' '-')"
device="${LJOS_IOS_SIMULATOR:-booted}"
if [ "$device" = booted ] && ! grep -q '(Booted)' <<<"$(xcrun simctl list devices booted)"; then
  echo "ios-sim-run.sh: no simulator is booted; boot one (xcrun simctl boot <device>) or name it in LJOS_IOS_SIMULATOR" >&2
  exit 1
fi
work="$(mktemp -d "${TMPDIR:-/tmp}/ljos-ios-sim.XXXXXX")"
app="$work/$name.app"
# Also when the install fails or the run is interrupted.
trap 'xcrun simctl uninstall "$device" "$id" > /dev/null 2>&1 || true; rm -rf "$work"' EXIT
mkdir "$app"
cp "$bin" "$app/$name"
cat > "$app/Info.plist" << EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>$id</string>
  <key>CFBundleExecutable</key><string>$name</string>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>CFBundleShortVersionString</key><string>1</string>
</dict>
</plist>
EOF
codesign --force --sign - "$app" 2> /dev/null
xcrun simctl install "$device" "$app"
# The installed copy, spawned: the simulator knows it by its bundle, and
# `simctl spawn` exits with its status where `simctl launch` exits 0.
installed="$(xcrun simctl get_app_container "$device" "$id" app)"
# The simulator passes on variables named SIMCTL_CHILD_<name> as <name>.
export SIMCTL_CHILD_RUST_BACKTRACE="${RUST_BACKTRACE:-1}"
[ -z "${CARGO_MANIFEST_DIR:-}" ] || export SIMCTL_CHILD_CARGO_MANIFEST_DIR="$CARGO_MANIFEST_DIR"
status=0
xcrun simctl spawn "$device" "$installed/$name" "$@" || status=$?
exit "$status"
