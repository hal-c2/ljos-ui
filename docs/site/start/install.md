---
title: Install Ljós
description: Install the Ljós toolchain, run the repository checks and add the ljos crate to a Rust project.
section: start
order: 3
---

# Install Ljós

This page shows you how to set up the Ljós development environment, verify that the command-line tool and test suites work on your machine, and depend on the `ljos` crate from a Rust project.

## What you need

Ljós is written in Rust (2024 edition) and uses [`mise`](https://mise.jdx.dev/) to manage tools and repository tasks.

Nothing else needs to be installed to run `.ljos` and `.qml` applications, check files with `ljos check`, format `.ljos` and `.qml` files and `.lts` and `.ts` modules with `ljos fmt`, or run `tst_*.ljos` and `tst_*.qml` tests with `ljos test`: Ljós reads both against its own type descriptions. Measuring an app against Qt needs a local `qml6` (Qt 6.11 or newer); see [Bringing existing QML](../language/porting-from-qt.md).

Building an application into a program of its own (`ljos bundle`) and writing native types need Rust 1.98 or newer, from [rustup](https://rustup.rs).

## Install the command

No release is published yet, so cargo builds `ljos` from the repository:

```sh
cargo install --locked --git https://github.com/hal-c2/ljos-ui ljos_cli
```

On Linux the build also needs a C compiler, `pkg-config` and the development files of fontconfig and ALSA. `ljos bundle` needs them too (ALSA's only for an application that plays sound). On Debian and Ubuntu:

```sh
sudo apt install build-essential pkg-config libfontconfig1-dev libasound2-dev
```

It is all you need to write, run, check, test and build an application. Start one with `ljos new`, and see [Your first app](./first-app.md) for what to do with it:

```sh
ljos new hello
cd hello
ljos run
```

The rest of this page is for working on Ljós itself, or in Rust.

## Set up the toolchain from the repository

From a checkout of the `ljos-ui` repository, install the pinned tools with `mise` and run the verification tasks:

```sh
mise install
mise run check
mise run test
mise run features
```

Here is what each task does:

- `mise install` installs the Rust toolchain and tools declared for the workspace.
- `mise run check` runs the formatter check, `clippy` and `parse_check`.
- `mise run test` runs the Rust unit and integration tests across the workspace crates.
- `mise run features` runs the Gherkin behaviour scenarios headlessly on a software adapter (no GPU is required) and prints an `ok`/`FAILED` summary.

Once built, check that the `ljos` command is available:

```sh
ljos --help
```

```text
Ljós UI toolkit

Usage: ljos <COMMAND>

Commands:
  new      Start an application: a directory with a window, a test and the file its tier is set in,
           which `ljos run`, `ljos test` and `ljos bundle` take as it is
  mcp      Serve the authoring MCP server on stdio
  i18n     Translation catalogues
  check    Compile projects of `.ljos` and `.qml` files and report what the compiler says; with
           `--stats`, how many expressions run in the tier-1 binding VM
  types    The table of types Ljós's API is checked against, for another tool: `--dts` writes it as
           TypeScript declarations
  lsp      Serve the language server protocol on stdio, for an editor: what `ljos check` finds in an
           open `.ljos` or `.qml` file, `.ts` or `.lts` module, at its place in the text, and the
           rename of a `.ts` module to `.lts`
  audit    Run the design audit on what a `.ljos` or `.qml` file shows, under a matrix of settings
           (colour scheme, contrast, text size, window size); exits with 1 when it finds an error
  run      Open a window on a `.ljos` or `.qml` file, or on the `Main` of a directory; with
           `--watch`, apply every save to the running application
  render   Draw a project to a PNG without a window, after letting a stated time pass; what `mise
           run gallery` renders with
  test     Run the `TestCase`s of `tst_*.ljos` and `tst_*.qml` files on a virtual clock and print
           the results as Qt's runner for QML tests does; the exit status is the number of failed
           tests
  fmt      Lay `.ljos` and `.qml` files out the one way the formatter knows: `--check` says which
           files are not laid out, `--diff` shows what would change
  migrate  Rewrite files in Qt's QML in Ljós's own API (`Ljos.Ui`), with the edits `ljos render
           --compat=lower` makes as a file loads; without `--write`, say what would change
  shaders  Compile the GLSL 440 shaders of `ShaderEffect`s to `.ljsh` files beside them, for an
           application that compiles none at run time: `--check` says which are missing or out of
           date
  glyphs   Bake the glyphs a program reaches, at the sizes and weights its styles name, into one
           read-only file for a device that lays text out with no shaper (`ljos_glyphs`)
  update   Make an update of an installed program's QML: compile a directory into a pack for the
           program (`--for` its binary or the `kept.json` its build wrote) and say whether it takes
           it. Exits with 2, writing nothing, when the update reaches what a shaken program left out
  bundle   Build a directory of `.ljos` and `.qml` files into one small program that needs neither
           `ljos` nor the files, with the parts of the toolkit its QML reaches and no others. Needs
           Rust; the first build compiles the toolkit. With `--dylib`, a program and the shared
           runtime it loads
  bench    Measure QML applications on Ljós and on Qt inside a limit on memory and CPU (a systemd
           scope); writes `report.json` and `report.md`. Exits with 2 when an application was not
           inside the limit asked for
  observe  Open a window on a running application, as Erlang's observer opens one on a node: its
           processes, its mailboxes, its objects with their properties for editing and a picture of
           the one picked, and its supervision tree with the faults it took. The application is one
           started with `ljos run --mcp`
  attach   Serve a running application's inspector on stdio, for an MCP client that starts its
           servers as programs: each line is one JSON-RPC message, posted to the inspector's port or
           Unix socket. The application is one started with `ljos run --mcp`
  android  An application on Android: `bundle` builds its package, `run` installs and starts it on a
           phone or emulator
  design   The module Ljos.Design: `export` writes it as QML files, `tokens` takes a theme file to
           Design Tokens for a design tool and back
  package  Zipped packages an application installs while it runs: `pack` makes one, `inspect` reads
           one, `install`, `list`, `rollback` and `remove` do what the application's installer does
  help     Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
```

## Use the `ljos` crate in a Rust project

If you are building a pure Ljós application, you only need the `ljos` command-line tool. If you want to register native Rust types with `#[derive(LjosObject)]` and `#[ljos_impl]`, add the `ljos` crate to your `Cargo.toml`:

```toml
[package]
name = "my-app"
version = "0.1.0"
edition = "2024"

[dependencies]
ljos = { path = "../../crates/ljos" }
```

<!-- check: verify crate version or git dependency URL to recommend for projects outside the ljos-ui workspace -->

In your Rust code, import `ljos::prelude::*`, create an engine with `ljos::engine()`, and register your module with `engine.register_module(ljos::module!(...))`.

## Editor and agent setup

The `ljos-ui` repository includes a `.mcp.json` configuration file at its root. Coding agents that read `.mcp.json` can start `ljos mcp` automatically with no extra configuration. To wire an MCP client manually to your own project directory, run:

```sh
ljos mcp --project .
```

## See also

- [What is Ljós?](./index.md)
- [Your first app](./first-app.md)
- [Command-line reference](./cli.md)
- [MCP servers for agents](./mcp.md)
