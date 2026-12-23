# The oxc_parser fork

QuickJS is forked too, for one fix to its number text: see QUICKJS.md.

`vendor/oxc_parser` is [`oxc_parser`](https://crates.io/crates/oxc_parser) **0.144.0** from crates.io with a QML mode added. It is a package of its own, `ljos_oxc_parser`, so it is never mistaken for the published crate; its library is still called `oxc_parser`. The root `Cargo.toml` names it by path:

```toml
[workspace.dependencies]
oxc_parser = { package = "ljos_oxc_parser", version = "0.144.0", path = "vendor/oxc_parser" }
```

Crates write `oxc_parser.workspace = true` and `use oxc_parser::…` as before. Because the fork is reached by path and not by a `[patch.crates-io]`, a crate outside this repository that depends on Ljós (by path or by git) gets it with no line of its own: cargo applies `[patch]` only in the workspace being built, so a patch here would never reach it. No crate Ljós builds depends on the published `oxc_parser`; if one ever did, the two would be separate crates, and the `oxc_*` pins below must still match the fork's.

`crates/ljos_syntax` is its public face: callers write `ljos_syntax::parse` and `ljos_syntax::ast::LjosDocument`, so a rebase of the fork only touches that crate.

This is the only copy of the fork. qml-solid will depend on `ljos_syntax` from this repository by git `rev` and not keep its own copy (ARCHITECTURE.md §4, decision D7).

## Why a fork

QML mode is a recursive-descent parser for QML's declarative shell (imports, pragmas, objects, bindings, declarations). It calls straight into Oxc's JavaScript parser for every binding value, handler and function. To do that it needs `ParserImpl`, the lexer, `checkpoint_with_error_recovery`, `fatal_error` and `lookahead`, which are all `pub(crate)`. It cannot be a separate crate on Oxc's public API (06 §2.1).

## What the fork changes

`mise run oxc:diff` prints the full diff against the registry tarball. Everything outside `src/qml/` is about 170 lines in seven files, and the error recovery below touches none of them:

| File | Change |
|---|---|
| `src/lib.rs` | `pub mod qml;`, and `Parser::parse_qml(self) -> qml::LjosParserReturn<'a>`, which builds a `ParserImpl` the way `Parser::parse` does and calls its `parse_qml`. `Parser::parse_qml_script(self) -> ParserReturn<'a>` parses a script taken out of a QML document: plain JavaScript with the lexer's `qml` flag set, so a string may go on over the end of a line there too, and a line may start with the `as` of a cast (`ljos_compiler` reads every binding and handler that way). |
| `src/lib.rs` (typed documents), `src/js/mod.rs` | `Parser::parse_typed_qml(self)` is `parse_qml` for a document whose scripts are TypeScript: `ParserImpl::typed`, which `pragma Scripts: JavaScript` turns off, has `at_qml_cast` end the statement at a line that starts with `as`. `js::operator` is `pub(crate)`, for that function to read an operator's precedence. |
| `src/lib.rs` (`match` and `is`) | `Parser::parse_with_sugar(self) -> (ParserReturn<'a>, Vec<qml::sugar::Edit>)` parses a script or module with Ljós's `match` and `is` read (docs/DIALECT.md §4.18) and gives the edits that write them away; `ParserImpl::parse` is `parse_keeping_sugar` without the edits. `ParserImpl` has a `sugar: qml::sugar::Sugar` field, off unless one of those two (or QML mode) turns it on, so a plain parse reads neither. |
| `src/lib.rs` (one parser) | `Parser`'s entry points (`parse`, `parse_expression`, `parse_qml`, `parse_typed_qml`, `parse_qml_script`, `parse_with_sugar`) run every known `ParserConfig` as a `RuntimeParserConfig` (`Parser::runtime_config`): no tokens as `RuntimeParserConfig::new(false)`, tokens as `new(true)`. Upstream gives each static config a non-generic copy of its own, so a binary that parses both with tokens (`qml_compat`'s `words.rs`) and without held the parser twice, about 16 kB gzip of ljos-web's compiler wasm (#1500). What it costs is a branch on a `bool` for each token. The QML entry points dispatch to non-generic helpers too, as `parse` does, so no consuming crate builds a copy of its own. A rebase keeps the `runtime_config` dispatch. |
| `src/cursor.rs` | A checkpoint keeps how many sugar edits there were, how many statements they ended (`Sugar::ends`), and how many uses of a pipe's topic `%`, and a rewind drops those recorded since, as it drops errors. |
| `src/js/expression.rs` | Two hooks: `match (` at the start of a primary expression (`parse_sugar_match`), and `is` after an operand at the precedence of `<` (`parse_sugar_is`). Both test `sugar.on` first, so a plain parse is unchanged. A third is beside upstream's `as` and `satisfies`: a line break before `as` does not end the operand where `at_qml_cast` says it is QML's cast. In QML mode `as` is no error in plain JavaScript either (`as_in_ts`), since Qt casts in the scripts a document imports; `satisfies` still is. |
| `src/js/statement.rs` | `parse_statement_list_item` remembers where the item starts, where an `is` that binds declares its names. The old body is `parse_statement_list_item_unsugared`. |
| `src/qml/sugar.rs` (new) | `match` and `is` read as text edits rather than nodes (oxc's tree has none, and a fork of `oxc_ast` would be a second fork to keep), `lower(source, edits) -> (String, SpanMap)`, and the `SpanMap` from the lowered text back to the source. A member a pattern names is copied from the source, not written, so a rule against the name is reported at it. The `;` a typed document leaves out before a line that starts with `as` is an edit too (`sugar_end_statement`), so a script cut out of the lowered text ends where the document's did. The patterns TC39's proposal has that Ljós leaves out (extractors, custom matchers, relational patterns, `var`/`null` bindings, a regex's `g` and `y` flags) are errors here. `ljos_syntax::desugar` is the entry point the rest of Ljós uses. |
| `src/qml/sugar/pipe.rs` (new), `src/js/expression.rs` (the pipe) | The pipe `head \|> body` with the topic `%` (TC39's Hack pipe, DIALECT.md §4.17.1), read as text edits as `match` is. Two more hooks in `expression.rs`, both behind `sugar.on`: `%` where a primary expression starts is the topic (`parse_sugar_topic`), and `\|>` ends a binary expression and is read at the precedence of `=>` and assignment, after the head (`parse_sugar_pipe`). `%` after an operand is still the remainder. The proposal's early errors (a body that does not use `%`, `%` outside a body, an arrow, conditional, assignment or `yield` body not in parentheses) are errors here; `\|>>`, `\|?>` and `+>` are not read. The names the lowering declares (the topics, a `match`'s `$s`) start with one `$` more than any name the source writes (`Sugar::start`, `Sugar::name`), so a body never reads one in place of the file's own. |
| `src/diagnostics.rs` | One constructor, `qml(message: &'static str, span: Span)`, for QML-mode errors. |
| `src/lexer/mod.rs` | A `pub(crate) qml: bool` field on `Lexer`, initialised to `false`. QML mode sets it, and `at_qml_cast` reads it. |
| `src/lexer/string.rs` | When `qml` is set, a string literal may contain line breaks: three match arms keyed on `$lexer.qml` and a cold-path method `read_string_literal_over_lines`. The break is one line feed in the value whatever the file ends its lines with, as Qt's engine has it. Plain JavaScript lexing is unchanged. |
| `src/qml/ast.rs` (new, 313 lines) | The QML tree: `LjosDocument`, `LjosPragma`/`LjosPragmaValue`, `LjosImport`/`LjosImportSource`, `LjosModuleImport`/`LjosImportName` (TC39's `import { … } from` and `import * as … from`, kept apart from QML's imports; `LjosImport::lowered` marks the QML import `ljos_syntax` writes for one), `LjosQualifiedName`, `LjosObject`, `LjosMember`, `LjosBinding`/`LjosBindingValue`, `LjosPropertyDeclaration`, `LjosTypeName`, `LjosSignalDeclaration`/`LjosSignalParameter`, `LjosInlineComponent` (with the span of its `export`), `LjosEnumDeclaration`/`LjosEnumMember`. `LjosDocument::rootless` is a file of components with no root object: its root is typed `""` and holds them. All nodes are arena-allocated, and leaves are ordinary Oxc `Expression`, `Statement` and `Function` nodes. |
| `src/qml/mod.rs` (new, 944 lines) | QML mode turns sugar on, and its return has the edits (`LjosParserReturn::sugar`). The parser: `parse_qml_document` reads pragmas and imports, then exactly one root object, or, when the header is followed by `component` or `export`, a file of components (`parse_qml_components`) that must export one. An import followed by `{`, `*`, `type {`/`type *` or a name and `from` is TC39's (`qml_at_module_import`, `parse_qml_module_import`); a default import is an error. A pragma's value is a name or a string (`Translator: "My Context"`), or a list of them (`ValueTypeBehavior: Addressable, Assertable`); one that is missing does not take the first word of the next line (`qml_at_header_end`). A pragma or an import may go on over several lines, its version and name too, and ends with a `;` or a line break, one inside a comment not counted (`qml_end_statement`); without either the error is reported and both statements are kept. A version is one or two numbers below 255, read as `2.15` however its dot is spaced (`parse_qml_import_version`). A TC39 import ends as TC39 has it, where a break in a comment counts. `export` stands only before a component. Contextual keywords (`property`, `signal`, `required`, `readonly`, `default`, `component`, `enum`) are found by lookahead. `{ ... }` after a binding is an object literal or a block, decided by checkpoint and rewind. `at_qml_cast` tells an `as` on a new line that casts, as in Qt, from a statement that starts with a name `as` (`as(a).b`, also with the `.b` on the line after), which every such line of a typed document is. Calls `qml_recover` for every import, pragma and object member. A binding whose value is a function with a block body ends at its brace, so a member may follow on the same line (`onX: (e) => { } width: 3`). |
| `src/qml/recovery.rs` (new, 216 lines) | Member-level error recovery, see below. |

`Cargo.toml` is the published one except for four lines, marked at its top: the package name (`ljos_oxc_parser`), the `description` (which says it is a fork), `publish = false`, and `LICENSE` in `include`. `LICENSE` is oxc's own MIT licence, taken unchanged from the `crates_v0.144.0` tag of the oxc repository (the published crate does not carry it); keep it with the fork and update it on a rebase. `rustfmt.toml` (ours) turns formatting off: as a path dependency the fork is reached by the workspace's `cargo fmt --all`, and it keeps upstream's formatting so it diffs cleanly against the release.

### Error recovery

Oxc reports almost every syntax error as *fatal*: `set_fatal_error` stores it, moves the lexer to the end of the file and the parser unwinds on dummy nodes. QML mode keeps that machinery and contains it. `ParserImpl::qml_recover` (`src/qml/recovery.rs`) runs one unit (an object member, an import, a pragma) under a checkpoint. If the unit ends with `fatal_error` set, it takes the error and files it as an ordinary diagnostic, rewinds to the unit's start, skips to a synchronisation point and returns `None`; the caller carries on with the next unit. A failed unit is omitted from the tree (no error node), so `ljos_front` and the IR need no changes. Why rewind and re-scan: the skip then does not depend on how far the JavaScript parser got.

- **Member skip.** From the member's first token (always consumed, so progress is guaranteed), tracks `(`, `[`, `{` and template `${` on a stack; a closer pops to its matching opener (`onClicked: { foo( }` ends at the `}`). Stops after a `;` or before a `}` at depth zero, before a new-line token that starts a member (`name:`, `Type {`, `a.b`, `function`, `enum`, or a declaration word and a name), and, when brackets are still open, before such a token that is indented no deeper than the broken member.
- **Header skip** (import, pragma): to the end of the line or the next `;`.
- **Unclosed objects** at end of file are a non-fatal error and keep their members. The object loop tests `Eof` and `fatal_error` instead of `has_fatal_error()`, which is also true at an `Undetermined` token.
- **Root** without `{` keeps its members (non-fatal error); a second root object is a non-fatal error. `panicked` is now only set when the root has no type name.
- **Import names** must not continue on the next line (`parse_qml_import_name`), or a half-typed `import Foo.` would swallow the root object's type.
- **Diagnostics** are sorted by position and de-duplicated in `parse_qml`, because re-lexing a skipped region reports a lexer error a second time.
- **Rebase notes.** Recovery depends on `checkpoint_with_error_recovery`, `rewind`, `fatal_error`, `errors`, `lexer.errors`, `state.{cover_initialized_name,trailing_commas,not_parenthesized_arrow}` (cleaned of the failed attempt's keys), `re_lex_template_substitution_tail` and `Token::is_on_new_line`. If a rebase renames one, `src/qml/recovery.rs` is the only file to fix. Tests: `crates/ljos_syntax/tests/it/recovery.rs` and `fuzz.rs`.

### Known limitations (not fixed yet)

- **Recovery limits.** A regex literal that contains a bracket or quote, inside a member that is itself broken, can confuse the skip (the skip does not re-lex `/` as a regex). An unterminated string swallows the rest of the file, because QML strings may span lines. A diagnostic is placed where the parser noticed the problem, which for an unclosed bracket can be a later line than the cause. A failed member is omitted whole, even when only its value is broken. A nested object whose header is broken (`Rect` without `{`) is omitted with its body.
- **Annotations** (`@Foo`) are a fatal "not supported yet" error.
- **Diagnostics** are message plus span: no codes, no severity, one label.

These belong in the fork itself, under `src/qml/`, with tests in `crates/ljos_syntax/tests/`.

## Rebase policy

From 06 §3.4:

- **Cadence.** Rebase every 4–8 oxc releases, or straight away when a security or parser-correctness fix lands. Do not rebase weekly. The workspace pins one exact version.
- **Containment.** Keep the patch confined to `lib.rs` (the `qml` module and `parse_qml`), `diagnostics.rs`, `lexer/{mod,string}.rs` and the `src/qml/` directory, so conflicts stay local. New QML work goes in `src/qml/`.
- **Drift check.** `mise run oxc:check` downloads the newest `oxc_parser` release into a scratch directory, applies the patch (the diff of oxc's own files plus a copy of `src/qml/`) and builds it standalone. It reports whether a rebase would be mechanical. Nothing in the repository changes.
- **Upstream.** The multi-line string flag in the lexer is the only change outside `qml/` that could be generic. Offer it upstream as a lexer option; if accepted, the fork shrinks to `src/qml/` plus visibility. Do not count on it.

### How to rebase

1. `mise run oxc:check` to see whether the patch applies and builds on the target release.
2. Replace `vendor/oxc_parser` with the new release's crate contents (`Cargo.toml`, `Cargo.toml.orig`, `README.md`, `src/`, `examples/`), and the oxc repository's `LICENSE` at the release's tag; keep `rustfmt.toml`. Make the four manifest changes again (name, description, `publish`, `include`).
3. Re-apply the four-file patch (save `mise run oxc:diff` output from before step 2) and copy `src/qml/` back.
4. Update the `oxc_*` pins in the root `[workspace.dependencies]`, the fork's `version` there included, to the same release; they have to match exactly.
5. Fix `src/qml/mod.rs` where it touches parser internals.
6. `cargo test -p ljos_syntax -p ljos_front` and `mise run parse` (495/495 on `corpus/qtdoc/examples`) must stay green.
7. Update the version in this file.

### Last drift check

2026-10-10: fork base 0.144.0, newest release 0.153.0. The patch applies with line offsets only, and the patched 0.153.0 builds.
