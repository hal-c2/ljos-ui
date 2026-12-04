#!/usr/bin/env python3
"""Renames Ljós's Rust API away from "QML", from one explicit table.

Ljós's own types, macros and crates were named after the language Ljós first
ran. They are Ljós's now (docs/ARCHITECTURE.md, docs/DIALECT.md): `.ljos`
files, TypeScript, and Qt's QML as the way in. This script is the rename,
kept so it can be run again when main moves:

    git reset --hard <the commit before the output commit>
    python3 scripts/rename-qml.py            # rewrites the tree, then `mise run fmt`
    python3 scripts/rename-qml.py --check    # exits 1 while anything is left

It is idempotent: on a renamed tree it finds nothing. `--table` prints the
mapping as Markdown, `--files` lists what it would change and changes nothing.

Only the names in RENAMES change, each as a whole word, so `createQmlObject`,
`QtQml`, `qml6`, `qmldir`, `.qml`, `user-qml` and `qt_types` stay as written.
What stays on purpose is in KEPT (for the record and for `--table`), and the
paths it never opens are in SKIP_PREFIXES. A file whose first lines hold
`rename-qml: keep-file` is never rewritten: that is how the deprecated names
kept for one release (the `deprecated` modules and the shim crates) survive a
rerun. Lines between `rename-qml: keep-start` and `rename-qml: keep-end`
are kept the same way, for an old name that has to sit beside new code
(a proc macro lives at its crate's root; a deprecated method in its impl).
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

# (old, new, what it is). Whole-word, case-sensitive.
RENAMES: list[tuple[str, str, str]] = [
    # Crates. Each old name stays as a shim crate for one release.
    ("qml_syntax", "ljos_syntax", "crate: the parser's face (oxc fork's markup mode)"),
    ("qml_front", "ljos_front", "crate: discover, scope, names, TypeOracle"),
    ("qml_fmt", "ljos_fmt", "crate: the formatter behind `ljos fmt`"),
    ("qml_edit", "ljos_edit", "crate: structured edits, rebase, tree diff"),
    # Native types: ljos_engine, ljos_web, ljos_macros and the `ljos` facade.
    ("QmlObject", "LjosObject", "trait + derive: a native object (TypeScript already calls it LjosObject)"),
    ("QmlType", "LjosType", "trait: a native type's static meta"),
    ("QmlValue", "LjosValue", "trait: converts to and from Value"),
    ("QmlList", "LjosList", "struct: a list property's value"),
    ("QmlListModel", "LjosListModel", "trait: a Rust list model"),
    ("QmlSingleton", "LjosSingleton", "trait: a native singleton"),
    ("QmlImplInfo", "LjosImplInfo", "trait: what #[ljos_impl] adds"),
    ("qml_impl", "ljos_impl", "attribute macro"),
    ("qml_impl_parts", "ljos_impl_parts", "ljos_macros internal"),
    ("qml_impl_info", "ljos_impl_info", "method behind LjosImplInfo"),
    ("qml_singleton", "ljos_singleton", "attribute macro"),
    ("derive_qml_object", "derive_ljos_object", "ljos_macros entry point"),
    ("QmlText", "ComponentText", "struct: text compiled at run time (Qt.createQmlObject)"),
    ("QmlTextError", "ComponentTextError", "struct"),
    ("QmlTextCompiler", "ComponentTextCompiler", "type alias"),
    ("set_qml_text_compiler", "set_component_text_compiler", "Engine method"),
    ("compile_qml_text", "compile_component_text", "ljos internal"),
    ("register_qml_type", "register_file_type", "Engine method: a component file as a type"),
    ("QmlView", "LjosView", "ljos_egui: a scene inside an egui Ui"),
    ("QmlFrontEnd", "LjosFrontEnd", "ljos_mcp_author internal"),
    # The markup tree (vendor/oxc_parser/src/qml, ours; re-exported by ljos_syntax::ast).
    ("QmlDocument", "LjosDocument", "AST"),
    ("QmlObject", "LjosObject", "AST (same word as the trait above)"),
    ("QmlMember", "LjosMember", "AST"),
    ("QmlBinding", "LjosBinding", "AST"),
    ("QmlBindingValue", "LjosBindingValue", "AST"),
    ("QmlImport", "LjosImport", "AST"),
    ("QmlImportSource", "LjosImportSource", "AST"),
    ("QmlPragma", "LjosPragma", "AST"),
    ("QmlQualifiedName", "LjosQualifiedName", "AST"),
    ("QmlTypeName", "LjosTypeName", "AST"),
    ("QmlPropertyDeclaration", "LjosPropertyDeclaration", "AST"),
    ("QmlSignalDeclaration", "LjosSignalDeclaration", "AST"),
    ("QmlSignalParameter", "LjosSignalParameter", "AST"),
    ("QmlInlineComponent", "LjosInlineComponent", "AST"),
    ("QmlEnumDeclaration", "LjosEnumDeclaration", "AST"),
    ("QmlEnumMember", "LjosEnumMember", "AST"),
    ("QmlParserReturn", "LjosParserReturn", "AST: what parse_qml returns"),
]

# The derive's helper attribute. `#[ljos(...)]`; the derive and #[ljos_impl]
# still read `#[qml(...)]` for one release (ljos_macros::is_ljos_attr).
ATTRIBUTE = (re.compile(r"#\[qml([(\]])"), r"#[ljos\1")

# Names that stay, and why. Not read by the code: the word-boundary match is
# what keeps them; this is the list the PR and `--table` show.
KEPT: list[tuple[str, str]] = [
    ("qml_compat, qmltypes, qml_compare, qt_types, qt_signals", "crates that exist for Qt compat mode and Qt parity"),
    ("ljos_design_qml", "writes QML files for Qt's tools"),
    ("`user-qml`, `dev-qml` cargo features; user_qml, qml_dirs, watch_qml_dirs, is_qml, UserQml, DevQml, NotQml, QmlFile, Code::QmlLjosSyntax, files::QML", "about `.qml` files on disk"),
    ("parse_qml, parse_qml_script, mod qml in the oxc fork; QML_GLOBALS", "the parser's QML language mode"),
    ("qml_types / QmlTypes in ljos_engine", "types read from component files"),
    ("QmlSpring, qml(), qml_curve, qml_list in ljos_design; mod qml, qml_name in ljos_3d", "QML text written for, or names read from, Qt Quick types"),
    ("qmldir, Qmldir, QmldirBlocks, read_qmldir, add_qmldir", "Qt's qmldir file format"),
    ("createQmlObject, QtQml, QQml*, qml6, qmltestrunner", "Qt's names"),
    ("__qml_* identifiers the macros generate", "hidden, and named in crates/ljos_cli/link/hot.txt's mangled symbols"),
    ("qml_name and other locals", "a local's name is not API"),
    ("MCP tools qml_check, qml_lint, qml_format, qml_edit_apply", "a tool's name is its wire protocol"),
]

TEXT_SUFFIXES = {
    ".rs", ".toml", ".lock", ".md", ".feature", ".py", ".sh", ".json", ".snap", ".yml", ".yaml", ".txt",
}

SKIP_PREFIXES = (
    ".github/",  # CI's workflows name no renamed item, and lanes do not touch them
    "corpus/",
    "third_party/",
    "docs/research/",  # dated reports, kept as written
    "docs/adr/",  # decisions as they were taken
    "docs/spikes/",
    "vendor/rquickjs",
    "vendor/accesskit",
    "vendor/QUICKJS.md",
    "vendor/ACCESSKIT.md",
    "crates/ljos_cli/link/",  # mangled symbols: rewritten by mangled(), not as words
    "scripts/rename-qml.py",
    "scripts/rename_qml_test.py",  # its fixture holds old names on purpose
    "Cargo.lock",  # cargo writes it again from the moved crates: see relock()
)

# Directories and files that move with the rename.
MOVES = [
    ("crates/qml_syntax", "crates/ljos_syntax"),
    ("crates/qml_front", "crates/ljos_front"),
    ("crates/qml_fmt", "crates/ljos_fmt"),
    ("crates/qml_edit", "crates/ljos_edit"),
    ("crates/ljos_macros/src/qml_impl.rs", "crates/ljos_macros/src/ljos_impl.rs"),
]

HOT_ORDER = "crates/ljos_cli/link/hot.txt"
KEEP_MARK = "rename-qml: keep-file"
KEPT_SPAN = re.compile(r"[^\n]*rename-qml: keep-start.*?rename-qml: keep-end[^\n]*", re.S)


def table() -> dict[str, str]:
    out: dict[str, str] = {}
    for old, new, _ in RENAMES:
        if out.setdefault(old, new) != new:
            raise SystemExit(f"{old} is renamed twice")
    return out


def word_pattern(names: dict[str, str]) -> re.Pattern[str]:
    # Longest first, so a name never stops at a shorter one's end; \b on both
    # sides keeps createQmlObject, QtQml and qml_impl_foo's neighbours whole.
    alternatives = "|".join(re.escape(n) for n in sorted(names, key=len, reverse=True))
    return re.compile(rf"(?<![A-Za-z0-9_])({alternatives})(?![A-Za-z0-9_])")


def mangled_pattern(names: dict[str, str]) -> re.Pattern[str]:
    # A mangled symbol writes an identifier as its length then its text, so a
    # name only matches with its own length in front: `9QmlObject`.
    alternatives = "|".join(
        re.escape(f"{len(n)}{n}") for n in sorted(names, key=len, reverse=True)
    )
    return re.compile(rf"(?<![0-9])({alternatives})")


def rewrite(text: str, names: dict[str, str], words: re.Pattern[str]) -> str:
    def one(part: str) -> str:
        part = words.sub(lambda m: names[m.group(1)], part)
        return ATTRIBUTE[0].sub(ATTRIBUTE[1], part)

    out, at = [], 0
    for kept_span in KEPT_SPAN.finditer(text):
        out.append(one(text[at : kept_span.start()]))
        out.append(kept_span.group(0))
        at = kept_span.end()
    out.append(one(text[at:]))
    return "".join(out)


def mangled(text: str, names: dict[str, str]) -> str:
    def one(m: re.Match[str]) -> str:
        old = m.group(1).lstrip("0123456789")
        new = names[old]
        return f"{len(new)}{new}"

    return mangled_pattern(names).sub(one, text)


def tracked(root: Path) -> list[str]:
    out = subprocess.run(
        ["git", "ls-files", "-z"], cwd=root, check=True, capture_output=True
    ).stdout
    return [p for p in out.decode().split("\0") if p]


def wanted(path: str) -> bool:
    if path.startswith(SKIP_PREFIXES):
        return False
    if path.startswith("mise-tasks/"):
        return True
    return Path(path).suffix in TEXT_SUFFIXES


def kept(text: str) -> bool:
    return KEEP_MARK in "\n".join(text.splitlines()[:5])


def move(root: Path, dry: bool) -> list[str]:
    done = []
    for old, new in MOVES:
        src, dst = root / old, root / new
        if not src.exists() or dst.exists():
            continue
        # A shim crate keeps the old directory: only the real crate moves.
        lib = src / "src" / "lib.rs"
        if lib.exists() and kept(lib.read_text()):
            continue
        done.append(f"{old} -> {new}")
        if not dry:
            subprocess.run(["git", "mv", old, new], cwd=root, check=True)
    return done


def relock(root: Path) -> None:
    """Has cargo write Cargo.lock for the renamed crates, compiling nothing.

    Rewriting the lock as text would leave it out of cargo's order and would
    rename the shim crates' own entries; `cargo metadata` resolves offline
    from what is already fetched. It reads every member, so filmcraft's
    submodule has to be checked out (`mise run setup`)."""
    subprocess.run(
        # rustup's cargo first, so the checkout's pinned toolchain writes it.
        [
            "mise", "exec", "--", "bash", "-c",
            'export PATH="$HOME/.cargo/bin:$PATH"; exec cargo metadata --offline --format-version 1',
        ],
        cwd=root,
        check=True,
        stdout=subprocess.DEVNULL,
    )


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--check", action="store_true", help="change nothing; exit 1 if anything is left")
    ap.add_argument("--files", action="store_true", help="list what would change; change nothing")
    ap.add_argument("--table", action="store_true", help="print the mapping as Markdown")
    ap.add_argument(
        "--no-fmt",
        action="store_true",
        help="skip `mise run fmt` (a longer name can rewrap a line; rustfmt sorts the new `use` lists)",
    )
    args = ap.parse_args()

    if args.table:
        print("| Was | Now | What |\n|---|---|---|")
        for old, new, what in RENAMES:
            print(f"| `{old}` | `{new}` | {what} |")
        print("| `#[qml(...)]` | `#[ljos(...)]` | the derive's helper attribute |")
        print("\n| Kept | Why |\n|---|---|")
        for what, why in KEPT:
            print(f"| {what} | {why} |")
        return 0

    root = Path(
        subprocess.run(
            ["git", "rev-parse", "--show-toplevel"], check=True, capture_output=True, text=True
        ).stdout.strip()
    )
    dry = args.check or args.files
    names = table()
    words = word_pattern(names)

    changed = move(root, dry)
    for path in tracked(root):
        if path == HOT_ORDER:
            file = root / path
            if not file.exists():
                continue
            text = file.read_text()
            new = mangled(text, names)
        elif wanted(path):
            # After a move, ls-files still lists the old path until it is read
            # from the index again; follow the move.
            file = root / path
            for old, new_dir in MOVES:
                if not file.exists() and path.startswith(old + "/"):
                    file = root / (new_dir + path[len(old):])
            if not file.is_file():
                continue
            try:
                text = file.read_text()
            except UnicodeDecodeError:
                continue
            if kept(text):
                continue
            new = rewrite(text, names, words)
        else:
            continue
        if new != text:
            changed.append(str(file.relative_to(root)))
            if not dry:
                file.write_text(new)

    if args.files or args.check:
        print("\n".join(changed))
    if args.check:
        return 1 if changed else 0
    if args.files:
        return 0
    print(f"rename-qml: {len(changed)} paths changed", file=sys.stderr)
    if changed:
        relock(root)
    if changed and not args.no_fmt:
        subprocess.run(["mise", "run", "fmt"], cwd=root, check=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
