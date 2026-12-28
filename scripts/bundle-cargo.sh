#!/usr/bin/env bash
# Cargo as this checkout's tasks run it (mise-tasks/_lib/env.sh: its target
# directory, its settings and its own builds of its own crates), as a program:
# the CARGO mise-tasks/bundle gives `ljos bundle`, which starts cargo itself.
set -euo pipefail
# shellcheck source-path=SCRIPTDIR source=../mise-tasks/_lib/env.sh
. "$(dirname "$0")/../mise-tasks/_lib/env.sh"
cargo "$@"
