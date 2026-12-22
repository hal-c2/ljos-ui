#!/usr/bin/env bash
# The features runner and the programs its steps run, into <dir>: what ci.yml's
# `features-build` job uploads for the lint and every shard of the main check, and what a pull
# request's one features job builds for itself. Some scenarios build a program from their own
# files, which a shard with no Rust cannot; they run here and keep their programs in
# <dir>/programs for the shard. With `modules`, the runtime-modules scenarios and the set on the
# shared runtime they read, which no other file reads; with `shaken`, the
# tree-shaking scenarios whose program the bundle links as it ships one (LTO, stripped), and only
# those: the file's others need no program of their own, and the shard runs them.
#
# With --kept-only, only the kept programs, into a <dir> an earlier run of this script built:
# ci.yml runs `shaken` (a fat-LTO link and its scenario) as a step of its own, with a bound of
# its own, after the step that builds the rest, so that neither step's bound has to cover both.
#
#     scripts/ci-features-build.sh [--kept-only] <dir> [modules] [shaken]
set -euo pipefail
usage="scripts/ci-features-build.sh [--kept-only] <dir> [modules] [shaken]"
kept_only=''
if [ "${1:-}" = --kept-only ]; then
  kept_only=1
  shift
fi
bin="${1:?$usage}"
shift
modules='' shaken=''
for asked in "$@"; do
  case "$asked" in
    "") ;;
    modules) modules=1 ;;
    shaken) shaken=1 ;;
    *) echo "$usage: no programs are kept for $asked" >&2; exit 2 ;;
  esac
done
# Ljós's own crates at opt-level 1, where Cargo.toml leaves them at 0 for the debugger. The ledger
# is one process on one core, and its time is their code's: 806 scenarios took 88 s of CPU at 0 and
# 51 s at 1, the slowest scenario (a watch face whose glow is blurred every frame) 75 s and 55 s
# (2026-12-22). Debug assertions stay on. "*" is every dependency: at the level it has in
# Cargo.toml, so the cache the setup restores still holds.
own=(--config 'profile.dev.opt-level=1' --config 'profile.dev.package."*".opt-level=0')
build() {
  mkdir -p "$bin"
  runner=$(cargo "${own[@]}" test -p ljos_bdd --test features --no-run --message-format=json \
    | jq -r 'select(.reason == "compiler-artifact" and .target.name == "features" and .executable != null) | .executable')
  cp "$runner" "$bin/features"
  # One build, so that `ljos` is built once, with the features all of them need.
  cargo "${own[@]}" build -p ljos_cli -p ljos_fuzz -p ljos_bdd -p ljos --bin ljos --bin ljos-fuzz \
    --bin features-lint --example packed_log
  cp target/debug/ljos target/debug/ljos-fuzz target/debug/features-lint \
    target/debug/examples/packed_log "$bin/"
  # The set runtime-modules.feature reads and runs: a program, the shared runtime and Rust's
  # standard library, built as one ships. A debug runtime builds no faster and weighs 2.5 times
  # as much in the artifact every shard downloads. It takes longer than all of the above, so it
  # is built only when that file runs. The bundle reads the QML with the `ljos` built above rather
  # than build one of its own.
  [ -z "$modules" ] || LJOS_BIN="$bin/ljos" mise-tasks/bundle examples/packed-app/qml --dylib --out "$bin/set/packed-app"
  ls -la "$bin"
}
if [ -z "$kept_only" ]; then
  build
else
  for built in features ljos packed_log ${modules:+set/packed-app}; do
    [ -e "$bin/$built" ] || { echo "$usage: --kept-only needs $bin/$built, which an earlier run builds" >&2; exit 2; }
  done
fi
# A regular expression matching the names of the scenarios of the feature file $1 that build a
# program with the bundle (`the author runs "mise-tasks/bundle …"`, not --dry or --update-for).
bundling() {
  awk '
    function close_scenario() { if (name != "" && builds) names = names (names == "" ? "" : "|") name }
    /^[[:space:]]*(Scenario|Scenario Outline|Scenario Template|Example|Rule|Background):/ {
      close_scenario(); name = ""; builds = 0
      if ($0 ~ /^[[:space:]]*(Scenario|Scenario Outline|Scenario Template|Example):/) {
        name = $0; sub(/^[^:]*:[[:space:]]*/, "", name); sub(/[[:space:]]+$/, "", name)
        gsub(/[][\\.^$*+?(){}|]/, "\\\\&", name)
        name = "^" name "$"
      }
      next
    }
    /the author (runs|has run) "mise-tasks\/bundle / && !/--dry|--update-for/ { builds = 1 }
    END { close_scenario(); print names }
  ' "$1"
}
keep() {
  LJOS_BDD_FEATURES_BIN="$bin/features" \
    LJOS_BIN="$bin/ljos" \
    LJOS_PACKED_LOG_BIN="$bin/packed_log" \
    LJOS_DYLIB_SET="$bin/set/packed-app" \
    LJOS_DYLIB_PROGRAMS_OUT="$bin/programs" \
    bash mise-tasks/features/run --backend ljos "$@"
}
# The whole file, so that features:run builds what its programs share before its scenarios start.
[ -z "$modules" ] || keep features/tooling/runtime-modules.feature
if [ -n "$shaken" ]; then
  names=$(bundling features/tooling/tree-shaking.feature)
  [ -n "$names" ] || { echo "$usage: tree-shaking.feature builds no program with the bundle" >&2; exit 1; }
  keep -n "$names" features/tooling/tree-shaking.feature
fi
