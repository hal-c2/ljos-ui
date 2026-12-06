#!/usr/bin/env python3
# Sources: diff.py (what it pairs); scenes.json (the scene names).
"""The pairing diff.py makes of two directories of pictures.

    python3 -I tools/liquid-glass-reference/test_diff.py

Needs no Pillow: only names are read.
"""

from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import diff  # noqa: E402

SCENES = {"stripes": {}, "ramp": {}}


class Pairs(unittest.TestCase):
    def test_a_diff_picture_written_into_an_input_directory_is_no_pair(self):
        with tempfile.TemporaryDirectory() as apple, tempfile.TemporaryDirectory() as ljos:
            a, b = Path(apple), Path(ljos)
            for d in (a, b):
                (d / "stripes-light.png").touch()
            # A run with --out set to Apple's directory left this behind.
            (a / "stripes-light.diff.png").touch()
            self.assertEqual(diff.pairs([a, b], SCENES), [("stripes", "light", "stripes-light")])

    def test_only_scenes_scenes_json_knows_are_paired_and_the_ramp_comes_first(self):
        with tempfile.TemporaryDirectory() as apple:
            a = Path(apple)
            for name in ("stripes-dark", "ramp-light", "notes-light", "README"):
                (a / f"{name}.png").touch()
            self.assertEqual(
                diff.pairs([a], SCENES),
                [("ramp", "light", "ramp-light"), ("stripes", "dark", "stripes-dark")],
            )

    def test_only_narrows_to_the_named_scenes(self):
        with tempfile.TemporaryDirectory() as apple:
            a = Path(apple)
            for name in ("stripes-dark", "ramp-light"):
                (a / f"{name}.png").touch()
            self.assertEqual(diff.pairs([a], SCENES, ["stripes"]), [("stripes", "dark", "stripes-dark")])


if __name__ == "__main__":
    unittest.main()
