#!/usr/bin/env python3
"""Removes, from a target directory several checkouts build into, the builds of the workspace's own
crates that a checkout has no more use for:
python3 scripts/checkout_sets.py <target> [<build directory>]

Each checkout has its own there (own_crates, mise-tasks/_lib/env.sh), and cargo removes none. A
checkout's are removed when it is gone, or when no task ran in it for LJOS_SETS_KEPT_DAYS days (14).
They are a cache: a checkout that comes back builds those crates once more. Where cargo keeps the
intermediate files apart from the target (build.build-dir), they are what is removed, there.

What it goes by, both written while building:
  <profile>/ljos-units/<hash>    the checkout (its path) whose build cargo gave that hash, by
                                 scripts/workspace-rustc
  <target>/ljos-checkouts/<sum>  the same path, written again whenever a task runs there (env.sh)

What is not written down stays: dependencies, builds from before this, another project's files. A
profile's directory that a cargo is building in is left for the next time."""

from __future__ import annotations

import fcntl
import os
import re
import shutil
import sys
import time
from contextlib import contextmanager
from pathlib import Path

UNITS = "ljos-units"
CHECKOUTS = "ljos-checkouts"
SWEPT = ".swept"
# Every lock a cargo of any version holds while it reads or writes a profile's directory.
LOCKS = (".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock")
# Where a build's hash is in a name, the fingerprints first: cargo takes a build whose fingerprint
# is gone for one to make, whatever else of it is left when this is stopped half-way.
PLACES = (".fingerprint", "deps", "examples", "build", "incremental")
HASH = re.compile(r"[0-9a-f]{16}")
IN_NAME = re.compile(r"-([0-9a-f]{16})(?=\.|$)")
DAY = 24 * 60 * 60
# When a checkout was used that nothing here says it of: no number of days ago.
NOT_KNOWN = float("inf")


def kept_days(text: str | None) -> float:
    if not text:
        return 14
    if not re.fullmatch(r"[0-9]+", text):
        raise SystemExit(f"LJOS_SETS_KEPT_DAYS is {text}, not a number of days or off")
    return int(text)


def profiles(target: Path) -> list[Path]:
    """The directories of `target` with builds written down: <profile>, <triple>/<profile>. One a
    link leads to is not among them, as it need not be in `target`, and what is outside is not this
    script's to remove."""
    target = target.resolve()
    found = [*target.glob(f"*/{UNITS}"), *target.glob(f"*/*/{UNITS}")]
    return sorted(units.parent for units in found if units.is_dir() and units.resolve() == units)


def written(directory: Path) -> dict[str, tuple[str, float]]:
    """What each file of `directory` says, and when it was written."""
    said = {}
    for file in directory.iterdir() if directory.is_dir() else ():
        try:
            said[file.name] = (file.read_text().rstrip("\n"), file.stat().st_mtime)
        except (OSError, UnicodeDecodeError):
            continue
    return said


def last_used(target: Path, build: Path) -> dict[str, float]:
    """When each checkout was last used: a task ran there, or built something."""
    used: dict[str, float] = {}
    marks = marked(target)
    for said in [marks, *(written(profile / UNITS) for profile in profiles(target))]:
        for checkout, when in said.values():
            used[checkout] = max(when, used.get(checkout, 0))
    if build != target:
        ours = {checkout for checkout, _ in marks.values()}
        for profile in profiles(build):
            for checkout, when in written(profile / UNITS).values():
                # One that is not marked here may build into another target, and be marked in that.
                used[checkout] = max(when, used.get(checkout, 0)) if checkout in ours else NOT_KNOWN
    return used


def marked(target: Path) -> dict[str, tuple[str, float]]:
    if (target / CHECKOUTS).is_symlink():
        return {}
    return {name: said for name, said in written(target / CHECKOUTS).items() if name != SWEPT}


def is_gone(checkout: str) -> bool:
    # A checkout without the file builds none of these: it is at an older commit.
    return not os.path.exists(os.path.join(checkout, "scripts", "workspace-rustc"))


@contextmanager
def locked(profile: Path):
    """Holds cargo's locks of `profile`: False, holding none, when a cargo has one."""
    held = []
    try:
        for name in LOCKS:
            held.append(os.open(profile / name, os.O_RDWR | os.O_CREAT | os.O_CLOEXEC, 0o644))
            fcntl.flock(held[-1], fcntl.LOCK_EX | fcntl.LOCK_NB)
        yield True
    except BlockingIOError:
        yield False
    finally:
        for lock in held:
            os.close(lock)


def size(path: str) -> int:
    """The bytes removing `path` frees: none of a file that has another name, too."""
    status = os.lstat(path)
    return status.st_blocks * 512 if status.st_nlink == 1 else 0


def remove(entry: os.DirEntry) -> int:
    if not entry.is_dir(follow_symlinks=False):
        freed = size(entry.path)
        os.unlink(entry.path)
        return freed
    freed = sum(size(os.path.join(at, name)) for at, _, names in os.walk(entry.path) for name in names)
    shutil.rmtree(entry.path)
    return freed


def remove_builds(profile: Path, hashes: set[str]) -> int:
    """Removes the builds with these hashes from `profile`, and says how many bytes that freed."""
    freed = 0
    for place in PLACES:
        # As in profiles().
        if (profile / place).is_symlink() or not (profile / place).is_dir():
            continue
        with os.scandir(profile / place) as entries:
            doomed = [e for e in entries if (m := IN_NAME.search(e.name)) and m[1] in hashes]
        freed += sum(remove(entry) for entry in doomed)
    # Last, so that what an interrupted removal left is still known.
    for name in hashes:
        os.unlink(profile / UNITS / name)
    return freed


def sweep(target: Path, build: Path, days: float, now: float) -> tuple[set[str], int, bool]:
    """The checkouts whose builds were removed, the bytes freed, and whether no cargo was building in
    any of the directories."""

    def done_with() -> dict[str, bool]:
        used = last_used(target, build)
        return {checkout: is_gone(checkout) or now - when > days * DAY for checkout, when in used.items()}

    def doomed(profile: Path) -> dict[str, str]:
        done = done_with()
        return {
            name: checkout
            for name, (checkout, _) in written(profile / UNITS).items()
            if HASH.fullmatch(name) and done.get(checkout)
        }

    removed, freed, all_free = set(), 0, True
    for profile in dict.fromkeys([*profiles(target), *profiles(build)]):
        if not doomed(profile):
            continue
        try:
            with locked(profile) as ours:
                if not ours:
                    all_free = False
                    continue
                # Again: until now a task could run in one of them, and build. One that starts from
                # here on waits for the lock, and makes its builds again.
                builds = doomed(profile)
                freed += remove_builds(profile, set(builds))
                removed |= set(builds.values())
        except OSError as error:
            # Another user's, say. It is no reason to look again at the next build: that would find
            # the same, where a cargo that holds a lock is done by then.
            print(f"left the builds in {profile}: {error}", file=sys.stderr)
    # A mark goes last: it says of what is left in `build` that its checkout is idle.
    left = {c for p in [*profiles(target), *profiles(build)] for c, _ in written(p / UNITS).values()}
    done = done_with()
    for name, (checkout, _) in marked(target).items():
        if done.get(checkout) and checkout not in left:
            # Another task's clean-up may have been first.
            (target / CHECKOUTS / name).unlink(missing_ok=True)
    return removed, freed, all_free


def main(argv: list[str]) -> int:
    if len(argv) not in (2, 3):
        print("usage: checkout_sets.py <target> [<build directory>]", file=sys.stderr)
        return 2
    if os.environ.get("LJOS_SETS_KEPT_DAYS") == "off":
        return 0
    target, build = Path(argv[1]).resolve(), Path(argv[-1]).resolve()
    days = kept_days(os.environ.get("LJOS_SETS_KEPT_DAYS"))
    removed, freed, all_free = sweep(target, build, days, time.time())
    if removed:
        checkouts = "1 checkout" if len(removed) == 1 else f"{len(removed)} checkouts"
        print(
            f"removed the builds of {checkouts} gone or unused for {days:g} days from {build}: "
            f"{freed / 1e9:.1f} GB (LJOS_SETS_KEPT_DAYS sets the days, or off)"
        )
    if all_free:
        (target / CHECKOUTS / SWEPT).write_text("")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
