#!/usr/bin/env bash
# Reports a main check (ci.yml's `main-check` job). On a pass it moves `verified` to the commit
# it checked and closes the open `main-check` issue; otherwise it opens that issue (or comments
# on the open one) with the failed jobs and the commits since `verified`, the range that broke.
# After hal-c2's script of the same name, which reads the verdict of an aggregate job: there is
# none here (runner slots), so the verdict is read from the jobs themselves. A skipped job
# passes; a failed or cancelled one fails the check.
#
# Usage: main-check.sh   (NEEDS, the job's `needs` as JSON; GH_TOKEN, GITHUB_REPOSITORY,
#   GITHUB_SHA, GITHUB_SERVER_URL, RUN_ID, RUN_ATTEMPT)
set -euo pipefail

repo=${GITHUB_REPOSITORY:?} sha=${GITHUB_SHA:?}
server=${GITHUB_SERVER_URL:-https://github.com}
run_url="$server/$repo/actions/runs/${RUN_ID:?}"
short=${sha:0:10}

unfinished=$(jq -r 'to_entries[] | select(.value.result != "success" and .value.result != "skipped")
                    | "\(.key): \(.value.result)"' <<<"${NEEDS:?}")

open_issue=$(gh issue list --repo "$repo" --label main-check --state open --limit 1 --json number --jq '.[0].number // empty')
verified=$(gh api "repos/$repo/git/ref/heads/verified" --jq .object.sha 2>/dev/null || true)

if [ -z "$unfinished" ]; then
  if [ -z "$verified" ]; then
    gh api "repos/$repo/git/refs" -f ref=refs/heads/verified -f sha="$sha" >/dev/null
  elif [ "$verified" != "$sha" ]; then
    # Never backwards: only a commit that holds `verified` replaces it. A compare that fails
    # (the API, not the commit) leaves `verified` and the issue as they are; the next check moves them.
    if ! status=$(gh api "repos/$repo/compare/$verified...$sha" --jq .status); then
      echo "::warning::could not compare $short with verified ($verified); left verified where it is"
      exit 0
    fi
    if [ "$status" != ahead ]; then
      echo "::warning::$short is not ahead of verified ($verified, $status); left verified where it is"
      exit 0
    fi
    gh api -X PATCH "repos/$repo/git/refs/heads/verified" -f sha="$sha" >/dev/null
  fi
  echo "verified is now $sha"
  if [ -n "$open_issue" ]; then
    gh issue close "$open_issue" --repo "$repo" --comment "The main check passes at $sha ([run]($run_url)); \`verified\` is there now."
  fi
  exit 0
fi

while IFS= read -r job; do
  echo "::error title=Main check::$job"
done <<<"$unfinished"
# Runs end out of order: when a later commit already passed, this one's failure was fixed
# before it was reported, and an issue now would name a main that is not broken.
if [ -n "$verified" ] && [ "$verified" != "$sha" ] \
  && [ "$(gh api "repos/$repo/compare/$verified...$sha" --jq .status)" = behind ]; then
  echo "::warning::$short is behind verified ($verified), which passed since; no issue filed"
  exit 1
fi
# The jobs by the names the run shows, a shard each, with links; `needs` names only the job.
failed=$(gh api --paginate "repos/$repo/actions/runs/$RUN_ID/attempts/${RUN_ATTEMPT:-1}/jobs" \
  --jq '.jobs[] | select(.name != "main-check")
        | select(.conclusion == "failure" or .conclusion == "cancelled" or .conclusion == "timed_out")
        | "- [\(.name)](\(.html_url)): \(.conclusion)"')
if [ -z "$failed" ]; then
  failed=$(while IFS= read -r job; do echo "- $job"; done <<<"$unfinished")
fi
if [ -n "$verified" ]; then
  range="Commits since \`verified\` ([compare]($server/$repo/compare/$verified...$sha)):"$'\n'
  range+=$(gh api "repos/$repo/compare/$verified...$sha" \
    --jq '.commits[] | "- \(.sha[0:10]) \(.commit.message | split("\n")[0])"')
else
  range="There is no \`verified\` commit yet, so any commit up to $short may have broken it."
fi
body="The main check fails at $sha ([run]($run_url)).

Failed jobs:
$failed

$range"

gh label create main-check --repo "$repo" --color B60205 \
  --description "The main check fails; the issue says which jobs and commits" 2>/dev/null || true
if [ -n "$open_issue" ]; then
  gh issue comment "$open_issue" --repo "$repo" --body "$body"
else
  gh issue create --repo "$repo" --label main-check --title "Main check fails at $short" --body "$body"
fi
exit 1
