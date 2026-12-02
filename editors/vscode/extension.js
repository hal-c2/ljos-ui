// The Ljós extension: grammars and language configuration come from
// package.json; this file starts `ljos lsp` over stdio for the documents it
// serves. Plain JavaScript on purpose, so there is no build step; the one
// dependency is vscode-languageclient (`npm install` before packaging).
'use strict';

const vscode = require('vscode');
const { LanguageClient, TransportKind } = require('vscode-languageclient/node');

/** @type {LanguageClient | undefined} The client this extension owns, starting or running. */
let client;
/** @type {vscode.FileSystemWatcher | undefined} One for the extension's life, shared by every client. */
let watcher;
// Activation, both restarts and deactivation run one after another: a
// restart that came while another was stopping or starting would otherwise
// start a second server and lose track of the first.
let lifecycle = Promise.resolve();

/** @param {() => Promise<void>} step */
function enqueue(step) {
  const next = lifecycle.then(step);
  lifecycle = next.catch(() => {});
  return next;
}

// .qml and .ts files get the server too: it checks them as Ljós reads them.
const DOCUMENT_LANGUAGES = ['ljos', 'lts', 'qml', 'typescript'];

function serverPath() {
  return vscode.workspace.getConfiguration('ljos').get('path') || 'ljos';
}

function createClient() {
  const serverOptions = {
    command: serverPath(),
    args: ['lsp'],
    transport: TransportKind.stdio,
  };
  const clientOptions = {
    documentSelector: DOCUMENT_LANGUAGES.map((language) => ({ scheme: 'file', language })),
    outputChannelName: 'Ljós',
    synchronize: { fileEvents: watcher },
  };
  return new LanguageClient('ljos', 'Ljós', serverOptions, clientOptions);
}

// Run only through `enqueue`, so a stop never meets a start still pending.
async function start() {
  const starting = createClient();
  client = starting;
  try {
    await starting.start();
  } catch (error) {
    if (client === starting) client = undefined;
    await starting.dispose().catch(() => {});
    vscode.window.showErrorMessage(
      `Ljós: could not start \`${serverPath()} lsp\` (${error.message}). Set "ljos.path" to the ljos executable.`,
    );
  }
}

// The client stays owned until its server has shut down.
async function stop() {
  const running = client;
  if (!running) return;
  try {
    await running.stop();
  } finally {
    if (client === running) client = undefined;
  }
}

const restart = () => enqueue(async () => {
  await stop();
  await start();
});

/** @param {vscode.ExtensionContext} context */
async function activate(context) {
  watcher = vscode.workspace.createFileSystemWatcher('**/*.{ljos,lts,qml,ts}');
  context.subscriptions.push(
    watcher,
    vscode.commands.registerCommand('ljos.restartServer', restart),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration('ljos.path')) return restart();
    }),
  );
  await enqueue(start);
}

function deactivate() {
  return enqueue(stop);
}

module.exports = { activate, deactivate };
