# Changes

What a program that depends on Ljós changes when it moves to a newer one.
The rest is in `git log`.

## Unreleased

- The network client, the validator's regular expressions and the
  Markdown reader are features now (`network`, `regex`, `markdown`), so
  that a shaken build links them only when its QML reaches them
  (docs/research/14-tree-shaking.md, S5). `ljos`'s `standard` turns all
  three on, as do `ljos_shell`'s defaults, so a program on either with its
  defaults changes nothing. A program that builds `ljos_shell` with
  `default-features = false` adds `"network"` to fetch `http:` and
  `https:` addresses, and `"regex"` and `"markdown"` for patterns and
  Markdown. A program that depends on `ljos_quick` directly adds
  `features = ["regex", "markdown"]`: neither is a default of that crate
  any more. Without them a request fails naming `--with network`, a
  `RegularExpressionValidator` accepts everything and Markdown is shown as
  plain text, each with a warning that names its feature.
- `ljos`: the standard modules (QtQml, QtQuick, QtQuick.Controls and its
  styles) are now the facade's `standard` feature, on by default and
  implied by `dev`, `dev-qml`, `user-qml` and `mcp`. A program that builds
  `ljos` with `default-features = false` and `features = ["shell"]` adds
  `"standard"`, unless it registers the `modules.rs` its build script writes
  (`ljos::build`, docs/research/14-tree-shaking.md). Without either, the
  shell registers no standard module, and the program says so when it
  starts (`warning: no standard module is registered`, in the app's log).
