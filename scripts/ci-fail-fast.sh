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

case "$mode" in
retry)
  # Only a later attempt can find one; the newest check run of a name is the one a pull
  # request shows and a ruleset reads, so a neutral one over it clears the red.
  [ "$attempt" -gt 1 ] || exit 0
  found=$(gh api "repos/$repo/commits/$head/check-runs?check_name=$(jq -rn --arg c "$check" '$c|@uri')&filter=latest" \
    --jq '[.check_runs[] | select(.conclusion == "failure")] | length' 2>/dev/null) || found=0
  if [ "${found:-0}" -gt 0 ]; then
    gh api "repos/$repo/check-runs" -X POST \
      -f name="$check" -f head_sha="$head" -f status=completed -f conclusion=neutral \
      -f "output[title]=Rerun in attempt $attempt" \
      -f "output[summary]=The failure an earlier attempt recorded here is being retried in $server/$repo/actions/runs/$run/attempts/$attempt." \
      >/dev/null || echo "::warning title=Fail fast::could not supersede the earlier '$check'"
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
# its check run's) for the first error lines. Each read is best effort: the cancel must come.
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
summary="### $title"$'\n\n'"The run was cancelled after this failure (fail fast), so every job in it, this one too, reports cancelled. This check keeps the failure. Log: $job_url"
if [ -n "$errors" ]; then
  summary+=$'\n\n```\n'"$errors"$'\n```'
fi

echo "::error title=Fail fast::$title; the run is cancelled, so this job also reads cancelled. Log: $job_url"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
  printf '%s\n' "$summary" >>"$GITHUB_STEP_SUMMARY"
fi
# A fork's pull request gets a read-only token: no check run then, but the run still stops.
gh api "repos/$repo/check-runs" -X POST \
  -f name="$check" -f head_sha="$head" -f status=completed -f conclusion=failure \
  -f details_url="$job_url" -f "output[title]=$title" -f "output[summary]=$summary" \
  >/dev/null || echo "::warning title=Fail fast::could not write the '$check' check run"

gh run cancel "$run" -R "$repo"
