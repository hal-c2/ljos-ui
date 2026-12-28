"""Tests for ci-submodule.sh against a stand-in git that is refused (mise run ci:test)."""

import configparser
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "ci-submodule.sh"
GIT = shutil.which("git")

# Refuses the first FAKE_GIT_REFUSALS `submodule update`s as github.com refused PR #1947's
# (2026-12-26) and hands everything else to the real git, so a try that is let through is a real
# clone and trips over whatever an earlier one left. FAKE_GIT_LEAVES is what a refused try leaves
# behind: `gitdir`, a repository cut off part-way, or `files`, a work tree without one.
FAKE_GIT = """#!/usr/bin/env bash
if [ "$1 $2" = "submodule update" ]; then
  echo "$*" >> "$FAKE_GIT_LOG"
  path=${!#}
  if [ "$(wc -l < "$FAKE_GIT_LOG")" -le "${FAKE_GIT_REFUSALS:-0}" ]; then
    case "${FAKE_GIT_LEAVES:-}" in
      gitdir) mkdir -p ".git/modules/$path/objects/pack" && touch ".git/modules/$path/objects/pack/tmp_pack_x" ;;
      files) mkdir -p "$path" && echo half > "$path/half" ;;
    esac
    echo "Cloning into '$PWD/$path'..." >&2
    echo "fatal: unable to access 'https://example.org/$path/': The requested URL returned error: 403" >&2
    echo "fatal: clone of 'https://example.org/$path' into submodule path '$PWD/$path' failed" >&2
    echo "Failed to clone '$path' a second time, aborting" >&2
    exit 1
  fi
fi
exec "$REAL_GIT" "$@"
"""

PATH = "third_party/dep"
UPDATE = f"submodule update --init --checkout --depth 1 -- {PATH}"


class CiSubmodule(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        shared = tempfile.TemporaryDirectory()
        cls.addClassCleanup(shared.cleanup)
        root = Path(shared.name)
        bin_dir = root / "bin"
        bin_dir.mkdir()
        fake = bin_dir / "git"
        fake.write_text(FAKE_GIT)
        fake.chmod(0o755)
        # Nothing of the caller's git: a hook's GIT_DIR would point these at its repository.
        env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        cls.real_env = {
            **env,
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_NOSYSTEM": "1",
            # The submodules' upstreams are directories here, which git refuses by default.
            "GIT_CONFIG_COUNT": "1",
            "GIT_CONFIG_KEY_0": "protocol.file.allow",
            "GIT_CONFIG_VALUE_0": "always",
            **{f"GIT_{who}_{what}": "t@example.org" for who in ("AUTHOR", "COMMITTER") for what in ("NAME", "EMAIL")},
        }
        cls.env = {
            **cls.real_env,
            "PATH": f"{bin_dir}{os.pathsep}{env['PATH']}",
            "REAL_GIT": GIT,
            # No test waits on a retry for real.
            "SUBMODULE_PAUSE": "0",
        }
        cls.app = root / "app"
        cls.git(root, "init", "-q", str(cls.app))
        for name in ("dep", "other"):
            upstream = root / name
            cls.git(root, "init", "-q", str(upstream))
            (upstream / "file").write_text(name)
            cls.git(upstream, "add", "file")
            cls.git(upstream, "commit", "-qm", name)
            cls.git(cls.app, "submodule", "add", "-q", f"file://{upstream}", f"third_party/{name}")
        cls.git(cls.app, "commit", "-qm", "app")

    def setUp(self):
        self.new_checkout()

    def new_checkout(self):
        """As actions/checkout leaves one: the submodules' directories there and empty."""
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.dir = Path(directory.name)
        self.checkout = self.dir / "checkout"
        self.log = self.dir / "git.log"
        self.env = {**type(self).env, "FAKE_GIT_LOG": str(self.log)}
        self.git(self.dir, "clone", "-q", str(self.app), str(self.checkout))

    @classmethod
    def git(cls, cwd, *args):
        done = subprocess.run([GIT, *args], cwd=cwd, env=cls.real_env, capture_output=True, text=True)
        if done.returncode != 0:
            raise AssertionError(f"git {' '.join(args)}: {done.stderr}")
        return done.stdout

    def run_script(self, *args, **env):
        return subprocess.run(
            ["bash", str(SCRIPT), *args],
            cwd=self.checkout,
            env={**self.env, **env},
            capture_output=True,
            text=True,
        )

    def calls(self):
        return self.log.read_text().splitlines() if self.log.exists() else []

    def assert_fetched(self, name="dep"):
        path = f"third_party/{name}"
        self.assertEqual((self.checkout / path / "file").read_text(), name)
        # A leading space: checked out, at the commit recorded.
        self.assertEqual(self.git(self.checkout, "submodule", "status", "--", path)[0], " ")

    def test_a_fetch_that_works_is_made_once(self):
        result = self.run_script(PATH)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), [UPDATE])
        self.assertNotIn("::", result.stdout + result.stderr)
        self.assert_fetched()

    def test_a_fetch_refused_once_is_tried_again(self):
        result = self.run_script(PATH, FAKE_GIT_REFUSALS="1")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), [UPDATE] * 2)
        self.assertRegex(
            result.stderr,
            rf"::warning::fetching {PATH} from file://\S+/dep failed with status 1 \(attempt 1 of 5: "
            rf"fatal: unable to access '\S+': The requested URL returned error: 403\); trying again in 0s",
        )
        self.assertNotIn("giving up", result.stderr)
        self.assert_fetched()

    def test_a_fetch_always_refused_fails_with_gits_status_after_the_last_attempt(self):
        result = self.run_script(PATH, "third_party/other", FAKE_GIT_REFUSALS="99", SUBMODULE_ATTEMPTS="3")
        self.assertEqual(result.returncode, 1)
        # Nor is the next submodule tried.
        self.assertEqual(self.calls(), [UPDATE] * 3)
        self.assertIn("attempt 2 of 3", result.stderr)
        self.assertNotIn("attempt 3 of 3", result.stderr)
        self.assertRegex(
            result.stderr,
            rf"::error::fetching {PATH} from \S+ failed 3 times, the last with status 1 \(fatal: .*403\); giving up",
        )
        # What git said is in the log for every try.
        self.assertEqual(result.stdout.count("a second time, aborting"), 3)

    def test_a_half_made_clone_does_not_fail_the_next_try(self):
        for leaves in ("gitdir", "files"):
            with self.subTest(leaves=leaves):
                self.new_checkout()
                result = self.run_script(PATH, FAKE_GIT_REFUSALS="1", FAKE_GIT_LEAVES=leaves)
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertEqual(self.calls(), [UPDATE] * 2)
                self.assert_fetched()
                self.assertFalse((self.checkout / PATH / "half").exists())

    def test_the_real_git_fails_on_what_the_stand_in_leaves(self):
        # Else the test above would pass with nothing cleared.
        for leaves in ("gitdir", "files"):
            with self.subTest(leaves=leaves):
                self.new_checkout()
                env = {**self.env, "FAKE_GIT_REFUSALS": "1", "FAKE_GIT_LEAVES": leaves}
                tries = [
                    subprocess.run(["git", *UPDATE.split()], cwd=self.checkout, env=env, capture_output=True).returncode
                    for _ in range(2)
                ]
                self.assertNotIn(0, tries)

    def test_a_submodule_there_before_is_never_removed(self):
        self.git(self.checkout, *UPDATE.split())
        mine = self.checkout / PATH / "mine"
        mine.write_text("mine")
        result = self.run_script(PATH, FAKE_GIT_REFUSALS="1")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(mine.read_text(), "mine")

    def test_several_are_fetched_in_turn(self):
        result = self.run_script(PATH, "third_party/other", FAKE_GIT_REFUSALS="1")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), [UPDATE, UPDATE, UPDATE.replace(PATH, "third_party/other")])
        self.assert_fetched()
        self.assert_fetched("other")

    def test_five_tries_each_waiting_longer(self):
        bin_dir = self.dir / "bin"
        bin_dir.mkdir()
        sleep = bin_dir / "sleep"
        sleep.write_text('#!/usr/bin/env bash\necho "$1" >> "$FAKE_GIT_LOG.sleeps"\n')
        sleep.chmod(0o755)
        env = {k: v for k, v in self.env.items() if k != "SUBMODULE_PAUSE"}
        result = subprocess.run(
            ["bash", str(SCRIPT), PATH],
            cwd=self.checkout,
            env={**env, "PATH": f"{bin_dir}{os.pathsep}{env['PATH']}", "FAKE_GIT_REFUSALS": "4"},
            capture_output=True,
            text=True,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), [UPDATE] * 5)
        self.assertEqual(Path(f"{self.log}.sleeps").read_text().split(), ["30", "60", "90", "120"])

    def test_counts_with_a_leading_zero_are_decimal(self):
        result = self.run_script(PATH, FAKE_GIT_REFUSALS="1", SUBMODULE_ATTEMPTS="08", SUBMODULE_PAUSE="00")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("attempt 1 of 8", result.stderr)

    def test_a_usage_error_fetches_nothing(self):
        for args, env, says in (
            ((), {}, "usage"),
            (("third_party",), {}, "not a submodule"),
            (("no/such",), {}, "not a submodule"),
            ((PATH,), {"SUBMODULE_ATTEMPTS": "0"}, "SUBMODULE_ATTEMPTS"),
            ((PATH,), {"SUBMODULE_ATTEMPTS": "two"}, "SUBMODULE_ATTEMPTS"),
            ((PATH,), {"SUBMODULE_PAUSE": "1m"}, "SUBMODULE_PAUSE"),
        ):
            with self.subTest(args=args, env=env):
                result = self.run_script(*args, **env)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertIn(says, result.stderr)
        self.assertEqual(self.calls(), [])


class Modules(unittest.TestCase):
    def test_cargo_fetches_only_the_submodules_it_builds_from(self):
        # Who installs `ljos` from the repository's address, or bundles with it, has cargo fetch
        # every submodule but those with `update = none`.
        modules = configparser.ConfigParser()
        modules.read_string("\n".join(map(str.strip, (ROOT / ".gitmodules").read_text().splitlines())))
        workspace = (ROOT / "Cargo.toml").read_text()
        self.assertGreater(len(modules.sections()), 1)
        for name in modules.sections():
            module = modules[name]
            with self.subTest(path=module["path"]):
                built = f'path = "{module["path"]}/' in workspace
                self.assertEqual(module.get("update"), None if built else "none")

    def test_every_command_given_for_the_corpus_fetches_it(self):
        # Without `--checkout` git leaves out a submodule with `update = none`, and says nothing.
        told = subprocess.run(
            ["git", "grep", "-hE", "submodule update [-].*corpus/qtdoc"],
            cwd=ROOT, stdout=subprocess.PIPE, text=True, check=True,
        ).stdout.splitlines()
        self.assertEqual([line for line in told if "--checkout" not in line], [])


class Workflows(unittest.TestCase):
    def test_ci_fetches_every_submodule_through_the_script(self):
        # actions/checkout's own `submodules` is one `git submodule update` too.
        bare = re.compile(r"^[^#\n]*(git submodule|submodules:\s*['\"]?(true|recursive))", re.M)
        files = [*ROOT.glob(".github/workflows/*.yml"), *ROOT.glob(".github/actions/*/action.yml")]
        self.assertGreater(len(files), 1)
        for file in files:
            with self.subTest(file=file.name):
                self.assertIsNone(bare.search(file.read_text()))


if __name__ == "__main__":
    unittest.main()
