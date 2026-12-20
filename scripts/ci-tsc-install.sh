#!/usr/bin/env bash
# Installs a pinned TypeScript on a CI runner and names it to every later step as `LJOS_TSC`, the
# checker the tests and scenarios that run TypeScript look for (crates/ljos_compiler/src/ts/tsc.rs).
# Without one each of them said "SKIPPED: no tsc" and passed, so declarations TypeScript 7 rejects
# (`Application.arguments`, TS1100: #1508) went through CI unseen.
#
# TypeScript 7's compiler is a static binary in its platform package, which needs no Node: the
# runner's Node is removed by jobs that make room (`/usr/local/lib/node_modules`). The package is
# fetched from npm's registry and held to the integrity npm publishes for it (sha512), so a
# changed tarball fails the job rather than checking with another TypeScript.
#
# Usage: ci-tsc-install.sh
# Overridable, for a run off CI: TSC_DIR (where it is unpacked; $RUNNER_TEMP/tsc) and GITHUB_ENV
# (the file `LJOS_TSC=` is appended to; unset prints it instead).
set -euo pipefail

version=7.0.2
url="https://registry.npmjs.org/@typescript/typescript-linux-x64/-/typescript-linux-x64-${version}.tgz"
# npm's `integrity` for the tarball, sha512-EYdf2cNg…H/A==, as hex.
sha512=11875fd9c360eeb8025899f109d27e177577f4ef2285bdfb78702ed4b2bca00162ce04d06cf38aef31c75db3edf2b5f6e023aa3835de237b087f47c25c6ec7fc

if [ "$(uname -sm)" != "Linux x86_64" ]; then
  echo "ci-tsc-install.sh: the pinned TypeScript is linux-x64's, not $(uname -sm)'s" >&2
  exit 1
fi

dir=${TSC_DIR:-${RUNNER_TEMP:?set RUNNER_TEMP or TSC_DIR}/tsc}
mkdir -p "$dir"
# Absolute, as the tests run `ljos` from directories of their own, where a relative `LJOS_TSC`
# names nothing.
dir=$(cd "$dir" && pwd)
tarball="$dir/typescript-linux-x64-${version}.tgz"
curl --fail --silent --show-error --location --retry 5 --retry-all-errors --output "$tarball" "$url"
echo "$sha512  $tarball" | sha512sum --check --quiet
tar -xzf "$tarball" -C "$dir"
tsc="$dir/package/lib/tsc"
"$tsc" --version
if [ -n "${GITHUB_ENV:-}" ]; then
  echo "LJOS_TSC=$tsc" >>"$GITHUB_ENV"
else
  echo "LJOS_TSC=$tsc"
fi
