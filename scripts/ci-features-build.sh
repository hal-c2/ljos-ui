#!/usr/bin/env bash
# The features runner and the programs its steps run, into <dir>: what ci.yml's
# `features-build` job uploads for the lint and every shard of the main check, and what a pull
# request's one features job builds for itself. With `modules`, the runtime-modules scenarios
# run here too: they build a program from each scenario's own files, which a shard with no Rust
# cannot, and keep those programs in <dir>/programs for the shard.
#
#     scripts/ci-features-build.sh <dir> [modules]
set -euo pipefail
bin="${1:?scripts/ci-features-build.sh <dir> [modules]}"
mkdir -p "$bin"
runner=$(cargo test -p ljos_bdd --test features --no-run --message-format=json \
  | jq -r 'select(.reason == "compiler-artifact" and .target.name == "features" and .executable != null) | .executable')
cp "$runner" "$bin/features"
# One build, so that `ljos` is built once, with the features all of them need.
cargo build -p ljos_cli -p ljos_fuzz -p ljos_bdd -p ljos --bin ljos --bin ljos-fuzz \
  --bin features-lint --example packed_log
cp target/debug/ljos target/debug/ljos-fuzz target/debug/features-lint \
  target/debug/examples/packed_log "$bin/"
# The set runtime-modules.feature reads and runs: a program, the shared runtime and Rust's
# standard library, built as one ships. A debug runtime builds no faster and weighs 2.5 times
# as much in the artifact every shard downloads.
mise-tasks/bundle examples/packed-app/qml --dylib --out "$bin/set/packed-app"
ls -la "$bin"
if [ "${2:-}" = modules ]; then
  LJOS_BDD_FEATURES_BIN="$bin/features" \
    LJOS_BIN="$bin/ljos" \
    LJOS_PACKED_LOG_BIN="$bin/packed_log" \
    LJOS_DYLIB_SET="$bin/set/packed-app" \
    LJOS_DYLIB_PROGRAMS_OUT="$bin/programs" \
    bash mise-tasks/features/run --backend ljos features/tooling/runtime-modules.feature
fi
