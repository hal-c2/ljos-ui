# Changes

What a program that depends on Ljós changes when it moves to a newer one.
The rest is in `git log`.

## Unreleased

- `ljos`: the standard modules (QtQml, QtQuick, QtQuick.Controls and its
  styles) are now the facade's `standard` feature, on by default and
  implied by `dev`, `dev-qml`, `user-qml` and `mcp`. A program that builds
  `ljos` with `default-features = false` and `features = ["shell"]` adds
  `"standard"`, unless it registers the `modules.rs` its build script writes
  (`ljos::build`, docs/research/14-tree-shaking.md). Without either, the
  shell registers no standard module, and the program says so when it
  starts (`warning: no standard module is registered`, in the app's log).
