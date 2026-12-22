#!/usr/bin/env python3
"""Tests for ci_changes.py on a made-up workspace: python3 scripts/ci_changes_test.py"""

from __future__ import annotations

import io
import json
import re
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import ci_changes as cc  # noqa: E402

ROOT = "/w"


def package(name, deps=(), tests=1, doctest=True, path=None, test_features=None, no_default=False):
    """`deps` are names, or (name, kind) pairs, or ("path", dir) for a path outside members."""
    dependencies = []
    for d in deps:
        if isinstance(d, tuple) and d[0] == "path":
            dependencies.append({"name": d[1].rsplit("/", 1)[-1], "path": f"{ROOT}/{d[1]}"})
        elif isinstance(d, tuple):
            dependencies.append({"name": d[0], "kind": d[1], "path": f"{ROOT}/crates/{d[0]}"})
        else:
            dependencies.append({"name": d, "kind": None, "path": f"{ROOT}/crates/{d}"})
    targets = [{"kind": ["lib"], "test": True, "doctest": doctest}]
    targets += [{"kind": ["test"], "test": True}] * (tests - 1)
    return {
        "name": name,
        "manifest_path": f"{ROOT}/{path or 'crates/' + name}/Cargo.toml",
        "dependencies": dependencies,
        "targets": targets,
        "metadata": (
            {"ci": {k: v for k, v in (("test-features", test_features), ("test-no-default-features", no_default)) if v}}
            if test_features or no_default else None
        ),
    }


# The engine underneath; the runner and the desktop binary on top; a confined module crate
# that only the runner links; a leaf crate nothing links; the macros and the web crate
# that is built on wasm32 alone.
META = {
    "workspace_root": ROOT,
    "packages": [
        package("ljos_engine", deps=[("path", "vendor/rquickjs")], tests=5),
        package("ljos_quick", deps=["ljos_engine"], tests=3),
        package("ljos_quick3d", deps=["ljos_quick"]),
        package("ljos_bdd", deps=["ljos_quick", "ljos_quick3d"], tests=2),
        package("ljos_cli", deps=["ljos_quick", ("ljos_bdd", "dev")]),
        package("ljos_mcp_author", deps=["ljos_quick"]),
        package("ljos_mcp_core"),
        package("ljos_macros"),
        package("ljos_web", deps=["ljos_macros"]),
        package("ljos_fmt", doctest=False),
    ],
}

FEATURES = {
    "features/quick/text.feature": "Feature: t\n  Scenario: a\n  Scenario: b\n",
    "features/quick3d/view.feature": 'Feature: v\n  Scenario: a\n    Given """\n    import QtQuick3D\n    """\n',
    "features/quick/uses3d.feature": "Feature: u\n  Scenario: a\n    Given\n      import QtQuick3D 6.0\n",
    "features/desktop/window.feature": "@desktop\nFeature: w\n  Scenario: a\n",
    "features/quick/outline.feature": (
        "Feature: o\n  Scenario Outline: x <n>\n    Examples:\n      | n |\n      | 1 |\n      | 2 |\n      | 3 |\n"
    ),
}


def run(*paths, mode="pr", features=FEATURES):
    out, _ = cc.plan(mode, list(paths), cc.Workspace.from_metadata(META), features)
    return out


def tested(out):
    return {
        p.removeprefix("-p ").split(" --features ")[0]
        for s in out["tests"]
        for p in s["packages"].split(" -p ")
    }


def feature_files(out):
    return {f for s in out["features"] for f in s["files"].split()}


class Plans(unittest.TestCase):
    def test_docs_run_nothing(self):
        out = run("docs/ARCHITECTURE.md", "README.md", "docs/DIALECT.md")
        self.assertFalse(out["full"] or out["clippy"] or out["lint"] or out["acceptance"])
        self.assertEqual(out["tests"], [])
        self.assertEqual(out["features"], [])

    def test_engine_tests_its_dependents_and_every_feature(self):
        out = run("crates/ljos_engine/src/model.rs")
        self.assertFalse(out["full"])
        self.assertEqual(tested(out), set(cc.Workspace.from_metadata(META).dirs) - {"ljos_mcp_core", "ljos_fmt", "ljos_macros", "ljos_web"})
        self.assertEqual(feature_files(out), set(FEATURES))
        self.assertTrue(out["acceptance"])
        self.assertIn("-p ljos_engine", out["clippy_args"])
        self.assertFalse(out["wasm"])

    def test_a_feature_file_runs_alone_with_the_lint(self):
        out = run("features/quick/text.feature")
        self.assertEqual(feature_files(out), {"features/quick/text.feature"})
        self.assertTrue(out["lint"])
        self.assertFalse(out["clippy"])
        self.assertEqual(out["tests"], [])

    def test_a_file_running_a_set_program_runs_the_file_that_builds_them(self):
        features = dict(FEATURES)
        features[cc.SET_PROGRAMS] = 'Feature: r\n  Scenario: a\n    Given a program built with "--dylib"\n'
        features["features/tooling/observe-modules.feature"] = (
            '@desktop\nFeature: m\n  Scenario: a\n    Given a program built with "--dylib --inspector" that has loaded "x"\n'
        )
        out = run("features/tooling/observe-modules.feature", features=features)
        self.assertEqual(
            feature_files(out), {"features/tooling/observe-modules.feature", cc.SET_PROGRAMS}
        )
        out = run("features/quick/text.feature", features=features)
        self.assertEqual(feature_files(out), {"features/quick/text.feature"})

    def test_a_file_running_a_static_program_runs_the_file_that_builds_them(self):
        features = dict(FEATURES)
        features[cc.SET_PROGRAMS] = 'Feature: r\n  Scenario: a\n    Given a program built with "--dylib"\n'
        features["features/tooling/user-files.feature"] = (
            'Feature: u\n  Scenario: a\n    Given a program built with "--with user-qml"\n'
        )
        out = run("features/tooling/user-files.feature", features=features)
        self.assertEqual(
            feature_files(out), {"features/tooling/user-files.feature", cc.SET_PROGRAMS}
        )

    def test_a_pull_request_leaves_the_set_programs_to_the_main_check(self):
        features = dict(FEATURES)
        features[cc.SET_PROGRAMS] = 'Feature: r\n  Scenario: a\n    Given a program built with "--dylib"\n'
        observe = "features/tooling/observe-modules.feature"
        features[observe] = (
            '# Sources\n\n@ljos-only @desktop\nFeature: m\n  Scenario: a\n    Given a program built with "--dylib"\n'
        )
        ws = cc.Workspace.from_metadata(META)

        def files(*paths, mode="pr", quick=True, features=features):
            return feature_files(cc.plan(mode, list(paths), ws, features, quick=quick)[0])

        rest = set(features) - {cc.SET_PROGRAMS}
        # Every other file still runs, whether a path runs everything or a crate every file.
        for path in ("Cargo.lock", ".github/workflows/ci.yml", "crates/ljos_engine/src/model.rs"):
            self.assertEqual(files(path), rest, path)
            self.assertEqual(files(path, quick=False), set(features), path)
        # What cannot say what changed leaves nothing out.
        self.assertEqual(files(mode="full"), set(features))
        # @desktop scenarios are skipped on a pull request, so they need no programs there.
        self.assertEqual(files(observe), {observe})
        self.assertEqual(files(observe, quick=False), {observe, cc.SET_PROGRAMS})
        # The file itself, and what its scenarios are about.
        self.assertEqual(files(cc.SET_PROGRAMS), {cc.SET_PROGRAMS})
        for path in ("crates/ljos_bdd/src/author/set.rs", "crates/ljos_engine/src/module_loader/mapped.rs"):
            self.assertEqual(files(path), set(features), path)
        self.assertEqual(files("Cargo.lock", "mise-tasks/bundle"), set(features))
        # A file that would run here needs the programs, and runs the file that builds them.
        features["features/tooling/user-files.feature"] = (
            'Feature: u\n  @desktop\n  Scenario: a\n  Scenario: b\n    Given a program built with "--with user-qml"\n'
        )
        self.assertEqual(
            files("features/tooling/user-files.feature"), {"features/tooling/user-files.feature", cc.SET_PROGRAMS}
        )
        self.assertEqual(files("Cargo.lock"), set(features))

    def test_a_file_that_only_reads_the_set_keeps_it(self):
        features = dict(FEATURES)
        features[cc.SET_PROGRAMS] = 'Feature: r\n  Scenario: a\n    Given a program built with "--dylib"\n'
        reads = "features/tooling/set-size.feature"
        features[reads] = 'Feature: s\n  Scenario: a\n    Given a set laid out by the bundle with "--dylib"\n'
        ws = cc.Workspace.from_metadata(META)
        for quick in (True, False):
            for path, wanted in ((reads, {reads, cc.SET_PROGRAMS}), ("Cargo.lock", set(features))):
                with self.subTest(path=path, quick=quick):
                    out, _ = cc.plan("pr", [path], ws, features, quick=quick)
                    self.assertEqual(feature_files(out), wanted)

    def test_a_file_with_any_listed_step_keeps_the_set(self):
        ws = cc.Workspace.from_metadata(META)
        for _, step in cc.SET_STEPS:
            features = dict(FEATURES)
            features[cc.SET_PROGRAMS] = "Feature: r\n  Scenario: a\n    Given nothing\n"
            reads = "features/tooling/set-size.feature"
            features[reads] = f'Feature: s\n  Scenario: a\n    Given {step}--dylib"\n'
            with self.subTest(step=step):
                out, _ = cc.plan("pr", [reads], ws, features, quick=True)
                self.assertEqual(feature_files(out), {reads, cc.SET_PROGRAMS})

    def test_every_step_that_reaches_a_set_is_listed(self):
        """From the runner's own code: the steps that call an author function that finds the
        set or builds a program on it. One of them missing from the list would run on a shard
        with nothing built for it."""
        bdd = Path(__file__).resolve().parent.parent / "crates/ljos_bdd/src"
        reach = {"Set::find(": "set", "Program::built_with(": "programs"}
        makers = {}
        for path in sorted(bdd.rglob("*.rs")):
            name = None
            for line in path.read_text(encoding="utf-8").splitlines():
                if fn := re.search(r"\bfn (\w+)", line):
                    name = fn[1]
                for call, kind in reach.items():
                    if call in line and not line.lstrip().startswith("//"):
                        makers[name] = kind
        self.assertEqual(set(makers.values()), set(reach.values()), "the calls that reach a set were renamed")
        found = set()
        for path in sorted((bdd / "steps").rglob("*.rs")):
            # Each step: its attributes, then its function up to the next step's attributes.
            for step in re.split(r"\n(?=(?:#\[[^\n]*\]\n)*#\[(?:given|when|then)\()", path.read_text(encoding="utf-8")):
                attributes = step.partition("fn ")[0]
                for maker, kind in makers.items():
                    if re.search(rf"\b{maker}\(", step):
                        listed = [(k, s) for k, s in cc.SET_STEPS if k == kind and s in attributes]
                        self.assertTrue(listed, f"{path.name}: not in scripts/set-steps.txt as {kind}: {attributes.strip()}")
                        found.update(listed)
        self.assertEqual(found, set(cc.SET_STEPS), "a listed step that no step of the runner has")

    def test_a_set_step_list_it_cannot_read_is_refused(self):
        self.assertEqual(cc.set_steps('# why\n\nset  a set "\n'), [("set", 'a set "')])
        for text in ("", "# only why\n", 'sets  a set "\n', "set  a set\n", "set\n"):
            with self.subTest(text=text), self.assertRaises(ValueError):
                cc.set_steps(text)

    def test_the_shared_runtime_paths_exist(self):
        root = Path(__file__).resolve().parent.parent
        for path in (*cc.SET_RUNTIME, cc.SET_PROGRAMS):
            self.assertTrue((root / path).exists(), path)

    def test_a_deleted_feature_file_runs_only_the_lint(self):
        out = run("features/quick/gone.feature")
        self.assertEqual(out["features"], [])
        self.assertTrue(out["lint"])

    def test_a_fixture_runs_its_area(self):
        out = run("features/quick/fixtures/logo.png")
        self.assertEqual(
            feature_files(out),
            {"features/quick/text.feature", "features/quick/uses3d.feature", "features/quick/outline.feature"},
        )

    def test_the_lockfile_runs_everything(self):
        for path in ("Cargo.lock", "mise.toml", ".github/workflows/ci.yml", "crates/ljos_bdd/src/steps.rs"):
            with self.subTest(path):
                out = run(path)
                self.assertTrue(out["full"])
                self.assertEqual(out["clippy_args"], "--workspace")
                self.assertEqual(feature_files(out), set(FEATURES))
                self.assertTrue(out["wasm"] and out["lint"] and out["acceptance"])

    def test_an_unknown_path_runs_everything(self):
        self.assertTrue(run("tools/new-thing.sh")["full"])
        self.assertTrue(run("crates/ljos_new/src/lib.rs")["full"])

    def test_a_confined_crate_runs_the_files_importing_its_module(self):
        out = run("crates/ljos_quick3d/src/lib.rs")
        self.assertEqual(feature_files(out), {"features/quick3d/view.feature", "features/quick/uses3d.feature"})
        self.assertEqual(tested(out), {"ljos_quick3d", "ljos_bdd", "ljos_cli"})

    def test_a_crate_only_the_desktop_binary_links_runs_desktop_scenarios(self):
        meta = json.loads(json.dumps(META))
        meta["packages"].append(package("ljos_shell"))
        next(p for p in meta["packages"] if p["name"] == "ljos_cli")["dependencies"].append(
            {"name": "ljos_shell", "kind": None, "path": f"{ROOT}/crates/ljos_shell"}
        )
        out, _ = cc.plan("pr", ["crates/ljos_shell/src/lib.rs"], cc.Workspace.from_metadata(meta), FEATURES)
        self.assertEqual(feature_files(out), {"features/desktop/window.feature"})
        self.assertFalse(out["acceptance"])

    def test_a_leaf_crate_tests_itself(self):
        out = run("crates/ljos_fmt/src/lib.rs")
        self.assertEqual(tested(out), {"ljos_fmt"})
        self.assertEqual(out["features"], [])
        self.assertEqual(out["tests"][0]["doc"], "")

    def test_android_runs_when_the_js_crate_is_reached(self):
        meta = json.loads(json.dumps(META))
        meta["packages"].append(package("ljos_js", deps=["ljos_engine"]))
        ws = cc.Workspace.from_metadata(meta)
        out, _ = cc.plan("pr", ["crates/ljos_js/src/lib.rs"], ws, FEATURES)
        self.assertTrue(out["android"])
        # A crate under it changed: what is built from it includes ljos_js.
        out, _ = cc.plan("pr", ["crates/ljos_engine/src/model.rs"], ws, FEATURES)
        self.assertTrue(out["android"])
        out, _ = cc.plan("pr", ["features/quick/text.feature"], ws, FEATURES)
        self.assertFalse(out["android"])
        self.assertTrue(run(mode="full")["android"])

    def test_android_runs_when_the_android_host_or_shell_changed(self):
        meta = json.loads(json.dumps(META))
        meta["packages"] += [package("ljos_host"), package("ljos_shell", deps=["ljos_host"])]
        ws = cc.Workspace.from_metadata(meta)
        for path in ["crates/ljos_host/src/android.rs", "crates/ljos_shell/src/android.rs"]:
            out, _ = cc.plan("pr", [path], ws, FEATURES)
            self.assertTrue(out["android"], path)

    def test_the_phone_runs_for_android_paths_only(self):
        for path in [
            "crates/ljos_platform/src/android_documents.rs",
            "examples/android_scenarios/src/lib.rs",
            "android/app/build.gradle.kts",
            "mise-tasks/features/android",
            "features/mobile/badge.feature",
            "crates/ljos_jni/src/lib.rs",
        ]:
            self.assertTrue(run(path)["phone"], path)
        for path in ["crates/ljos_engine/src/model.rs", "features/quick/text.feature", "docs/android.md"]:
            self.assertFalse(run(path)["phone"], path)
        self.assertTrue(run(mode="full")["phone"])

    def test_a_path_that_names_android_is_the_phones(self):
        # Directly: through plan(), a path the synthetic workspace does not know builds everything.
        for path in [
            "crates/ljos_platform/src/android_documents.rs",
            "examples/android_scenarios/src/lib.rs",
            "android/app/build.gradle.kts",
            "mise-tasks/features/android",
        ]:
            self.assertTrue(cc.on_phone(path), path)
        self.assertFalse(cc.on_phone("docs/android.md"))
        self.assertFalse(cc.on_phone("crates/ljos_engine/src/model.rs"))

    def test_a_change_that_builds_everything_also_runs_the_phone(self):
        # A dependency or toolchain bump can compile and still break the app on a device.
        self.assertTrue(run("Cargo.lock")["phone"])

    def test_the_web_crate_checks_the_web_build(self):
        self.assertTrue(run("crates/ljos_mcp_core/src/lib.rs")["wasm"])

    def test_the_web_macros_check_the_web_build(self):
        # What `#[ljos_impl]` generates for the web compiles only on wasm32.
        self.assertTrue(run("crates/ljos_macros/src/web.rs")["wasm"])
        self.assertTrue(run("crates/ljos_web/src/web/value.rs")["wasm"])

    def test_a_file_a_crate_reads_tests_that_crate_only(self):
        out = run("skills/embedding/SKILL.md")
        self.assertEqual(tested(out), {"ljos_mcp_author"})
        self.assertFalse(out["clippy"])

    def test_a_site_page_tests_the_examples_check(self):
        out = run("docs/site/start/index.md")
        self.assertEqual(tested(out), {"ljos_cli"})
        self.assertFalse(out["clippy"])

    def test_a_rust_site_page_also_tests_the_skills_that_copy_it(self):
        out = run("docs/site/rust/models.md")
        self.assertEqual(tested(out), {"ljos_cli", "ljos_mcp_author"})
        self.assertFalse(out["clippy"])

    def test_a_crates_notes_test_that_crate_only(self):
        out = run("crates/ljos_engine/README.md")
        self.assertEqual(tested(out), {"ljos_engine"})
        self.assertFalse(out["clippy"])

    def test_a_vendored_path_dependency_tests_its_users(self):
        out = run("vendor/rquickjs/src/lib.rs")
        self.assertIn("ljos_engine", tested(out))
        self.assertFalse(out["full"])
        self.assertTrue(run("vendor/unused/src/lib.rs")["full"])

    def test_acceptance_alone(self):
        out = run("acceptance/example/suite.toml")
        self.assertTrue(out["acceptance"])
        self.assertEqual(out["tests"], [])

    def test_full_mode_runs_everything(self):
        out = run(mode="full")
        self.assertTrue(out["full"])
        self.assertEqual(tested(out), set(cc.Workspace.from_metadata(META).dirs))

    def test_none_mode_runs_nothing(self):
        out = run(mode="none")
        self.assertEqual(set(out), set(run(mode="full")))
        self.assertFalse(any(v for k, v in out.items() if k != "clippy_args"))
        self.assertEqual(out["clippy_args"], "")

    def test_none_mode_reads_nothing(self):
        # A push to main runs it in a checkout that need not be a workspace.
        with redirect_stdout(io.StringIO()) as stdout, redirect_stderr(io.StringIO()):
            self.assertEqual(cc.main(["--mode", "none", "--root", "/nonexistent"]), 0)
        self.assertEqual(stdout.getvalue(), cc.emit(cc.nothing()) + "\n")

    def test_only_keeps_the_named_jobs_and_skips_the_rest(self):
        # A dispatch that checks one heavy job on a branch (the phone, say) without the rest of
        # the heavy tier, which a change to ci.yml would otherwise run whole.
        out = cc.only(run(mode="full"), ["phone"])
        self.assertEqual(out, {**cc.nothing(), "phone": True})
        out = cc.only(run(mode="full"), ["tests", "lint"])
        self.assertEqual(out["tests"], run(mode="full")["tests"])
        self.assertTrue(out["lint"])
        self.assertFalse(out["clippy"] or out["docs"] or out["phone"] or out["full"])

    def test_only_keeps_what_the_clippy_job_reads_with_it(self):
        # One job runs clippy, the no-default-features check and the web build from four plan
        # fields: naming the job keeps all four, so it checks what the plan gave it.
        full = run(mode="full")
        out = cc.only(full, ["clippy"])
        for key in ("clippy", "clippy_args", "clippy_no_default", "wasm"):
            self.assertEqual(out[key], full[key], key)
        self.assertFalse(out["phone"] or out["docs"] or out["lint"])

    def test_only_refuses_a_field_that_is_part_of_a_job(self):
        # `only=wasm` would keep the web build's flag and skip the job that reads it: a green
        # run with no web build in it.
        for part in ("wasm", "clippy_args", "clippy_no_default", "full"):
            with self.assertRaises(ValueError) as e:
                cc.only(run(mode="full"), [part])
            self.assertIn("no job", str(e.exception))
        with self.assertRaises(ValueError) as e:
            cc.only(run(mode="full"), ["wasm"])
        self.assertIn("clippy", str(e.exception))

    def test_only_keeps_a_job_off_when_the_change_does_not_reach_it(self):
        self.assertFalse(cc.only(run("README.md"), ["phone"])["phone"])

    def test_only_refuses_a_name_the_plan_does_not_have(self):
        with self.assertRaises(ValueError):
            cc.only(run(mode="full"), ["telephone"])

    def test_only_through_main(self):
        with tempfile.TemporaryDirectory() as d:
            meta = Path(d) / "meta.json"
            meta.write_text(json.dumps(META))
            with redirect_stdout(io.StringIO()) as stdout, redirect_stderr(io.StringIO()):
                self.assertEqual(cc.main(["--mode", "full", "--metadata", str(meta), "--root", d, "--only", "phone"]), 0)
        self.assertEqual(stdout.getvalue(), cc.emit({**cc.nothing(), "phone": True}) + "\n")

    def test_docs_run_in_every_mode_that_runs(self):
        self.assertTrue(run("README.md")["docs"])
        self.assertTrue(run(mode="full")["docs"])

    def test_tasks_smoke_runs_for_the_tasks_or_everything(self):
        self.assertTrue(run("mise-tasks/bundle")["tasks"])
        self.assertTrue(run("mise.toml")["tasks"])
        self.assertTrue(run(mode="full")["tasks"])
        self.assertFalse(run("crates/ljos_engine/src/model.rs")["tasks"])
        # Everything else runs for the lockfile; the tasks wait for the main check.
        out = run("Cargo.lock")
        self.assertTrue(out["full"])
        self.assertFalse(out["tasks"])

    def test_full_mode_without_metadata_tests_the_workspace(self):
        out, _ = cc.plan("full", [], cc.Workspace.from_metadata({"workspace_root": ROOT, "packages": []}), FEATURES)
        self.assertEqual(
            out["tests"], [{"name": "1/1", "packages": "--workspace", "doc": "--workspace", "no_default": ""}]
        )


    def test_a_package_tests_with_the_features_its_tests_need(self):
        meta = json.loads(json.dumps(META))
        meta["packages"].append(package("ljos_looks", deps=["ljos_engine"], test_features=["all"]))
        out, _ = cc.plan("pr", ["crates/ljos_looks/src/lib.rs"], cc.Workspace.from_metadata(meta), FEATURES)
        self.assertEqual(
            out["tests"],
            [{"name": "1/1", "packages": "-p ljos_looks --features ljos_looks/all",
              "doc": "-p ljos_looks --features ljos_looks/all", "no_default": ""}],
        )
        # The shard that tests it with others turns on only its features.
        out, _ = cc.plan("full", [], cc.Workspace.from_metadata(meta), FEATURES)
        shard = next(s for s in out["tests"] if "-p ljos_looks" in s["packages"])
        self.assertTrue(shard["packages"].endswith("--features ljos_looks/all"))
        others = [s for s in out["tests"] if s is not shard]
        self.assertFalse(any("--features" in s["packages"] for s in others))

    def test_a_package_shipped_without_its_defaults_is_tested_and_linted_so(self):
        meta = json.loads(json.dumps(META))
        # Heavy enough that the main check splits the workspace over shards.
        meta["packages"][0] = package("ljos_engine", deps=[("path", "vendor/rquickjs")], tests=25, no_default=True)
        meta["packages"].append(package("ljos_looks", deps=["ljos_quick"], tests=25, test_features=["all"], no_default=True))
        ws = cc.Workspace.from_metadata(meta)
        # A change reaching it: its shard tests it again, without `--features`, and clippy too.
        out, _ = cc.plan("pr", ["crates/ljos_quick/src/lib.rs"], ws, FEATURES, quick=True)
        self.assertEqual(out["tests"][0]["no_default"], "-p ljos_looks")
        self.assertEqual(out["clippy_no_default"], "-p ljos_looks")
        out, _ = cc.plan("pr", ["crates/ljos_engine/src/model.rs"], ws, FEATURES, quick=True)
        self.assertEqual(out["tests"][0]["no_default"], "-p ljos_engine -p ljos_looks")
        self.assertEqual(out["clippy_no_default"], "-p ljos_engine -p ljos_looks")
        # A change it cannot feel: nothing builds it either way.
        out, _ = cc.plan("pr", ["crates/ljos_fmt/src/lib.rs"], ws, FEATURES)
        self.assertEqual([s["no_default"] for s in out["tests"]], [""])
        self.assertEqual(out["clippy_no_default"], "")
        # Only a file its tests read: tested so, but no code changed to lint.
        out, _ = cc.plan("pr", ["crates/ljos_engine/NOTES.md"], ws, FEATURES)
        self.assertEqual([s["no_default"] for s in out["tests"]], ["-p ljos_engine"])
        self.assertEqual(out["clippy_no_default"], "")
        # Split into shards, each package goes with the shard that tests it.
        out, _ = cc.plan("full", [], ws, FEATURES)
        self.assertGreater(len(out["tests"]), 1)
        for shard in out["tests"]:
            for p in ("ljos_engine", "ljos_looks"):
                self.assertEqual(p in shard["no_default"].split(), p in shard["packages"].split())
        self.assertEqual(out["clippy_no_default"], "-p ljos_engine -p ljos_looks")
        # A list keeps those default features on in that build, for that package alone.
        meta["packages"][0]["metadata"] = {"ci": {"test-no-default-features": ["std"]}}
        ws = cc.Workspace.from_metadata(meta)
        out, _ = cc.plan("pr", ["crates/ljos_engine/src/model.rs"], ws, FEATURES, quick=True)
        self.assertEqual(out["tests"][0]["no_default"], "-p ljos_engine -p ljos_looks --features ljos_engine/std")
        self.assertEqual(out["clippy_no_default"], "-p ljos_engine -p ljos_looks --features ljos_engine/std")
        out, _ = cc.plan("pr", ["crates/ljos_quick/src/lib.rs"], ws, FEATURES, quick=True)
        self.assertEqual(out["clippy_no_default"], "-p ljos_looks")
        # An empty list keeps nothing, as `true` does.
        meta["packages"][0]["metadata"] = {"ci": {"test-no-default-features": []}}
        ws = cc.Workspace.from_metadata(meta)
        out, _ = cc.plan("pr", ["crates/ljos_engine/src/model.rs"], ws, FEATURES, quick=True)
        self.assertEqual(out["clippy_no_default"], "-p ljos_engine -p ljos_looks")
        meta["packages"][0]["metadata"] = {"ci": {"test-no-default-features": ["std"]}}
        ws = cc.Workspace.from_metadata(meta)
        # Without the key, or with anything but true or a list of names, nothing changes.
        self.assertEqual(run("crates/ljos_engine/src/model.rs")["clippy_no_default"], "")
        meta["packages"][0]["metadata"] = {"ci": {"test-no-default-features": "yes"}}
        self.assertEqual(cc.Workspace.from_metadata(meta).no_default, {"ljos_looks"})
        self.assertEqual(cc.nothing()["clippy_no_default"], "")

    def test_qml_anywhere_tests_the_tree_wide_qml_readers(self):
        meta = json.loads(json.dumps(META))
        for name in cc.QML_READERS:
            meta["packages"].append(package(name))
        ws = cc.Workspace.from_metadata(meta)
        for path in ("crates/ljos_quick/qml/Button.qml", "bench/form.qml", "examples/hello/main.qml"):
            with self.subTest(path):
                out, _ = cc.plan("pr", [path], ws, FEATURES)
                self.assertLessEqual(set(cc.QML_READERS), tested(out))
        out, _ = cc.plan("pr", ["features/quick/fixtures/a.qml"], ws, FEATURES)
        self.assertFalse(set(cc.QML_READERS) & tested(out))

    def test_an_embedded_file_changes_the_crate_that_embeds_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            meta = json.loads(json.dumps(META).replace(ROOT, tmp))
            # The binary that serves the brief.
            next(p for p in meta["packages"] if p["name"] == "ljos_cli")["dependencies"].append(
                {"name": "ljos_mcp_author", "kind": None, "path": f"{tmp}/crates/ljos_mcp_author"}
            )
            for rel, text in {
                "crates/ljos_mcp_author/src/prompts.rs": 'const B: &str = include_str!("../../../docs/design/brief.md");',
                "crates/ljos_engine/tests/manifest.rs": 'const L: &str = include_str!("../../../ledger/x.toml");',
                "crates/ljos_quick/src/own.rs": 'const O: &str = include_str!("own.txt");',
                "crates/ljos_quick/src/model.rs": (
                    'fn a() {}\n#[cfg(all(test, feature = "decode"))]\nmod tests { const C: &[u8] = include_bytes!("../../../docs/media/clip.h264"); }'
                ),
                "crates/ljos_fmt/src/tests.rs": (
                    'const D: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../ljos_quick/demo/Main.qml"));'
                ),
                "crates/ljos_engine/src/lib.rs": 'fn f() { Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/x"); }',
                "crates/ljos_quick/src/render.rs": (
                    'fn r() { std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../features/q/m.mesh")); }'
                ),
                "crates/ljos_fmt/src/lib.rs": (
                    'const F: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/fmt.md"));'
                ),
            }.items():
                (root / rel).parent.mkdir(parents=True, exist_ok=True)
                (root / rel).write_text(text)
            ws = cc.Workspace.from_metadata(meta)
            ws.scan_includes(root)
            self.assertEqual(ws.includes, {
                "docs/design/brief.md": {("ljos_mcp_author", "src")},
                "ledger/x.toml": {("ljos_engine", "tests")},
                "docs/media/clip.h264": {("ljos_quick", "tests")},
                "crates/ljos_quick/demo/Main.qml": {("ljos_fmt", "tests")},
                "corpus/x": {("ljos_engine", "tests")},
                "features/q/m.mesh": {("ljos_quick", "tests")},
                "docs/fmt.md": {("ljos_fmt", "src")},
            })
            out, _ = cc.plan("pr", ["docs/media/clip.h264"], ws, FEATURES)
            self.assertEqual(tested(out), {"ljos_quick"})
            self.assertFalse(out["clippy"])
            out, _ = cc.plan("pr", ["corpus/x/main.qml"], ws, FEATURES)
            self.assertIn("ljos_engine", tested(out))
            out, _ = cc.plan("pr", ["docs/design/brief.md"], ws, FEATURES)
            self.assertIn("ljos_cli", tested(out))
            self.assertTrue(out["clippy"])
            out, _ = cc.plan("pr", ["ledger/x.toml"], ws, FEATURES)
            self.assertIn("ljos_engine", tested(out))
            self.assertNotIn("ljos_quick", tested(out))


class Shards(unittest.TestCase):
    def test_weights_count_scenarios_and_example_rows(self):
        self.assertEqual(cc.feature_weight(FEATURES["features/quick/text.feature"]), 2)
        self.assertEqual(cc.feature_weight(FEATURES["features/quick/outline.feature"]), 3)

    def test_the_split_is_balanced_and_stable(self):
        weights = {f"f{i}": w for i, w in enumerate([9, 7, 6, 5, 4, 3, 2, 1, 1])}
        a = cc.split(weights, 3)
        self.assertEqual(a, cc.split(dict(reversed(list(weights.items()))), 3))
        loads = [sum(weights[n] for n in s) for s in a]
        self.assertLessEqual(max(loads) - min(loads), 2)
        self.assertEqual(sorted(n for s in a for n in s), sorted(weights))

    def test_a_folded_test_program_weighs_its_files(self):
        with tempfile.TemporaryDirectory() as d:
            it = Path(d) / "crates" / "a" / "tests" / "it"
            it.mkdir(parents=True)
            for f in ("main.rs", "one.rs", "two.rs", "three.rs"):
                (it / f).write_text("")
            self.assertEqual(cc.test_weight({"src_path": str(it / "main.rs")}), 3)
            self.assertEqual(cc.test_weight({"src_path": str(Path(d) / "crates" / "a" / "tests" / "one.rs")}), 1)
            self.assertEqual(cc.test_weight({"src_path": str(Path(d) / "crates" / "a" / "src" / "main.rs")}), 1)
            self.assertEqual(cc.test_weight({}), 1)

    def test_the_quick_tier_runs_the_features_and_the_lint_as_one_shard(self):
        many = {f"features/quick/f{i}.feature": "Feature: f\n" + "  Scenario: s\n" * 1000 for i in range(9)}
        self.assertGreater(len(run("crates/ljos_engine/src/model.rs", features=many)["features"]), 1)
        out, _ = cc.plan("pr", ["crates/ljos_engine/src/model.rs"], cc.Workspace.from_metadata(META), many, quick=True)
        self.assertEqual([s["name"] for s in out["features"]], ["1/1"])
        self.assertEqual(feature_files(out), set(many))
        # A deleted feature file runs only the lint, which has no job of its own here.
        out, _ = cc.plan("pr", ["features/quick/gone.feature"], cc.Workspace.from_metadata(META), FEATURES, quick=True)
        self.assertTrue(out["lint"])
        self.assertEqual(out["features"], [{"name": "1/1", "files": ""}])
        self.assertEqual(run("features/quick/gone.feature")["features"], [])
        # Nothing to run or lint: no shard at all.
        out, _ = cc.plan("pr", ["README.md"], cc.Workspace.from_metadata(META), FEATURES, quick=True)
        self.assertEqual(out["features"], [])

    def test_the_quick_tier_tests_in_one_shard(self):
        # Thirty crates of five test programs: the main check splits a change reaching six of
        # them two ways and everything three ways; the quick tier never splits.
        meta = {"workspace_root": ROOT, "packages": [package(f"c{i}", tests=5) for i in range(30)]}
        ws = cc.Workspace.from_metadata(meta)
        some = [f"crates/c{i}/src/lib.rs" for i in range(6)]
        self.assertEqual(len(cc.plan("pr", some, ws, FEATURES)[0]["tests"]), 2)
        self.assertEqual(len(cc.plan("full", [], ws, FEATURES)[0]["tests"]), 3)
        for mode, paths in (("pr", some), ("full", [])):
            out, _ = cc.plan(mode, paths, ws, FEATURES, quick=True)
            self.assertEqual([s["name"] for s in out["tests"]], ["1/1"])
        self.assertEqual(tested(out), set(ws.dirs))

    def test_shard_count_is_bounded(self):
        self.assertEqual(cc.shard_count(1, 1500, 6), 1)
        self.assertEqual(cc.shard_count(15_000, 1500, 6), 6)
        self.assertEqual(cc.shard_count(3000, 1500, 6), 2)

    def test_output_is_one_line_per_key(self):
        text = cc.emit(run("crates/ljos_engine/src/model.rs"))
        keys = [line.split("=", 1)[0] for line in text.splitlines()]
        self.assertEqual(keys, ["full", "clippy", "clippy_args", "clippy_no_default", "wasm", "android", "tests", "lint", "features", "acceptance", "phone", "docs", "tasks"])
        json.loads(dict(line.split("=", 1) for line in text.splitlines())["tests"])


if __name__ == "__main__":
    unittest.main()
