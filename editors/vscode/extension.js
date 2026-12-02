// The Ljós extension: grammars and language configuration come from
// package.json; this file starts `ljos lsp` over stdio for the documents it
// serves. Plain JavaScript on purpose, so there is no build step; the one
// dependency is vscode-languageclient (`npm install` before packaging).
'use strict';

const vscode = require('vscode');
const { LanguageClient, TransportKind } = require('vscode-languageclient/node');

/** @type {LanguageClient | undefined} */
let client;

// .qml and .ts files get the server too: it checks them as Ljós reads them.
const DOCUMENT_LANGUAGES = ['ljos', 'lts', 'qml', 'typescript'];

function createClient() {
  const command = vscode.workspace.getConfiguration('ljos').get('path') || 'ljos';
  const serverOptions = {
    command,
    args: ['lsp'],
    transport: TransportKind.stdio,
  };
  const clientOptions = {
    documentSelector: DOCUMENT_LANGUAGES.map((language) => ({ scheme: 'file', language })),
    outputChannelName: 'Ljós',
    synchronize: {
      fileEvents: vscode.workspace.createFileSystemWatcher('**/*.{ljos,lts,qml,ts}'),
    },
  };
  return new LanguageClient('ljos', 'Ljós', serverOptions, clientOptions);
}

async function start() {
  client = createClient();
  try {
    await client.start();
  } catch (error) {
    const command = vscode.workspace.getConfiguration('ljos').get('path') || 'ljos';
    client = undefined;
    vscode.window.showErrorMessage(
      `Ljós: could not start \`${command} lsp\` (${error.message}). Set "ljos.path" to the ljos executable.`,
    );
  }
}

async function stop() {
  const running = client;
  client = undefined;
  if (running) await running.stop();
}

/** @param {vscode.ExtensionContext} context */
async function activate(context) {
  context.subscriptions.push(
    vscode.commands.registerCommand('ljos.restartServer', async () => {
      await stop();
      await start();
    }),
    vscode.workspace.onDidChangeConfiguration(async (event) => {
      if (event.affectsConfiguration('ljos.path')) {
        await stop();
        await start();
      }
    }),
  );
  await start();
}

function deactivate() {
  return stop();
}

module.exports = { activate, deactivate };
