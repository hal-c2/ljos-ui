#!/usr/bin/env python3
# Sources: diff.py (what it pairs); scenes.json (the scene names).
"""The pairing diff.py makes of two directories of pictures, and the sidebar
scene's measures.

    python3 -I tools/liquid-glass-reference/test_diff.py

Needs no Pillow: names are read, and the measures' pictures are painted here.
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


SIDEBAR = {"size": [720, 440]}
CLOSE = (255, 95, 87)


def picture(w: int, h: int, paint) -> "diff.Img":
    """A picture at logical pixels, painted by `paint(x, y)`, without Pillow."""
    img = object.__new__(diff.Img)
    img.w, img.h = w, h
    img.px = {(x, y): paint(x, y) for x in range(w) for y in range(h)}
    return img


def window(sidebar: int, tint, canvas, line_row: int, line, edge, close: tuple[float, float]):
    """A split view: a sidebar `sidebar` wide painted by `tint(x)`, its last
    column `edge`, a canvas with a line across it at `line_row`, and a close
    button of radius 6 centred at `close` (pixel centres are x + 0.5)."""

    def paint(x, y):
        if (x + 0.5 - close[0]) ** 2 + (y + 0.5 - close[1]) ** 2 <= 36:
            return CLOSE
        if x < sidebar - 1:
            return tint(x)
        if x == sidebar - 1:
            return edge
        return line if y == line_row else canvas

    return picture(720, 440, paint)


class Sidebar(unittest.TestCase):
    def test_an_opaque_sidebar_is_measured_where_its_colour_ends(self):
        grey = (238, 238, 238)
        img = window(144, lambda x: grey, (255, 255, 255), 52, (229, 229, 229), grey, (26, 26))
        m = diff.measure_sidebar(img, SIDEBAR)
        self.assertEqual(m["sidebar width (pt)"][0], 144)
        self.assertEqual(m["sidebar colour, below its rows"][0], grey)
        self.assertLess(m["… the backdrop showing through it (ΔE across)"][0], 0.5)
        self.assertEqual(m["sidebar's trailing column (the hairline)"][0], grey)
        self.assertEqual(m["detail canvas colour"][0], (255, 255, 255))
        self.assertEqual(m["toolbar band: row of the line under it (pt)"][0], 52)
        self.assertEqual(m["… that line's colour"][0], (229, 229, 229))
        self.assertEqual(m["close button's centre (pt)"][0], "(26.0, 26.0)")

    def test_a_sidebar_the_backdrop_shows_through_keeps_its_hairline_apart(self):
        bars = lambda x: (255, 190, 190) if x < 90 else (255, 230, 190) if x < 180 else (245, 245, 190)
        line = (219, 219, 219)
        img = window(256, bars, (250, 250, 250), 44, line, (230, 230, 230), (16, 16))
        m = diff.measure_sidebar(img, SIDEBAR)
        self.assertEqual(m["sidebar width (pt)"][0], 256)
        self.assertGreater(m["… the backdrop showing through it (ΔE across)"][0], 10)
        self.assertEqual(m["sidebar's trailing column (the hairline)"][0], (230, 230, 230))
        self.assertEqual(m["toolbar band: row of the line under it (pt)"][0], 44)
        self.assertEqual(m["close button's centre (pt)"][0], "(16.0, 16.0)")

    def test_the_backdrops_red_bar_through_the_sidebar_is_no_close_button(self):
        # The first bar, #cc6666, seen unchanged through a clear sidebar under
        # the title band, where the close button is looked for.
        bars = lambda x: (204, 102, 102) if x < 90 else (204, 204, 102)
        img = window(256, bars, (250, 250, 250), 44, (219, 219, 219), (230, 230, 230), (16, 16))
        m = diff.measure_sidebar(img, SIDEBAR)
        self.assertEqual(m["close button's centre (pt)"][0], "(16.0, 16.0)")

    def test_the_red_bar_lightened_by_glass_is_no_close_button(self):
        for w in (0.0, 0.25, 0.5, 0.75):
            bar = tuple(round(v + (255 - v) * w) for v in (204, 102, 102))
            self.assertFalse(diff.is_close_red(bar), bar)
        self.assertTrue(diff.is_close_red(CLOSE))

    def test_a_window_without_a_line_under_its_band_says_so(self):
        grey = (40, 40, 40)
        img = window(144, lambda x: grey, (35, 35, 35), -1, None, grey, (26, 26))
        m = diff.measure_sidebar(img, SIDEBAR)
        self.assertEqual(m["toolbar band: row of the line under it (pt)"][0], "none")


if __name__ == "__main__":
    unittest.main()
