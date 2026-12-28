#!/usr/bin/env python3
"""What a built program weighs, and where: `mise run bundle --report` and `mise run bench:size`.

    size_report.py report PROGRAM --stripped OUT --json FILE [--name N] [--profile P] [--target T]
                          [--rustc VERSION] [--top N]
        PROGRAM is built with its symbols. It is stripped into OUT, the program
        that ships. The report prints OUT's size, its size under gzip -9, its
        sections, and PROGRAM's symbols charged to crates and to families of
        crates. FILE gets the same as JSON (size.json).
    size_report.py check REPORT --budget FILE [--update]
        Fails when REPORT's stripped size is more than the budget's allowed
        growth over the budget's bytes. --update writes REPORT's size into the
        budget instead.
    size_report.py table REPORT...
        A Markdown table of several reports, for docs/BENCHMARKS.md.
    size_report.py total REPORT... --json FILE [--name N]
        The weight of a set of files that ship together (`bundle --dylib`: a
        program, the shared runtime and the standard library), one report
        each: their sizes and the sum. FILE gets it as JSON, with the sum in
        `bytes`, so `check` holds a set to a budget as it does one program.

A report also says what `.rodata` holds: its symbols by crate and its largest
objects one by one. A file a crate embeds (`include_bytes!`) is one object
there, so a pack of several MB shows by name, or as an anonymous constant of
that size when nothing names it.

Each symbol is charged to the first crate in its demangled path that is not
the standard library's or a container's (`core`, `alloc`, `std`, `hashbrown`,
`smallvec`), so `Vec<ljos_quick::Item>`'s methods count as ljos_quick's.
Symbols without a path go to buckets of their own: the unwind tables, the C of
SQLite, ring and QuickJS, anonymous constants, and other C. This is the method
of docs/research/14-tree-shaking.md's appendix, made a tool.

Only the standard library: the tasks need python3 already, and a Rust tool
would build before the program it measures.
"""

from __future__ import annotations

import argparse
import heapq
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from fractions import Fraction
from pathlib import Path

FORMAT = 1
# The symbol types of code (t), read-only data (r) and data (d) nm prints,
# local and global: what a crate puts in the program. Weak, common and
# undefined symbols are another object's or nobody's bytes.
SYMBOL_TYPES = "tTrRdD"
# The sections a report names one by one; the rest are summed. Code, its
# constants, the unwind tables Rust's panics need, and the relocations and
# relocated tables a position-independent program pays for in every process.
NAMED_SECTIONS = (".text", ".rodata", ".eh_frame", ".gcc_except_table", ".rela.dyn", ".data.rel.ro")
MB = 1_000_000
# How many of .rodata's largest objects a report keeps, one by one.
RODATA_LARGEST = 15

# Not crates of their own, or containers of another crate's types: the next
# path segment owns the symbol. The keywords are the words of `<impl Trait
# for Type>` and `<dyn Trait>` a path can start after.
STD = {
    "core", "alloc", "std", "hashbrown", "smallvec", "impl", "dyn", "for",
    "const", "mut", "as",
}

# Families answer "what would leaving this out save" (the note's section 3):
# each is a part a build could go without, so each is its own row. A crate
# matches the first family whose pattern matches its whole name.
FAMILIES = [
    ("dev tooling (CLI only)",
     r"(ljos_bdd|cucumber|gherkin|ljos_mcp_author|rmcp|schemars|ljos_bench|qml_fmt|ljos_fmt|qml_edit|ljos_edit"
     r"|ljos_test|ljos_dev|ljos_audit|ljos_fuzz|clap\w*|ljos_cli|ljos_drive|ljos_ratchet|qml_compare|ljos_child"
     r"|ljos_studio|ljos_design\w*|ljos_blocks|notify\w*|inotify\w*|ljos_facade_dev|ljos_style_sync)"),
    ("compiler / parser (malleable builds)",
     r"(ljos_compiler|qml_front|ljos_front|qml_syntax|ljos_syntax|qml_compat|qmltypes|qt_types|qt_signals|oxc\w*"
     r"|tree_sitter\w*|ljos_macros|logos\w*)"),
    ("3D + physics",
     r"(ljos_3d|ljos_quick3d\w*|rapier\w*|parry\w*|nalgebra\w*|ljos_physics|simba|gltf\w*|ljos_shader|naga\w*)"),
    ("video/audio codecs",
     r"(filmcraft\w*|symphonia\w*|ljos_media|cpal\w*|alsa\w*|pipewire\w*|rubato|\[ffmpeg\])"),
    ("pdf", r"(hayro\w*|pdf\w*|ljos_pdf)"),
    ("lottie / svg / vector",
     r"(ljos_lottie|resvg|usvg|tiny_skia\w*|vello\w*|kurbo|peniko|fearless_simd)"),
    ("images",
     r"(image\w*|zune\w*|png|jpeg\w*|gif|tiff|weezl|fdeflate|moxcms|exr|ravif|rav1e|avif\w*|qoi|kamadak_exif|half)"),
    ("gpu (wgpu)", r"(wgpu\w*|ash|gpu_alloc\w*|gpu_descriptor\w*|glow|khronos\w*)"),
    ("text + fonts",
     r"(ljos_text|skrifa|read_fonts|harfrust|swash|fontique|parley|icu\w*|unicode\w*|font\w*|ttf_parser|rustybuzz"
     r"|yeslogic\w*|ljos_i18n)"),
    ("dbus/a11y/platform/egui",
     r"(zbus\w*|zvariant\w*|accesskit\w*|atspi\w*|ljos_a11y|ljos_platform|winit|wayland\w*|x11\w*|smithay\w*|sctk"
     r"|xkb\w*|calloop|ljos_secrets|ljos_shell|egui\w*|epaint|emath|ecolor|ljos_egui|ljos_render|ljos_jni)"),
    ("net/tls/storage",
     r"(rustls\w*|ring|\[ring C\]|webpki\w*|tokio\w*|hyper\w*|reqwest|h2|http\w*|ureq|\[sqlite C\]|rusqlite"
     r"|ljos_localstorage|mio)"),
    ("script engine", r"(\[quickjs C\]|ljos_js|ljos_rquickjs\w*|rquickjs\w*)"),
    ("engine core (quick/controls/engine/reactive/ir/styles)",
     r"(ljos|ljos_engine|ljos_quick|ljos_controls|ljos_styles|ljos_style_manifest|ljos_reactive|ljos_ir"
     r"|ljos_runtime|ljos_host|ljos_route|ljos_positioning|ljos_timeline|ljos_jsonmodel|ljos_folderlistmodel"
     r"|ljos_xml|ljos_aot|ljos_facade_app|ljos_facade_aot|ljos_mcp_core)"),
    # What every Rust program carries; a symbol lands here only when no
    # crate of its own is in its path (`core::fmt::write`, a hash table of
    # integers).
    ("standard library", r"(core|alloc|std|hashbrown|smallvec|panic_unwind|unwind|std_detect|rustc_demangle|addr2line"
     r"|gimli|object|miniz_oxide|adler2?|memchr)"),
    ("unwind tables", r"\[unwind tables\]"),
]
FAMILY_RES = [(name, re.compile(rf"^{pattern}$")) for name, pattern in FAMILIES]
PATH_TOKEN = re.compile(r"(?<![:\w])([A-Za-z_][A-Za-z0-9_]*)::")
QUICKJS_C = re.compile(r"(JS_|js_|__JS|lre_|libregexp|libunicode|unicode_|lre)")


class Failure(Exception):
    """A report that cannot be made, or a budget that is broken: the message says which and why."""


# ---------------------------------------------------------------- attribution


def owner(name: str) -> str:
    """The crate, or the bucket, a symbol's bytes are charged to."""
    if name == "__FRAME_END__" or name.startswith("GCC_except_table"):
        return "[unwind tables]"
    if "::" in name:
        tokens = PATH_TOKEN.findall(name)
        crates = [t for t in tokens if t not in STD]
        if crates:
            return crates[0]
        return tokens[0] if tokens else "[C/other]"
    if name.startswith(("sqlite3", "yy_")):
        return "[sqlite C]"
    if name.startswith(("ring_core", "x25519", "ecp_")) or "nistz" in name:
        return "[ring C]"
    if QUICKJS_C.match(name):
        return "[quickjs C]"
    if name.startswith("anon."):
        return "[anon rodata/consts]"
    return "[C/other]"


def family(crate: str) -> str:
    for name, pattern in FAMILY_RES:
        if pattern.match(crate):
            return name
    return "other"


class Rodata:
    """What the symbols inside .rodata's addresses hold: bytes per owner and
    the largest objects. Read from the same `nm` lines as `attribute`, so a
    program is listed once."""

    def __init__(self, start: int, size: int, largest: int = RODATA_LARGEST):
        self.start, self.end, self.keep = start, start + size, largest
        self.size = size
        self.crates: dict[str, int] = {}
        self.heap: list[tuple[int, str]] = []

    def add(self, address: int, size: int, name: str, crate: str) -> None:
        if not self.start <= address < self.end:
            return
        self.crates[crate] = self.crates.get(crate, 0) + size
        # Smallest first, so the one a larger object pushes out is at the top;
        # the name breaks ties, so two reports of one program keep alike.
        item = (size, name)
        if len(self.heap) < self.keep:
            heapq.heappush(self.heap, item)
        elif item > self.heap[0]:
            heapq.heapreplace(self.heap, item)

    def result(self) -> dict:
        largest = sorted(self.heap, key=lambda i: (-i[0], i[1]))
        return {
            "bytes": self.size,
            "in_symbols": sum(self.crates.values()),
            "crates": dict(ranked(self.crates)),
            "largest": [{"name": name, "crate": owner(name), "bytes": size} for size, name in largest],
        }


def attribute(lines, types: str = SYMBOL_TYPES, rodata: Rodata | None = None) -> dict[str, int]:
    """Bytes per owner, from `nm -C -S --size-sort --defined-only` lines ("addr size type name").
    With RODATA, the symbols at .rodata's addresses are also counted there."""
    sizes: dict[str, int] = {}
    for line in lines:
        parts = line.rstrip("\n").split(" ", 3)
        if len(parts) < 4 or parts[2] not in types:
            continue
        try:
            size = int(parts[1], 16)
        except ValueError:
            continue
        crate = owner(parts[3])
        sizes[crate] = sizes.get(crate, 0) + size
        if rodata is not None:
            try:
                address = int(parts[0], 16)
            except ValueError:
                continue
            rodata.add(address, size, parts[3], crate)
    return sizes


def by_family(crates: dict[str, int]) -> dict[str, int]:
    families: dict[str, int] = {}
    for crate, size in crates.items():
        f = family(crate)
        families[f] = families.get(f, 0) + size
    return families


def ranked(sizes: dict[str, int]) -> list[tuple[str, int]]:
    """Largest first, then by name, so two reports of one program list alike."""
    return sorted(sizes.items(), key=lambda kv: (-kv[1], kv[0]))


# ---------------------------------------------------------------- sections


def elf_sections(path: str) -> dict[str, int]:
    """The bytes each section takes in the file, from the ELF section headers.

    A section that takes no file bytes (.bss, SHT_NOBITS) is left out: the
    report is about what is copied to a device.
    """
    sizes: dict[str, int] = {}
    for name, kind, _address, size in elf_headers(path):
        # SHT_NULL is the first header's placeholder; SHT_NOBITS takes no file bytes.
        if kind in (0, 8):
            continue
        sizes[name] = sizes.get(name, 0) + size
    return sizes


def elf_section(path: str, wanted: str) -> tuple[int, int] | None:
    """The address and size of the section named WANTED, or None."""
    for name, kind, address, size in elf_headers(path):
        if name == wanted and kind not in (0, 8):
            return address, size
    return None


def elf_headers(path: str) -> list[tuple[str, int, int, int]]:
    """Each section's name, type, address and size, from the ELF section headers."""
    with open(path, "rb") as f:
        ident = f.read(16)
        if len(ident) < 16 or ident[:4] != b"\x7fELF":
            raise Failure(f"{path} is not an ELF program: the size report reads Linux's and Android's programs only")
        wide = {1: False, 2: True}.get(ident[4])
        order = {1: "<", 2: ">"}.get(ident[5])
        if wide is None or order is None:
            raise Failure(f"{path} has an ELF class or byte order the size report does not know")
        if wide:
            f.seek(0x28)
            (shoff,) = struct.unpack(order + "Q", f.read(8))
            f.seek(0x3A)
            entsize, count, names_index = struct.unpack(order + "HHH", f.read(6))
            layout = order + "IIQQQQIIQQ"
        else:
            f.seek(0x20)
            (shoff,) = struct.unpack(order + "I", f.read(4))
            f.seek(0x2E)
            entsize, count, names_index = struct.unpack(order + "HHH", f.read(6))
            layout = order + "IIIIIIIIII"
        if shoff == 0:
            raise Failure(f"{path} has no section headers")
        header = struct.calcsize(layout)
        if entsize < header:
            raise Failure(f"{path}'s section headers are {entsize} bytes, fewer than an ELF header's {header}")

        def section(i: int):
            f.seek(shoff + i * entsize)
            data = f.read(header)
            if len(data) < header:
                raise Failure(f"{path} ends inside its section headers")
            # name, type, flags, addr, offset, size, link, info, align, entsize
            return struct.unpack(layout, data)

        # More sections than a 16-bit count holds keep the count, or the
        # names' index, in the first header (the ELF gABI's extended numbering).
        first = section(0)
        if count == 0:
            count = first[5]
        if names_index == 0xFFFF:
            names_index = first[6]
        headers = [section(i) for i in range(count)]
        if not 0 < names_index < count:
            raise Failure(f"{path} names its sections in section {names_index}, which it does not have")
        names_header = headers[names_index]
        f.seek(names_header[4])
        names = f.read(names_header[5])
    out = []
    for name_at, kind, _flags, address, _offset, size, *_ in headers:
        end = names.find(b"\0", name_at)
        name = names[name_at:end if end >= 0 else len(names)].decode("utf-8", "replace")
        out.append((name, kind, address, size))
    return out


# ---------------------------------------------------------------- tools


def tool(kind: str, cross: str | None) -> list[str]:
    """The binutils program of KIND (nm, strip): the variable named after it (NM,
    STRIP) if set; for another machine's program (CROSS, its triple) the
    triple's own, else LLVM's, which reads every architecture; for this
    machine's, the system's before LLVM's, so that one machine's reports
    compare run after run."""
    given = os.environ.get(kind.upper())
    if given:
        return given.split()
    if cross:
        # Rust's triple first, then the one distributions name their binutils
        # by, which leaves out the vendor (aarch64-linux-gnu-strip).
        prefixes = [cross]
        short = cross.replace("-unknown-", "-", 1)
        if short != cross:
            prefixes.append(short)
        names = [f"{p}-{kind}" for p in prefixes] + [f"llvm-{kind}", kind]
    else:
        names = [kind, f"llvm-{kind}"]
    for name in names:
        found = shutil.which(name)
        if found:
            return [found]
    raise Failure(f"the size report needs {kind} (binutils or LLVM's llvm-{kind}) on PATH, or {kind.upper()} set to one")


def strip(program: str, out: str, cross: str | None) -> str:
    command = tool("strip", cross) + ["--strip-all", "-o", out, program]
    done = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, check=False)
    if done.returncode != 0:
        raise Failure(f"{' '.join(command)} failed:\n{done.stdout}")
    return command[0]


def symbols(program: str, cross: str | None, rodata: Rodata | None = None) -> tuple[dict[str, int], str]:
    command = tool("nm", cross) + ["-C", "-S", "--size-sort", "--defined-only", program]
    # A program of tens of MB has a few hundred thousand symbols: read as they come.
    with tempfile.TemporaryFile() as errors:
        with subprocess.Popen(command, stdout=subprocess.PIPE, stderr=errors, text=True, errors="replace",
                              env=dict(os.environ, LC_ALL="C")) as nm:
            crates = attribute(nm.stdout, rodata=rodata)
        if nm.returncode != 0:
            errors.seek(0)
            raise Failure(f"{' '.join(command)} failed:\n{errors.read().decode('utf-8', 'replace')}")
    if not crates:
        raise Failure(f"{program} has no symbols to attribute: build it unstripped (bundle --report does)")
    return crates, command[0]


def gzip_size(path: str) -> int:
    """Its size under `gzip -9`, as the note measures it; zlib's level 9 where gzip is missing."""
    gz = shutil.which("gzip")
    if gz:
        total = 0
        with open(path, "rb") as source, subprocess.Popen([gz, "-9", "-n", "-c"], stdin=source,
                                                          stdout=subprocess.PIPE) as run:
            assert run.stdout is not None
            for chunk in iter(lambda: run.stdout.read(1 << 20), b""):
                total += len(chunk)
        if run.returncode != 0:
            raise Failure(f"gzip -9 failed on {path}")
        return total
    import zlib  # noqa: PLC0415 - only where gzip is missing

    pack = zlib.compressobj(9, zlib.DEFLATED, 31)
    total = 0
    with open(path, "rb") as source:
        for chunk in iter(lambda: source.read(1 << 20), b""):
            total += len(pack.compress(chunk))
    return total + len(pack.flush())


# ---------------------------------------------------------------- report


def make_report(program: str, stripped: str, *, name: str, profile: str, target: str | None,
                cross: bool = False, rustc: str | None = None) -> dict:
    Path(stripped).parent.mkdir(parents=True, exist_ok=True)
    stripper = strip(program, stripped, target if cross else None)
    # Stripping moves no section, so the unstripped program's addresses are
    # the shipped one's.
    found = elf_section(program, ".rodata")
    rodata = Rodata(*found) if found else None
    crates, lister = symbols(program, target if cross else None, rodata)
    report = {
        "format": FORMAT,
        "name": name,
        "program": os.path.abspath(stripped),
        "profile": profile,
        "target": target or "host",
        "rustc": rustc,
        # Two strippers can leave a few bytes apart: a budget compares runs of one.
        "tools": {"strip": os.path.basename(stripper), "nm": os.path.basename(lister)},
        "bytes": {
            "stripped": os.path.getsize(stripped),
            "gzip9": gzip_size(stripped),
            "unstripped": os.path.getsize(program),
        },
        "sections": dict(ranked(elf_sections(stripped))),
        "symbols": {"types": SYMBOL_TYPES, "total": sum(crates.values())},
        "families": dict(ranked(by_family(crates))),
        "crates": dict(ranked(crates)),
    }
    if rodata is not None:
        report["rodata"] = rodata.result()
    return report


def mb(n: int) -> str:
    return f"{n / MB:.2f} MB"


def share(n: int, total: int) -> str:
    return f"{100 * n / total:5.1f} %" if total else "    - "


def render(report: dict, top: int) -> str:
    b = report["bytes"]
    lines = [
        f"{report['name']} ({report['profile']} profile, {report['target']})",
        f"  stripped    {b['stripped']:>12,} bytes  {mb(b['stripped'])}",
        f"  gzip -9     {b['gzip9']:>12,} bytes  {mb(b['gzip9'])}",
        f"  unstripped  {b['unstripped']:>12,} bytes  {mb(b['unstripped'])}",
        "",
        "sections of the stripped program",
    ]
    sections = report["sections"]
    rest = sum(v for k, v in sections.items() if k not in NAMED_SECTIONS)
    for name in NAMED_SECTIONS:
        if name in sections:
            lines.append(f"  {name:<18} {mb(sections[name]):>10}  {share(sections[name], b['stripped'])}")
    lines.append(f"  {'the rest':<18} {mb(rest):>10}  {share(rest, b['stripped'])}")
    total = report["symbols"]["total"]
    lines += ["", f"by family ({mb(total)} in symbols of types {report['symbols']['types']})"]
    for name, size in report["families"].items():
        lines.append(f"  {mb(size):>10}  {share(size, total)}  {name}")
    shown = list(report["crates"].items())[:top]
    lines += ["", f"by crate (the {len(shown)} largest of {len(report['crates'])})"]
    for name, size in shown:
        lines.append(f"  {mb(size):>10}  {share(size, total)}  {name}")
    rodata = report.get("rodata")
    if rodata:
        lines += ["", f"what .rodata holds ({mb(rodata['bytes'])}, {mb(rodata['in_symbols'])} of it in symbols)"]
        for name, size in list(rodata["crates"].items())[:10]:
            lines.append(f"  {mb(size):>10}  {share(size, rodata['bytes'])}  {name}")
        lines += ["", f"the largest in .rodata (the {len(rodata['largest'])} largest objects)"]
        for item in rodata["largest"]:
            lines.append(f"  {mb(item['bytes']):>10}  {share(item['bytes'], rodata['bytes'])}  {short(item['name'])}")
    return "\n".join(lines)


def short(name: str, width: int = 100) -> str:
    """A symbol's name cut to WIDTH: generic paths run to thousands of characters."""
    return name if len(name) <= width else name[:width - 1] + "…"


def largest_rodata(report: dict) -> str:
    """The largest object in .rodata and its size, or "-" for a report without them."""
    largest = (report.get("rodata") or {}).get("largest") or []
    if not largest:
        return "-"
    top = largest[0]
    return f"{short(top['name'], 60)} {mb(top['bytes'])}"


def load(path: str, what: str) -> dict:
    try:
        with open(path, encoding="utf-8") as f:
            data = json.load(f)
    except OSError as e:
        raise Failure(f"cannot read the {what} {path}: {e.strerror}") from e
    except json.JSONDecodeError as e:
        raise Failure(f"the {what} {path} is not JSON: {e}") from e
    if not isinstance(data, dict):
        raise Failure(f"the {what} {path} is not a JSON object")
    return data


def stripped_bytes(report: dict, path: str) -> int:
    size = report.get("bytes", {}).get("stripped") if isinstance(report.get("bytes"), dict) else None
    if not isinstance(size, int) or size <= 0:
        raise Failure(f"the report {path} has no stripped size (bytes.stripped)")
    return size


# ---------------------------------------------------------------- a set


def total(paths: list[str], *, name: str | None = None) -> dict:
    """The reports of the files of one set, and their sum. They must be of
    one build: a sum across profiles or machines means nothing."""
    if not paths:
        raise Failure("a total needs at least one report")
    reports = [(path, load(path, "report")) for path in paths]
    first_path, first = reports[0]
    for path, r in reports[1:]:
        for key in ("profile", "target"):
            if r.get(key) != first.get(key):
                raise Failure(
                    f"{path} was built for the {r.get(key)} {key} and {first_path} for {first.get(key)}: "
                    f"a set's files are of one build"
                )
    files = {}
    sums = {"stripped": 0, "gzip9": 0, "unstripped": 0}
    for path, r in reports:
        b = r.get("bytes") if isinstance(r.get("bytes"), dict) else {}
        stripped_bytes(r, path)
        files[r.get("name", path)] = {k: b.get(k, 0) for k in sums}
        for k in sums:
            sums[k] += b.get(k, 0)
    return {
        "format": FORMAT,
        "name": name or first.get("name", first_path),
        "profile": first.get("profile"),
        "target": first.get("target"),
        "rustc": first.get("rustc"),
        "bytes": sums,
        "files": files,
    }


def render_total(report: dict) -> str:
    b = report["bytes"]
    width = max(len(k) for k in report["files"])
    lines = [f"{report['name']} ({report['profile']} profile, {report['target']}), stripped and under gzip -9"]
    for name, sizes in report["files"].items():
        lines.append(f"  {name:<{width}}  {mb(sizes['stripped']):>10}  {mb(sizes['gzip9']):>10}  "
                     f"{share(sizes['stripped'], b['stripped'])}")
    lines.append(f"  {'the set':<{width}}  {mb(b['stripped']):>10}  {mb(b['gzip9']):>10}")
    return "\n".join(lines)


# ---------------------------------------------------------------- budget

# The minimal app's budget. bench:size names its other budgets' own (--app, --cli, --budget).
UPDATE_WITH = "mise run bench:size --update"


def another_programs(report: dict, report_path: str, budget: dict, budget_path: str) -> str | None:
    """What to say of a report of a program other than the budget's: two applications built for one
    profile and target differ in nothing else that a budget records."""
    app, name = budget.get("app"), report.get("name")
    if app is None or name is None or os.path.basename(app) == name:
        return None
    return f"{budget_path} is a budget for {app}, and {report_path} is a report of {name}"


def check(report_path: str, budget_path: str, update_with: str = UPDATE_WITH) -> tuple[bool, str]:
    """Whether the report is within its budget, and the sentence that says so; a failure names
    `update_with`, the command that measures this budget again."""
    report = load(report_path, "report")
    budget = load(budget_path, "budget")
    size = stripped_bytes(report, report_path)
    name = report.get("name", report_path)
    another = another_programs(report, report_path, budget, budget_path)
    if another:
        return False, f"{another}: the two do not compare"
    for key in ("profile", "target"):
        if budget.get(key) is not None and report.get(key) != budget.get(key):
            return False, (
                f"{budget_path} is a budget for the {budget[key]} {key}, and {report_path} was built for "
                f"{report.get(key)}: the two do not compare"
            )
    growth = Fraction(str(budget.get("growth_percent", 2)))
    allowed = budget.get("bytes")
    if not isinstance(allowed, int) or allowed <= 0:
        return False, (
            f"{budget_path} has no bytes to hold {name}'s {size} bytes to: measure the budget "
            f"({update_with}) and commit it"
        )
    change = Fraction(size - allowed, allowed) * 100
    how = f"{float(abs(change)):.2f} % {'over' if change > 0 else 'under'}" if change else "exactly"
    said = (
        f"{name} is {size} bytes stripped ({report.get('profile')}, {report.get('target')}), {how} "
        f"the budget of {allowed} bytes in {budget_path}, which allows {float(growth):g} % of growth"
    )
    was, now = budget.get("rustc"), report.get("rustc")
    if was and now and was != now:
        # A new compiler moves sizes by itself; say so, the bytes still count.
        said += f" (the budget was measured with {was}, this with {now})"
    if change > growth:
        return False, (
            f"{said}. If the growth is meant, say why in the commit that runs {update_with}"
        )
    return True, said


def update(report_path: str, budget_path: str) -> str:
    report = load(report_path, "report")
    size = stripped_bytes(report, report_path)
    try:
        budget = load(budget_path, "budget")
    except Failure:
        if os.path.exists(budget_path):
            raise
        budget = {}
    another = another_programs(report, report_path, budget, budget_path)
    if another:
        raise Failure(f"{another}: change the budget's app by hand if that is meant")
    for key in ("profile", "target"):
        if budget.get(key) is not None and report.get(key) != budget.get(key):
            raise Failure(
                f"{budget_path} is a budget for the {budget[key]} {key}, and {report_path} was built for "
                f"{report.get(key)}: change the budget's {key} by hand if that is meant"
            )
    was = budget.get("bytes")
    budget.update({
        "app": budget.get("app", report.get("name")),
        "profile": report.get("profile"),
        "target": report.get("target"),
        "measure": "stripped",
        "growth_percent": budget.get("growth_percent", 2),
        "bytes": size,
        "rustc": report.get("rustc"),
    })
    with open(budget_path, "w", encoding="utf-8") as f:
        json.dump(budget, f, indent=2)
        f.write("\n")
    return f"{budget_path}: {was if isinstance(was, int) else 'no'} bytes -> {size} bytes"


# ---------------------------------------------------------------- table


def table(paths: list[str], families: int = 3) -> str:
    rows = [
        "| App | Profile | Stripped | gzip -9 | .text | .rodata | Largest in .rodata | Unwind | Largest families |",
        "|---|---|---:|---:|---:|---:|---|---:|---|",
    ]
    for path in paths:
        r = load(path, "report")
        b, s = r["bytes"], r["sections"]
        unwind = s.get(".eh_frame", 0) + s.get(".eh_frame_hdr", 0) + s.get(".gcc_except_table", 0)
        largest = ", ".join(f"{k} {mb(v)}" for k, v in list(r["families"].items())[:families])
        rows.append(
            f"| {r['name']} | {r['profile']} | {mb(b['stripped'])} | {mb(b['gzip9'])} | {mb(s.get('.text', 0))} "
            f"| {mb(s.get('.rodata', 0))} | {largest_rodata(r)} | {mb(unwind)} | {largest} |"
        )
    return "\n".join(rows)


# ---------------------------------------------------------------- command line


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="size_report.py", description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    rep = commands.add_parser("report", help="strip a program and say what it weighs, and where")
    rep.add_argument("program", help="the program, built with its symbols")
    rep.add_argument("--stripped", required=True, help="where the stripped program goes")
    rep.add_argument("--json", required=True, help="where size.json goes")
    rep.add_argument("--name", help="the application's name (default: the program's)")
    rep.add_argument("--profile", default="small")
    rep.add_argument("--target", help="the target triple it was built for, which the report and a budget name it by")
    rep.add_argument("--cross", action="store_true",
                     help="it was built for another machine: strip and read it with --target's own tools")
    rep.add_argument("--rustc", help="the compiler that built it (rustc --version)")
    rep.add_argument("--top", type=int, default=25, help="how many crates the table lists")
    chk = commands.add_parser("check", help="compare a report with a budget")
    chk.add_argument("report")
    chk.add_argument("--budget", required=True)
    chk.add_argument("--update", action="store_true", help="write the report's size into the budget")
    chk.add_argument("--update-with", default=UPDATE_WITH,
                     help="the command that measures this budget again, which a failure names")
    tab = commands.add_parser("table", help="a Markdown table of reports")
    tab.add_argument("reports", nargs="+")
    tot = commands.add_parser("total", help="the sum of the reports of files that ship together")
    tot.add_argument("reports", nargs="+")
    tot.add_argument("--json", required=True, help="where the set's size.json goes")
    tot.add_argument("--name", help="the set's name (default: the first report's)")
    a = parser.parse_args(argv)
    try:
        if a.command == "report":
            report = make_report(a.program, a.stripped, name=a.name or Path(a.stripped).name,
                                 profile=a.profile, target=a.target, cross=a.cross, rustc=a.rustc)
            Path(a.json).parent.mkdir(parents=True, exist_ok=True)
            with open(a.json, "w", encoding="utf-8") as f:
                json.dump(report, f, indent=1)
                f.write("\n")
            print(render(report, a.top))
            print(f"\nwritten to {a.json}")
            return 0
        if a.command == "check":
            if a.update:
                print(update(a.report, a.budget))
                return 0
            ok, said = check(a.report, a.budget, a.update_with)
            print(said, file=sys.stdout if ok else sys.stderr)
            return 0 if ok else 1
        if a.command == "total":
            report = total(a.reports, name=a.name)
            Path(a.json).parent.mkdir(parents=True, exist_ok=True)
            with open(a.json, "w", encoding="utf-8") as f:
                json.dump(report, f, indent=1)
                f.write("\n")
            print(render_total(report))
            print(f"\nwritten to {a.json}")
            return 0
        print(table(a.reports))
        return 0
    except Failure as e:
        print(f"size report: {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
