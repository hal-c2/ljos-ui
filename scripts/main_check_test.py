#!/usr/bin/env python3
"""Tests for main-check-base.sh and main-check.sh, ci.yml's main check, against a stand-in
`gh` that answers from a made-up repository: python3 scripts/main_check_test.py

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

HERE = Path(__file__).resolve().parent
BASE = HERE / "main-check-base.sh"
REPORT = HERE / "main-check.sh"
REPO = "owner/repo"

# The stand-in gh. STATE is a JSON file: `refs` (name -> sha), `runs` (gh run list's
# answer), `issues` (gh issue list's, and gh issue view's by number), `compare` ("a...b" -> the
# compare API's answer), `jobs` (the jobs API's), `runs_at` (sha -> run id -> the jobs of a run
# on it), `page` (how many runs or jobs an answer holds, 100 unless given), and `ref_error`,
# `issues_error`, `view_error` and `jobs_error` (an HTTP status every ref read, issue list,
# issue view or jobs read fails with). A failure answers as gh does: the error body on stdout, `gh: ... (HTTP n)` on stderr. Every
# call is appended to CALLS, one JSON list per line.
GH = textwrap.dedent('''\
    #!/usr/bin/env python3
    import json, os, subprocess, sys
    args = sys.argv[1:]
    with open(os.environ["CALLS"], "a") as f:
        f.write(json.dumps(args) + "\\n")
    state = json.load(open(os.environ["STATE"]))
    repo = "repos/" + os.environ["GITHUB_REPOSITORY"] + "/"

    def fail(status, message):
        print(json.dumps({"message": message, "documentation_url": "https://docs.github.com/rest", "status": str(status)}))
        print(f"gh: {message} (HTTP {status})", file=sys.stderr)
        sys.exit(1)

    def value(name):
        return args[args.index(name) + 1] if name in args else None

    def answer(data):
        jq = value("--jq")
        text = json.dumps(data)
        if jq:
            text = subprocess.run(["jq", "-r", jq], input=text, text=True,
                                  capture_output=True, check=True).stdout
            sys.stdout.write(text)
        else:
            print(text)
        sys.exit(0)

    def answer_list(name, items, path):
        # A page at a time, each through --jq on its own, and only the first without --paginate.
        size = state.get("page", 100)
        pages = [items[n:n + size] for n in range(0, len(items), size)] or [[]]
        for page in pages if "--paginate" in args else pages[:1]:
            text = json.dumps({name: page})
            subprocess.run(["jq", "-r", value("--jq")], input=text, text=True, check=True)
        sys.exit(0)

    if args[:2] == ["run", "list"]:
        answer(state.get("runs", []))
    if args[:2] == ["issue", "list"]:
        if "issues_error" in state:
            fail(state["issues_error"], "Server Error")
        answer(state.get("issues", []))
    if args[:2] == ["issue", "view"]:
        if "view_error" in state:
            fail(state["view_error"], "Server Error")
        answer(next({"body": "", "comments": [], **i} for i in state["issues"] if i["number"] == int(args[2])))
    if args[0] == "api":
        path = next(a for a in args[1:] if a.startswith(repo))[len(repo):]
        if "-X" in args or path == "git/refs":
            sys.exit(0)
        if path.startswith("git/ref/heads/"):
            if "ref_error" in state:
                fail(state["ref_error"], "Server Error")
            sha = state.get("refs", {}).get(path[len("git/ref/heads/"):])
            if sha is None:
                fail(404, "Not Found")
            answer({"object": {"sha": sha}})
        if path.startswith("compare/"):
            found = state.get("compare", {}).get(path[len("compare/"):])
            if found is None:
                fail(502, "Server Error")
            answer(found)
        if path.startswith("actions/runs?"):
            query = dict(q.split("=") for q in path.split("?")[1].split("&"))
            answer_list("workflow_runs", [{"id": int(n)} for n in state.get("runs_at", {}).get(query["head_sha"], {})], path)
        if path.startswith("actions/runs/"):
            if "jobs_error" in state:
                fail(state["jobs_error"], "Server Error")
            for runs in state.get("runs_at", {}).values():
                for n, jobs in runs.items():
                    if path.startswith(f"actions/runs/{n}/"):
                        answer_list("jobs", jobs, path)
            answer_list("jobs", state.get("jobs", []), path)
    sys.exit(0)
''')


def git(cwd, *args):
    return subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True, text=True).stdout.strip()


class Stand(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.dir)
        bin_dir = self.dir / "bin"
        bin_dir.mkdir()
        (bin_dir / "gh").write_text(GH)
        (bin_dir / "gh").chmod(0o755)
        self.calls = self.dir / "calls"
        self.calls.touch()
        self.state = self.dir / "state.json"
        self.env = {
            **os.environ,
            "PATH": f"{bin_dir}{os.pathsep}{os.environ['PATH']}",
            "CALLS": str(self.calls),
            "STATE": str(self.state),
            "GITHUB_REPOSITORY": REPO,
            "GITHUB_SERVER_URL": "https://github.example",
            "GH_TOKEN": "unused",
        }

    def given(self, **state):
        self.state.write_text(json.dumps(state))

    def made(self):
        """The calls that changed something: refs written, issues and labels touched."""
        calls = [json.loads(line) for line in self.calls.read_text().splitlines()]
        return [c for c in calls if ("-X" in c or "git/refs" in " ".join(c) or c[0] in ("issue", "label"))
                and c[:2] not in (["issue", "list"], ["issue", "view"])]


class Base(Stand):
    def setUp(self):
        super().setUp()
        self.repo = self.dir / "checkout"
        self.repo.mkdir()
        git(self.repo, "init", "-q", "-b", "main")
        for n in range(3):
            git(self.repo, "-c", "user.name=t", "-c", "user.email=t@example.com",
                "commit", "-q", "--allow-empty", "-m", f"c{n}")
        self.shas = git(self.repo, "rev-list", "--reverse", "HEAD").split()

    def run_base(self):
        return subprocess.run([str(BASE)], cwd=self.repo, env=self.env, check=True,
                              capture_output=True, text=True)

    def base(self):
        out = self.run_base().stdout
        # ci.yml tees stdout into $GITHUB_OUTPUT, which takes key=value lines and fails the
        # step on any other: every answer is held to it.
        for line in out.splitlines():
            self.assertRegex(line, r"^[a-z]+=[^\n]*$", f"not a key=value line for $GITHUB_OUTPUT: {line!r}")
        return dict(line.split("=", 1) for line in out.splitlines())

    def test_without_verified_everything_runs(self):
        self.given()
        self.assertEqual(self.base(), {"mode": "all"})

    def test_what_changed_since_verified_runs(self):
        self.given(refs={"verified": self.shas[0]})
        self.assertEqual(self.base(), {"mode": "check", "base": self.shas[0]})

    def test_nothing_runs_when_head_is_verified(self):
        self.given(refs={"verified": self.shas[2]})
        self.assertEqual(self.base(), {"mode": "skip"})

    def test_nothing_runs_when_a_main_check_already_reported_head(self):
        # It failed (or it would be verified): the open issue names it, in a comment here, and the
        # next commit gets a look.
        head = self.shas[2]
        self.given(refs={"verified": self.shas[0]},
                   issues=[{"body": f"The main check fails at {self.shas[1]}", "comments": [{"body": f"The main check fails at {head}"}]}])
        self.assertEqual(self.base(), {"mode": "skip"})

    def test_a_main_check_that_never_reported_head_runs_again(self):
        # A run that was cancelled or whose report failed left no mention of HEAD: it is retried.
        self.given(refs={"verified": self.shas[0]},
                   issues=[{"body": f"The main check fails at {self.shas[1]}", "comments": []}])
        self.assertEqual(self.base(), {"mode": "check", "base": self.shas[0]})

    def test_every_open_issue_is_asked_whether_head_was_reported(self):
        # An issue closed by mistake and opened again stands beside a newer one.
        self.given(refs={"verified": self.shas[0]},
                   issues=[{"body": f"The main check fails at {self.shas[1]}", "comments": []},
                           {"body": f"The main check fails at {self.shas[2]}", "comments": []}])
        self.assertEqual(self.base(), {"mode": "skip"})

    def test_a_comment_that_only_names_head_is_no_report_of_it(self):
        # A person says which commit has the fix; that commit is the one to check.
        self.given(refs={"verified": self.shas[0]},
                   issues=[{"body": f"The main check fails at {self.shas[1]}",
                            "comments": [{"body": f"Fixed by {self.shas[2]}."}]}])
        self.assertEqual(self.base(), {"mode": "check", "base": self.shas[0]})

    def test_an_issue_list_that_fails_checks_head(self):
        self.given(refs={"verified": self.shas[0]}, issues_error=502)
        out = self.run_base()
        self.assertEqual(out.stdout, f"mode=check\nbase={self.shas[0]}\n")
        self.assertIn("::warning::", out.stderr)

    def test_a_verified_main_does_not_hold_runs_everything(self):
        self.given(refs={"verified": "f" * 40})
        self.assertEqual(self.base(), {"mode": "all"})

    def test_a_verified_main_does_not_hold_warns_on_stderr_only(self):
        # The path that recovers must not fail its step: the warning is a workflow command the
        # runner reads from stderr too, and stdout is exactly the one output line.
        self.given(refs={"verified": "f" * 40})
        out = self.run_base()
        self.assertEqual(out.stdout, "mode=all\n")
        self.assertIn("::warning::verified (" + "f" * 40 + ") is not behind", out.stderr)


SHA = "a" * 40
OLD = "b" * 40
PASSED = {"changes": {"result": "success"}, "test": {"result": "success"}, "phone": {"result": "skipped"}}
FAILED = {"changes": {"result": "success"}, "test": {"result": "failure"}, "phone": {"result": "skipped"}}
# The nightly run's jobs that need Qt, skipped by the main check of what changed.
NO_QT = {**PASSED, "qt-types": {"result": "skipped"}}
QT_FAILED = {**PASSED, "qt-types": {"result": "failure"}}
QT_PASSED = {**PASSED, "qt-types": {"result": "success"}}
# A run that looked at nothing: every job skipped but the one that says so.
NOTHING = {job: {"result": "success" if job == "changes" else "skipped"} for job in NO_QT}
WAITS = "Closes once these jobs have run again and passed: "


def waiting(number, *jobs):
    """An open issue whose report waits for `jobs`."""
    return {"number": number, "body": f"The main check fails at {OLD}.\n\n{WAITS}{' '.join(jobs)}\n\nCommits: ..."}


def comment(text, login="github-actions"):
    return {"author": {"login": login}, "body": text}


class Report(Stand):
    def report(self, needs):
        env = {**self.env, "NEEDS": json.dumps(needs), "GITHUB_SHA": SHA, "RUN_ID": "42", "RUN_ATTEMPT": "2"}
        return subprocess.run([str(REPORT)], env=env, capture_output=True, text=True)

    def test_a_first_pass_creates_verified(self):
        self.given()
        self.assertEqual(self.report(PASSED).returncode, 0)
        self.assertEqual(self.made(), [["api", f"repos/{REPO}/git/refs", "-f", "ref=refs/heads/verified", "-f", f"sha={SHA}"]])

    def test_a_missing_verified_is_none_though_gh_prints_its_404(self):
        # The 404's body on stdout is not a sha: the first failure says there is no `verified`.
        self.given()
        self.assertEqual(self.report(FAILED).returncode, 1)
        body = self.made()[-1][self.made()[-1].index("--body") + 1]
        self.assertIn("There is no `verified` commit yet", body)
        self.assertNotIn("Not Found", body)

    def test_a_pass_whose_verified_cannot_be_read_reports_nothing(self):
        # Taken for none, the unread ref would be created over a newer one. Unreported, the
        # next main check looks at this commit again.
        self.given(ref_error=502, issues=[{"number": 9}])
        out = self.report(PASSED)
        self.assertEqual(out.returncode, 1)
        self.assertIn("::error title=Main check::could not read the verified branch", out.stdout)
        self.assertIn("HTTP 502", out.stderr)
        self.assertEqual(self.made(), [])

    def test_a_failure_whose_verified_cannot_be_read_still_files_the_issue(self):
        # Unfiled, a broken main would go unreported; the issue says the range is missing.
        self.given(ref_error=502, jobs=[{"name": "test", "html_url": "https://job/1", "conclusion": "failure"}])
        out = self.report(FAILED)
        self.assertEqual(out.returncode, 1)
        self.assertIn("HTTP 502", out.stderr)
        create = self.made()[-1]
        self.assertEqual(create[:2], ["issue", "create"])
        body = create[create.index("--body") + 1]
        self.assertIn("- [test](https://job/1): failure", body)
        self.assertIn("Commit range unavailable", body)
        self.assertNotIn("compare/", body)

    def test_a_failure_whose_commit_list_fails_still_files_the_issue(self):
        # No compare answers: the behind check cannot say behind, and the commit list is missing.
        self.given(refs={"verified": OLD}, jobs=[{"name": "e2e", "html_url": "https://job/1", "conclusion": "failure"}])
        self.assertEqual(self.report(FAILED).returncode, 1)
        create = self.made()[-1]
        self.assertEqual(create[:2], ["issue", "create"])
        body = create[create.index("--body") + 1]
        self.assertIn("- [e2e](https://job/1): failure", body)
        self.assertIn(f"compare/{OLD}...{SHA}", body)
        self.assertIn("Commit details unavailable", body)

    def test_a_failure_whose_jobs_lookup_fails_still_files_the_issue(self):
        # Unfiled, the failure would never be reported: the issue names the jobs `needs` knows
        # and links the run for the rest.
        self.given(refs={"verified": OLD}, compare={f"{OLD}...{SHA}": {"status": "ahead", "commits": []}}, jobs_error=502)
        self.assertEqual(self.report(FAILED).returncode, 1)
        create = self.made()[-1]
        self.assertEqual(create[:2], ["issue", "create"])
        body = create[create.index("--body") + 1]
        self.assertIn("- test: failure", body)
        self.assertIn("Failed jobs unavailable", body)
        self.assertIn("[run](https://github.example/owner/repo/actions/runs/42)", body)

    def test_a_pass_moves_verified_forward_and_closes_the_issue(self):
        self.given(refs={"verified": OLD}, compare={f"{OLD}...{SHA}": {"status": "ahead"}}, issues=[waiting(9, "test")])
        self.assertEqual(self.report(PASSED).returncode, 0)
        made = self.made()
        self.assertEqual(made[0], ["api", "-X", "PATCH", f"repos/{REPO}/git/refs/heads/verified", "-f", f"sha={SHA}"])
        self.assertEqual(made[1][:3], ["issue", "close", "9"])
        self.assertIn("https://github.example/owner/repo/actions/runs/42", made[1][-1])

    def test_a_pass_never_moves_verified_backwards(self):
        self.given(refs={"verified": OLD}, compare={f"{OLD}...{SHA}": {"status": "behind"}}, issues=[{"number": 9}])
        out = self.report(PASSED)
        self.assertEqual(out.returncode, 0)
        self.assertIn("::warning::", out.stdout)
        self.assertEqual(self.made(), [])

    def test_a_pass_whose_compare_fails_moves_nothing(self):
        # The API, not the commit: verified stays, the issue stays open, the check does not fail.
        self.given(refs={"verified": OLD}, issues=[{"number": 9}])
        out = self.report(PASSED)
        self.assertEqual(out.returncode, 0)
        self.assertIn("::warning::could not compare", out.stdout)
        self.assertEqual(self.made(), [])

    def test_a_pass_on_verified_closes_the_issue_only(self):
        self.given(refs={"verified": SHA}, issues=[waiting(9, "test")])
        self.assertEqual(self.report(PASSED).returncode, 0)
        self.assertEqual([c[:2] for c in self.made()], [["issue", "close"]])

    def ahead(self, *issues, **state):
        self.given(refs={"verified": OLD}, compare={f"{OLD}...{SHA}": {"status": "ahead", "commits": []}},
                   issues=list(issues), **state)

    def text(self, call):
        return call[call.index("--body" if "--body" in call else "--comment") + 1]

    def waits(self, call):
        return [line[len(WAITS):] for line in self.text(call).splitlines() if line.startswith(WAITS)]

    def test_a_pass_that_skipped_the_failed_job_leaves_the_issue_open(self):
        # #1898: qt-types-features failed in the nightly run, and the next main check, which
        # never runs it, closed the issue. `verified` still moves: what that check looks at passed.
        for needs in (NO_QT, NOTHING):
            with self.subTest(needs=needs):
                self.calls.write_text("")
                self.ahead(waiting(9, "qt-types"))
                out = self.report(needs)
                self.assertEqual(out.returncode, 0)
                self.assertEqual([c[:3] for c in self.made()], [["api", "-X", "PATCH"]])
                self.assertIn("#9 stays open: qt-types", out.stdout)

    def test_a_pass_that_ran_the_failed_job_closes_the_issue(self):
        self.ahead(waiting(9, "qt-types"))
        self.assertEqual(self.report(QT_PASSED).returncode, 0)
        self.assertEqual(self.made()[-1][:3], ["issue", "close", "9"])

    def test_a_pass_that_ran_one_of_two_failed_jobs_says_which_is_left(self):
        self.ahead(waiting(9, "test", "qt-types"))
        self.assertEqual(self.report(NO_QT).returncode, 0)
        made = self.made()
        self.assertEqual(made[-1][:3], ["issue", "comment", "9"])
        self.assertEqual(self.waits(made[-1]), ["qt-types"])
        # Its next pass reads that comment, not the body: qt-types alone closes it.
        issue = waiting(9, "test", "qt-types")
        issue["comments"] = [comment(self.text(made[-1]))]
        self.calls.write_text("")
        self.ahead(issue)
        self.assertEqual(self.report({**QT_PASSED, "test": {"result": "skipped"}}).returncode, 0)
        self.assertEqual(self.made()[-1][:3], ["issue", "close", "9"])

    def test_an_issue_that_does_not_say_what_it_waits_for_needs_every_job(self):
        # A report from before the line, a person's issue, or a job ci.yml has no more.
        everything = {job: {"result": "success"} for job in NO_QT}
        for issue in ({"number": 9}, waiting(9, "gone")):
            with self.subTest(issue=issue):
                self.calls.write_text("")
                self.ahead(issue)
                self.assertEqual(self.report(QT_PASSED).returncode, 0)
                self.assertNotIn("close", [c[1] for c in self.made()])
                self.calls.write_text("")
                self.assertEqual(self.report(everything).returncode, 0)
                self.assertEqual(self.made()[-1][:3], ["issue", "close", "9"])

    def test_only_the_main_checks_own_comments_say_what_an_issue_waits_for(self):
        issue = waiting(9, "qt-types")
        issue["comments"] = [comment(f"{WAITS}test", login="someone")]
        self.ahead(issue)
        self.assertEqual(self.report(NO_QT).returncode, 0)
        self.assertNotIn("close", [c[1] for c in self.made()])

    def test_a_pass_looks_at_every_open_issue(self):
        # One closed by mistake and opened again stands beside a newer one.
        self.ahead(waiting(12, "test"), waiting(9, "qt-types"), waiting(7, "test"))
        self.assertEqual(self.report(NO_QT).returncode, 0)
        self.assertEqual([c[:3] for c in self.made()[1:]], [["issue", "close", "12"], ["issue", "close", "7"]])

    def test_an_issue_that_cannot_be_read_stays_open(self):
        self.ahead(waiting(9, "test"), view_error=502)
        out = self.report(PASSED)
        self.assertEqual(out.returncode, 0)
        self.assertIn("::warning::could not read #9", out.stdout)
        self.assertEqual([c[:3] for c in self.made()], [["api", "-X", "PATCH"]])

    def test_a_report_says_which_jobs_the_issue_waits_for(self):
        self.ahead()
        self.assertEqual(self.report(QT_FAILED).returncode, 1)
        self.assertEqual(self.waits(self.made()[-1]), ["qt-types"])

    def test_a_second_failure_keeps_waiting_for_the_first_ones_jobs(self):
        # `test` fails now; `qt-types`, which failed before, was not run.
        self.ahead(waiting(9, "qt-types", "changes"))
        self.assertEqual(self.report({**NO_QT, "test": {"result": "failure"}}).returncode, 1)
        self.assertEqual(self.waits(self.made()[-1]), ["qt-types test"])

    def test_the_range_says_when_verified_never_passed_the_failed_job(self):
        # A check that skipped qt-types moved `verified`: the break may be older than the range.
        ran = [{"name": "test 1/3", "conclusion": "success"}, {"name": "qt-types", "conclusion": "skipped"}]
        self.ahead(runs_at={OLD: {"7": ran}})
        self.assertEqual(self.report(QT_FAILED).returncode, 1)
        self.assertIn("No main check is known to have passed qt-types at `verified`", self.text(self.made()[-1]))
        ran[1]["conclusion"] = "success"
        self.calls.write_text("")
        self.ahead(runs_at={OLD: {"7": ran}})
        self.assertEqual(self.report(QT_FAILED).returncode, 1)
        self.assertNotIn("No main check is known", self.text(self.made()[-1]))

    def test_a_pass_past_the_first_page_of_runs_counts(self):
        # A commit checked again and again has more runs than a page of the API holds.
        skipped = [{"name": "qt-types", "conclusion": "skipped"}]
        passed = [{"name": "qt-types", "conclusion": "success"}]
        self.ahead(page=2, runs_at={OLD: {"7": skipped, "8": skipped, "9": passed}})
        self.assertEqual(self.report(QT_FAILED).returncode, 1)
        self.assertNotIn("No main check is known", self.text(self.made()[-1]))

    def test_a_job_passes_when_its_shards_on_every_page_do(self):
        # One of the shards is past the first page of the run's jobs.
        for last, known in (("success", True), ("failure", False)):
            with self.subTest(last=last):
                self.calls.write_text("")
                shards = [{"name": f"qt-types {n}/3", "conclusion": c} for n, c in enumerate(("success", "success", last), 1)]
                self.ahead(page=2, runs_at={OLD: {"7": shards}})
                self.assertEqual(self.report(QT_FAILED).returncode, 1)
                said = "No main check is known" in self.text(self.made()[-1])
                self.assertEqual(said, not known)

    def test_a_failure_behind_a_verified_that_skipped_the_job_is_filed(self):
        # The later commit's pass says nothing of a job it did not run, nor does one shard of two.
        for ran in ([{"name": "qt-types", "conclusion": "skipped"}],
                    [{"name": "qt-types 1/2", "conclusion": "success"}, {"name": "qt-types 2/2", "conclusion": "failure"}]):
            with self.subTest(ran=ran):
                self.calls.write_text("")
                self.given(refs={"verified": OLD}, compare={f"{OLD}...{SHA}": {"status": "behind", "commits": []}},
                           runs_at={OLD: {"7": ran}})
                self.assertEqual(self.report(QT_FAILED).returncode, 1)
                create = self.made()[-1]
                self.assertEqual(create[:2], ["issue", "create"])
                self.assertIn("No main check is known to have passed qt-types at `verified`", self.text(create))

    def test_a_failure_opens_an_issue_naming_jobs_and_commits(self):
        self.given(
            refs={"verified": OLD},
            compare={f"{OLD}...{SHA}": {"commits": [
                {"sha": "c" * 40, "commit": {"message": "ljos_engine: one\n\nbody"}},
                {"sha": SHA, "commit": {"message": "ljos_quick: two"}},
            ]}},
            jobs=[
                {"name": "test 2/3", "html_url": "https://job/1", "conclusion": "failure"},
                {"name": "test 1/3", "html_url": "https://job/2", "conclusion": "success"},
                {"name": "phone", "html_url": "https://job/3", "conclusion": "skipped"},
                {"name": "main-check", "html_url": "https://job/4", "conclusion": None},
            ],
        )
        out = self.report(FAILED)
        self.assertEqual(out.returncode, 1)
        self.assertIn("::error title=Main check::test: failure", out.stdout)
        made = self.made()
        self.assertEqual([c[:2] for c in made], [["label", "create"], ["issue", "create"]])
        create = made[1]
        self.assertEqual(create[create.index("--title") + 1], f"Main check fails at {SHA[:10]}")
        body = create[create.index("--body") + 1]
        self.assertIn("- [test 2/3](https://job/1): failure", body)
        self.assertNotIn("test 1/3", body)
        self.assertIn(f"- {'c' * 10} ljos_engine: one\n- {SHA[:10]} ljos_quick: two", body)
        self.assertIn(f"compare/{OLD}...{SHA}", body)

    def test_a_failure_comments_on_the_open_issue(self):
        self.given(issues=[{"number": 9}])
        self.assertEqual(self.report(FAILED).returncode, 1)
        made = self.made()
        self.assertEqual(made[-1][:3], ["issue", "comment", "9"])
        body = made[-1][made[-1].index("--body") + 1]
        # No job listing from the API: the verdict's own names stand in.
        self.assertIn("- test: failure", body)
        self.assertIn("There is no `verified` commit yet", body)

    def test_a_failure_behind_verified_files_nothing(self):
        # A later commit passed before this run ended: the failure is already fixed.
        self.given(refs={"verified": OLD}, compare={f"{OLD}...{SHA}": {"status": "behind"}}, issues=[{"number": 9}],
                   runs_at={OLD: {"7": [{"name": "test 1/2", "conclusion": "success"}, {"name": "test 2/2", "conclusion": "success"}]}})
        out = self.report(FAILED)
        self.assertEqual(out.returncode, 1)
        self.assertIn("::warning::", out.stdout)
        self.assertEqual(self.made(), [])

    def test_a_cancelled_job_fails_the_check(self):
        self.given()
        needs = {**PASSED, "phone": {"result": "cancelled"}}
        self.assertEqual(self.report(needs).returncode, 1)
        self.assertNotIn(["api", f"repos/{REPO}/git/refs"], [c[:2] for c in self.made()])


if __name__ == "__main__":
    # The script and the stand-in gh filter answers through jq, as gh's --jq does: without it
    # every test would fail on a missing program rather than say what is missing.
    if shutil.which("jq") is None:
        sys.exit(f"{Path(__file__).name} needs jq, which is not on PATH: install jq (mise install; "
                 "Arch: pacman -S jq; Debian, Ubuntu: apt install jq; macOS: brew install jq)")
    unittest.main()
