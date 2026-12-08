#!/usr/bin/env python3
"""What the Lottie JSON schema says of every file of a conformance corpus.

    lottie_schema.py <schema.json> <corpus dir>

Prints one line per Lottie file, its path under the corpus first, then
`valid` or `invalid <where>: <what>` (the first error by position, so the
line stays put while the file does), sorted by path: the schema.txt the gate
reads. The schema is the Lottie Animation Community's published one
(draft 2020-12), read with the `jsonschema` package.
"""

import json
import pathlib
import sys

try:
    import jsonschema
except ImportError:
    sys.exit(
        "lottie_schema.py: needs the Python package jsonschema (pip install jsonschema)"
    )


def where(error):
    path = "/".join(str(p) for p in error.absolute_path)
    return "/" + path


def leaves(error):
    if not error.context:
        yield error
    for sub in error.context:
        yield from leaves(sub)


def cause(error):
    """The part of a `oneOf` failure that says what is wrong.

    A shape or a layer is one of a dozen kinds told apart by `ty`, so a
    `oneOf` fails on the whole object, and every branch but the object's own
    kind fails only because `ty` is another kind's. The branch whose `ty`
    matched holds the cause. When no branch is told apart that way (a value
    that is one of a few constants), the `oneOf` itself is the cause.
    """
    if not error.context:
        return error
    depth = len(error.absolute_path) + 1
    branches = {}
    for sub in error.context:
        branches.setdefault(sub.relative_schema_path[0], []).append(sub)

    def other_kind(errors):
        return any(
            len(e.absolute_path) == depth and e.absolute_path[-1] == "ty"
            for sub in errors
            for e in leaves(sub)
        )

    own = [errs for errs in branches.values() if not other_kind(errs)]
    if not own or len(own) == len(branches):
        return error
    first = sorted(own[0], key=lambda e: [str(p) for p in e.absolute_path])[-1]
    return cause(first)


def said(error):
    """A failure among a few constants names them, not "any of the schemas"."""
    allowed = [e.validator_value for e in error.context if e.validator == "const"]
    if error.context and len(allowed) == len(error.context):
        return f"{error.instance!r} is not one of {', '.join(map(repr, allowed))}"
    return error.message


def main(argv):
    if len(argv) != 3:
        sys.exit(__doc__)
    schema = json.loads(pathlib.Path(argv[1]).read_text(encoding="utf-8"))
    corpus = pathlib.Path(argv[2])
    validator = jsonschema.Draft202012Validator(schema)
    lines = []
    for file in sorted(corpus.rglob("*.json")):
        if file.stem.endswith("-meta"):
            continue
        name = file.relative_to(corpus).as_posix()
        try:
            data = json.loads(file.read_text(encoding="utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as e:
            lines.append(f"{name} invalid not JSON: {e}")
            continue
        errors = sorted(
            validator.iter_errors(data),
            key=lambda e: [str(p) for p in e.absolute_path],
        )
        if not errors:
            lines.append(f"{name} valid")
            continue
        first = cause(jsonschema.exceptions.best_match(errors) or errors[0])
        message = " ".join(said(first).split())
        if len(message) > 160:
            message = message[:157] + "..."
        lines.append(f"{name} invalid {where(first)}: {message}")
    print("\n".join(lines))


if __name__ == "__main__":
    main(sys.argv)
