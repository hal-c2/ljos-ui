#!/usr/bin/env python3
"""What the build of an example downloads before it compiles anything: pictures, meshes and fonts
that are in no repository.

gallery-assets.py            which examples have such assets, and whether they are here
gallery-assets.py <id>...    download and unpack those of each, and put them where its build does;
                             an example with none passes, an id that is no example fails
gallery-assets.py --check <id>...
                             exit 1, naming what is missing, when an example's assets are not where
                             its build puts them; an example with none passes

corpus/assets.json says where they come from. `places` maps a directory of the example to one of
the archive; `beside` puts each file of `listed` (a source of the example's that names them, one a
line, each under `url`) in a directory of the example; `standin` links the whole as `downloaded`
beside the example's stand-ins, whose downloader says that is where it put them. The files are kept in LJOS_CORPUS_ASSETS,
default <target>/corpus-assets/<id>, and linked into corpus/qtdoc, as the example's own build would
copy them there. The links are excluded from the submodule's status."""
import json, os, re, shutil, subprocess, sys, urllib.parse, urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# Absolute, as cargo reads a relative CARGO_TARGET_DIR: the assets are linked
# into corpus/qtdoc, where a link to a relative path would point from the
# example's directory.
TARGET = os.path.abspath(os.environ.get("CARGO_TARGET_DIR") or os.path.join(ROOT, "target"))
CACHE = os.path.abspath(os.environ.get("LJOS_CORPUS_ASSETS") or os.path.join(TARGET, "corpus-assets"))
QTDOC = os.path.join(ROOT, "corpus", "qtdoc")


def fetch(url, to):
    """Whole or not at all: half a file is not one to use next time."""
    os.makedirs(os.path.dirname(to), exist_ok=True)
    with urllib.request.urlopen(url) as answer, open(to + ".part", "wb") as out:
        shutil.copyfileobj(answer, out)
    os.replace(to + ".part", to)


def link(directory, place, to):
    """`place`, of the example at `directory`, is `to`; git in the submodule does not see it."""
    path = os.path.join(directory, place)
    if os.path.islink(path):
        os.unlink(path)
    elif os.path.exists(path):
        sys.exit(f"{path} is there and is not a link: the example's own, not to be replaced")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    os.symlink(to, path)
    git_dir = subprocess.run(["git", "-C", QTDOC, "rev-parse", "--absolute-git-dir"], capture_output=True, text=True, check=True).stdout.strip()
    exclude = os.path.join(git_dir, "info", "exclude")
    os.makedirs(os.path.dirname(exclude), exist_ok=True)
    line = "/" + os.path.relpath(path, QTDOC)
    have = open(exclude).read().splitlines() if os.path.exists(exclude) else []
    if line not in have:
        with open(exclude, "a") as out:
            out.write(line + "\n")


def not_checked_out(directory):
    return (f"{os.path.relpath(directory, ROOT)} is not checked out: "
            "run `git submodule update --init --checkout corpus/qtdoc` (or `mise run setup`) first")


def names(directory, spec):
    if not os.path.exists(os.path.join(directory, spec["listed"])):
        sys.exit(not_checked_out(directory))
    with open(os.path.join(directory, spec["listed"])) as source:
        found = re.findall(r'^\s*"([^":]+\.\w+)",?\s*$', source.read(), re.M)
    if not found:
        sys.exit(f"{spec['listed']} names no files")
    return found


def missing(eid, directory, spec):
    """What of the example's assets is not where its build puts them. Its picture without them
    is another one: a view with no mesh is black, and a run of it measures nothing it draws."""
    if "listed" in spec:
        places = [os.path.join(spec["beside"], name) for name in names(directory, spec)]
    else:
        places = list(spec.get("places", {}))
    gone = [p for p in places if not os.path.exists(os.path.join(directory, p))]
    if spec.get("standin") and not os.path.isdir(os.path.join(ROOT, "corpus", "standins", eid, "downloaded")):
        gone.append(os.path.join("corpus", "standins", eid, "downloaded"))
    return gone


def listed(directory, spec, kept):
    found = names(directory, spec)
    for index, name in enumerate(found):
        file = os.path.join(kept, name)
        if not os.path.exists(file):
            print(f"{index + 1} of {len(found)}, {name}", flush=True)
            fetch(urllib.parse.urljoin(spec["url"], urllib.parse.quote(name)), file)
        link(directory, os.path.join(spec["beside"], name), file)


def archive(directory, spec, kept):
    done = os.path.join(kept, ".unpacked")
    if not os.path.exists(done):
        zip_file = os.path.join(kept, os.path.basename(urllib.parse.urlparse(spec["url"]).path))
        if not os.path.exists(zip_file):
            print(f"downloading {spec['url']}", flush=True)
            fetch(spec["url"], zip_file)
        without = spec.get("without", [])
        subprocess.run(["unzip", "-o", "-q", zip_file, "-d", kept] + (["-x"] + without if without else []), check=True)
        # Unpacked, the archive is the same again.
        os.unlink(zip_file)
        open(done, "w").close()
    for place, within in spec.get("places", {}).items():
        link(directory, place, os.path.join(kept, within))
    if spec.get("standin"):
        here = os.path.join(ROOT, "corpus", "standins", os.path.basename(kept), "downloaded")
        if os.path.islink(here):
            os.unlink(here)
        os.symlink(kept, here)


def main():
    assets = json.load(open(os.path.join(ROOT, "corpus", "assets.json")))
    examples = {e["id"]: e for e in json.load(open(os.path.join(ROOT, "corpus", "examples.json")))["examples"]}
    if len(sys.argv) == 1:
        for eid, spec in assets.items():
            here = os.path.isdir(os.path.join(CACHE, eid))
            print(f"{eid}: {'here' if here else 'not here'} ({spec['url']})")
        return
    if sys.argv[1] == "--check":
        bad = False
        for eid in sys.argv[2:]:
            if eid not in assets:
                continue
            directory = os.path.join(QTDOC, examples[eid]["dir"])
            if not os.path.isdir(directory):
                # Fetching its assets would not help: the example itself is not here.
                bad = True
                print(f"{eid}: {not_checked_out(directory)}", file=sys.stderr)
                continue
            gone = missing(eid, directory, assets[eid])
            if gone:
                bad = True
                print(f"{eid}: {len(gone)} of its downloaded assets are missing, {gone[0]} first; "
                      f"run `mise run gallery:assets {eid}` first", file=sys.stderr)
        sys.exit(1 if bad else 0)
    for eid in sys.argv[1:]:
        if eid not in examples:
            sys.exit(f"{eid} is not an example of corpus/examples.json")
        if eid not in assets:
            # As --check passes it: its build downloads nothing, so nothing is missing.
            print(f"{eid}: its build downloads nothing")
            continue
        directory = os.path.join(QTDOC, examples[eid]["dir"])
        kept = os.path.join(CACHE, eid)
        os.makedirs(kept, exist_ok=True)
        (listed if "listed" in assets[eid] else archive)(directory, assets[eid], kept)
        print(f"{eid}: {kept}")


if __name__ == "__main__":
    main()
