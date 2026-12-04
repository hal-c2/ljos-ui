#!/usr/bin/env python3
"""Tests for rename-qml.py on a throwaway repository: python3 scripts/rename_qml_test.py"""

from __future__ import annotations

import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = str(Path(__file__).resolve().parent / "rename-qml.py")
BEFORE = "use qml_syntax::parse;\n"


class Run(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name) / "repo"
        self.root.mkdir()
        # An inherited GIT_DIR or GIT_WORK_TREE (a hook's, say) points git at
        # another repository whatever the cwd, and a global commit.gpgSign
        # fails the commit on a machine without the key: neither may decide
        # what this fixture is.
        env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        git = [
            "git", "-c", "user.name=t", "-c", "user.email=t@t",
            "-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false",
        ]
        subprocess.run(git + ["init", "-q"], cwd=self.root, env=env, check=True)
        (self.root / "lib.rs").write_text(BEFORE)
        # The tests live in the tree the script renames, under their own path.
        (self.root / "scripts").mkdir()
        (self.root / "scripts" / "rename_qml_test.py").write_text(Path(__file__).read_text())
        subprocess.run(git + ["add", "lib.rs", "scripts"], cwd=self.root, env=env, check=True)
        subprocess.run(git + ["commit", "-qm", "x"], cwd=self.root, env=env, check=True)
        # The script relocks through `mise exec … cargo` and formats through
        # `mise run fmt`: a stand-in mise notes each call, so a dry run that
        # reached either shows up here without touching a real lock.
        bin_dir = Path(self.dir.name) / "bin"
        bin_dir.mkdir()
        self.calls = Path(self.dir.name) / "mise-calls"
        mise = bin_dir / "mise"
        mise.write_text(f'#!/bin/sh\necho "$*" >> "{self.calls}"\n')
        mise.chmod(mise.stat().st_mode | stat.S_IXUSR)
        self.env = dict(env, PATH=f"{bin_dir}{os.pathsep}{os.environ['PATH']}")

    def tearDown(self):
        self.dir.cleanup()

    def run_script(self, *args):
        return subprocess.run(
            [sys.executable, SCRIPT, *args],
            cwd=self.root,
            env=self.env,
            capture_output=True,
            text=True,
        )

    def mise_calls(self):
        return self.calls.read_text().splitlines() if self.calls.exists() else []

    # BEFORE holds a live rename target: were this file rewritten, a rerun of
    # the migration would leave these tests with nothing to rename.
    def test_files_lists_and_changes_nothing(self):
        out = self.run_script("--files")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(out.stdout.split(), ["lib.rs"])
        self.assertEqual((self.root / "lib.rs").read_text(), BEFORE)
        self.assertEqual(self.mise_calls(), [], "--files relocked or formatted")

    def test_check_exits_1_and_changes_nothing(self):
        out = self.run_script("--check")
        self.assertEqual(out.returncode, 1, out.stderr)
        self.assertEqual(out.stdout.split(), ["lib.rs"])
        self.assertEqual((self.root / "lib.rs").read_text(), BEFORE)
        self.assertEqual(self.mise_calls(), [])

    # The stand-in is only proof when a real run does reach it.
    def test_a_real_run_rewrites_relocks_and_formats(self):
        out = self.run_script()
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual((self.root / "lib.rs").read_text(), "use ljos_syntax::parse;\n")
        calls = self.mise_calls()
        self.assertEqual(len(calls), 2, calls)
        self.assertIn("cargo metadata", calls[0])
        self.assertEqual(calls[1], "run fmt")


if __name__ == "__main__":
    unittest.main()
