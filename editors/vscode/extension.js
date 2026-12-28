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
// An object so editors:check can shorten it.
const timing = { shutdownMs: 2000 };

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

/** True once `child` has exited, false if it is still running after `ms`. */
function exitWithin(child, ms) {
  if (child.exitCode !== null || child.signalCode !== null) return Promise.resolve(true);
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve(false), ms);
    child.once('exit', () => {
      clearTimeout(timer);
      resolve(true);
    });
  });
}

/**
 * Ends the server process of `of`: true once it has exited. A server that
 * was asked to shut down gets `graceMs` to exit by itself first.
 * @param {LanguageClient} of
 */
async function end(of, graceMs = 0) {
  const child = servers.get(of)?.child;
  if (!child) return true;
  if (graceMs > 0 && (await exitWithin(child, graceMs))) return true;
  const exited = exitWithin(child, timing.shutdownMs);
  child.kill('SIGKILL');
  return exited;
}

/**
 * Resolves once `of` is not starting, or after `timing.shutdownMs`: the client
 * restarts a crashed server by itself, and a stop in that phase is refused.
 * The wait is bounded so deactivation never hangs on a server that never
 * comes up; the stop that follows then ends its process.
 * @param {LanguageClient} of
 */
function settled(of) {
  if (of.state !== State.Starting) return Promise.resolve();
  return new Promise((resolve) => {
    const done = () => {
      clearTimeout(timer);
      listener.dispose();
      resolve();
    };
    const timer = setTimeout(done, timing.shutdownMs);
    const listener = of.onDidChangeState(({ newState }) => {
      if (newState !== State.Starting) done();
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
    await starting.dispose().catch(() => {});
    // A process that cannot be ended stays owned, so the next stop tries
    // again and no restart starts a second server beside it.
    if (!(await end(starting))) {
      vscode.window.showErrorMessage(
        `Ljós: could not start \`${serverPath()} lsp\` (${error.message}), and its process did not stop.`,
      );
      return;
    }
    if (client === starting) client = undefined;
    vscode.window.showErrorMessage(
      `Ljós: could not start \`${serverPath()} lsp\` (${error.message}). Set "ljos.path" to the ljos executable.`,
    );
  }
}

// The client stays owned until its process has exited, whatever the client
// says: a stop that timed out leaves the client Stopped with its server
// still running, so a later stop resolving proves nothing. The server gets
// `timing.shutdownMs` to exit after `shutdown`, and is ended otherwise. Only a
// process that outlives that stays owned, and the error stops the restart,
// so no second server starts beside it.
async function stop() {
  const running = client;
  if (!running) return;
  await settled(running);
  let failure;
  try {
    await running.stop(timing.shutdownMs);
  } catch (error) {
    failure = error;
  }
  if (!(await end(running, failure ? 0 : timing.shutdownMs))) {
    const reason = failure ? failure.message : 'it did not exit';
    vscode.window.showErrorMessage(`Ljós: the language server did not stop (${reason}); it was not restarted.`);
    throw failure ?? new Error('the language server did not exit');
  }
  if (client === running) client = undefined;
}

const restart = () => enqueue(async () => {
  await stop();
  await start();
});

/** @param {vscode.ExtensionContext} context */
async function activate(context) {
  // Cargo.toml sets the size tier an application's files are checked for.
  watcher = vscode.workspace.createFileSystemWatcher('**/{*.ljos,*.lts,*.qml,*.ts,Cargo.toml}');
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

module.exports = { activate, deactivate, timing };
