#!/usr/bin/env bash
# ios-bindings.sh: the drift guard of the bundled iOS bindings, on a Mac.
#
# The vendored rquickjs-sys bundles aarch64-apple-ios.rs and
# aarch64-apple-ios-sim.rs, copies of its aarch64-apple-darwin.rs plus the
# fork's declarations (vendor/QUICKJS.md). This regenerates both with
# bindgen against Xcode's iPhoneOS and iPhoneSimulator SDKs (ljos_js's
# `bindgen` feature) and diffs them against the bundled files; anything but
# formatting and the numbering of anonymous types differing fails (#1002).
#
# bindgen writes its bindings on one line when it does not format them, so
# a line count of the raw file says 2 whatever it holds: each is formatted
# with rustfmt before it is compared.
#
# The regeneration never writes into the checkout: the bindings come from
# the build's OUT_DIR, in a throwaway target directory (a warm one would not
# run the build script again). The root Cargo.lock (`--locked`) pins bindgen.
#
# Environment: LIBCLANG_PATH names the directory of the libclang bindgen
# loads, Xcode's own by default. The iOS rustup targets must be installed.
set -euo pipefail
cd "$(dirname "$0")/.."

[ "$(uname -s)" = Darwin ] || { echo "ios-bindings: needs a Mac with Xcode (its iOS SDKs)" >&2; exit 1; }
bindings=vendor/rquickjs-sys/src/bindings
if [ -z "${LIBCLANG_PATH:-}" ]; then
  LIBCLANG_PATH="$(xcode-select -p)/Toolchains/XcodeDefault.xctoolchain/usr/lib"
fi
[ -e "$LIBCLANG_PATH/libclang.dylib" ] || {
  echo "ios-bindings: no libclang.dylib in $LIBCLANG_PATH; set LIBCLANG_PATH" >&2
  exit 1
}
export LIBCLANG_PATH

work=$(mktemp -d "${TMPDIR:-/tmp}/ios-bindings.XXXXXX")
trap 'rm -rf "$work"' EXIT

# Writes FILE to OUT formatted, with every identifier that holds an anonymous
# type's `_bindgen_ty_<n>` renamed by its order of first appearance, as
# android-bindings.sh does: bindgen's numbering shifts with the headers
# around quickjs.h, while two distinct anonymous types keep two names.
normalise() {
  cp "$1" "$2"
  rustfmt --edition 2021 "$2"
  perl -i -pe 's{\b(\w*_bindgen_ty_\d+\w*)}{
    my $id = $1; my $n = ($seen{$id} //= ++$k);
    (my $s = $id) =~ s/_bindgen_ty_\d+/_bindgen_ty_N/g; "$s\@$n"
  }ge' "$2"
}

status=0
for target in aarch64-apple-ios aarch64-apple-ios-sim; do
  sdk=iphoneos
  [ "$target" = aarch64-apple-ios-sim ] && sdk=iphonesimulator
  echo "ios-bindings: regenerating $target bindings with bindgen ($sdk SDK)"
  # Both cc and bindgen's libclang read the SDK from SDKROOT.
  SDKROOT="$(xcrun --sdk "$sdk" --show-sdk-path)" \
    cargo check --locked -p ljos_js --features bindgen --target "$target" --target-dir "$work/target"
  found=("$work/target/$target"/debug/build/ljos_rquickjs_sys-*/out/bindings.rs)
  [ "${#found[@]}" -eq 1 ] && [ -f "${found[0]}" ] || {
    echo "ios-bindings: expected one rquickjs-sys OUT_DIR for $target, found: ${found[*]}" >&2
    exit 1
  }
  normalise "${found[0]}" "$work/generated.rs"
  normalise "$bindings/$target.rs" "$work/bundled.rs"
  if diff -u --label "$bindings/$target.rs" --label "bindgen ($target)" \
    "$work/bundled.rs" "$work/generated.rs" > "$work/bindings.diff"; then
    echo "ios-bindings: $target matches the bundled bindings"
  else
    echo "ios-bindings: $target drifted from the bundled bindings (vendor/QUICKJS.md):" >&2
    cat "$work/bindings.diff" >&2
    status=1
  fi
done
exit "$status"
