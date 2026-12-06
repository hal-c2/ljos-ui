#!/usr/bin/env bash
# Says how much the scheduled main check tests (ci.yml), as `mode=` and, for `check`, `base=`,
# for $GITHUB_OUTPUT: stdout is teed there, and the runner refuses a line that is not
# key=value, so stdout holds those lines only and every diagnostic goes to stderr. `verified` is the last main commit a main check passed:
#   skip    HEAD is `verified`, or a main check already ran on it (if it failed, its issue
#           is open; the next commit to main gets the next look)
#   check   what changed since `verified`: ci_changes.py --mode pr --base <base>
#   all     there is no `verified` yet, or it is not behind HEAD: everything
# After hal-c2's script of the same name. `verified` is read through the API rather than
# fetched, as the checkout has main's whole history, `verified` in it.
#
# Usage: main-check-base.sh   (GH_TOKEN, GITHUB_REPOSITORY; a checkout of main with its history)
set -euo pipefail

repo=${GITHUB_REPOSITORY:?}
head=$(git rev-parse HEAD)
if ! base=$(gh api "repos/$repo/git/ref/heads/verified" --jq .object.sha 2>/dev/null) || [ -z "$base" ]; then
  echo "mode=all"
  exit 0
fi
checked=$(gh run list --repo "$repo" --workflow ci.yml --event schedule \
  --commit "$head" --status completed --limit 1 --json databaseId --jq length)
if [ "$base" = "$head" ] || [ "$checked" != 0 ]; then
  echo "mode=skip"
  exit 0
fi
# A `verified` main does not hold (a ref moved by hand) leaves no range to look at.
if ! git merge-base --is-ancestor "$base" "$head" 2>/dev/null; then
  echo "::warning::verified ($base) is not behind $head; checking everything" >&2
  echo "mode=all"
  exit 0
fi
echo "mode=check"
echo "base=$base"
