#!/usr/bin/env python3
"""Tests for ci-fail-fast.sh, ci.yml's fail fast, against a stand-in `gh`:
python3 scripts/ci_fail_fast_test.py

The stand-in runs each call's `--jq` through jq, as gh does, so the filters are tested too.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "ci-fail-fast.sh"
REPO = "owner/repo"
HEAD = "a" * 40

# STATE: `jobs` (the jobs API's list), `annotations` (job id -> the annotations API's
# answer), `checks` (the commit's check runs), `read_error` (an HTTP status every read fails
# with), `annotations_error` (one only the annotations read fails with), `create_error` and
# `cancel_error` (one every check run creation, or the cancel, fails with: a fork's read-only
# token is 403 for both). Every call is appended to CALLS, one JSON list per line.
#
# A check run this creates joins `checks`, as one of the current ATTEMPT. GitHub counts it as a
# job of the run whose check suite it lands in, and while a rerun goes on `filter=latest` leaves
# out what an earlier attempt of that run posted (seen on run 51049173653 and four others).
# That `filter=all` still has it then is GitHub's documentation and what it answers once the
# rerun is over; no rerun in progress was asked. A check with no `attempt` is one in another
# run's suite, which `latest` does show.
GH = textwrap.dedent('''\
    #!/usr/bin/env python3
    import json, os, subprocess, sys
    from urllib.parse import parse_qs
    args = sys.argv[1:]
    with open(os.environ["CALLS"], "a") as f:
        f.write(json.dumps(args) + "\\n")
    state = json.load(open(os.environ["STATE"]))

    def answer(data):
        jq = args[args.index("--jq") + 1] if "--jq" in args else None
        text = json.dumps(data)
        if jq:
            text = subprocess.run(["jq", "-r", jq], input=text, text=True,
                                  capture_output=True, check=True).stdout
        sys.stdout.write(text)
        sys.exit(0)

    def refuse(status):
        print(f"gh: Resource not accessible by integration (HTTP {status})", file=sys.stderr)
        sys.exit(1)

    if args[:2] == ["run", "cancel"]:
        if "cancel_error" in state:
            refuse(state["cancel_error"])
        print(f"✓ Request to cancel workflow {args[2]} submitted.")
        sys.exit(0)
    path = args[1].split("?")[0].split("/", 3)[3]
    if path != "check-runs" and "read_error" in state:
        refuse(state["read_error"])
    if path.endswith("/jobs"):
        answer({"jobs": state.get("jobs", [])})
    if path.endswith("/annotations"):
        if "annotations_error" in state:
            refuse(state["annotations_error"])
        answer(state.get("annotations", {}).get(path.split("/")[1], []))
    if path.endswith("/check-runs") and path.startswith("commits/"):
        query = parse_qs(args[1].partition("?")[2])
        found = [c for c in state.get("checks", []) if c["name"] == query["check_name"][0]]
        if query.get("filter", ["latest"])[0] == "latest":
            found = [c for c in found if c.get("attempt") in (None, int(os.environ["ATTEMPT"]))][-1:]
        answer({"check_runs": found[::-1]})
    if path == "check-runs":
        if "create_error" in state:
            refuse(state["create_error"])
        fields = dict(args[i + 1].split("=", 1) for i, a in enumerate(args) if a == "-f")
        state.setdefault("checks", []).append(
            {**fields, "attempt": int(os.environ["ATTEMPT"])})
        json.dump(state, open(os.environ["STATE"], "w"))
        print('{"id": 1}')
        sys.exit(0)
    sys.exit(f"stand-in gh: no answer for {args}")
''')


class FailFast(unittest.TestCase):
    def setUp(self) -> None:
        self.dir = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.dir)
        bin_dir = self.dir / "bin"
        bin_dir.mkdir()
        (bin_dir / "gh").write_text(GH)
        (bin_dir / "gh").chmod(0o755)
        self.summary = self.dir / "summary.md"
        self.env = {
            **os.environ,
            "PATH": f"{bin_dir}:{os.environ['PATH']}",
            "CALLS": str(self.dir / "calls"),
            "STATE": str(self.dir / "state.json"),
            "GH_TOKEN": "x",
            "REPO": REPO,
            "RUN": "7",
            "ATTEMPT": "1",
            "JOB": "test all",
            "HEAD_SHA": HEAD,
            "GITHUB_SERVER_URL": "https://github.com",
            "GITHUB_STEP_SUMMARY": str(self.summary),
        }
        self.given()

    def given(self, **state: object) -> None:
        (self.dir / "state.json").write_text(json.dumps(state))

    def run_script(self, mode: str, **env: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(["bash", str(SCRIPT), mode], env={**self.env, **env},
                              capture_output=True, text=True, check=False)

    def calls(self) -> list[list[str]]:
        path = self.dir / "calls"
        return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []

    def created(self) -> list[dict[str, str]]:
        out = []
        for call in self.calls():
            if call[1] == f"repos/{REPO}/check-runs":
                fields = {}
                for i, a in enumerate(call):
                    if a == "-f":
                        k, _, v = call[i + 1].partition("=")
                        fields[k] = v
                out.append(fields)
        return out

    def attempt(self, number: int, **jobs: str) -> None:
        """One attempt of the run, as ci.yml's jobs drive the script: each job in `jobs` reconciles
        first and stops when it `fails`. A job `cancelled` is stopped by another's cancel before
        its own fail-fast step, and a job left out was not rerun. When the attempt ends, GitHub
        carries every job of the attempt before that this one has none of over to it, as it was,
        and it counts a check run the script posted as one."""
        for job in jobs:
            out = self.run_script("reconcile", ATTEMPT=str(number), JOB=job)
            self.assertEqual(out.returncode, 0, out.stderr)
        for job, ending in jobs.items():
            if ending == "fails":
                out = self.run_script("stop", ATTEMPT=str(number), JOB=job)
                self.assertEqual(out.returncode, 0, out.stderr)
        state = json.loads((self.dir / "state.json").read_text())
        checks = state.setdefault("checks", [])
        have = {c["name"] for c in checks if c.get("attempt") == number}
        before = {c["name"]: c for c in checks if c.get("attempt") == number - 1}
        checks += [{**c, "attempt": number} for name, c in before.items() if name not in have]
        self.given(**state)

    def shown(self) -> dict[str, str]:
        """What the pull request shows: the newest check run of each name."""
        checks = json.loads((self.dir / "state.json").read_text()).get("checks", [])
        return {c["name"]: c["conclusion"] for c in checks}

    def test_a_job_that_passes_when_rerun_shows_no_failure(self) -> None:
        self.attempt(1, features="fails")
        self.assertEqual(self.shown(), {"failed: features": "failure"})
        self.attempt(2, features="passes")
        self.assertEqual(self.shown(), {"failed: features": "neutral"})

    def test_a_job_that_passed_when_rerun_stays_clear_on_every_later_attempt(self) -> None:
        # Attempt 3 reruns the whole run, attempt 4 another job alone.
        self.attempt(1, features="fails", clippy="cancelled")
        self.attempt(2, features="passes", clippy="passes")
        self.attempt(3, features="passes", clippy="passes")
        self.attempt(4, clippy="passes")
        self.assertEqual(self.shown(), {"failed: features": "neutral"})

    def test_a_job_that_passes_on_its_third_attempt_shows_no_failure(self) -> None:
        self.attempt(1, features="fails")
        self.attempt(2, features="fails")
        self.attempt(3, features="passes")
        self.assertEqual(self.shown(), {"failed: features": "neutral"})

    def test_a_job_that_fails_again_when_rerun_shows_its_newest_failure(self) -> None:
        self.attempt(1, features="fails")
        self.attempt(2, features="fails")
        self.assertEqual(self.shown(), {"failed: features": "failure"})
        [first, superseded, second] = self.created()
        self.assertEqual([c["conclusion"] for c in (first, superseded, second)], ["failure", "neutral", "failure"])

    def test_a_job_that_passed_when_rerun_and_then_fails_shows_the_failure(self) -> None:
        self.attempt(1, features="fails")
        self.attempt(2, features="passes")
        self.attempt(3, features="fails")
        self.assertEqual(self.shown(), {"failed: features": "failure"})

    def test_a_failed_job_that_is_not_rerun_keeps_its_failure(self) -> None:
        # Two jobs failed at about the same time, and one alone is rerun.
        self.attempt(1, clippy="fails", features="fails")
        self.attempt(2, clippy="passes")
        self.assertEqual(self.shown(), {"failed: clippy": "neutral", "failed: features": "failure"})
        self.attempt(3, features="passes")
        self.assertEqual(self.shown(), {"failed: clippy": "neutral", "failed: features": "neutral"})

    def test_a_fail_fast_cancel_leaves_only_the_real_failure(self) -> None:
        # features was stopped by clippy's cancel, so nothing says it failed; when clippy passes
        # and features then fails, only that shows.
        self.attempt(1, clippy="fails", features="cancelled")
        self.assertTrue(self.cancelled())
        self.assertEqual(self.shown(), {"failed: clippy": "failure"})
        self.attempt(2, clippy="passes", features="fails")
        self.assertEqual(self.shown(), {"failed: clippy": "neutral", "failed: features": "failure"})

    def test_a_failure_is_kept_as_a_check_run_before_the_cancel(self) -> None:
        self.given(
            jobs=[
                {"name": "clippy", "id": 1, "html_url": "https://job/1", "steps": []},
                {"name": "test all", "id": 2, "html_url": "https://job/2", "steps": [
                    {"name": "Run cargo nextest", "conclusion": "failure"},
                    {"name": "Run df -h /", "conclusion": "success"},
                ]},
            ],
            annotations={"2": [
                {"annotation_level": "failure", "message": "test it::a ... FAILED\nmore"},
                {"annotation_level": "warning", "message": "slow"},
                {"annotation_level": "failure", "message": "Process completed with exit code 101."},
            ]},
        )
        out = self.run_script("stop")
        self.assertEqual(out.returncode, 0, out.stderr)
        [check] = self.created()
        self.assertEqual(check["name"], "failed: test all")
        self.assertEqual(check["head_sha"], HEAD)
        self.assertEqual(check["conclusion"], "failure")
        self.assertEqual(check["details_url"], "https://job/2")
        self.assertEqual(check["output[title]"], "test all failed at: Run cargo nextest")
        self.assertIn("test it::a ... FAILED\nProcess completed with exit code 101.", check["output[summary]"])
        self.assertNotIn("slow", check["output[summary]"])
        self.assertIn("::error title=Fail fast::test all failed at: Run cargo nextest", out.stdout)
        self.assertIn("### test all failed at: Run cargo nextest", self.summary.read_text())
        self.assertIn("Fail fast: GitHub took the cancel, so this job and the run's others end cancelled", self.summary.read_text())
        self.assertNotIn("::warning", out.stdout)
        # The record comes first: the cancel ends this job too.
        self.assertEqual(self.calls()[-1], ["run", "cancel", "7", "-R", REPO])

    def cancelled(self) -> bool:
        return ["run", "cancel", "7", "-R", REPO] in self.calls()

    def test_the_run_is_cancelled_when_nothing_can_be_read(self) -> None:
        # The record still names the job and points at the run, and a warning says why it
        # names no step: a failed read is not an empty one.
        self.given(read_error=502)
        out = self.run_script("stop")
        self.assertEqual(out.returncode, 0, out.stderr)
        [check] = self.created()
        self.assertEqual(check["output[title]"], "test all failed")
        self.assertEqual(check["details_url"], "https://github.com/owner/repo/actions/runs/7")
        self.assertEqual(self.calls()[-1], ["run", "cancel", "7", "-R", REPO])
        self.assertIn("::warning title=Fail fast::could not read this attempt's jobs, so the 'failed: test all' check "
                      "names no failed step or error and links the run, not the job: "
                      "gh: Resource not accessible by integration (HTTP 502)", out.stdout)
        self.assertNotIn("read-only token", out.stdout)

    def test_a_job_with_no_failed_step_read_gives_no_warning(self) -> None:
        # An empty answer is an answer: nothing to warn about.
        self.given(jobs=[{"name": "test all", "id": 2, "html_url": "https://job/2", "steps": []}])
        out = self.run_script("stop")
        self.assertEqual(out.returncode, 0, out.stderr)
        [check] = self.created()
        self.assertEqual(check["output[title]"], "test all failed")
        self.assertNotIn("::warning", out.stdout)

    def test_a_failed_annotations_read_warns_and_keeps_the_failed_steps(self) -> None:
        self.given(
            jobs=[{"name": "test all", "id": 2, "html_url": "https://job/2", "steps": [
                {"name": "Run cargo nextest", "conclusion": "failure"},
            ]}],
            annotations_error=502,
        )
        out = self.run_script("stop")
        self.assertEqual(out.returncode, 0, out.stderr)
        [check] = self.created()
        self.assertEqual(check["output[title]"], "test all failed at: Run cargo nextest")
        self.assertEqual(check["details_url"], "https://job/2")
        self.assertNotIn("```", check["output[summary]"])
        self.assertIn("::warning title=Fail fast::could not read the job's annotations, so the 'failed: test all' "
                      "check quotes no error lines: gh: Resource not accessible by integration (HTTP 502)", out.stdout)
        self.assertTrue(self.cancelled())

    def test_a_fork_with_a_read_only_token_neither_records_nor_cancels(self) -> None:
        # Both writes are refused. The failed job keeps its failure, the step does not fail on
        # top of it, and the annotation says why the other jobs go on.
        self.given(create_error=403, cancel_error=403)
        out = self.run_script("stop")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertFalse(self.cancelled(), "a cancel without the record would leave nothing reading failure")
        self.assertIn(
            "::warning title=Fail fast::could not write the 'failed: test all' check run, so the run is not cancelled",
            out.stdout)
        self.assertIn("(HTTP 403) (a fork's pull request gets a read-only token)", out.stdout)
        self.assertIn("::error title=Fail fast::test all failed; the run is not cancelled, so this job keeps its failure",
                      out.stdout)
        self.assertNotIn("reads cancelled", out.stdout)
        self.assertIn("Fail fast: the run is not cancelled", self.summary.read_text())
        self.assertNotIn("is cancelled", self.summary.read_text())

    def test_a_check_run_refused_for_another_reason_also_keeps_the_run_going(self) -> None:
        self.given(create_error=500)
        out = self.run_script("stop")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertFalse(self.cancelled())
        self.assertIn("(HTTP 500)", out.stdout)
        self.assertNotIn("read-only token", out.stdout)

    def test_a_refused_cancel_after_the_record_says_the_run_goes_on(self) -> None:
        self.given(cancel_error=403)
        out = self.run_script("stop")
        self.assertEqual(out.returncode, 0, out.stderr)
        [check] = self.created()
        self.assertEqual(check["conclusion"], "failure")
        self.assertTrue(self.cancelled())
        self.assertIn("::warning title=Fail fast::could not cancel the run, so its other jobs run to their end:", out.stdout)
        self.assertIn("::error title=Fail fast::test all failed; the run could not be cancelled", out.stdout)
        self.assertIn("Fail fast: the run could not be cancelled", self.summary.read_text())
        # The check run is posted before the cancel is tried and outlives it, so its body
        # can only say what a cancel would do, never that one happened.
        body = check["output[summary]"]
        self.assertNotIn("Fail fast cancels the run", body)
        self.assertNotIn("reports cancelled", body.replace("if it does, every job in it, this one too, reports cancelled", ""))
        self.assertIn("if it does, every job in it, this one too, reports cancelled", body)
        self.assertIn("The job's log says whether the cancel went through", body)

    def test_a_rerun_whose_supersede_is_refused_promises_no_way_out(self) -> None:
        # Neither this attempt passing nor anything else clears a failure check run on the
        # head: only a later supersede or a new head does.
        self.given(checks=[{"name": "failed: test all", "conclusion": "failure"}], create_error=500)
        out = self.run_script("reconcile", ATTEMPT="2")
        self.assertNotIn("until this attempt passes", out.stdout)
        self.assertIn("stays red on this head until a later run supersedes it or a new head replaces it", out.stdout)

    def test_a_first_attempt_with_no_failure_on_its_head_only_looks(self) -> None:
        # A new head has nothing to supersede: one read, no write.
        self.given(checks=[])
        out = self.run_script("reconcile")
        self.assertEqual(out.returncode, 0, out.stderr)
        [lookup] = self.calls()
        self.assertIn(f"repos/{REPO}/commits/{HEAD}/check-runs?check_name=failed%3A%20test%20all", lookup[1])
        self.assertEqual(self.created(), [])
        self.assertNotIn("::warning", out.stdout)

    def test_a_first_attempt_supersedes_a_failure_an_earlier_run_left_on_its_head(self) -> None:
        # A pull request closed and reopened with no new commit (or a new run of the same
        # head) starts at attempt 1 on a head an earlier run recorded a failure on; passing
        # must not leave that failure red.
        self.given(checks=[{"name": "failed: test all", "conclusion": "failure"}])
        out = self.run_script("reconcile", RUN="8")
        self.assertEqual(out.returncode, 0, out.stderr)
        [check] = self.created()
        self.assertEqual(check["name"], "failed: test all")
        self.assertEqual(check["head_sha"], HEAD)
        self.assertEqual(check["conclusion"], "neutral")
        self.assertIn("https://github.com/owner/repo/actions/runs/8/attempts/1", check["output[summary]"])
        self.assertNotIn("::warning", out.stdout)

    def test_a_failed_lookup_warns_with_githubs_answer_and_writes_nothing(self) -> None:
        # A 502 is not "no failure here": the step says the lookup failed and what GitHub
        # answered, and still never fails the job.
        self.given(checks=[{"name": "failed: test all", "conclusion": "failure"}], read_error=502)
        out = self.run_script("reconcile", ATTEMPT="2")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(self.created(), [])
        self.assertIn("::warning title=Fail fast::could not look for a 'failed: test all' an earlier run left on "
                      "this head, so one there stays red until a later run supersedes it or a new head replaces it: "
                      "gh: Resource not accessible by integration (HTTP 502)", out.stdout)

    def test_a_lookup_refused_to_a_fork_says_why(self) -> None:
        self.given(read_error=403)
        out = self.run_script("reconcile")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertIn("could not look for a 'failed: test all'", out.stdout)
        self.assertIn("(HTTP 403) (a fork's pull request gets a read-only token)", out.stdout)

    def test_a_rerun_supersedes_the_failure_an_earlier_attempt_left(self) -> None:
        self.given(checks=[{"name": "failed: test all", "conclusion": "failure"}])
        out = self.run_script("reconcile", ATTEMPT="2")
        self.assertEqual(out.returncode, 0, out.stderr)
        [check] = self.created()
        self.assertEqual(check["name"], "failed: test all")
        self.assertEqual(check["conclusion"], "neutral")
        lookup = self.calls()[0][1]
        self.assertIn("check_name=failed%3A%20test%20all", lookup)

    def test_a_rerun_whose_supersede_is_refused_warns_and_goes_on(self) -> None:
        self.given(checks=[{"name": "failed: test all", "conclusion": "failure"}], create_error=403)
        out = self.run_script("reconcile", ATTEMPT="2")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertIn("::warning title=Fail fast::could not supersede the earlier 'failed: test all'", out.stdout)
        self.assertIn("(a fork's pull request gets a read-only token)", out.stdout)

    def test_a_rerun_with_no_failure_left_writes_nothing(self) -> None:
        self.given(checks=[{"name": "failed: test all", "conclusion": "neutral"}])
        out = self.run_script("reconcile", ATTEMPT="3")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(self.created(), [])


if __name__ == "__main__":
    if not shutil.which("jq"):
        sys.exit("jq is needed: the stand-in gh runs each --jq through it")
    unittest.main()
