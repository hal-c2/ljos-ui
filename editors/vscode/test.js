// Drives extension.js's server lifecycle with stand-ins for `vscode` and
// `vscode-languageclient`, and a real process for the server: a restart
// whose server does not answer `shutdown` ends it and starts the next one; a
// stop waits while the client restarts a crashed server; a server that
// cannot be ended stays owned and is not doubled, even when the client
// already calls itself Stopped or never got it running; a client stuck
// starting does not hang deactivation. Run by `mise run editors:check`;
// needs no npm install.
'use strict';

const assert = require('assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const Module = require('module');

const State = { Stopped: 1, Running: 2, Starting: 3 };

// The server: a process that runs until it is killed, whatever it is given.
const dir = fs.mkdtempSync(path.join(process.env.TMPDIR || os.tmpdir(), 'ljos-vscode-'));
const server = path.join(dir, 'server');
fs.writeFileSync(server, '#!/bin/sh\ntrap "" TERM\nexec sleep 600\n', { mode: 0o755 });

const clients = [];
const errors = [];
const commands = {};
const watched = [];
// How the next client's start goes: 'runs', 'fails', or 'fails unkillable'
// (its process ignores every signal).
let nextStart = 'runs';

class LanguageClient {
  constructor(_id, _name, serverOptions) {
    this.serverOptions = serverOptions;
    this.state = State.Stopped;
    this.shutdown = 'answers';
    this.stops = 0;
    this.listeners = [];
    clients.push(this);
  }
  setState(newState) {
    this.state = newState;
    for (const l of [...this.listeners]) l({ newState });
  }
  onDidChangeState(l) {
    this.listeners.push(l);
    return { dispose: () => this.listeners.splice(this.listeners.indexOf(l), 1) };
  }
  async start() {
    this.setState(State.Starting);
    // Either form vscode-languageclient takes: a function giving the
    // process, or the executable to start.
    const o = this.serverOptions;
    this.child =
      typeof o === 'function'
        ? await o()
        : require('child_process').spawn(o.command, o.args, { stdio: 'pipe' });
    if (nextStart !== 'runs') {
      if (nextStart === 'fails unkillable') this.child.kill = () => true;
      this.setState(State.Stopped);
      throw new Error('the server did not initialize');
    }
    this.setState(State.Running);
  }
  async stop() {
    this.stops += 1;
    if (this.state === State.Starting) throw new Error('the client is starting');
    // vscode-languageclient: a stopped client's stop resolves, and a timed-out
    // one leaves the client Stopped with its process as it was.
    if (this.state === State.Stopped) return;
    if (this.shutdown === 'times out') {
      this.setState(State.Stopped);
      throw new Error('Stopping the server timed out');
    }
    this.child.kill('SIGKILL');
    this.setState(State.Stopped);
  }
  async dispose() {}
}

const vscode = {
  workspace: {
    getConfiguration: () => ({ get: () => server }),
    createFileSystemWatcher: (pattern) => {
      watched.push(pattern);
      return { dispose() {} };
    },
    onDidChangeConfiguration: () => ({ dispose() {} }),
  },
  commands: {
    registerCommand: (name, f) => {
      commands[name] = f;
      return { dispose() {} };
    },
  },
  window: { showErrorMessage: (m) => errors.push(m) },
};

const load = Module._load;
Module._load = function (request, ...rest) {
  if (request === 'vscode') return vscode;
  if (request === 'vscode-languageclient/node') return { LanguageClient, State, TransportKind: { stdio: 0 } };
  return load.call(this, request, ...rest);
};
const extension = require('./extension.js');
extension.timing.shutdownMs = 200;

const exited = (child) => child.exitCode !== null || child.signalCode !== null;
const gone = (child) =>
  exited(child) ? Promise.resolve() : new Promise((r) => child.once('exit', r));
const tick = () => new Promise((r) => setImmediate(r));

(async () => {
  await extension.activate({ subscriptions: [] });
  const first = clients[0];
  assert.strictEqual(first.state, State.Running);

  // The server reads all of these from disk, and is told when one changes:
  // Cargo.toml has the size tier the files are checked for.
  assert.strictEqual(watched.length, 1);
  const names = /^\*\*\/\{(.*)\}$/.exec(watched[0])[1].split(',');
  assert.deepStrictEqual(names.sort(), ['*.ljos', '*.lts', '*.qml', '*.ts', 'Cargo.toml']);

  // The server does not answer `shutdown`: it is ended, and the next starts.
  first.shutdown = 'times out';
  await commands['ljos.restartServer']();
  await tick();
  assert.ok(exited(first.child), 'the server that did not shut down is ended');
  assert.strictEqual(clients.length, 2, 'the restart starts the next server');
  assert.strictEqual(clients[1].state, State.Running);
  assert.deepStrictEqual(errors, []);

  // The client is restarting a crashed server: the stop waits for it.
  const second = clients[1];
  second.setState(State.Starting);
  const restarting = commands['ljos.restartServer']();
  await tick();
  assert.strictEqual(second.stops, 0, 'no stop while the client is starting');
  second.setState(State.Running);
  await restarting;
  assert.strictEqual(second.stops, 1);
  await gone(second.child);
  assert.strictEqual(clients.length, 3);

  // A server that cannot be ended stays owned, and no second one starts.
  const third = clients[2];
  third.shutdown = 'times out';
  third.child.kill = () => true;
  await assert.rejects(commands['ljos.restartServer']());
  assert.strictEqual(clients.length, 3, 'no server starts beside the one still running');
  assert.strictEqual(errors.length, 1, 'the failed stop is told');
  // The client now calls itself Stopped and its stop resolves; the process
  // still runs, so it is still owned.
  await assert.rejects(commands['ljos.restartServer']());
  assert.strictEqual(clients.length, 3, 'a stop that resolved does not hand the server over');
  assert.ok(!exited(third.child));
  assert.strictEqual(errors.length, 2);
  delete third.child.kill;
  await extension.deactivate();
  assert.strictEqual(third.stops, 3, 'deactivation still reaches the server');
  await gone(third.child);

  // A client stuck starting does not hang deactivation, and its process ends.
  await extension.activate({ subscriptions: [] });
  const fourth = clients[3];
  fourth.setState(State.Starting);
  const before = Date.now();
  await extension.deactivate();
  assert.ok(Date.now() - before < 1000, 'deactivation is bounded');
  await gone(fourth.child);

  // A start that failed with a process that cannot be ended keeps it owned.
  nextStart = 'fails unkillable';
  await commands['ljos.restartServer']();
  const fifth = clients[4];
  assert.match(errors.at(-1), /did not stop/);
  assert.ok(!exited(fifth.child));
  nextStart = 'runs';
  await assert.rejects(commands['ljos.restartServer']());
  assert.strictEqual(clients.length, 5, 'no server starts beside the one that failed to start');
  delete fifth.child.kill;
  await commands['ljos.restartServer']();
  await gone(fifth.child);
  assert.strictEqual(clients.length, 6);
  assert.strictEqual(clients[5].state, State.Running);
  await extension.deactivate();
  await gone(clients[5].child);

  console.log('vscode: ok');
})().catch((e) => {
  for (const c of clients) c.child?.kill('SIGKILL');
  console.error(e);
  process.exit(1);
}).finally(() => fs.rmSync(dir, { recursive: true, force: true }));
