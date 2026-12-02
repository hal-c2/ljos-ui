// Drives extension.js's server lifecycle with stand-ins for `vscode` and
// `vscode-languageclient`, and a real process for the server: a restart
// whose server does not answer `shutdown` ends it and starts the next one; a
// stop waits while the client restarts a crashed server; a server that
// cannot be ended stays owned and is not doubled. Run by `mise run
// editors:check`; needs no npm install.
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
    this.setState(State.Running);
  }
  async stop() {
    this.stops += 1;
    if (this.state === State.Starting) throw new Error('the client is starting');
    if (this.shutdown === 'times out') throw new Error('Stopping the server timed out');
    this.child.kill('SIGKILL');
    this.setState(State.Stopped);
  }
  async dispose() {}
}

const vscode = {
  workspace: {
    getConfiguration: () => ({ get: () => server }),
    createFileSystemWatcher: () => ({ dispose() {} }),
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

const exited = (child) => child.exitCode !== null || child.signalCode !== null;
const gone = (child) =>
  exited(child) ? Promise.resolve() : new Promise((r) => child.once('exit', r));
const tick = () => new Promise((r) => setImmediate(r));

(async () => {
  await extension.activate({ subscriptions: [] });
  const first = clients[0];
  assert.strictEqual(first.state, State.Running);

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
  const kill = third.child.kill.bind(third.child);
  third.child.kill = () => true;
  await assert.rejects(commands['ljos.restartServer']());
  assert.strictEqual(clients.length, 3, 'no server starts beside the one still running');
  assert.strictEqual(errors.length, 1, 'the failed stop is told');
  third.child.kill = kill;
  third.shutdown = 'answers';
  await extension.deactivate();
  assert.strictEqual(third.stops, 2, 'deactivation still reaches the server');
  await gone(third.child);

  console.log('vscode: ok');
})().catch((e) => {
  for (const c of clients) c.child?.kill('SIGKILL');
  console.error(e);
  process.exit(1);
}).finally(() => fs.rmSync(dir, { recursive: true, force: true }));
