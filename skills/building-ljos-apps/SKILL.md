---
name: building-ljos-apps
description: "Builds and tests a Rust program on Ljós without filling the disk, and links it to Ljós's shared runtime (the ljos_dylib crate) instead of a static copy of Ljós in every program. Use when the user builds, tests or ships a Rust application or tool that depends on the ljos crate, when its target directory grows large, or when they ask to link Ljós dynamically or to ship programs that share one runtime."
---

# Building Ljós apps

Build the user's Rust program on Ljós so that its build output stays small, and, where several programs ship together, link them to one shared runtime. It needs Rust and Cargo, and a project that depends on the `ljos` crate by `git` or by `path`.

Every program that links Ljós statically carries its own copy of it: the engine, the scene, the renderer, the shell and the script engine. Each binary, each example and each test program is such a program, so a project with twenty test files under `tests/` writes twenty copies on every build. Three things keep that down: one target directory where there is room, fewer and smaller programs, and the shared runtime.

## 1. One target directory, on a disk with room

- Set `CARGO_TARGET_DIR` before the first cargo command, in the same shell as every cargo command, to a directory on a disk with room. Write the path out in full. Use one target per repository, shared by every checkout of it (clones, git worktrees), so one build serves them all; never one per checkout.
- When checkouts share a target, also set `__CARGO_DEFAULT_LIB_METADATA` to a name of the checkout (cargo's own variable). Cargo hashes a path package the same in every checkout and judges freshness by modification time, so without it one checkout's newer build of a crate can be linked into another checkout's program built from older sources.
- Program names are shared too: `target/debug/app` is whichever checkout built last. Copy a program you keep or measure out of the target right after its build.
- Check before building: `cargo metadata --format-version 1 --no-deps | jq -r .target_directory` must print the directory you set.
- Set the variable rather than `build.target-dir` in the project's `.cargo/config.toml`: where there is room is the machine's business, not the project's.

```bash
export CARGO_TARGET_DIR=/data/cargo-targets/my-app
export __CARGO_DEFAULT_LIB_METADATA=my-app-feature-x
```

## 2. Build fewer, smaller programs

- Build only the packages you changed: `cargo build -p <package>`, `cargo test -p <package>`. Never `cargo test --workspace --no-run`: it links every test program of every package, each with Ljós in it.
- Give each package one integration test program: `tests/it/main.rs` with a `mod` per area (`tests/it/models.rs`, `tests/it/threads.rs`). Cargo makes every other file directly under `tests/` a program of its own. Run one area by its module instead of building more programs: `cargo test -p <package> --test it -- models::`.
- Keep the dev profile's debug info to line tables, as Ljós's own workspace does. Profiles are read only from the root of the workspace being built, never from a dependency's, so set it in your own root `Cargo.toml`:

  ```toml
  [profile.dev]
  debug = "line-tables-only"
  ```

  Don't turn full debug info back on (`CARGO_PROFILE_DEV_DEBUG=2`, `-g` in `RUSTFLAGS`) except to debug, and then only for that build.
- `--release` builds a second full tree. Build it only to measure or to ship.

## 3. The shared runtime (`ljos_dylib`)

`ljos_dylib` is the `ljos` facade built as one Rust dylib, `libljos_dylib.so`. A program that depends on it takes `ljos`, and everything under it, from that library instead of linking its own copy, and every program of a set maps the one file and shares its pages. Your code still names `ljos`; nothing in it changes.

It pays when several programs ship together. One program alone is larger on the runtime than its static build, in disk and in memory, because a shared library keeps everything any program could call; ship a lone program static. As a measure (Linux x86-64, `shell` and `standard`, stripped): the static program weighed 48 MB; on the runtime it weighed 0.2 MB, beside 97 MB of runtime and 1.2 MB of `libstd`. Two programs come out about even, and from the third on each one saves nearly its whole static size. Weigh your own set before choosing.

### Depend on it

Depend on `ljos_dylib` from the same place as `ljos`: the same git URL and `rev`, or a path into the same checkout. From two places, cargo sees two `ljos` packages, and the program links one of them twice.

Make it an optional dependency behind a `dylib` feature, so the static build stays the default. Give it the same features as `ljos`: its features are the facade's, by the same names (`shell`, `gl`, `wgpu`, `x11`, `title-bar`, `standard`, `collation`, `woff`, `monospace`, `user-qml`, `dev`, `mcp`, `styles`, `styles-material`, `styles-macos`, `styles-ios`, `styles-windows`, `styles-fluentwinui3`). Media, PDF, the web engine, WebRTC and 3D have no feature there. A set that `ljos bundle --dylib` lays out for a directory of QML (below) carries them as libraries of their own, which the program loads when a file imports them. A Rust application built by hand, as here, has no such libraries: it turns on `ljos`'s own feature (`media`, `pdf`, `webengine`, `webrtc`), and for 3D depends on `ljos_quick3d` and calls `ljos_quick3d::register(&engine)` in its setup (`ljos_quick3d_physics::register(&engine)` too for the physics). Without that, `import QtQuick3D` fails with "module is not installed". Its defaults are `shell`, `standard`, `js`, `gl`, `wgpu`, `x11` and `title-bar`, while `ljos`'s defaults also have media, collation, WOFF and the monospace face, so turn the defaults off on both and list what the program uses. List `standard` with `shell`: it registers the standard modules (QtQml, QtQuick, QtQuick.Controls), and without it the program stops at its first `import QtQuick` with "module is not installed". List `gl` too: on Linux it draws the windows, and without it (or `wgpu`) the processor does. `wgpu` adds about 2 MB and draws where GL doesn't start; `ljos`'s `quick3d` brings it. List `x11` and `title-bar` as well: without them the program starts on Wayland desktops alone, and its windows show no title where the compositor draws no title bar. A feature of your own that turns on a part of `ljos` also turns it on in the runtime, with `?` so that it does not pull the runtime into a static build:

```toml
[features]
dylib = ["dep:ljos_dylib"]
collation = ["ljos/collation", "ljos_dylib?/collation"]

[dependencies]
ljos = { git = "https://github.com/hal-c2/ljos-ui", rev = "…", default-features = false, features = ["shell", "gl", "x11", "title-bar", "standard"] }
ljos_dylib = { git = "https://github.com/hal-c2/ljos-ui", rev = "…", optional = true, default-features = false, features = ["shell", "gl", "x11", "title-bar", "standard"] }

[build-dependencies]
ljos = { git = "https://github.com/hal-c2/ljos-ui", rev = "…", default-features = false, features = ["build"] }
```

From a local checkout instead, both are paths into it: `ljos = { path = "../ljos-ui/crates/ljos", … }` and `ljos_dylib = { path = "../ljos-ui/crates/ljos_dylib", … }`. `ljos_dylib`'s build script reads the checkout it sits in (`crates/`, `vendor/`, `Cargo.toml`, `Cargo.lock`) to compute the runtime's set id, so it builds only inside a whole checkout of Ljós, which a git or path dependency is.

The build script's `ljos` stays static: it runs on the build machine and is never shipped.

In `src/main.rs`, name the crate. Naming it is what links it: rustc then finds `ljos` inside the runtime and takes it from there.

```rust
#[cfg(feature = "dylib")]
use ljos_dylib as _;
```

In `build.rs`, tell the linker where the program finds the runtime: `lib/` beside its own `bin/`, wherever the set is unpacked, and never in the system's directories. It must be a DT_RPATH, not the newer DT_RUNPATH: a RUNPATH serves only the program's own needs, and the runtime in turn needs Rust's standard library from the same `lib/`. Linkers may default to RUNPATH, hence `--disable-new-dtags`. `$ORIGIN` reaches the linker as written, since no shell is in between.

```rust
fn main() {
    if std::env::var_os("CARGO_FEATURE_DYLIB").is_some()
        && std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux")
    {
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN/../lib");
        println!("cargo:rustc-link-arg-bins=-Wl,--disable-new-dtags");
    }
    // …and compile the QML into the pack, as a static build does.
}
```

### Build it

Add a profile for it to your root `Cargo.toml`. Ljós defines one in its own workspace, but a dependency's profiles never reach yours. It is release without LTO: rustc cannot run LTO across a dylib, and with `ljos` in the runtime there is nothing left for it but the program's own crate. Keep `panic = "unwind"`, release's default: Ljós catches a script's panic and keeps the program up.

```toml
[profile.dylib]
inherits = "release"
lto = false
```

```bash
host=$(rustc -vV | sed -n 's/^host: //p')
RUSTFLAGS="-C prefer-dynamic" cargo build --profile dylib --target "$host" --features dylib -p <app>
```

- `-C prefer-dynamic` is required. Without it rustc links the standard library into the runtime, the program meets it twice (inside the runtime, and as the toolchain's `libstd`), and rustc refuses to link.
- Name `--target`, even this machine's. With a target named, `RUSTFLAGS` reach only the target's crates and stay off build scripts and proc-macros, which build as in any other build.
- `RUSTFLAGS` sets aside `rustflags` from cargo's configuration. If the project sets some there, put them in `RUSTFLAGS` too.
- The program lands in `$CARGO_TARGET_DIR/<host>/dylib/`.
- Test programs built with `--features dylib` link the runtime too, but have no rpath: `rustc-link-arg-bins` reaches only binaries. They need the target's `deps/` and the toolchain's library directory (`$(rustc --print sysroot)/lib/rustlib/<host>/lib`) on the library path. `cargo test` with the same flags gives them both; a test program run by hand needs `LD_LIBRARY_PATH` set to them.

### Lay out the set

A set is the program and the libraries it needs, in one directory:

```text
<set>/bin/<app>
<set>/lib/libljos_dylib<hash>.so    from $CARGO_TARGET_DIR/<host>/dylib/deps/
<set>/lib/libstd-<hash>.so          from $(rustc --print sysroot)/lib/rustlib/<host>/lib/
```

Take each library's name from the program's NEEDED entries (`readelf -d bin/<app>`), not from a glob: `deps/` keeps earlier builds' runtimes beside this one, and the toolchain can hold more than one `libstd`. Cargo leaves the hash out of a path package's library (`libljos_dylib.so`) unless `__CARGO_DEFAULT_LIB_METADATA` is set. Strip each file. Several programs built in the same cargo run against the same runtime share one `lib/`: the second program costs only its own code.

`ljos bundle <dir> --dylib` lays out a set for an application that is a directory of QML with no Rust of its own; it needs Rust, and no checkout of Ljós. It writes `bin/<name>`, `lib/libljos_dylib<hash>.so`, `lib/libstd<hash>.so` and `lib/ljos/modules.json`, each stripped; `--report` weighs each file and the set. `--with lottie` adds a module library, `lib/ljos/libljos_lottie.so`, which the runtime loads the first time a file imports `Qt.labs.lottieqt` (or `Ljos.Lottie`) and never unloads; the program does not register that module itself. `xml`, `jsonmodel`, `localstorage`, `folderlistmodel`, `timeline`, `positioning`, `media`, `pdf`, `webrtc`, `webengine`, `quick3d` and `physics` are module libraries too, and the bundle adds each one whose module the QML uses without being asked. An `Image` of a PDF document imports nothing that says so: name `pdf` with `--with` for it, and the runtime loads the library when it meets the first one. `Ljos.Models` is the runtime's own: a library that adds a model to it (`JsonListModel`, `XmlListModel`, `FolderListModel`) loads when the first object of that type is made. Name one with `--with` when only a file the program does not carry yet, such as its user's, makes that type. A module library is a dylib crate that depends on `ljos_dylib` and the module's own crate and says only `ljos_dylib::export_module!(["Qt.labs.lottieqt"], ljos_lottie::register);`. It is built in the same cargo run as the program: built alone it links a runtime of its own, whose set id differs, and the loader refuses it. `lib/ljos/modules.json` names the module libraries and the set id; the runtime reads it only when an import is missing, so a set without module libraries runs without it.

### Limits

- Linux only. `bundle --dylib` refuses other targets; macOS, Windows and Android are later steps, and iOS stays static.
- The crates the runtime is made of (`ljos` and the crates under it) cannot link it in their own tests: those stay static.
- A program linked statically loads no module libraries: everything it has, it was linked with.

## Before you report

- `cargo metadata … .target_directory` printed the directory you meant, and no `target/` appeared in the checkout.
- Only the packages you changed were built, and no `--workspace` test build ran.
- A program you ship with others was built on the shared runtime, and you said what the set weighs against the static programs.
