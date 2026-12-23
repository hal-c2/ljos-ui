#!/usr/bin/env python3
"""Which scenarios of the feature files given build a program of their own, read from their steps.

    kept_programs.py keep programs|bundle <file>…
        the scenarios whose programs scripts/ci-features-build.sh keeps for a runner that builds
        nothing: a regular expression of their names (features:run -n), then the files they are
        in, one a line; nothing when no scenario builds one. `bundle` is the scenarios that run
        the bundle, whatever else they build, and `programs` the rest of those that build one
    kept_programs.py flags set|programs [--every-surface] <file>…
        the flags such steps give, each once

The steps are scripts/set-steps.txt's. A scenario counts as the runner sees it (cucumber's
expansion and crates/ljos_bdd/src/filter.rs): with its Background's steps, one for each row of an
outline's Examples, and only when its tags let CI's ledger run it, or, with --every-surface, a
ledger that has every surface.
"""

from __future__ import annotations

import argparse
import re
from dataclasses import dataclass, field
from pathlib import Path

# The steps that build a program, which mise-tasks/features/run reads too.
STEPS_FILE = Path(__file__).resolve().parent / "set-steps.txt"
KINDS = ("set", "programs", "bundle")


def read_steps(text: str) -> list[tuple[str, str]]:
    """The (kind, step) pairs of a list like STEPS_FILE. One it cannot read is an error: a step
    left out would have CI run scenarios whose programs nobody built."""
    steps = []
    for line in text.splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        kind, step = (*line.split(None, 1), "")[:2]
        step = step.strip()
        if kind not in KINDS or not step.endswith('"'):
            raise ValueError(f"{STEPS_FILE.name}: not a kind ({', '.join(KINDS)}) and a step up to its quote: {line}")
        steps.append((kind, step))
    if not steps:
        raise ValueError(f"{STEPS_FILE.name}: names no step")
    return steps


STEPS = read_steps(STEPS_FILE.read_text(encoding="utf-8"))

# As crates/ljos_bdd/src/filter.rs has them.
SURFACES = ("headless", "desktop", "android", "ios", "wgpu", "chromium")
# What CI's ledger provides: no compositor, phone or web engine is installed there.
CI_SURFACES = ("headless",)
# Tags that keep a scenario from a run whatever it provides.
NOT_RUN = {"backlog", "dropped", "blocked"}


def builds_a_program(line: str) -> bool:
    """Whether a line the author runs has the bundle build a program, as `builds_a_program` in
    crates/ljos_bdd/src/author/bundled.rs says."""
    words = line.split()
    return words[:1] == ["mise-tasks/bundle"] and not any(
        w in ("--dry", "--update-for") or w.startswith("--update-for=") for w in words[1:]
    )


@dataclass
class Scenario:
    name: str
    tags: set[str]
    # By kind, what the steps' quotes hold: a program's flags, the bundle's line.
    needs: dict[str, list[str]] = field(default_factory=dict)

    def runs(self, surfaces: tuple[str, ...]) -> bool:
        """Whether a ledger that provides `surfaces` runs it."""
        parked = NOT_RUN | {f"backlog-{surface}" for surface in surfaces}
        # CI builds with no table of Qt's types (LJOS_QT_TYPES=none); features:run's may have it.
        if surfaces == CI_SURFACES:
            parked.add("qt-table")
        asked = self.tags & set(SURFACES)
        return not self.tags & parked and (not asked or bool(asked & set(surfaces)))


def _needs(steps: list[str]) -> dict[str, list[str]]:
    needs: dict[str, list[str]] = {}
    for text in steps:
        for kind, step in STEPS:
            if text.startswith(step):
                given = text[len(step):].partition('"')[0]
                if kind != "bundle" or builds_a_program(given):
                    needs.setdefault(kind, []).append(given)
    return needs


_HEADER = re.compile(
    r"(Feature|Rule|Background|Scenario Outline|Scenario Template|Scenarios|Scenario|Examples|Example):\s*(.*)$"
)
_STEP = re.compile(r"(?:Given|When|Then|And|But|\*)\s+(.*)$")
_CELL = re.compile(r"((?:\\.|[^|\\])*)\|")
# The runner's own (cucumber's TEMPLATE_REGEX).
_PLACEHOLDER = re.compile(r"<([^>\s](?:[^>\s]?|[^>\t\n\r\v\f]*[^>\s]))>")


def _cells(row: str) -> list[str]:
    cells = _CELL.findall(row.strip()[1:])
    return [re.sub(r"\\(.)", lambda m: "\n" if m[1] == "n" else m[1], cell.strip()) for cell in cells]


@dataclass
class _Block:
    """A Background or a scenario as it is written, an outline not yet expanded."""

    name: str
    tags: set[str]
    before: list[str]
    steps: list[str] = field(default_factory=list)
    # Each Examples: its tags and its table's rows, the names first.
    examples: list[tuple[set[str], list[list[str]]]] = field(default_factory=list)

    def scenarios(self) -> list[Scenario]:
        if not self.examples:
            return [Scenario(self.name, self.tags, _needs(self.before + self.steps))]
        expanded = []
        for tags, table in self.examples:
            for row in table[1:]:
                values = dict(zip(table[0], row))
                fill = lambda text: _PLACEHOLDER.sub(lambda m: values.get(m[1], m[0]), text)
                steps = self.before + [fill(step) for step in self.steps]
                expanded.append(Scenario(fill(self.name), self.tags | tags, _needs(steps)))
        return expanded


def scenarios(text: str) -> list[Scenario]:
    """The scenarios of a feature file, as the runner has them."""
    blocks: list[_Block] = []
    feature_tags: set[str] = set()
    rule_tags: set[str] = set()
    feature_steps: list[str] = []
    rule_steps: list[str] = []
    tags: set[str] = set()
    # Where a step or a table's row read now belongs: nowhere above the first scenario.
    steps: list[str] | None = None
    table: list[list[str]] | None = None
    in_rule = False
    quote = None
    for raw in text.splitlines():
        line = raw.strip()
        if quote:
            if line.endswith(quote):
                quote = None
        elif steps is not None and line.startswith(('"""', "```")):
            quote = line[:3]
            if len(line) >= 6 and line.endswith(quote):
                quote = None
        elif not line or line.startswith("#"):
            continue
        elif line.startswith("@"):
            tags |= set(re.findall(r"@(\S+)", re.split(r"\s#", line)[0]))
        elif header := _HEADER.match(line):
            keyword, name = header[1], header[2]
            table = None
            if keyword == "Feature":
                feature_tags, steps = tags, None
            elif keyword == "Rule":
                rule_tags, rule_steps, steps, in_rule = tags, [], None, True
            elif keyword == "Background":
                steps = rule_steps if in_rule else feature_steps
            elif keyword in ("Examples", "Scenarios"):
                table = []
                if blocks:
                    blocks[-1].examples.append((tags, table))
            else:
                blocks.append(_Block(name, feature_tags | rule_tags | tags, feature_steps + rule_steps))
                steps = blocks[-1].steps
            tags = set()
        elif line.startswith("|"):
            if table is not None:
                table.append(_cells(line))
        elif table is None and steps is not None and (step := _STEP.match(line)):
            steps.append(step[1])
    return [scenario for block in blocks for scenario in block.scenarios()]


def _read(files: list[str], surfaces: tuple[str, ...]) -> list[tuple[str, list[Scenario]]]:
    return [
        (file, [s for s in scenarios(Path(file).read_text(encoding="utf-8")) if s.needs and s.runs(surfaces)])
        for file in files
    ]


def keep(kind: str, files: list[str]) -> list[str]:
    """What `keep` prints."""

    def kept(scenario: Scenario) -> bool:
        if kind == "bundle":
            return "bundle" in scenario.needs
        return "programs" in scenario.needs and "bundle" not in scenario.needs

    names: list[str] = []
    holding = []
    for file, found in _read(files, CI_SURFACES):
        mine = [s.name for s in found if kept(s)]
        if mine:
            holding.append(file)
            names += mine
    if not names:
        return []
    # Escaped by hand: the runner's regular expressions refuse the escaped spaces re.escape makes.
    escaped = [re.sub(r"[\\.+*?()|\[\]{}^$]", r"\\\g<0>", name) for name in dict.fromkeys(names)]
    return [f"^({'|'.join(escaped)})$", *holding]


def flags(kind: str, files: list[str], surfaces: tuple[str, ...]) -> list[str]:
    """What `flags` prints."""
    found = (s for _, scenarios in _read(files, surfaces) for s in scenarios)
    return list(dict.fromkeys(given for s in found for given in s.needs.get(kind, ())))


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    command = commands.add_parser("keep")
    command.add_argument("kind", choices=("programs", "bundle"))
    command.add_argument("files", nargs="*")
    command = commands.add_parser("flags")
    command.add_argument("kind", choices=("set", "programs"))
    command.add_argument("--every-surface", action="store_true")
    command.add_argument("files", nargs="*")
    args = parser.parse_args(argv)
    if args.command == "keep":
        lines = keep(args.kind, args.files)
    else:
        lines = flags(args.kind, args.files, SURFACES if args.every_surface else CI_SURFACES)
    for line in lines:
        print(line)


if __name__ == "__main__":
    main()
