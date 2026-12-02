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
// A match arm's `default:` is the keyword, not a property binding.
const binding = qml.find((p) => p.match && p.match.includes('(:)(?!:)'));
assert.ok(new RegExp(binding.match).test('    width: 3'));
assert.ok(!new RegExp(binding.match).test('        default: 3;'), 'default: is not a binding');
assert.ok(find('ljos', 'default-arm', '        default: 3;'));

// A small TextMate scanner for one line: begin/end and match rules and
// includes, the earliest match winning and the first rule on a tie, which is
// how TextMate reads them. Enough to see where a nested rule ends.
function scan(g, text) {
  const repo = grammars[g].repository;
  // An include names a rule, or a list of them; source.ts is left out.
  const rules = (list, seen = new Set()) =>
    list.flatMap((r) => {
      if (!r.include) return r.begin || r.match ? [r] : rules(r.patterns || [], seen);
      if (!r.include.startsWith('#') || seen.has(r.include)) return [];
      return rules([repo[r.include.slice(1)]], new Set(seen).add(r.include));
    });
  const scopes = [];
  let steps = 0;
  const run = (list, pos, end, name) => {
    while (pos < text.length) {
      assert.ok(++steps < 10000, `scan: no progress at ${pos} in ${text}`);
      let best;
      const close = end && { end };
      const candidates = (close ? [close] : []).concat(rules(list));
      for (const r of candidates) {
        const re = new RegExp(r === close ? end : r.begin || r.match, 'g');
        re.lastIndex = pos;
        const m = re.exec(text);
        if (m && (!best || m.index < best.m.index)) best = { r, m };
      }
      if (!best) return text.length;
      const after = best.m.index + Math.max(best.m[0].length, 1);
      if (best.r === close) {
        scopes.push([name, best.m.index]);
        return best.m.index + best.m[0].length;
      }
      pos = best.r.begin
        ? Math.max(run(best.r.patterns || [], best.m.index + best.m[0].length, best.r.end, best.r.name), after)
        : after;
    }
    return pos;
  };
  run(grammars[g].patterns, 0, undefined, undefined);
  return scopes;
}
// `${render({ value: 1 }) + suffix}` ends at its own brace, not the object's.
{
  const text = 'text: `a ${render({ value: 1 }) + suffix} b`';
  const ends = scan('ljos', text);
  const interpolation = ends.find(([name]) => name === 'meta.template.expression.ljos');
  assert.strictEqual(interpolation[1], text.lastIndexOf('}'), 'the interpolation ends at its own }');
  const simple = 'text: `a ${value} b`';
  assert.strictEqual(scan('ljos', simple).find(([n]) => n === 'meta.template.expression.ljos')[1], simple.indexOf('}'));
}
console.log('textmate: ok');
