#!/usr/bin/env bash
# The quick tier's fail fast (ci.yml's header). GitHub cancels runs, not jobs (the REST API
# has `runs/{id}/cancel` and `force-cancel`, nothing per job), and a run cancelled while the
# failed job is still in its last step ends that job `cancelled` with all the others: a red
# pull request then showed no failure at all (#1337). So before the cancel this writes a
# check run of its own, `failed: <job>`, completed with conclusion failure on the head the
# pull request (or the merge group) is checked at. It belongs to no workflow job, so the
# cancel cannot touch it, and it names the failed steps and their first errors. The same
# lines go to the job's step summary and an `::error::` annotation.
#
# Every write can be refused. A fork's pull request gets a read-only token whatever the
# workflow's `permissions:` say, so there neither the check run nor the cancel happens: the
# run goes on to its end and the failed job keeps its own conclusion, failure. Without the
# check run the cancel is skipped too, since it would end the failed job `cancelled` with
# nothing left that reads failure. A refused write is a warning naming GitHub's answer, never
# a failure of this step: the job has already failed, and an extra error would only hide why.
#
# Usage:
#   ci-fail-fast.sh stop    after a failed step: record the failure, then cancel the run
#   ci-fail-fast.sh retry   first step of a rerun: a `failed: <job>` left on the head by an
#                           earlier attempt is superseded, so the retry is not red from the start
# Environment: GH_TOKEN, REPO, RUN, ATTEMPT, JOB (the job's display name, as the jobs API
#   gives it), HEAD_SHA; GITHUB_SERVER_URL and GITHUB_STEP_SUMMARY when set.
set -euo pipefail

mode=${1:?usage: ci-fail-fast.sh stop|retry}
repo=${REPO:?} run=${RUN:?} attempt=${ATTEMPT:-1} job=${JOB:?} head=${HEAD_SHA:?}
server=${GITHUB_SERVER_URL:-https://github.com}
check="failed: $job"

# GitHub's answer to a refused write, on one line, and what a 403 means here.
refusal() {
  local first=${1%%$'\n'*}
  first=${first:-no answer}
  case "$1" in
  *"HTTP 403"*) printf "%s (a fork's pull request gets a read-only token)" "$first" ;;
  *) printf '%s' "$first" ;;
  esac
}

case "$mode" in
retry)
  # Only a later attempt can find one; the newest check run of a name is the one a pull
  # request shows and a ruleset reads, so a neutral one over it clears the red.
  [ "$attempt" -gt 1 ] || exit 0
  found=$(gh api "repos/$repo/commits/$head/check-runs?check_name=$(jq -rn --arg c "$check" '$c|@uri')&filter=latest" \
    --jq '[.check_runs[] | select(.conclusion == "failure")] | length' 2>/dev/null) || found=0
  if [ "${found:-0}" -gt 0 ]; then
    if ! err=$(gh api "repos/$repo/check-runs" -X POST \
      -f name="$check" -f head_sha="$head" -f status=completed -f conclusion=neutral \
      -f "output[title]=Rerun in attempt $attempt" \
      -f "output[summary]=The failure an earlier attempt recorded here is being retried in $server/$repo/actions/runs/$run/attempts/$attempt." \
      2>&1 >/dev/null); then
      echo "::warning title=Fail fast::could not supersede the earlier '$check', so it stays red on this head until a later attempt supersedes it or a new head replaces it: $(refusal "$err")"
    fi
  fi
  exit 0
  ;;
stop) ;;
*)
  echo "usage: ci-fail-fast.sh stop|retry" >&2
  exit 2
  ;;
esac

# The failed steps and the job's page from the jobs API; its error annotations (a job's id is
# its check run's) for the first error lines. Each read is best effort: a failed read holds up neither the record nor the cancel.
run_url="$server/$repo/actions/runs/$run"
job_json=$(gh api "repos/$repo/actions/runs/$run/attempts/$attempt/jobs?per_page=100" \
  --jq "[.jobs[] | select(.name == $(jq -n --arg j "$job" '$j'))][0] // empty" 2>/dev/null) || job_json=""
job_url=$run_url steps="" errors=""
if [ -n "$job_json" ]; then
  job_url=$(jq -r --arg u "$run_url" '.html_url // $u' <<<"$job_json")
  steps=$(jq -r '[.steps[]? | select(.conclusion == "failure") | .name] | join(", ")' <<<"$job_json")
  job_id=$(jq -r '.id // empty' <<<"$job_json")
  if [ -n "$job_id" ]; then
    errors=$(gh api "repos/$repo/check-runs/$job_id/annotations?per_page=50" \
      --jq '[.[] | select(.annotation_level == "failure") | .message | split("\n")[0]] | .[:10] | .[]' 2>/dev/null) || errors=""
  fi
fi

title="$job failed${steps:+ at: $steps}"
# Posted before the cancel is tried and kept after it, so it says what a cancel would do and
# leaves whether one happened to the job's log; the step summary and `::error` below know.
summary="### $title"$'\n\n'"This check keeps the failure. Fail fast then asks GitHub to cancel the run; if it does, every job in it, this one too, reports cancelled. The job's log says whether the cancel went through: $job_url"
if [ -n "$errors" ]; then
  summary+=$'\n\n```\n'"$errors"$'\n```'
fi

# The record first: the cancel ends this job too, and only the record then reads failure.
if err=$(gh api "repos/$repo/check-runs" -X POST \
  -f name="$check" -f head_sha="$head" -f status=completed -f conclusion=failure \
  -f details_url="$job_url" -f "output[title]=$title" -f "output[summary]=$summary" \
  2>&1 >/dev/null); then
  if err=$(gh run cancel "$run" -R "$repo" 2>&1 >/dev/null); then
    outcome="GitHub took the cancel, so this job and the run's others end cancelled; the '$check' check keeps the failure."
  else
    echo "::warning title=Fail fast::could not cancel the run, so its other jobs run to their end: $(refusal "$err")"
    outcome="the run could not be cancelled, so this job keeps its failure and the other jobs run on."
  fi
else
  echo "::warning title=Fail fast::could not write the '$check' check run, so the run is not cancelled (that would leave nothing reading failure) and its other jobs run to their end: $(refusal "$err")"
  outcome="the run is not cancelled, so this job keeps its failure and the other jobs run on."
fi

echo "::error title=Fail fast::$title; $outcome Log: $job_url"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
  printf '### %s\n\nFail fast: %s Log: %s\n' "$title" "$outcome" "$job_url" >>"$GITHUB_STEP_SUMMARY"
  if [ -n "$errors" ]; then
    printf '\n%s\n%s\n%s\n' '```' "$errors" '```' >>"$GITHUB_STEP_SUMMARY"
  fi
fi
