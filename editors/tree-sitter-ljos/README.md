# tree-sitter-ljos

A [tree-sitter](https://tree-sitter.github.io) grammar for Ljós's own dialect, files ending in `.ljos`
(`.qml` stays Qt QML run in compat mode, see `docs/DIALECT.md` §4.21).
It covers QML's structure (`pragma`, `import`, objects, `id:`, `property`, `signal`, `function`,
`component`, `enum`, handlers, grouped and attached properties) and the TypeScript subset scripts
use, with the dialect's own syntax: the pipe `|>` with the topic `%` (§4.17.1),
`match`/`when`/`default`/`is` and its patterns (§4.18) and `using` (§4.22).

It is written from docs/DIALECT.md and the repository's own samples; no other grammar was copied.

```sh
tree-sitter generate   # src/ is committed, so this only changes it when grammar.js does
tree-sitter test       # test/corpus
mise run editors:check # what CI runs for editors/
```

The grammar is for editors, so it accepts a little more than `ljos check` does (a pipe body that
never reads `%` parses). It does not parse `.lts` modules: a `.lts` file is TypeScript with the new
syntax, which is highlighted by `editors/textmate/lts.tmLanguage.json`.
