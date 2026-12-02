// The Ljós extension: grammars and language configuration come from
// package.json; this file starts `ljos lsp` over stdio for the documents it
// serves. Plain JavaScript on purpose, so there is no build step; the one
// dependency is vscode-languageclient (`npm install` before packaging).
'use strict';

const vscode = require('vscode');
const { spawn } = require('child_process');
const { LanguageClient, State } = require('vscode-languageclient/node');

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

// How long a server has to answer `shutdown` before it is ended.
const SHUTDOWN_MS = 2000;

/** @type {WeakMap<LanguageClient, { child?: import('child_process').ChildProcess }>} */
const servers = new WeakMap();

function createClient() {
  const owned = {};
  // The extension starts the process itself, so a server that never
  // answers `shutdown` can still be ended (the client restarts a crashed
  // one through here too, and `owned` follows it).
  const serverOptions = () =>
    new Promise((resolve, reject) => {
      const child = spawn(serverPath(), ['lsp'], { stdio: 'pipe' });
      owned.child = child;
      child.once('spawn', () => resolve(child));
      child.once('error', reject);
    });
  const clientOptions = {
    documentSelector: DOCUMENT_LANGUAGES.map((language) => ({ scheme: 'file', language })),
    outputChannelName: 'Ljós',
    synchronize: { fileEvents: watcher },
  };
  const made = new LanguageClient('ljos', 'Ljós', serverOptions, clientOptions);
  servers.set(made, owned);
  return made;
}

/**
 * Ends the server process of `of`: true once it has exited.
 * @param {LanguageClient} of
 */
function end(of) {
  const child = servers.get(of)?.child;
  if (!child || child.exitCode !== null || child.signalCode !== null) return Promise.resolve(true);
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve(false), SHUTDOWN_MS);
    child.once('exit', () => {
      clearTimeout(timer);
      resolve(true);
    });
    child.kill('SIGKILL');
  });
}

/**
 * Resolves once `of` is not starting: the client restarts a crashed
 * server by itself, and a stop in that phase is refused.
 * @param {LanguageClient} of
 */
function settled(of) {
  if (of.state !== State.Starting) return Promise.resolve();
  return new Promise((resolve) => {
    const listener = of.onDidChangeState(({ newState }) => {
      if (newState === State.Starting) return;
      listener.dispose();
      resolve();
    });
  });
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
    await end(starting);
    vscode.window.showErrorMessage(
      `Ljós: could not start \`${serverPath()} lsp\` (${error.message}). Set "ljos.path" to the ljos executable.`,
    );
  }
}

// The client stays owned until its server has stopped: shut down when it
// answers, ended when it does not. Only a server that outlives both stays
// owned, and the error stops the restart, so no second one starts beside it.
async function stop() {
  const running = client;
  if (!running) return;
  await settled(running);
  try {
    await running.stop(SHUTDOWN_MS);
  } catch (error) {
    if (!(await end(running))) {
      vscode.window.showErrorMessage(
        `Ljós: the language server did not stop (${error.message}); it was not restarted.`,
      );
      throw error;
    }
  }
  if (client === running) client = undefined;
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
