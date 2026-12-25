#!/usr/bin/env bash
# Reports a main check (ci.yml's `main-check` job). On a pass it moves `verified` to the commit
# it checked and closes each open `main-check` issue whose failed jobs it ran; otherwise it opens
# that issue (or comments on the newest open one) with the failed jobs and the commits since
# `verified`, the range that broke. After hal-c2's script of the same name, which reads the
# verdict of an aggregate job: there is none here (runner slots), so the verdict is read from the
# jobs themselves. A skipped job does not fail the check; a failed or cancelled one does.
#
# A skipped job has not passed either. The check of what changed since `verified` runs the jobs
# that change reaches and never those that need Qt, so its pass says nothing of a break the
# nightly run found in one of them (#1898 was closed by such a pass). So each report ends its
# list of jobs with a line, `waits_on`, naming those that have to run again and pass, and only
# a job's own success takes it off. The newest report's line counts, and only one this script
# wrote: anybody can comment.
#
# The job runs in one concurrency group that never cancels (`main-check-report`), so reports
# read `verified` and the issue, and write them, one at a time: a run rerun after a newer one
# passed reads the newer `verified` here and files nothing.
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

waits_on="Closes once these jobs have run again and passed: "

# read_waits <issue>: sets `told`, the jobs its newest report waits for, and `waits`, those of
# them that did not pass in this run. An issue that does not say (a report from before the
# line, a person's), or that names a job ci.yml no longer has, waits for every job: the
# nightly run has them all. Fails when the issue cannot be read.
read_waits() {
  told=$(gh issue view "$1" --repo "$repo" --json body,comments --jq '
    [.body, (.comments[] | select(.author.login == "github-actions") | .body)
     | split("\n")[] | select(startswith("'"$waits_on"'")) | ltrimstr("'"$waits_on"'")] | last // ""') || return 1
  waits=$(jq -rn --argjson needs "$NEEDS" --arg told "$told" '
    ($told | split(" ") | map(select(. != ""))) as $jobs
    | (if $jobs == [] or any($jobs[]; . as $job | $needs | has($job) | not) then $needs | keys_unsorted else $jobs end)
    | map(select($needs[.].result != "success")) | join(" ")')
}

# unproven: the failed jobs that no main check is known to have passed at `verified`. A check
# that skipped a job moves `verified` too, so a break in that job can be older than it. A run
# passes a job when every shard of it does. A lookup that fails knows of none.
unproven() {
  local run runs jobs passed=""
  runs=$(gh api --paginate "repos/$repo/actions/runs?head_sha=$verified&branch=main&per_page=100" --jq '.workflow_runs[].id') || runs=""
  for run in $runs; do
    # Grouped once all are read: --jq sees a page at a time, and a job's shards may be on two.
    if jobs=$(gh api --paginate "repos/$repo/actions/runs/$run/jobs?per_page=100" --jq '.jobs[] | {name, conclusion}'); then
      passed+=" $(jq -rs '[group_by(.name | split(" ")[0])[] | select(all(.[]; .conclusion == "success"))
        | .[0].name | split(" ")[0]] | join(" ")' <<<"$jobs")"
    fi
  done
  jq -rn --argjson needs "$NEEDS" --arg passed "$passed" '
    [$needs | to_entries[] | select(.value.result != "success" and .value.result != "skipped") | .key]
    - ($passed | split(" ")) | join(", ")'
}

open_issues=$(gh issue list --repo "$repo" --label main-check --state open --limit 100 --json number --jq '.[].number')
open_issue=${open_issues%%$'\n'*}
# A missing `verified` is a 404, and its error body comes out on stdout: only the sha of an
# answer that succeeded is a sha. Any other failure must not be taken for none: a pass stops
# there rather than create `verified` over a newer one (unreported, the next main check looks
# again), and a failure is still filed, without the range `verified` would give.
lookup_err=$(mktemp)
trap 'rm -f "$lookup_err"' EXIT
unread=""
if verified=$(gh api "repos/$repo/git/ref/heads/verified" --jq .object.sha 2>"$lookup_err"); then
  :
elif grep -q "HTTP 404" "$lookup_err"; then
  verified=""
else
  cat "$lookup_err" >&2
  verified="" unread=1
  if [ -z "$unfinished" ]; then
    echo "::error title=Main check::could not read the verified branch; nothing reported"
    exit 1
  fi
fi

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
  # Every open one: an issue closed by mistake and opened again stands beside a newer one.
  for issue in $open_issues; do
    if ! read_waits "$issue"; then
      echo "::warning::could not read #$issue; left it open"
    elif [ -z "$waits" ]; then
      gh issue close "$issue" --repo "$repo" --comment "The main check passes at $sha ([run]($run_url)), the jobs that failed here among those it ran; \`verified\` is there now."
    else
      echo "#$issue stays open: $waits did not run"
      # Said once, when it changes: every later check that skips the same jobs adds nothing.
      if [ "$waits" != "$told" ]; then
        gh issue comment "$issue" --repo "$repo" --body "The main check passes at $sha ([run]($run_url)), but it did not run every job this waits for.

$waits_on$waits"
      fi
    fi
  done
  exit 0
fi

while IFS= read -r job; do
  echo "::error title=Main check::$job"
done <<<"$unfinished"
not_passed=""
if [ -n "$verified" ]; then
  not_passed=$(unproven)
fi
# Runs end out of order: when a later commit already passed the jobs that failed here, the
# failure was fixed before it was reported, and an issue now would name a main that is not
# broken. A later commit whose check skipped one of them says nothing of it.
if [ -n "$verified" ] && [ "$verified" != "$sha" ] && [ -z "$not_passed" ] \
  && [ "$(gh api "repos/$repo/compare/$verified...$sha" --jq .status)" = behind ]; then
  echo "::warning::$short is behind verified ($verified), which passed since; no issue filed"
  exit 1
fi
# The jobs by the names the run shows, a shard each, with links; `needs` names only the job.
# An API failure here or below leaves the issue less detailed, never unfiled: unfiled, the
# break goes unreported until a later main check runs and fails again.
needed=$(while IFS= read -r job; do echo "- $job"; done <<<"$unfinished")
if ! failed=$(gh api --paginate "repos/$repo/actions/runs/$RUN_ID/attempts/${RUN_ATTEMPT:-1}/jobs" \
  --jq '.jobs[] | select(.name != "main-check")
        | select(.conclusion == "failure" or .conclusion == "cancelled" or .conclusion == "timed_out")
        | "- [\(.name)](\(.html_url)): \(.conclusion)"'); then
  failed="$needed"$'\n'"Failed jobs unavailable (the jobs API failed); the [run]($run_url) lists them."
elif [ -z "$failed" ]; then
  failed="$needed"
fi
if [ -n "$unread" ]; then
  range="Commit range unavailable (the \`verified\` branch could not be read); any commit up to $short may have broken it."
elif [ -n "$verified" ]; then
  range="Commits since \`verified\` ([compare]($server/$repo/compare/$verified...$sha)):"$'\n'
  if commits=$(gh api "repos/$repo/compare/$verified...$sha" \
    --jq '.commits[] | "- \(.sha[0:10]) \(.commit.message | split("\n")[0])"'); then
    range+=$commits
  else
    range+="Commit details unavailable (the compare API failed); the compare link lists them."
  fi
  if [ -n "$not_passed" ]; then
    range="No main check is known to have passed $not_passed at \`verified\`, so an older commit may have broken it."$'\n\n'"$range"
  fi
else
  range="There is no \`verified\` commit yet, so any commit up to $short may have broken it."
fi
# What an open issue waited for and this run did not pass stays on the line: a failure of
# another job does not take it off. An issue that cannot be read may wait for any of them.
waits=""
if [ -n "$open_issue" ] && ! read_waits "$open_issue"; then
  waits=$(jq -r 'keys_unsorted | join(" ")' <<<"$NEEDS")
fi
waits=$(jq -r --arg before "$waits" '($before | split(" ") | map(select(. != "")))
  + [to_entries[] | select(.value.result != "success" and .value.result != "skipped") | .key]
  | unique | join(" ")' <<<"$NEEDS")
body="The main check fails at $sha ([run]($run_url)).

Failed jobs:
$failed

$waits_on$waits

$range"

gh label create main-check --repo "$repo" --color B60205 \
  --description "The main check fails; the issue says which jobs and commits" 2>/dev/null || true
if [ -n "$open_issue" ]; then
  gh issue comment "$open_issue" --repo "$repo" --body "$body"
else
  gh issue create --repo "$repo" --label main-check --title "Main check fails at $short" --body "$body"
fi
exit 1
