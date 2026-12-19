"""Tests for ci-apt-install.sh against a stand-in /etc/apt and apt-get (mise run ci:test)."""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "ci-apt-install.sh"

# Records each call. Fails `install` when FAKE_APT_FAIL is set, with apt's status for a package
# it cannot find, and the first FAKE_APT_UPDATE_FAILS `update`s as a mirror part-way through a
# sync failed them (PR #1460, 2026-12-16).
FAKE_APT_GET = """#!/usr/bin/env bash
echo "$*" >> "$FAKE_APT_LOG"
while [ "$1" = -o ]; do shift 2; done
if [ "$1" = update ]; then
  updates=$(( $(cat "$FAKE_APT_LOG.updates" 2>/dev/null || echo 0) + 1 ))
  echo "$updates" > "$FAKE_APT_LOG.updates"
  if [ "$updates" -le "${FAKE_APT_UPDATE_FAILS:-0}" ]; then
    echo "E: Failed to fetch http://security.ubuntu.com/ubuntu/dists/resolute-security/universe/binary-amd64v3/Packages.xz  File has unexpected size (626692 != 626724). Mirror sync in progress?" >&2
    echo "E: Some index files failed to download. They have been ignored, or old ones used instead." >&2
    exit 100
  fi
fi
if [ "$1" = install ] && [ -n "${FAKE_APT_FAIL:-}" ]; then
  echo "E: Unable to locate package $3" >&2
  exit 100
fi
"""

UPDATE = "-o Acquire::Retries=3 update"


def install(*packages):
    return " ".join(["-o Acquire::Retries=3 install -y", *packages])


class CiAptInstall(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        root = Path(self.dir.name)
        self.apt = root / "apt"
        (self.apt / "sources.list.d").mkdir(parents=True)
        self.os_release = root / "os-release"
        self.os_release.write_text('NAME="Ubuntu"\nVERSION_CODENAME=resolute\nUBUNTU_CODENAME=resolute\n')
        self.log = root / "apt.log"
        fake = root / "apt-get"
        fake.write_text(FAKE_APT_GET)
        fake.chmod(0o755)
        self.env = {
            **os.environ,
            "APT_ROOT": str(self.apt),
            "OS_RELEASE": str(self.os_release),
            "APT_ARCH": "amd64",
            "SUDO": "",
            "APT_GET": str(fake),
            "FAKE_APT_LOG": str(self.log),
            # No test waits on a retry for real.
            "APT_UPDATE_PAUSE": "0",
        }

    def tearDown(self):
        self.dir.cleanup()

    def run_script(self, *args, **env):
        return subprocess.run(
            ["bash", str(SCRIPT), *args],
            env={**self.env, **env},
            capture_output=True,
            text=True,
        )

    def added(self):
        return self.apt / "sources.list.d" / "ci-ubuntu-archive.sources"

    def image_sources(self):
        return self.apt / "sources.list.d" / "ubuntu.sources"

    def calls(self):
        return self.log.read_text().splitlines() if self.log.exists() else []

    def test_microsoft_only_adds_the_release_sources(self):
        ms = self.apt / "sources.list.d" / "microsoft-prod.list"
        ms.write_text("deb [arch=amd64] https://packages.microsoft.com/ubuntu/26.04/prod resolute main\n")
        result = self.run_script("libfontconfig1-dev", "libasound2-dev")
        self.assertEqual(result.returncode, 0, result.stderr)
        sources = self.added().read_text()
        self.assertIn("URIs: http://archive.ubuntu.com/ubuntu\nSuites: resolute resolute-updates\n", sources)
        self.assertIn("URIs: http://security.ubuntu.com/ubuntu\nSuites: resolute-security\n", sources)
        self.assertEqual(sources.count("Components: main restricted universe multiverse"), 2)
        self.assertIn("no Ubuntu archive source", result.stderr)
        self.assertEqual(self.calls(), [UPDATE, install("libfontconfig1-dev", "libasound2-dev")])

    def test_microsoft_one_line_source_is_moved_aside(self):
        ms = self.apt / "sources.list.d" / "microsoft-prod.list"
        line = "deb [arch=amd64] https://packages.microsoft.com/ubuntu/26.04/prod resolute main\n"
        ms.write_text(line)
        self.image_sources().write_text("Types: deb\nURIs: http://azure.archive.ubuntu.com/ubuntu/\n")
        result = self.run_script("pkg-config")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(ms.exists())
        self.assertEqual((self.apt / "sources.list.d" / "microsoft-prod.list.disabled").read_text(), line)
        self.assertIn(f"::warning::moving aside {ms}", result.stderr)
        self.assertTrue(self.image_sources().exists())
        self.assertEqual(self.calls(), [UPDATE, install("pkg-config")])

    def test_microsoft_deb822_source_is_moved_aside(self):
        ms = self.apt / "sources.list.d" / "microsoft-prod.sources"
        ms.write_text(
            "Types: deb\nURIs: https://packages.microsoft.com/ubuntu/26.04/prod\n"
            "Suites: resolute\nComponents: main\n"
        )
        result = self.run_script("pkg-config")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(ms.exists())
        self.assertTrue((self.apt / "sources.list.d" / "microsoft-prod.sources.disabled").exists())
        self.assertIn(f"::warning::moving aside {ms}", result.stderr)
        # Moving it aside leaves no archive source, so the release's are added as before.
        self.assertTrue(self.added().exists())

    def test_commented_out_microsoft_line_is_left_alone(self):
        other = self.apt / "sources.list.d" / "other.list"
        other.write_text(
            "# deb https://packages.microsoft.com/ubuntu/26.04/prod resolute main\n"
            "deb http://azure.archive.ubuntu.com/ubuntu/ resolute main\n"
        )
        result = self.run_script("pkg-config")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(other.exists())
        self.assertNotIn("moving aside", result.stderr)

    def test_no_sources_at_all_adds_them(self):
        result = self.run_script("pkg-config")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(self.added().exists())

    def test_existing_ubuntu_sources_is_left_alone(self):
        self.image_sources().write_text("Types: deb\nURIs: http://azure.archive.ubuntu.com/ubuntu/\n")
        result = self.run_script("pkg-config")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.image_sources().read_text(), "Types: deb\nURIs: http://azure.archive.ubuntu.com/ubuntu/\n")
        self.assertFalse(self.added().exists())
        self.assertEqual(self.calls(), [UPDATE, install("pkg-config")])

    def test_a_mirror_list_naming_the_archive_counts(self):
        # As GitHub's images ship it: the source names a list, the list names the hosts.
        source = "Types: deb\nURIs: mirror+file:/etc/apt/apt-mirrors.txt\nSuites: resolute\n"
        self.image_sources().write_text(source)
        (self.apt / "apt-mirrors.txt").write_text(
            "http://azure.archive.ubuntu.com/ubuntu/\tpriority:1\nhttp://archive.ubuntu.com/ubuntu/\tpriority:2\n"
        )
        result = self.run_script("pkg-config")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(self.added().exists())
        self.assertEqual(self.calls(), [UPDATE, install("pkg-config")])

    def test_a_mirror_list_that_names_no_archive_does_not_count(self):
        self.image_sources().write_text("Types: deb\nURIs: mirror+file:/etc/apt/apt-mirrors.txt\n")
        (self.apt / "apt-mirrors.txt").write_text("https://mirror.example.org/ubuntu/\n")
        result = self.run_script("pkg-config")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(self.added().exists())

    def test_every_mirror_list_on_a_uris_line_is_read(self):
        # deb822's URIs takes a list: the archive in the first of two still counts.
        source = "Types: deb\nURIs: mirror+file:/etc/apt/apt-mirrors.txt mirror+file:/etc/apt/other-mirrors.txt\n"
        self.image_sources().write_text(source)
        (self.apt / "apt-mirrors.txt").write_text("http://archive.ubuntu.com/ubuntu/\n")
        (self.apt / "other-mirrors.txt").write_text("https://mirror.example.org/ubuntu/\n")
        result = self.run_script("pkg-config")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(self.added().exists())

    def test_a_comment_right_after_a_mirror_list_is_not_part_of_its_path(self):
        source = "Types: deb\nURIs: mirror+file:/etc/apt/apt-mirrors.txt#the runner's\n"
        self.image_sources().write_text(source)
        (self.apt / "apt-mirrors.txt").write_text("http://archive.ubuntu.com/ubuntu/\n")
        result = self.run_script("pkg-config")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(self.added().exists())

    def test_a_commented_out_mirror_list_does_not_count(self):
        source = "Types: deb\nURIs: https://mirror.example.org/ubuntu/ # mirror+file:/etc/apt/apt-mirrors.txt\n"
        self.image_sources().write_text(source)
        (self.apt / "apt-mirrors.txt").write_text("http://archive.ubuntu.com/ubuntu/\n")
        result = self.run_script("pkg-config")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(self.added().exists())

    def test_a_missing_mirror_list_does_not_count(self):
        self.image_sources().write_text("Types: deb\nURIs: mirror+file:/etc/apt/apt-mirrors.txt\n")
        result = self.run_script("pkg-config")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(self.added().exists())

    def test_empty_ubuntu_sources_does_not_count(self):
        self.image_sources().write_text("")
        (self.apt / "sources.list.d" / "microsoft-prod.list").write_text(
            "deb https://packages.microsoft.com/ubuntu/26.04/prod resolute main\n"
        )
        result = self.run_script("pkg-config")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Suites: resolute resolute-updates", self.added().read_text())
        self.assertEqual(self.image_sources().read_text(), "")

    def test_added_sources_count_on_a_second_run(self):
        self.assertEqual(self.run_script("pkg-config").returncode, 0)
        before = self.added().read_text()
        result = self.run_script("shellcheck")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertNotIn("no Ubuntu archive source", result.stderr)
        self.assertEqual(self.added().read_text(), before)

    def test_one_line_sources_list_counts(self):
        (self.apt / "sources.list").write_text(
            "deb http://azure.archive.ubuntu.com/ubuntu/ noble main universe\n"
        )
        result = self.run_script("pkg-config")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(self.added().exists())

    def test_commented_out_archive_line_does_not_count(self):
        (self.apt / "sources.list").write_text("# deb http://archive.ubuntu.com/ubuntu noble main\n")
        result = self.run_script("pkg-config")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(self.added().exists())

    def test_arm_uses_ports(self):
        result = self.run_script("pkg-config", APT_ARCH="arm64")
        self.assertEqual(result.returncode, 0, result.stderr)
        sources = self.added().read_text()
        self.assertNotIn("archive.ubuntu.com", sources)
        self.assertEqual(sources.count("URIs: http://ports.ubuntu.com/ubuntu-ports"), 2)

    def test_failed_install_fails_with_apts_status(self):
        result = self.run_script("libfontconfig1-dev", FAKE_APT_FAIL="1")
        self.assertEqual(result.returncode, 100)
        self.assertIn("Unable to locate package", result.stderr)

    def test_update_that_fails_once_is_tried_again_and_installs(self):
        result = self.run_script("pkg-config", FAKE_APT_UPDATE_FAILS="1")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), [UPDATE, UPDATE, install("pkg-config")])
        self.assertIn("Mirror sync in progress?", result.stderr)
        self.assertIn(
            "::warning::apt-get update failed with status 100 (attempt 1 of 5); "
            "a mirror may be mid-sync, trying again in 0s",
            result.stderr,
        )
        self.assertNotIn("giving up", result.stderr)

    def test_update_that_always_fails_ends_with_apts_status_after_the_last_attempt(self):
        result = self.run_script("pkg-config", FAKE_APT_UPDATE_FAILS="99", APT_UPDATE_ATTEMPTS="3")
        self.assertEqual(result.returncode, 100)
        # Nothing is installed from an index apt could not read.
        self.assertEqual(self.calls(), [UPDATE] * 3)
        self.assertIn("attempt 2 of 3", result.stderr)
        self.assertNotIn("attempt 3 of 3", result.stderr)
        self.assertIn("::error::apt-get update failed 3 times, the last with status 100; giving up", result.stderr)

    def test_update_is_tried_five_times_by_default(self):
        result = self.run_script("pkg-config", FAKE_APT_UPDATE_FAILS="4")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), [UPDATE] * 5 + [install("pkg-config")])

    def test_one_attempt_does_not_retry(self):
        result = self.run_script("pkg-config", FAKE_APT_UPDATE_FAILS="1", APT_UPDATE_ATTEMPTS="1")
        self.assertEqual(result.returncode, 100)
        self.assertEqual(self.calls(), [UPDATE])
        self.assertNotIn("::warning::apt-get update failed", result.stderr)

    def test_counts_with_a_leading_zero_are_decimal(self):
        # bash's arithmetic reads "08" as octal and fails; the script reads it as 8.
        result = self.run_script(
            "pkg-config", FAKE_APT_UPDATE_FAILS="2", APT_UPDATE_ATTEMPTS="08", APT_UPDATE_PAUSE="00"
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), [UPDATE] * 3 + [install("pkg-config")])
        self.assertIn("attempt 2 of 8", result.stderr)

    def test_attempts_that_are_not_a_count_are_a_usage_error(self):
        for attempts in ("0", "00", "two", "-1"):
            with self.subTest(attempts=attempts):
                result = self.run_script("pkg-config", APT_UPDATE_ATTEMPTS=attempts)
                self.assertEqual(result.returncode, 2)
                self.assertIn("APT_UPDATE_ATTEMPTS", result.stderr)
        result = self.run_script("pkg-config", APT_UPDATE_PAUSE="1m")
        self.assertEqual(result.returncode, 2)
        self.assertIn("APT_UPDATE_PAUSE", result.stderr)
        self.assertEqual(self.calls(), [])

    def test_no_codename_fails_before_apt(self):
        self.os_release.write_text('NAME="Ubuntu"\n')
        result = self.run_script("pkg-config")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("VERSION_CODENAME", result.stderr)
        self.assertEqual(self.calls(), [])

    def test_no_packages_is_a_usage_error(self):
        result = self.run_script()
        self.assertEqual(result.returncode, 2)
        self.assertEqual(self.calls(), [])


if __name__ == "__main__":
    unittest.main()
