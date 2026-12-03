# Working on Ljós

Ljós is a general-purpose Rust UI toolkit for malleable software: apps that people and their agents can reshape while they run. Interfaces are declarative, scripts are typed TypeScript, every part of a running app can be observed and driven, and existing QML runs as a way in. It renders through egui. Read `docs/ARCHITECTURE.md` before changing anything; it wins over the research reports in `docs/research/`.

## Rules

1. **Clean room.** Follow `CLEAN_ROOM.md`. Never read or copy Qt or Slint source.
2. **General purpose.** No crate, type, API, tool or milestone is written for one application. App-specific glue lives in that app's repository (ARCHITECTURE.md principle 9).
3. **Behaviour first.** New behaviour starts as a scenario in `features/` (see `features/README.md`), then code.
4. **egui stays in three crates:** `ljos_egui`, `ljos_shell`, and the B0 backend of `ljos_render`.
5. **The parser is the app's choice.** Runtime crates depend on `ljos_ir`, never on `ljos_syntax` or `ljos_front`. An app that lets its users change it may link `ljos_compiler` through an opt-in feature; one that doesn't links no parser (malleable software, ARCHITECTURE.md goal 1).
6. **0 % CPU when idle.** Nothing polls. Work is scheduled by dirty state, timers, animations, input or messages.
7. **Bounded messages.** Threads talk to the Engine through `UiHandle` only.

## Commands

| Task | Command |
|---|---|
| First run after a clone (tools, submodules, Qt types; `--webengine` for CEF) | `mise run setup` |
| Run a QML file with hot reload (default `bench/feed.qml`) | `mise run dev [file.qml] [ljos run args…]` |
| Build / install the `ljos` CLI | `mise run build [--release]`, `mise run install [--root <dir>]` |
| Format, clippy | `mise run check` |
| Rust tests | `mise run test` |
| Gherkin ledger | `mise run features` |
| Gherkin, only the feature files a branch adds or changes (a change's gate; CI runs the ledger) | `mise run features:changed [path…]` |
| QML tests (`tst_*.qml`) | `mise run qttest` |
| External suite | `mise run features:acceptance <suite>` |
| qtdoc gallery | `mise run gallery` (after `mise run gallery:reference`) |
| Run one corpus example | `mise run gallery:run <id>` (no id lists them) |
| Click through corpus examples off-screen, list what each click did and logged | `mise run gallery:drive [id…]` |
| MCP authoring server | `mise run mcp` (also configured in `.mcp.json`) |
| Run an app off-screen (headless sway, own bus, cua-driver) | `mise run desktop:cua <file.qml> [args]`, `desktop:cua:exec <command…>`, `desktop:cua:call <tool> [json]`, `desktop:cua:stop` |
| Every task and its arguments | `mise tasks`, `mise run <task> --help` |

## Conventions

- Rust 1.98.1, edition 2024, resolver 3. Versions are pinned in `[workspace.dependencies]`.
- `mise-tasks/` are bash scripts with `#MISE` headers and `set -euo pipefail`.
- Use `thiserror` in libraries and `anyhow` only in binaries.
- Comments explain why, not what.
- New QML in Ljós's API and the TypeScript beside it are written in Ljós's dialect (docs/DIALECT.md): `Ljos.*` imports and no `Qt` global, `match` and `is` over if chains and `switch`, typed `.ts`/`.lts` modules, `` t`…` `` over `qsTr`. `skills/writing-ljos-dialect/SKILL.md` has each Qt habit's replacement, with examples.
