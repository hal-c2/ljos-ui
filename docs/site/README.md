# ljos.dev pages

The pages of the ljos.dev documentation, one directory per section: `start`, `language`, `ui`, `controls`, `data`, `rust` and `quality`. Each page is Markdown with front matter (`title`, `description`, `section`, `order`).

A change to behaviour fixes the page that describes it in the same commit.

## Code blocks

ljos.dev runs the examples beside their code, so every fence says what its block is:

- ` ```ljos ` is a whole app in Ljós's dialect: saved as `Main.ljos`, it passes `ljos check` and runs. It is written in Ljós's own API (`import Ljos…`, no `import QtQuick`), so `ljos migrate` has nothing left to change in it. Write it with `ljos migrate --write` and `ljos fmt`; do not change their output by hand.
- ` ```ljos harness=<name> ` is a part of an app: `harness/<name>.ljos` is the app, with one `//! snippet` line where the block goes, indented to match. Prefer making the block whole; keep the harnesses few.
- ` ```qml ` is Qt's QML, saved as `Main.qml`. It appears in two places only. ` ```qml before ` is on [Bringing existing QML](language/porting-from-qt.md): it passes `ljos check`, and the `ljos` block after it is what `ljos migrate --write` makes of it. Anywhere else a `qml` block is an example `crates/ljos_cli/tests/docs_site.txt` keeps in Qt's QML for a migrate gap it names; an example in Ljós's dialect labelled `qml` fails the test, which says to label it `ljos`.
- An example of several files gives each block `group=<id>`, and every block but the root `ljos` one `file=<Name>`: ` ```ljos file=Card.ljos group=card `, ` ```ts file=filter.ts group=filter `. An example's files are all `ljos` or all `qml`. A `ts` block is always a file of an example. A `javascript` block with `group=` is one too; without it, it is script run by the host.
- A file an example reads that a reader should see (an XML feed, a JSON list, a shader) is a `json`, `xml`, `text` or `wgsl` block of its group, with `file=`: ` ```xml file=feed.xml group=feed `. Its text is the file's.
- A file an example needs that is not worth showing (a picture, a sound) sits in `files/`, and the example's root block names it: ` ```ljos files=photo.jpg,beep.wav `. Every example that names it gets it beside `Main.ljos`. An example names only files it has, so ljos.dev never asks a server for one.
- Blocks that never run say what they are: `sh`, `rust`, `toml`, `json`, `text`, `xml`, `gherkin`, `javascript`, `diff`. A bare fence or another tag fails.

`cargo test -p ljos_cli --test it -- docs_site::` holds every page to these rules, CI runs it when `docs/site` changes, and `crates/ljos_cli/tests/docs_site.txt` lists the examples that are not there yet and why, each by its page and `<n>`, which counts the page's `ljos` and `qml` blocks together from 1. The list only shrinks: an entry that no longer applies fails the test.

The examples teach Ljós's dialect ([DIALECT.md](../DIALECT.md)): types from `Ljos.Core`, `Ljos.Ui`, `Ljos.Layout` and `Ljos.Models`, controls from the styled `Ljos.Controls`, text translated with `` t`…` ``, and TypeScript where an example has logic. Qt's forms (`import QtQuick…`, `qsTr`, `Ljos.Controls.Basic`) belong in `qml` blocks: on the porting page, beside the Ljós form, and in an example `docs_site.txt` keeps in Qt's QML for a gap. `mise run docs:dialect` (`scripts/docs_dialect.py`) checks this; it lists the examples that keep `Ljos.Controls.Basic` for a control the style does not draw yet, and `tasks:smoke` runs it in CI.

`<!-- check: ... -->` comments mark claims still to be verified against `features/` or the code.
