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
# Every call can be refused. A fork's pull request gets a read-only token whatever the
# workflow's `permissions:` say, so there neither the check run nor the cancel happens: the
# run goes on to its end and the failed job keeps its own conclusion, failure. Without the
# check run the cancel is skipped too, since it would end the failed job `cancelled` with
# nothing left that reads failure. A refused write, and a refused read, is a warning naming
# GitHub's answer, never a failure of this step: the job has already failed, and an extra error
# would only hide why. A read that fails is never taken for an empty answer: that would drop
# what it was for without a word.
#
# Usage:
#   ci-fail-fast.sh stop        after a failed step: record the failure, then cancel the run
#   ci-fail-fast.sh reconcile   first step of every run: a `failed: <job>` an earlier run left on
#                               the head is superseded, so this run is not red from the start.
#                               Not only a rerun lands on a head that has one: a pull request
#                               closed and reopened, a dispatch, a new run of the same commit
#                               all start at attempt 1 there.
#
# A rerun needs that write even when no failure shows. GitHub counts a check run posted here as a
# job of the run, so a rerun hides the earlier attempt's `failed: <job>` while it goes on, and
# when it ends copies over, red again, each job of the attempt before that it had none of itself:
# a job that had passed on its rerun got its old failure back a second later (run 51049173653,
# #1608). An attempt with a check run of that name of its own gets no copy. A job that is not
# rerun runs no reconcile, so its failure is copied over and stays, as it should.
# Environment: GH_TOKEN, REPO, RUN, ATTEMPT, JOB (the job's display name, as the jobs API
#   gives it), HEAD_SHA; GITHUB_SERVER_URL and GITHUB_STEP_SUMMARY when set.
set -euo pipefail

mode=${1:?usage: ci-fail-fast.sh stop|reconcile}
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

# gh writes GitHub's answer to a failed call here; a read's answer goes to stdout, so the two
# stay apart.
gh_err=$(mktemp)
trap 'rm -f "$gh_err"' EXIT

case "$mode" in
reconcile)
  # One read on every run, a write only when an earlier run or attempt left a failure here. The
  # newest check run of a name is the one a pull request shows and a ruleset reads, so a neutral
  # one over it clears the red. `filter=all`, since `latest` leaves out what an earlier attempt
  # of this run posted (above), and any failure counts, not only the newest check run: each
  # attempt then has one of its own, and GitHub has nothing to copy over.
  if ! found=$(gh api "repos/$repo/commits/$head/check-runs?check_name=$(jq -rn --arg c "$check" '$c|@uri')&filter=all&per_page=100" \
    --jq '[.check_runs[] | select(.conclusion == "failure")] | length' 2>"$gh_err"); then
    echo "::warning title=Fail fast::could not look for a '$check' an earlier run left on this head, so one there stays red until a later run supersedes it or a new head replaces it: $(refusal "$(<"$gh_err")")"
    exit 0
  fi
  if [ "${found:-0}" -gt 0 ]; then
    if ! err=$(gh api "repos/$repo/check-runs" -X POST \
      -f name="$check" -f head_sha="$head" -f status=completed -f conclusion=neutral \
      -f "output[title]=Checked again in run $run, attempt $attempt" \
      -f "output[summary]=The failure an earlier run recorded here is being checked again in $server/$repo/actions/runs/$run/attempts/$attempt." \
      2>&1 >/dev/null); then
      echo "::warning title=Fail fast::could not supersede the earlier '$check', so it stays red on this head until a later run supersedes it or a new head replaces it: $(refusal "$err")"
    fi
  fi
  exit 0
  ;;
stop) ;;
*)
  echo "usage: ci-fail-fast.sh stop|reconcile" >&2
  exit 2
  ;;
esac

# The failed steps and the job's page from the jobs API; its error annotations (a job's id is
# its check run's) for the first error lines. Each read is best effort: a failed read holds up
# neither the record nor the cancel, and says what the record goes without.
run_url="$server/$repo/actions/runs/$run"
job_url=$run_url steps="" errors="" job_json=""
if ! job_json=$(gh api "repos/$repo/actions/runs/$run/attempts/$attempt/jobs?per_page=100" \
  --jq "[.jobs[] | select(.name == $(jq -n --arg j "$job" '$j'))][0] // empty" 2>"$gh_err"); then
  job_json=""
  echo "::warning title=Fail fast::could not read this attempt's jobs, so the '$check' check names no failed step or error and links the run, not the job: $(refusal "$(<"$gh_err")")"
fi
if [ -n "$job_json" ]; then
  job_url=$(jq -r --arg u "$run_url" '.html_url // $u' <<<"$job_json")
  steps=$(jq -r '[.steps[]? | select(.conclusion == "failure") | .name] | join(", ")' <<<"$job_json")
  job_id=$(jq -r '.id // empty' <<<"$job_json")
  if [ -n "$job_id" ]; then
    if ! errors=$(gh api "repos/$repo/check-runs/$job_id/annotations?per_page=50" \
      --jq '[.[] | select(.annotation_level == "failure") | .message | split("\n")[0]] | .[:10] | .[]' 2>"$gh_err"); then
      errors=""
      echo "::warning title=Fail fast::could not read the job's annotations, so the '$check' check quotes no error lines: $(refusal "$(<"$gh_err")")"
    fi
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
