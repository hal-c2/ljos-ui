#!/usr/bin/env bash
# The features runner and the programs its steps run, into <dir>: what ci.yml's
# `features-build` job uploads for the lint and every shard of the main check, and what a pull
# request's one features job builds for itself.
#
# [files…] are the feature files that will run. Some of their scenarios build a program from
# their own files, which a shard with no Rust cannot; they run here and keep their programs in
# <dir>/programs for the shard. Which they are follows from their steps (scripts/set-steps.txt,
# read by scripts/kept_programs.py): no file is named here, so a new one is found as it is. The
# set on the shared runtime is laid out in <dir>/set when one of them reads it.
#
# With --lint, features:lint runs as soon as its program is built, before the set and the scenarios,
# and one that fails ends the build: it takes minutes, and an error in a feature file's text would
# otherwise be said after the hour the ledger takes. For the quick tier's features job; in the main
# check the lint is a job of its own, so that an error there costs no shard its result.
#
# With --bundled, only the scenarios that run the bundle to build a program as it ships one (LTO,
# stripped), into a <dir> an earlier run of this script built: ci.yml runs them as a step of their
# own, with a bound of its own, after the step that builds the rest, so that neither step's bound
# has to cover both (#1448).
#
#     scripts/ci-features-build.sh [--bundled | --lint] <dir> [files…]
set -euo pipefail
usage="scripts/ci-features-build.sh [--bundled | --lint] <dir> [files…]"
bundled='' lint=''
case "${1:-}" in
  --bundled) bundled=1; shift ;;
  --lint) lint=1; shift ;;
esac
bin="${1:?$usage}"
shift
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
  if [ -n "$lint" ] && ! "$bin/features-lint"; then
    echo "::error title=features:lint::the feature files do not pass features:lint, so no scenario ran; its errors are in the log of this step"
    exit 1
  fi
  # The set the scenarios read and run: a program, the shared runtime and Rust's standard
  # library, built as one ships. A debug runtime builds no faster and weighs 2.5 times as much
  # in the artifact every shard downloads. It takes longer than all of the above, so it is built
  # only when a scenario reads it. The bundle reads the QML with the `ljos` built above rather
  # than build one of its own. The formats are those of every set (scripts/set-parts.txt), so
  # that the scenarios' own programs share this one's runtime.
  local reads pictures
  pictures="$(sed -n 's/^pictures  *//p' scripts/set-parts.txt)"
  reads="$(python3 scripts/kept_programs.py flags set "$@")"
  [ -z "$reads" ] || LJOS_BIN="$bin/ljos" mise-tasks/bundle examples/packed-app/qml --dylib --with "$pictures" --out "$bin/set/packed-app"
  ls -la "$bin"
}
# Runs the scenarios of the files given that build a program of the kind $1, and says which.
keep() {
  local kind="$1" found names files
  shift
  found="$(python3 scripts/kept_programs.py keep "$kind" "$@")"
  if [ -z "$found" ]; then
    echo "features-build: no scenario of these files builds a program to keep ($kind)"
    return
  fi
  # The scenarios' names, then the files they are in.
  { read -r names; mapfile -t files; } <<<"$found"
  echo "features-build: keeping the programs ($kind) of the scenarios $names of ${files[*]}"
  # LJOS_FEATURES_KEEP has features:run build what the programs share before the scenarios start.
  LJOS_BDD_FEATURES_BIN="$bin/features" \
    LJOS_BIN="$bin/ljos" \
    LJOS_FUZZ_BIN="$bin/ljos-fuzz" \
    LJOS_PACKED_LOG_BIN="$bin/packed_log" \
    LJOS_DYLIB_SET="$bin/set/packed-app" \
    LJOS_DYLIB_PROGRAMS_OUT="$bin/programs" \
    LJOS_FEATURES_KEEP=1 \
    bash mise-tasks/features/run --backend ljos -n "$names" "${files[@]}"
}
if [ -z "$bundled" ]; then
  build "$@"
  keep programs "$@"
else
  for built in features ljos ljos-fuzz packed_log; do
    [ -e "$bin/$built" ] || { echo "$usage: --bundled needs $bin/$built, which an earlier run builds" >&2; exit 2; }
  done
  keep bundle "$@"
fi
