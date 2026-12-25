#!/usr/bin/env bash
# Says how much the scheduled main check tests (ci.yml), as `mode=` and, for `check`, `base=`,
# for $GITHUB_OUTPUT: stdout is teed there, and the runner refuses a line that is not
# key=value, so stdout holds those lines only and every diagnostic goes to stderr. `verified` is the last main commit a main check passed:
#   skip    HEAD is `verified`, or a main check already reported it failing: an open
#           `main-check` issue says so (the next commit to main gets the next look). A check
#           that ran on HEAD but never reported (cancelled, or the report itself failed) left no
#           such mention, so HEAD is checked again.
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
# Every open issue's body and comments, for a report main-check.sh filed on HEAD. Its words, not
# only the sha: a comment also names a commit to say it has the fix, or that jobs passed there.
# A lookup that fails reads as not reported: checking HEAD twice beats never reporting it.
if ! reported=$(gh issue list --repo "$repo" --label main-check --state open --limit 100 --json body,comments \
  --jq "[.[] | .body, .comments[].body | select(contains(\"The main check fails at $head\"))] | length"); then
  echo "::warning::could not read the main-check issue; checking $head" >&2
  reported=0
fi
if [ "$base" = "$head" ] || [ "${reported:-0}" != 0 ]; then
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
