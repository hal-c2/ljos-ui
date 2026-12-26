#!/usr/bin/env python3
"""Tests for checkout_sets.py: python3 scripts/checkout_sets_test.py. That cargo's own builds are
written down and found again is in mise-tasks/tasks/test, which runs cargo."""

from __future__ import annotations

import fcntl
import io
import os
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import checkout_sets as cs  # noqa: E402

NOW = 1_800_000_000.0
OURS, THEIRS, SCRIPT, DEPENDENCY = ("0" * 15 + n for n in "1234")


class Sweep(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name).resolve()
        self.target = self.root / "target"
        for checkout in ("ours", "theirs"):
            (self.root / checkout / "scripts").mkdir(parents=True)
            (self.root / checkout / "scripts/workspace-rustc").write_text("")

    def file(self, path: str, text: str = "x") -> Path:
        file = self.target / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text)
        return file

    def build(self, profile: str, name: str, unit: str, checkout: str | None, days: float = 0):
        """One crate's build, as cargo and the wrapper leave it."""
        for path in (
            f"deps/lib{name}-{unit}.rlib",
            f"deps/{name}-{unit}.d",
            f"deps/{name}-{unit}.{name}.1a2b-cgu.0.rcgu.o",
            f".fingerprint/{name}-{unit}/lib-{name}.json",
            f"build/{name}-{unit}/output",
            f"incremental/{name}-{unit}/{name}-abc/s-1/dep-graph.bin",
        ):
            self.file(f"{profile}/{path}")
        if checkout:
            self.written(self.file(f"{profile}/{cs.UNITS}/{unit}", f"{self.root / checkout}\n"), days)

    def mark(self, checkout: str, days: float):
        self.written(self.file(f"{cs.CHECKOUTS}/{checkout}", f"{self.root / checkout}\n"), days)

    def written(self, file: Path, days: float):
        os.utime(file, (NOW - days * cs.DAY,) * 2)

    def left(self) -> set[str]:
        """The hashes something is left of, records included."""
        return {
            unit
            for path in self.target.rglob("*")
            for unit in (OURS, THEIRS, SCRIPT, DEPENDENCY)
            if unit in path.name
        }

    def sweep(self, days: float = 14, build: Path | None = None):
        removed, freed, all_free = cs.sweep(self.target, build or self.target, days, NOW)
        return {Path(c).name for c in removed}, freed, all_free

    def test_a_checkout_that_is_gone_loses_its_builds_and_no_other_does(self):
        self.build("debug", "part", OURS, "ours")
        self.build("debug", "part", THEIRS, "theirs")
        self.build("debug", "serde", DEPENDENCY, None)
        self.mark("ours", 0)
        self.mark("theirs", 0)
        (self.root / "theirs/scripts/workspace-rustc").unlink()
        removed, freed, all_free = self.sweep()
        self.assertEqual((removed, all_free), ({"theirs"}, True))
        self.assertGreater(freed, 0)
        self.assertEqual(self.left(), {OURS, DEPENDENCY})
        self.assertFalse((self.target / cs.CHECKOUTS / "theirs").exists())
        self.assertTrue((self.target / cs.CHECKOUTS / "ours").exists())

    def test_a_checkout_no_task_ran_in_for_longer_than_the_limit_loses_its_builds(self):
        self.build("debug", "part", OURS, "ours", days=40)
        self.build("debug", "part", THEIRS, "theirs", days=40)
        self.mark("ours", 13)
        self.mark("theirs", 15)
        self.assertEqual(self.sweep()[0], {"theirs"})
        self.assertEqual(self.left(), {OURS})

    def test_a_checkout_without_a_mark_is_as_old_as_its_newest_build(self):
        self.build("debug", "part", OURS, "ours", days=40)
        self.build("release", "part", SCRIPT, "ours", days=2)
        self.build("debug", "part", THEIRS, "theirs", days=40)
        self.assertEqual(self.sweep()[0], {"theirs"})
        self.assertEqual(self.left(), {OURS, SCRIPT})

    def test_every_profile_and_target_triple_is_looked_through(self):
        self.build("release", "part", THEIRS, "theirs", days=40)
        self.build("wasm32-unknown-unknown/debug", "part", SCRIPT, "theirs", days=40)
        self.assertEqual(self.sweep()[0], {"theirs"})
        self.assertEqual(self.left(), set())

    def test_a_build_nobody_wrote_down_stays(self):
        self.build("debug", "part", THEIRS, None)
        self.assertEqual(self.sweep(), (set(), 0, True))
        self.assertEqual(self.left(), {THEIRS})

    def test_a_build_directory_apart_from_the_target_is_looked_through(self):
        self.target = self.root / "inner"
        self.build("debug", "part", OURS, "ours", days=40)
        self.build("debug", "part", THEIRS, "theirs", days=40)
        self.target = self.root / "target"
        self.mark("ours", 0)
        self.mark("theirs", 40)
        self.assertEqual(self.sweep(build=self.root / "inner"), ({"theirs"}, mock.ANY, True))
        self.target = self.root / "inner"
        self.assertEqual(self.left(), {OURS})

    def test_a_checkout_whose_marks_are_in_another_target_is_not_idle(self):
        inner, target = self.root / "inner", self.target
        self.target = inner
        self.build("debug", "part", THEIRS, "theirs", days=40)
        self.target = target
        self.mark("ours", 0)
        self.assertEqual(self.sweep(build=inner)[0], set())
        (self.root / "theirs/scripts/workspace-rustc").unlink()
        self.assertEqual(self.sweep(build=inner)[0], {"theirs"})

    def test_a_checkout_used_again_before_the_lock_was_had_keeps_its_builds(self):
        self.build("debug", "part", THEIRS, "theirs", days=40)
        self.mark("theirs", 40)
        locked = cs.locked

        def used_meanwhile(profile):
            self.mark("theirs", 0)
            return locked(profile)

        with mock.patch.object(cs, "locked", used_meanwhile):
            self.assertEqual(self.sweep(), (set(), 0, True))
        self.assertEqual(self.left(), {THEIRS})
        self.assertTrue((self.target / cs.CHECKOUTS / "theirs").exists())

    def test_a_directory_a_cargo_builds_in_is_left_alone(self):
        self.build("debug", "part", THEIRS, "theirs", days=40)
        self.build("release", "part", SCRIPT, "theirs", days=40)
        self.mark("theirs", 40)
        for lock in cs.LOCKS:
            with self.subTest(lock), open(self.target / "debug" / lock, "w") as held:
                # Shared, as cargo holds one it only reads by.
                fcntl.flock(held, fcntl.LOCK_SH)
                self.assertFalse(self.sweep()[2])
                self.assertEqual(self.left(), {THEIRS})
                self.assertTrue((self.target / cs.CHECKOUTS / "theirs").exists())
        self.assertEqual(self.sweep()[0], {"theirs"})
        self.assertEqual(self.left(), set())

    def test_the_locks_are_let_go_of(self):
        self.build("debug", "part", THEIRS, "theirs", days=40)
        self.sweep()
        for lock in cs.LOCKS:
            with open(self.target / "debug" / lock) as held:
                fcntl.flock(held, fcntl.LOCK_EX | fcntl.LOCK_NB)

    def test_a_directory_that_cannot_be_locked_is_left_and_the_others_are_not(self):
        self.build("debug", "part", THEIRS, "theirs", days=40)
        self.build("release", "part", OURS, "theirs", days=40)
        self.mark("theirs", days=40)
        # As a lock another user made: opening it fails, and will tomorrow.
        (self.target / "debug" / cs.LOCKS[0]).mkdir()
        said = self.run_main()
        self.assertIn(f"left the builds in {self.target / 'debug'}: ", said)
        self.assertIn("removed the builds of 1 checkout", said)
        self.assertEqual(self.left(), {THEIRS})
        self.assertTrue((self.target / cs.CHECKOUTS / cs.SWEPT).exists())

    def test_what_cannot_be_removed_is_still_written_down(self):
        self.build("debug", "part", THEIRS, "theirs", days=40)
        self.mark("theirs", 40)
        with mock.patch.object(cs, "remove", side_effect=PermissionError("not yours")):
            with redirect_stderr(io.StringIO()) as said:
                self.assertEqual(self.sweep(), (set(), 0, True))
        self.assertIn("not yours", said.getvalue())
        self.assertTrue((self.target / cs.CHECKOUTS / "theirs").exists())
        self.assertEqual(self.sweep()[0], {"theirs"})
        self.assertEqual(self.left(), set())

    def test_a_link_is_removed_and_not_what_it_leads_to(self):
        self.build("debug", "part", THEIRS, "theirs", days=40)
        elsewhere = self.root / "elsewhere"
        elsewhere.mkdir()
        (elsewhere / "kept").write_text("x")
        (self.target / f"debug/build/linked-{THEIRS}").symlink_to(elsewhere)
        self.sweep()
        self.assertEqual(self.left(), set())
        self.assertTrue((elsewhere / "kept").exists())

    def test_nothing_a_link_leads_out_to_is_removed(self):
        # Every directory on the way to a file it removes, put elsewhere with a link left for it.
        triple = "wasm32-unknown-unknown"
        ways = [triple, f"{triple}/debug", cs.CHECKOUTS]
        ways += [f"{triple}/debug/{place}" for place in (*cs.PLACES, cs.UNITS)]
        for number, way in enumerate(ways):
            with self.subTest(way):
                self.target = self.root / f"target{number}"
                self.build(f"{triple}/debug", "part", THEIRS, "theirs", days=40)
                self.file(f"{triple}/debug/examples/part-{THEIRS}")
                self.mark("theirs", 40)
                elsewhere = self.root / f"elsewhere{number}"
                (self.target / way).rename(elsewhere)
                (self.target / way).symlink_to(elsewhere)
                kept = sorted(elsewhere.rglob("*"))
                self.sweep()
                self.assertEqual(sorted(elsewhere.rglob("*")), kept)

    def test_a_mark_another_clean_up_removed_first_is_no_error(self):
        self.mark("theirs", days=40)
        said = cs.marked(self.target)
        self.assertEqual(len(said), 1)
        for name in said:
            (self.target / cs.CHECKOUTS / name).unlink()
        with mock.patch.object(cs, "marked", return_value=said):
            self.sweep()

    def test_a_target_that_is_a_link_itself_is_looked_through(self):
        self.build("debug", "part", THEIRS, "theirs", days=40)
        self.mark("theirs", days=40)
        (self.root / "named").symlink_to(self.target)
        with mock.patch.object(self, "target", self.root / "named"):
            self.assertIn("removed the builds of 1 checkout", self.run_main())
        self.assertEqual(self.left(), set())

    def test_a_record_that_is_no_hash_removes_nothing(self):
        self.build("debug", "part", OURS, None)
        self.written(self.file(f"debug/{cs.UNITS}/part", "/gone\n"), 40)
        self.assertEqual(self.sweep(), (set(), 0, True))
        self.assertEqual(self.left(), {OURS})

    def run_main(self, days: str | None = None) -> str:
        env = {} if days is None else {"LJOS_SETS_KEPT_DAYS": days}
        said = io.StringIO()
        with mock.patch.dict(os.environ, env), redirect_stdout(said), redirect_stderr(said):
            if days is None:
                os.environ.pop("LJOS_SETS_KEPT_DAYS", None)
            self.assertEqual(cs.main(["checkout_sets.py", str(self.target)]), 0)
        return said.getvalue()

    def test_it_says_what_it_removed_and_when_it_last_looked(self):
        self.build("debug", "part", THEIRS, "theirs")
        self.mark("ours", 0)
        (self.root / "theirs/scripts/workspace-rustc").unlink()
        self.assertIn("removed the builds of 1 checkout gone or unused for 14 days", self.run_main())
        self.assertTrue((self.target / cs.CHECKOUTS / cs.SWEPT).exists())
        self.assertEqual(self.run_main(), "")

    def test_the_days_are_a_number(self):
        self.mark("ours", 0)
        self.assertEqual(self.run_main("3"), "")
        with self.assertRaisesRegex(SystemExit, "not a number of days"):
            self.run_main("soon")

    def test_off_removes_nothing(self):
        self.build("debug", "part", THEIRS, "theirs", days=40)
        self.assertEqual(self.run_main("off"), "")
        self.assertEqual(self.left(), {THEIRS})


if __name__ == "__main__":
    unittest.main()
