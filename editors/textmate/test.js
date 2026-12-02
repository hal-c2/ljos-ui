// Offline check of the TextMate grammars: valid JSON, every include resolves
// inside the file (or names source.ts), every regex compiles, and a few
// patterns match the text they are written for. Oniguruma is not available
// offline, so regexes are tried as JavaScript's, which reads these the same.
'use strict';
const fs = require('fs');
const path = require('path');
const assert = require('assert');

const load = (f) => JSON.parse(fs.readFileSync(path.join(__dirname, f), 'utf8'));
const grammars = { ljos: load('ljos.tmLanguage.json'), lts: load('lts.tmLanguage.json') };

function walk(node, visit) {
  if (Array.isArray(node)) return node.forEach((n) => walk(n, visit));
  if (node && typeof node === 'object') {
    visit(node);
    for (const v of Object.values(node)) walk(v, visit);
  }
}

for (const [name, g] of Object.entries(grammars)) {
  assert.strictEqual(g.scopeName, `source.${name}`);
  walk(g, (n) => {
    for (const key of ['match', 'begin', 'end']) {
      if (typeof n[key] === 'string') new RegExp(n[key], 'u'.repeat(0));
    }
    if (typeof n.include === 'string') {
      const inc = n.include;
      if (inc.startsWith('#')) {
        assert.ok(g.repository[inc.slice(1)], `${name}: unknown include ${inc}`);
      } else {
        assert.ok(inc === '$self' || inc.startsWith('source.ts'), `${name}: unexpected include ${inc}`);
      }
    }
  });
}

const rx = (g, rule, key = 'match') => new RegExp(grammars[g].repository[rule][key]);
const find = (g, rule, text) => rx(g, rule).exec(text);

// the pipe and its topic
assert.ok(find('ljos', 'pipe', 'a |> f(%)'));
assert.ok(!find('ljos', 'pipe', 'a || b'));
for (const g of ['ljos', 'lts']) {
  assert.ok(find(g, 'topic', 'x |> Math.max(%, 0)'), 'topic in a call');
  assert.ok(find(g, 'topic', 'x |> % * 2'), 'topic as operand');
  assert.ok(!find(g, 'topic', 'n % 2'), 'remainder is not the topic');
  const m = find(g, 'topic', 'n |> % % 2');
  assert.strictEqual(m.index, 5, 'only the operand % is the topic');
}
// match, when, default, is, using
for (const g of ['ljos', 'lts']) {
  assert.ok(find(g, 'match-expression', 'const v = match (x) {'));
  assert.ok(!find(g, 'match-expression', 'text.match(re)'));
  assert.ok(rx(g, 'when-arm', 'begin').test('  when { status: 200, let body }: body;'));
  assert.ok(find(g, 'default-arm', '  default: 3;'));
  assert.ok(find(g, 'is-operator', 'if (x is String) {'));
  assert.ok(find(g, 'using-declaration', 'using r = open(p)'));
  assert.ok(!find(g, 'using-declaration', 'using(x)'));
}
// QML structure
const qml = grammars.ljos.repository['qml-structure'].patterns;
const hit = (text) => qml.findIndex((p) => new RegExp(p.match).test(text));
assert.ok(hit('pragma Singleton') >= 0);
assert.ok(hit('import "logic/dial.ts" as Dial') >= 0);
assert.ok(hit('    readonly property real cx: width / 2') >= 0);
assert.ok(hit('    signal picked(node: string)') >= 0);
assert.ok(hit('    id: root') >= 0);
assert.ok(hit('    onClicked: toggle()') >= 0);
assert.ok(hit('    Rectangle {') >= 0);
assert.ok(hit('    anchors.fill: parent') >= 0);
console.log('textmate: ok');
