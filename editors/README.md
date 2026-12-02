# Editor support

Files in Ljós's own dialect end in `.ljos`; `.qml` stays a Qt QML file, run in compat mode. A
`.lts` ("Ljós TypeScript") file is a TypeScript module that may use `match`, `is`, `|>` and
`using`; `.ts` stays plain TypeScript (docs/DIALECT.md §4.21).

| Directory | What | For |
|---|---|---|
| [`tree-sitter-ljos`](tree-sitter-ljos) | a tree-sitter grammar, highlights query and corpus tests | `.ljos`; Neovim, Helix, Zed, Emacs |
| [`textmate`](textmate) | `source.ljos` and `source.lts` grammars, and the dialect's injection into TypeScript | `.ljos`, `.lts`; VS Code, GitHub, Sublime |
| [`vscode`](vscode) | an extension: languages, grammars and `ljos lsp` | VS Code |

`.lts` has no tree-sitter grammar: it is TypeScript plus a little syntax, and the TextMate grammar
adds that to `source.ts`. A tree-sitter one would copy a whole TypeScript grammar. Inside a scope
`source.ts` opens (a declaration, a block, a call) only TypeScript's own rules apply, so
`ljos-dialect.injection.tmLanguage.json` injects the pipe, the topic, `match`, its arms' patterns,
`is` and `using` into every `source.lts` scope but comments and strings. VS Code loads it into
`source.lts` and `source.ljos`; another editor needs it registered as an injection the same way.

`mise run editors:check` regenerates the parser in a scratch copy and compares it with the
committed `src/`, runs the corpus (`tree-sitter test`) and the TextMate script, and reads the
extension's JSON. It needs the `tree-sitter` CLI and `node`.

`.gitattributes` has the repository show `.ljos` as QML and `.lts` as TypeScript on GitHub.

## Follow-ups

- Submit a Ljós grammar to [github-linguist](https://github.com/github-linguist/linguist) so GitHub
  names the languages itself. Not filed upstream.
- Publish the VS Code extension (the Marketplace and Open VSX). Not done.
