# Ljós for VS Code

Highlighting for `.ljos` (Ljós's own dialect) and `.lts` (a TypeScript module that may use `match`,
`is`, `|>` and `using`), and the `ljos lsp` language server for `.ljos`, `.lts`, `.qml` and `.ts`
files. `.qml` stays Qt QML, run in compat mode; `.ts` stays plain TypeScript.

The grammars live in [`../textmate`](../textmate); this extension copies them into `syntaxes/`.
`extension.js` is plain JavaScript, so nothing is compiled.

## Run it from source

Needs `node`, `npm` and a `ljos` binary on `PATH` (`mise run install`, or set `ljos.path`).

```sh
cd editors/vscode
npm install            # vscode-languageclient; needs the network
npm run sync           # copies the grammars into syntaxes/
code --extensionDevelopmentPath="$PWD" ../../examples
```

or open this folder in VS Code and press F5 ("Run the Ljós extension").

## Settings and commands

| | |
|---|---|
| `ljos.path` | the `ljos` executable; default `ljos`. The server is `<path> lsp` over stdio. |
| `ljos.trace.server` | `off`, `messages` or `verbose`, shown in the Ljós output channel. |
| `Ljós: Restart the language server` | after installing a new `ljos`. |

## Package

```sh
npm install
npm run package        # a .vsix through @vscode/vsce
```

It is not published; see the follow-ups in [`../README.md`](../README.md).
