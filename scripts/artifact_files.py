#!/usr/bin/env python3
"""Lists what a directory holds before it is uploaded as an artifact, and checks a
download against that list.

    write DIR   lists every file below DIR, with its size, in DIR/artifact-files.txt
    check DIR   says what of that list DIR lacks, or holds at another size, and exits 1;
                exits 0 when DIR holds all of it

actions/download-artifact can end its step with success before it has written every
file of the artifact. On run 48264578059 its log stopped at "Starting download" and
never said "Artifact download completed successfully"; the next step found no
set/packed-app/bin/, which the artifact held, being the last directory of the zip. A
job that went on would fail later, on whichever file a step reached first, with
nothing saying the download was cut short. So the job that uploads writes the list,
and each job that downloads checks it before it runs anything.

The list goes beside the files rather than as a hidden file, which upload-artifact
leaves out.
"""

import sys
from pathlib import Path

LIST = "artifact-files.txt"


class Failure(Exception):
    pass


def files_below(root):
    """Every file below ROOT but the list, as (path relative to ROOT, size), sorted."""
    found = []
    for path in root.rglob("*"):
        if path.is_file():
            relative = path.relative_to(root).as_posix()
            if relative != LIST:
                found.append((relative, path.stat().st_size))
    return sorted(found)


def write(root):
    if not root.is_dir():
        raise Failure(f"{root} is not a directory")
    lines = [f"{size}\t{path}\n" for path, size in files_below(root)]
    if not lines:
        raise Failure(f"{root} holds no files to list")
    (root / LIST).write_text("".join(lines))
    print(f"{root / LIST}: {len(lines)} files")


def read(listed):
    wanted = []
    for number, line in enumerate(listed.read_text().splitlines(), 1):
        size, tab, path = line.partition("\t")
        if not tab or not size.isdigit() or not path:
            raise Failure(f"{listed}:{number} is not `<size>\\t<path>`: {line!r}")
        wanted.append((path, int(size)))
    return wanted


def check(root):
    listed = root / LIST
    # Where the download stopped decides what is there; it says nothing about the
    # files the job then runs.
    cut_short = (
        "actions/download-artifact ended before it wrote the whole artifact (its log "
        "then lacks \"Artifact download completed successfully\"); the artifact holds "
        "them, so a rerun of this job downloads it again"
    )
    if not listed.is_file():
        held = len(files_below(root)) if root.is_dir() else 0
        raise Failure(
            f"{root} has no {LIST}, so it is not all of the artifact: it holds {held} "
            f"files. {cut_short}"
        )
    wanted = read(listed)
    missing = []
    short = []
    for path, size in wanted:
        file = root / path
        if not file.is_file():
            missing.append(path)
        elif file.stat().st_size != size:
            short.append(f"{path} ({file.stat().st_size} of {size} bytes)")
    if missing or short:
        said = []
        if missing:
            said.append(f"{len(missing)} missing, first {missing[0]}")
        if short:
            said.append(f"{len(short)} at another size, first {short[0]}")
        raise Failure(
            f"{root} lacks files of the artifact: of {len(wanted)} listed, "
            f"{'; '.join(said)}. {cut_short}"
        )
    print(f"{root}: all {len(wanted)} files of the artifact, at their sizes")


def main(argv):
    if len(argv) != 2 or argv[0] not in ("write", "check"):
        print(__doc__, file=sys.stderr)
        return 2
    try:
        (write if argv[0] == "write" else check)(Path(argv[1]))
    except Failure as e:
        print(f"artifact_files: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
