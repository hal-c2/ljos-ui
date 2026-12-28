#!/usr/bin/env python3
"""Tests for kept_programs.py, and that nothing CI runs names the feature files whose programs it
keeps: python3 scripts/kept_programs_test.py"""

from __future__ import annotations

import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import kept_programs as kp  # noqa: E402

BDD = ROOT / "crates/ljos_bdd/src"
BUNDLE = 'When the author runs "mise-tasks/bundle . --out app"'
PROGRAM = 'Given a program built with "--dylib"'


def needs(text: str, surfaces=kp.CI_SURFACES) -> dict[str, dict[str, list[str]]]:
    """Each scenario's needs, by its name, those with none left out."""
    return {s.name: s.needs for s in kp.scenarios(text) if s.needs and s.runs(surfaces)}


class Scenarios(unittest.TestCase):
    def test_each_scenario_says_what_its_own_steps_need(self):
        self.assertEqual(
            needs(
                "Feature: new\n"
                "  Scenario: reads the set\n"
                '    Given a set laid out by the bundle with "--dylib"\n'
                "  Scenario: needs nothing\n"
                '    Given the file "a program built with":\n'
                "  Scenario: runs a program\n"
                '    Given a program built with "--dylib --inspector" that has loaded "X"\n'
                '    And a program built with "--with user-qml"\n'
                "  Scenario: bundles\n"
                f"    {BUNDLE}\n"
            ),
            {
                "reads the set": {"set": ["--dylib"]},
                "runs a program": {"programs": ["--dylib --inspector", "--with user-qml"]},
                "bundles": {"bundle": ["mise-tasks/bundle . --out app"]},
            },
        )

    def test_a_background_step_is_each_of_its_scenarios(self):
        text = (
            "Feature: f\n"
            f"  Background:\n    {PROGRAM}\n"
            "  Scenario: one\n    Given x\n"
            "  Rule: r\n"
            f"    Background:\n      {BUNDLE}\n"
            "    Scenario: two\n      Given x\n"
            "  Rule: s\n"
            "    Example: three\n      Given x\n"
        )
        self.assertEqual({name: sorted(n) for name, n in needs(text).items()}, {
            "one": ["programs"], "two": ["bundle", "programs"], "three": ["programs"],
        })

    def test_an_outline_is_a_scenario_for_each_row_of_its_examples(self):
        text = (
            "Feature: f\n"
            "  Scenario Outline: built with <flags>\n"
            '    Given a program built with "<flags>"\n'
            '    When the author runs "<line>"\n'
            "    Examples:\n"
            "      | flags             | line                    |\n"
            "      | --dylib           | mise-tasks/bundle --dry |\n"
            "      | --dylib --with \\| | mise-tasks/bundle a     |\n"
            "    @desktop\n"
            "    Examples: on a desktop\n"
            "      | flags  | line |\n"
            "      | --more | ls   |\n"
        )
        self.assertEqual(needs(text), {
            "built with --dylib": {"programs": ["--dylib"]},
            "built with --dylib --with |": {"programs": ["--dylib --with |"], "bundle": ["mise-tasks/bundle a"]},
        })

    def test_only_steps_count(self):
        text = (
            f"Feature: f\n  {BUNDLE}\n"
            "  Scenario: a\n"
            f"    # {BUNDLE}\n"
            '    Given the file "x.feature":\n'
            f'      """\n      Scenario: b\n        {BUNDLE}\n      """\n'
            "    And the text:\n"
            f"      ```\n      {PROGRAM}\n      ```\n"
            f"      | {PROGRAM} |\n"
        )
        self.assertEqual(needs(text), {})

    def test_a_scenario_ci_does_not_run_keeps_nothing(self):
        for tags, runs in (
            ("@ljos-only", True), ("@headless @android", True), ("@backlog-desktop", True),
            ("@backlog", False), ("@backlog-headless", False), ("@dropped", False), ("@blocked", False),
            ("@desktop", False), ("@chromium", False), ("@qt-table", False), ("@no-qt-table", True),
        ):
            for text in (
                f"{tags}\nFeature: f\n  Scenario: a\n    {PROGRAM}\n",
                f"Feature: f\n  Rule: r\n    {tags}\n    Scenario: a\n      {PROGRAM}\n",
                f"Feature: f\n  {tags} # why\n  Rule: r\n    Scenario: a\n      {PROGRAM}\n",
            ):
                with self.subTest(text=text):
                    self.assertEqual(bool(needs(text)), runs)
        # features:run may have a desktop, so what it builds up front is every surface's.
        desktop = f"@desktop\nFeature: f\n  Scenario: a\n    {PROGRAM}\n"
        self.assertTrue(needs(desktop, kp.SURFACES))
        # A rule's tags are its own.
        self.assertEqual(
            list(needs(
                f"Feature: f\n  @backlog\n  Rule: r\n    Scenario: a\n      {PROGRAM}\n"
                f"  Rule: s\n    Scenario: b\n      {PROGRAM}\n"
            )),
            ["b"],
        )


class Cli(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.dir = Path(scratch.name)

    def file(self, name: str, text: str) -> str:
        path = self.dir / name
        path.write_text(text, encoding="utf-8")
        return str(path)

    def run_cli(self, *args: str) -> list[str]:
        out = io.StringIO()
        with redirect_stdout(out):
            kp.main(list(args))
        return out.getvalue().splitlines()

    def test_the_scenarios_to_keep_are_named_with_the_files_they_are_in(self):
        plain = self.file("plain.feature", "Feature: p\n  Scenario: a\n    Given x\n")
        both = self.file("both.feature", (
            "Feature: b\n"
            f"  Scenario: What (it) costs, a+b?\n    {PROGRAM}\n"
            f"  Scenario: ships\n    {BUNDLE}\n    {PROGRAM}\n"
        ))
        # One that bundles too is the bundling step's, which keeps all it builds.
        self.assertEqual(self.run_cli("keep", "programs", plain, both), [r"^(What \(it\) costs, a\+b\?)$", both])
        self.assertEqual(self.run_cli("keep", "bundle", plain, both), ["^(ships)$", both])
        self.assertEqual(self.run_cli("keep", "bundle", plain), [])
        self.assertEqual(self.run_cli("keep", "bundle"), [])

    def test_the_flags_are_each_said_once(self):
        a = self.file("a.feature", f"Feature: a\n  Scenario: a\n    {PROGRAM}\n    {PROGRAM}\n")
        b = self.file("b.feature", (
            f"Feature: b\n  Scenario: b\n    {PROGRAM}\n"
            '  @desktop\n  Scenario: c\n    Given a program built with "--dylib --inspector"\n'
        ))
        self.assertEqual(self.run_cli("flags", "programs", a, b), ["--dylib"])
        self.assertEqual(
            self.run_cli("flags", "programs", "--every-surface", a, b), ["--dylib", "--dylib --inspector"]
        )
        self.assertEqual(self.run_cli("flags", "set", a, b), [])

    def test_a_kind_it_does_not_know_is_refused(self):
        with self.assertRaises(SystemExit), redirect_stderr(io.StringIO()):
            kp.main(["keep", "sets"])


class Steps(unittest.TestCase):
    def test_a_step_list_it_cannot_read_is_refused(self):
        self.assertEqual(kp.read_steps('# why\n\nset  a set "\n'), [("set", 'a set "')])
        for text in ("", "# only why\n", 'sets  a set "\n', "set  a set\n", "set\n"):
            with self.subTest(text=text), self.assertRaises(ValueError):
                kp.read_steps(text)

    def test_every_step_that_builds_a_program_is_listed(self):
        """From the runner's own code: the steps that call an author function that finds the
        set, builds a program on it, or runs a line that may be the bundle. One of them missing
        from the list would run on a shard with nothing built for it."""
        reach = {"Set::find(": "set", "Program::built_with(": "programs", ".run_in(": "bundle"}
        makers = {}
        for path in sorted(BDD.rglob("*.rs")):
            name = None
            for line in path.read_text(encoding="utf-8").splitlines():
                if re.match(r"\s*mod tests\b", line):
                    break
                if fn := re.search(r"\bfn (\w+)", line):
                    name = fn[1]
                for call, kind in reach.items():
                    if call in line and not line.lstrip().startswith("//"):
                        makers[name] = kind
        self.assertEqual(set(makers.values()), set(reach.values()), "the calls that build a program were renamed")
        found = set()
        for path in sorted((BDD / "steps").rglob("*.rs")):
            attributes = ""
            # Each step's attributes, of which it may have several, then its function.
            for part in re.split(r"\n(?=#\[(?:given|when|then)\()", path.read_text(encoding="utf-8")):
                attribute, function, body = part.partition("fn ")
                attributes += attribute
                if not function:
                    continue
                for maker, kind in makers.items():
                    if re.search(rf"\.{maker}\(", body):
                        for text in re.findall(r'#"\^(.*?")', attributes):
                            self.assertIn(
                                (kind, text), kp.STEPS,
                                f"{path.name}: add this line to scripts/set-steps.txt, so that CI keeps what the "
                                f"step builds: {kind}  {text}",
                            )
                            found.add((kind, text))
                attributes = ""
        self.assertEqual(found, set(kp.STEPS), "a listed step that no step of the runner has")

    def test_a_build_is_what_the_runner_says_it_is(self):
        """The lines bundled.rs's own test holds `builds_a_program` to."""
        source = (BDD / "author/bundled.rs").read_text(encoding="utf-8")
        cases = re.findall(r'assert!\(\s*(!?)builds_a_program\(\s*"([^"]+)"', source)
        self.assertEqual({no for no, _ in cases}, {"", "!"}, "bundled.rs's test was rewritten")
        for no, line in cases:
            with self.subTest(line=line):
                self.assertEqual(kp.builds_a_program(line), not no)

    def test_the_tags_are_the_runners(self):
        source = (BDD / "filter.rs").read_text(encoding="utf-8")
        surfaces = re.search(r"const SURFACES: &\[&str\] = &\[([^\]]*)\]", source)
        self.assertEqual(tuple(re.findall(r'"([^"]+)"', surfaces[1])), kp.SURFACES)


class Ci(unittest.TestCase):
    """What CI runs is told the files a change selects, and names none of its own."""

    def commands(self, path: str) -> str:
        text = (ROOT / path).read_text(encoding="utf-8")
        return "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("#"))

    def test_no_feature_file_is_named(self):
        for path in (".github/workflows/ci.yml", "scripts/ci-features-build.sh"):
            with self.subTest(path=path):
                self.assertEqual(re.findall(r"[\w./-]+\.feature\b", self.commands(path)), [])

    def test_the_ledger_has_an_outline_of_builds_that_fail(self):
        """What the stand-in runner of Build below cannot show, and CI's own two runs do: that
        the runner's name filter takes an outline's names as they are expanded, and that a build
        that fails is kept, and copied with its status. Only this outline has either."""
        text = (ROOT / "features/tooling/bundle.feature").read_text(encoding="utf-8")
        bundled = [name for name, kinds in needs(text).items() if "bundle" in kinds]
        rows = [name for name in bundled if f"Scenario: {name}\n" not in text]
        self.assertGreaterEqual(len(rows), 2, bundled)
        outlines = re.findall(r"Scenario Outline: .*\n(?:.+\n)*", text)
        self.assertTrue(
            [o for o in outlines if BUNDLE.split(" . ")[0] in o and "exits with status 1" in o], outlines
        )

    def test_every_build_is_told_the_files(self):
        workflow = self.commands(".github/workflows/ci.yml")
        calls = [line.strip() for line in workflow.splitlines() if "scripts/ci-features-build.sh" in line]
        self.assertEqual(len(calls), 4, calls)
        for call in calls:
            self.assertRegex(call, r'read -ra files <<< "\$FILES" && scripts/ci-features-build\.sh .*"\$\{files\[@\]\}"$')

    def test_the_quick_tier_lints_before_its_scenarios(self):
        """A lint error is a line of a feature file: said after the ledger, it costs the pull
        request an hour of a runner. The main check's lint is a job of its own."""
        workflow = self.commands(".github/workflows/ci.yml")
        jobs = dict(re.findall(r"^  ([\w-]+):\n((?:    .*\n|\n)+)", workflow, re.M))
        for job, lints in (("features", True), ("features-build", False)):
            with self.subTest(job=job):
                self.assertEqual("scripts/ci-features-build.sh ${LINT:+--lint} " in jobs[job], lints)
                self.assertNotIn("bin/features-lint", jobs[job])
        self.assertIn("LINT: ${{ needs.changes.outputs.lint == 'true' && 'true' || '' }}", jobs["features"])
        self.assertIn('"$RUNNER_TEMP/bin/features-lint"', jobs["lint"])

    def test_the_ledger_builds_nothing_itself(self):
        """A quick run has Rust, so without the refusal a scenario whose program nothing kept
        would build it there and fail only on the main check's shards."""
        self.assertIn('LJOS_FEATURES_NO_BUILD: "1"', self.commands(".github/workflows/ci.yml"))


class Build(unittest.TestCase):
    """scripts/ci-features-build.sh in a checkout of its own, whose cargo, bundle and ledger only
    write down how they were run."""

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.dir = Path(scratch.name)
        for file in ("ci-features-build.sh", "kept_programs.py", "set-steps.txt", "set-parts.txt"):
            (self.dir / "scripts").mkdir(exist_ok=True)
            shutil.copy(ROOT / "scripts" / file, self.dir / "scripts" / file)
        made = json.dumps({
            "reason": "compiler-artifact", "target": {"name": "features"}, "executable": "target/debug/features",
        })
        self.program("bin/cargo", (
            "mkdir -p target/debug/examples\n"
            "for p in features ljos ljos-fuzz examples/packed_log; do : >target/debug/$p; done\n"
            "cp lint target/debug/features-lint\n"
            f"case \"$*\" in *--message-format=json*) echo '{made}' ;; esac\n"
        ))
        self.program("lint", 'echo lint >>ran\n')
        self.program("mise-tasks/bundle", 'echo "bundle $*" >>ran\nmkdir -p "${!#}/bin"\n')
        self.program("mise-tasks/features/run", (
            'echo "ledger $*" >>ran\n'
            'env | sed -n "s/^\\(LJOS_[A-Z_]*\\)=.*/\\1/p" | sort | tr "\\n" " " >env\n'
            'echo "$LJOS_DYLIB_PROGRAMS_OUT" >out\n'
        ))

    def program(self, path: str, text: str):
        (self.dir / path).parent.mkdir(parents=True, exist_ok=True)
        (self.dir / path).write_text(f"#!/usr/bin/env bash\nset -euo pipefail\n{text}", encoding="utf-8")
        (self.dir / path).chmod(0o755)

    def feature(self, name: str, *scenarios: str) -> str:
        (self.dir / "features").mkdir(exist_ok=True)
        text = "Feature: f\n" + "".join(f"  {s}\n" for s in scenarios)
        (self.dir / "features" / name).write_text(text, encoding="utf-8")
        return f"features/{name}"

    def build(self, *args: str, status: int = 0) -> list[str]:
        """What the bundle and the ledger were run with, and whether the lint was."""
        (self.dir / "ran").write_text("")
        env = {k: v for k, v in os.environ.items() if not k.startswith("LJOS_")}
        env["PATH"] = f"{self.dir / 'bin'}:{env['PATH']}"
        done = subprocess.run(
            ["bash", "scripts/ci-features-build.sh", *args], cwd=self.dir, env=env, capture_output=True, text=True
        )
        self.assertEqual(done.returncode, status, done.stderr)
        self.said = done.stdout
        return (self.dir / "ran").read_text().splitlines()

    def test_a_file_no_script_knows_has_its_programs_kept(self):
        plain = self.feature("plain.feature", "Scenario: a", "  Given x")
        new = self.feature(
            "new.feature", "Scenario: a", "  Given x", "Scenario: runs its own", f"  {PROGRAM}",
            "Scenario: ships", f"  {BUNDLE}",
        )
        self.assertEqual(self.build("kept", plain, new), [f"ledger --backend ljos -n ^(runs its own)$ {new}"])
        self.assertEqual((self.dir / "out").read_text().strip(), "kept/programs")
        # Every program a ledger of CI's is given, and the up-front build a name filter turns off.
        self.assertLessEqual(
            {"LJOS_BDD_FEATURES_BIN", "LJOS_BIN", "LJOS_FUZZ_BIN", "LJOS_PACKED_LOG_BIN", "LJOS_DYLIB_SET",
             "LJOS_DYLIB_PROGRAMS_OUT", "LJOS_FEATURES_KEEP"},
            set((self.dir / "env").read_text().split()),
        )
        self.assertEqual(self.build("--bundled", "kept", plain, new), [f"ledger --backend ljos -n ^(ships)$ {new}"])

    def test_the_set_is_laid_out_for_a_file_that_reads_it(self):
        reads = self.feature("reads.feature", "Scenario: a", '  Given a set laid out by the bundle with "--dylib"')
        self.assertEqual(
            self.build("kept", reads), ["bundle examples/packed-app/qml --dylib --with gif,jpeg,svg,tiff,webp --out kept/set/packed-app"]
        )

    def test_the_lint_runs_before_the_set_and_the_scenarios(self):
        reads = self.feature(
            "reads.feature", "Scenario: a", '  Given a set laid out by the bundle with "--dylib"',
            "Scenario: runs its own", f"  {PROGRAM}",
        )
        ran = [line.split()[0] for line in self.build("--lint", "kept", reads)]
        self.assertEqual(ran, ["lint", "bundle", "ledger"])
        # A change that reaches the lint alone has no file to run.
        self.assertEqual(self.build("--lint", "kept"), ["lint"])
        self.assertNotIn("::error", self.said)

    def test_a_lint_that_fails_ends_the_build(self):
        self.program("lint", "echo lint >>ran\nexit 1\n")
        new = self.feature("new.feature", "Scenario: runs its own", f"  {PROGRAM}")
        self.assertEqual(self.build("--lint", "kept", new, status=1), ["lint"])
        # An annotation: the only lines of a job the `failed: <job>` check quotes.
        self.assertIn("::error title=features:lint::", self.said)

    def test_files_that_build_nothing_keep_nothing(self):
        plain = self.feature("plain.feature", "Scenario: a", "  Given x", "@desktop", "Scenario: b", f"  {PROGRAM}")
        self.assertEqual(self.build("kept", plain), [])
        self.assertEqual(self.build("--bundled", "kept", plain), [])
        self.assertEqual(self.build("kept"), [])


if __name__ == "__main__":
    unittest.main()
