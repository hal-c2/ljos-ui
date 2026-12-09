#!/usr/bin/env python3
"""Tests for artifact_files.py: python3 scripts/artifact_files_test.py"""

import io
import runpy
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

SCRIPT = str(Path(__file__).resolve().parent / "artifact_files.py")
artifact_files = runpy.run_path(SCRIPT, run_name="artifact_files")
main = artifact_files["main"]
LIST = artifact_files["LIST"]


def run(*argv):
    out, err = io.StringIO(), io.StringIO()
    with redirect_stdout(out), redirect_stderr(err):
        code = main(list(argv))
    return code, out.getvalue(), err.getvalue()


class ArtifactFilesTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        # As features-build lays out its artifact: programs at the top, the set in a
        # directory the zip holds last.
        (self.root / "features").write_bytes(b"x" * 10)
        (self.root / "set/packed-app/bin").mkdir(parents=True)
        (self.root / "set/packed-app/bin/packed-app").write_bytes(b"y" * 7)
        (self.root / "set/packed-app/lib/ljos").mkdir(parents=True)
        (self.root / "set/packed-app/lib/ljos/modules.json").write_text("{}")

    def tearDown(self):
        self.dir.cleanup()

    def test_a_whole_download_passes(self):
        self.assertEqual(run("write", str(self.root))[0], 0)
        code, out, err = run("check", str(self.root))
        self.assertEqual((code, err), (0, ""))
        self.assertIn("all 3 files", out)

    def test_the_list_names_each_file_with_its_size_and_not_itself(self):
        run("write", str(self.root))
        self.assertEqual(
            (self.root / LIST).read_text(),
            "10\tfeatures\n7\tset/packed-app/bin/packed-app\n2\tset/packed-app/lib/ljos/modules.json\n",
        )
        run("write", str(self.root))
        self.assertNotIn(LIST, (self.root / LIST).read_text())

    def test_a_download_cut_short_names_what_it_lacks_and_why(self):
        run("write", str(self.root))
        (self.root / "set/packed-app/bin/packed-app").unlink()
        (self.root / "set/packed-app/bin").rmdir()
        code, _, err = run("check", str(self.root))
        self.assertEqual(code, 1)
        self.assertIn("1 missing, first set/packed-app/bin/packed-app", err)
        self.assertIn("ended before it wrote the whole artifact", err)

    def test_a_file_written_in_part_is_named_with_both_sizes(self):
        run("write", str(self.root))
        (self.root / "set/packed-app/bin/packed-app").write_bytes(b"y" * 3)
        code, _, err = run("check", str(self.root))
        self.assertEqual(code, 1)
        self.assertIn("set/packed-app/bin/packed-app (3 of 7 bytes)", err)

    def test_a_download_without_the_list_is_not_the_artifact(self):
        code, _, err = run("check", str(self.root))
        self.assertEqual(code, 1)
        self.assertIn(f"has no {LIST}", err)
        self.assertIn("holds 3 files", err)

    def test_a_download_that_wrote_nothing_is_not_the_artifact(self):
        code, _, err = run("check", str(self.root / "absent"))
        self.assertEqual(code, 1)
        self.assertIn("holds 0 files", err)

    def test_files_the_download_adds_are_not_its_concern(self):
        run("write", str(self.root))
        (self.root / "extra").write_text("made after")
        self.assertEqual(run("check", str(self.root))[0], 0)

    def test_an_empty_directory_has_nothing_to_upload(self):
        empty = self.root / "empty"
        empty.mkdir()
        code, _, err = run("write", str(empty))
        self.assertEqual(code, 1)
        self.assertIn("holds no files", err)

    def test_a_mangled_list_says_which_line(self):
        run("write", str(self.root))
        (self.root / LIST).write_text("10\tfeatures\nnot a line\n")
        code, _, err = run("check", str(self.root))
        self.assertEqual(code, 1)
        self.assertIn(f"{LIST}:2 is not", err)


if __name__ == "__main__":
    unittest.main()
