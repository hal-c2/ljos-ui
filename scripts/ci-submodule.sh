#!/usr/bin/env bash
# Fetches submodules on a CI runner, shallow, at the commits the checkout records:
# `git submodule update --init --checkout --depth 1` for each path given.
#
# github.com now and then refuses a runner one fetch and serves the next: a 403 for FilmCraft ended
# PR #1947's test job before anything was built, three minutes after the same run's clippy job had
# fetched it (2026-12-26). git tries a clone a second time itself, but at once, and got the same
# answer 60 ms later. So each submodule is tried up to SUBMODULE_ATTEMPTS times, waiting
# SUBMODULE_PAUSE seconds longer before each try, and the job ends with git's status only after the
# last.
#
# A clone cut off part-way can leave its git directory or files in the work tree, and git then
# fails every later try on those ("gitfile does not point to a valid repository", "already exists
# and is not an empty directory"). What a failed try left is removed before the next. A submodule
# that was there before this ran is never removed.
#
# Usage: ci-submodule.sh <path>...
# Overridable, for the tests (scripts/ci_submodule_test.py): SUBMODULE_ATTEMPTS (5) and
# SUBMODULE_PAUSE (30: waits of 30, 60, 90 and 120 s, as ci-apt-install.sh's).
set -euo pipefail

if [ "$#" -eq 0 ]; then
  echo "usage: ci-submodule.sh <path>..." >&2
  exit 2
fi

attempts=${SUBMODULE_ATTEMPTS:-5}
pause_step=${SUBMODULE_PAUSE:-30}
case "$attempts" in
  '' | *[!0-9]*) attempts=0 ;;
  # Read as decimal: bash's arithmetic takes a leading zero ("08") as octal and fails on it.
  *) attempts=$((10#$attempts)) ;;
esac
if [ "$attempts" -lt 1 ]; then
  echo "::error::SUBMODULE_ATTEMPTS (${SUBMODULE_ATTEMPTS:-}) must be a whole number of at least 1" >&2
  exit 2
fi
case "$pause_step" in
  '' | *[!0-9]*)
    echo "::error::SUBMODULE_PAUSE ($pause_step) must be a whole number of seconds" >&2
    exit 2
    ;;
  *) pause_step=$((10#$pause_step)) ;;
esac

cd "$(git rev-parse --show-toplevel)"

# A path that is no submodule fails every try alike, and what is removed below is only ever one's.
for path in "$@"; do
  case "$(git ls-files --stage -- "$path")" in
    "160000 "*$'\t'"$path") ;;
    *)
      echo "::error::$path is not a submodule of this checkout" >&2
      exit 2
      ;;
  esac
  # git keeps a submodule's address and repository by its name, which is its path unless renamed.
  if ! git config --file .gitmodules "submodule.$path.url" > /dev/null; then
    echo "::error::.gitmodules has no address for a submodule named $path" >&2
    exit 2
  fi
done

fetch() {
  local path=$1 git_dir url fresh=false attempt=1 status output reason pause
  git_dir=$(git rev-parse --git-path "modules/$path")
  url=$(git config --file .gitmodules "submodule.$path.url")
  if [ ! -e "$git_dir" ] && [ -z "$(ls -A "$path" 2> /dev/null)" ]; then
    fresh=true
  fi
  while :; do
    status=0
    output=$(git submodule update --init --checkout --depth 1 -- "$path" 2>&1) || status=$?
    [ -z "$output" ] || printf '%s\n' "$output"
    [ "$status" -ne 0 ] || return 0
    # The first thing git gave up on, for the annotation: the lines after it follow from it.
    reason=$(grep -m 1 '^fatal: ' <<< "$output" || echo "no reason given")
    if [ "$attempt" -ge "$attempts" ]; then
      echo "::error::fetching $path from $url failed $attempt times, the last with status $status ($reason); giving up" >&2
      return "$status"
    fi
    pause=$((pause_step * attempt))
    echo "::warning::fetching $path from $url failed with status $status (attempt $attempt of $attempts: $reason); trying again in ${pause}s" >&2
    if [ "$fresh" = true ]; then
      rm -rf -- "$git_dir" "$path"
      mkdir -p "$path"
    fi
    sleep "$pause"
    attempt=$((attempt + 1))
  done
}

for path in "$@"; do
  fetch "$path"
done
