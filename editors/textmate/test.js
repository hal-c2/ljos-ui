// Offline check of the TextMate grammars: valid JSON, every include resolves
// inside the file (or names source.ts), every regex compiles, a few patterns
// match the text they are written for, and the injection grammar brings the
// dialect into TypeScript's nested scopes. Oniguruma is not available
// offline, so regexes are tried as JavaScript's, which reads these the same.
'use strict';
const fs = require('fs');
const path = require('path');
const assert = require('assert');

const load = (f) => JSON.parse(fs.readFileSync(path.join(__dirname, f), 'utf8'));
const grammars = { ljos: load('ljos.tmLanguage.json'), lts: load('lts.tmLanguage.json') };
const injection = load('ljos-dialect.injection.tmLanguage.json');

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
  assert.ok(rx(g, 'match-block', 'begin').test('const v = match (x) {'));
  assert.ok(!rx(g, 'match-block', 'begin').test('text.match(re)'));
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
// A pragma's value is names and strings, and a string may have a space.
const pragma = new RegExp(qml.find((p) => p.match && p.match.includes('(pragma)')).match);
for (const value of ['Bound', '"My Context"', "'My; \\'own\\''", '"A b", C , \'D\'']) {
  assert.strictEqual(pragma.exec(`pragma Translator: ${value}; // c`)[4], value);
}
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

// The injection: every rule it brings is one of source.lts's, and VS Code
// loads it into both grammars (the extension's manifest and sync script).
{
  for (const { include } of injection.patterns) {
    const [scope, rule] = include.split('#');
    assert.strictEqual(scope, 'source.lts', `injection: ${include} is not a source.lts rule`);
    assert.ok(grammars.lts.repository[rule], `injection: unknown rule ${include}`);
  }
  const manifest = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'vscode', 'package.json'), 'utf8'));
  const entry = manifest.contributes.grammars.find((g) => g.scopeName === injection.scopeName);
  assert.ok(entry, 'package.json contributes the injection grammar');
  assert.deepStrictEqual(entry.injectTo, ['source.lts', 'source.ljos']);
  assert.strictEqual(path.basename(entry.path), 'ljos-dialect.injection.tmLanguage.json');
  const sync = fs.readFileSync(path.join(__dirname, '..', 'vscode', 'scripts', 'sync-grammars.js'), 'utf8');
  assert.ok(sync.includes(`'${path.basename(entry.path)}'`), 'the sync script copies the injection grammar');
}

// A stand-in for source.ts, shaped like TypeScript's grammar where it
// matters here: a declaration, a block and a call each open a scope whose
// rules are TypeScript's own, so none of source.lts's top-level rules reach
// inside. The real grammar is not available offline.
const ts = {
  comment: { match: '//.*', name: 'comment.line.double-slash.ts' },
  string: { begin: '"', end: '"', name: 'string.quoted.double.ts' },
  arrow: { match: '=>', name: 'storage.type.function.arrow.ts' },
  ret: { match: '\\breturn\\b', name: 'keyword.control.flow.ts' },
  number: { match: '\\b\\d+\\b', name: 'constant.numeric.decimal.ts' },
};
ts.round = { begin: '\\(', end: '\\)', name: 'meta.brace.round.ts' };
ts.block = { begin: '\\{', end: '\\}', name: 'meta.block.ts' };
ts.decl = { begin: '\\b(?:const|let|var)\\b', end: ';', name: 'meta.var.expr.ts' };
ts.round.patterns = [ts.comment, ts.string, ts.block, ts.round];
ts.block.patterns = [ts.comment, ts.string, ts.decl, ts.ret, ts.block, ts.round];
ts.decl.patterns = [ts.comment, ts.string, ts.arrow, ts.block, ts.round];
const tsTop = [ts.comment, ts.string, ts.decl, ts.block, ts.round];

// `L:a b -c, …`: does one of the selector's parts match the scope stack?
// A scope matches a name equal to it or one of its dot-prefixed parents.
function selects(selector, stack) {
  const is = (scope, name) => scope === name || scope.startsWith(`${name}.`);
  return selector.split(',').some((part) => {
    const words = part.trim().replace(/^[LR]:/, '').split(/\s+/);
    const want = words.filter((w) => !w.startsWith('-'));
    const not = words.filter((w) => w.startsWith('-')).map((w) => w.slice(1));
    let at = 0;
    for (const scope of stack) if (at < want.length && is(scope, want[at])) at += 1;
    return at === want.length && !not.some((n) => stack.some((s) => is(s, n)));
  });
}

// Tokens of one .lts (or .ljos) line: each named match with the scopes around it. The
// earliest match wins; on a tie an `L:` injection comes first, then the
// scope's end, then its rules in order.
function tokens(text, { inject = true, grammar = 'lts' } = {}) {
  const rule = (r) => {
    if (!r.include) return [r];
    const [scope, name] = r.include.split('#');
    if (scope === 'source.ts') {
      const part = { comment: [ts.comment], string: [ts.string], 'numeric-literal': [ts.number] }[name];
      return part || tsTop;
    }
    const repo = scope === '' ? grammars[grammar].repository : grammars.lts.repository;
    const found = repo[name];
    return found.patterns && !found.begin && !found.match ? found.patterns.flatMap(rule) : [found];
  };
  const out = [];
  const injected = injection.patterns.flatMap(rule);
  const run = (patterns, pos, end, stack) => {
    const own = patterns.flatMap(rule);
    for (let steps = 0; pos < text.length; steps++) {
      assert.ok(steps < 10000, `tokens: no progress at ${pos} in ${text}`);
      const candidates = [
        ...(inject && selects(injection.injectionSelector, stack) ? injected : []),
        ...(end ? [{ end }] : []),
        ...own,
      ];
      let best;
      for (const r of candidates) {
        const re = new RegExp(r.end && !r.begin ? r.end : r.begin || r.match, 'g');
        re.lastIndex = pos;
        const m = re.exec(text);
        if (m && (!best || m.index < best.m.index)) best = { r, m };
      }
      if (!best) return text.length;
      const { r, m } = best;
      const next = m.index + Math.max(m[0].length, 1);
      if (r.end && !r.begin) return m.index + m[0].length;
      // A begin rule's name is its scope; a match rule's is its token's.
      const inner = r.begin && r.name ? [...stack, r.name] : stack;
      const captures = Object.entries((r.begin ? r.beginCaptures : r.captures) || {});
      for (const [group, { name }] of captures) {
        if (m[group] !== undefined) out.push({ text: m[group], scopes: [...inner, name] });
      }
      if (!r.begin && !captures.length && r.name) out.push({ text: m[0], scopes: [...stack, r.name] });
      pos = r.begin ? Math.max(run(r.patterns || [], m.index + m[0].length, r.end, inner), next) : next;
    }
    return pos;
  };
  run(grammars[grammar].patterns, 0, undefined, [`source.${grammar}`]);
  return out;
}
const named = (list, scope) => list.filter((t) => t.scopes.at(-1) === scope);
{
  // The issue's line: source.ts takes the declaration, and its initializer
  // is TypeScript's scope.
  const line = 'const result = value |> Math.max(%, 0);';
  assert.deepStrictEqual(named(tokens(line, { inject: false }), 'keyword.operator.pipe.ljos'), [],
    'without the injection the declaration hides the pipe');
  const pipe = named(tokens(line), 'keyword.operator.pipe.ljos');
  assert.strictEqual(pipe.length, 1);
  assert.ok(pipe[0].scopes.includes('meta.var.expr.ts'));
  const topic = named(tokens(line), 'variable.language.topic.ljos');
  assert.strictEqual(topic.length, 1);
  assert.deepStrictEqual(topic[0].scopes.slice(1, -1), ['meta.var.expr.ts', 'meta.brace.round.ts']);

  // Nested: a declaration in a block in an arrow function in a declaration.
  const nested = tokens('const f = () => { const v = x |> g(%); return v is Point; };');
  const deep = named(nested, 'keyword.operator.pipe.ljos')[0];
  assert.deepStrictEqual(deep.scopes.slice(1, -1), ['meta.var.expr.ts', 'meta.block.ts', 'meta.var.expr.ts']);
  assert.strictEqual(named(nested, 'variable.language.topic.ljos').length, 1);
  const is = named(nested, 'keyword.operator.is.ljos');
  assert.strictEqual(is.length, 1);
  assert.ok(is[0].scopes.includes('meta.block.ts'));

  // match, its arms' patterns and `using` inside TypeScript's scopes.
  const arms = tokens('const s = match (n) { when { kind: "a", let x }: x; when 0: "zero" };');
  assert.strictEqual(named(arms, 'keyword.control.match.ljos').length, 1);
  assert.strictEqual(named(arms, 'keyword.control.when.ljos').length, 2);
  assert.deepStrictEqual(named(arms, 'variable.other.binding.ljos').map((t) => t.text), ['x']);
  assert.ok(named(arms, 'keyword.control.when.ljos').every((t) =>
    t.scopes.includes('meta.var.expr.ts') && t.scopes.includes('meta.match.body.ljos')));
  const using = tokens('function f() { using r = open(p); }');
  assert.strictEqual(named(using, 'storage.type.using.ljos').length, 1);

  // Arms are read only in a match's body: a `when` or `default` anywhere
  // else is TypeScript's name or key, and opens no pattern.
  const body = tokens('const s = match (n) { when 0: "zero"; default: "other" };');
  assert.strictEqual(named(body, 'keyword.control.default.ljos').length, 1);
  assert.ok(named(body, 'keyword.control.when.ljos')[0].scopes.includes('meta.match.body.ljos'));
  for (const plain of [
    'const when = flag ? 1 : 2;',
    'const o = { when : 1, default : 2 };',
    'function f(when) { return when ? a : b; }',
    'match(x); const o = { when : 1 };',
    'when ? a : b;',
  ]) {
    for (const inject of [true, false]) {
      const arm = (t) =>
        t.scopes.includes('meta.pattern.ljos') ||
        ['keyword.control.when.ljos', 'keyword.control.default.ljos'].includes(t.scopes.at(-1));
      const arms = tokens(plain, { inject }).filter(arm);
      assert.deepStrictEqual(arms.map((t) => t.text), [], `no arm in ${plain}`);
    }
  }

  // .ljos reads arms the same way, in a match's body only.
  const ljos = (line) => tokens(line, { grammar: 'ljos' });
  const binding = ljos('    readonly property string s: match (n) { when 0: "zero"; default: "other" }');
  for (const keyword of ['keyword.control.when.ljos', 'keyword.control.default.ljos']) {
    const [t] = named(binding, keyword);
    assert.ok(t && t.scopes.includes('meta.match.body.ljos'), `${keyword} in the body`);
  }
  for (const plain of ['    function f() { const when = flag ? 1 : 2; }', '    property var o: ({ when : 1, default : 2 })']) {
    const arms = ljos(plain).filter((t) =>
      t.scopes.includes('meta.pattern.ljos') ||
      ['keyword.control.when.ljos', 'keyword.control.default.ljos'].includes(t.scopes.at(-1)));
    assert.deepStrictEqual(arms.map((t) => t.text), [], `no arm in ${plain}`);
  }

  // Strings and comments stay what they are.
  for (const quiet of ['const s = "a |> b(%) is c";', 'const t = 1; // x |> f(%) is y']) {
    const dialect = tokens(quiet).filter((t) => t.scopes.at(-1).endsWith('.ljos'));
    assert.deepStrictEqual(dialect, [], `nothing of the dialect in ${quiet}`);
  }
  // At the top level source.lts's own rules still apply.
  const top = tokens('value |> % + 1', { inject: false });
  assert.strictEqual(named(top, 'keyword.operator.pipe.ljos').length, 1);
  assert.strictEqual(named(top, 'variable.language.topic.ljos').length, 1);
}
console.log('textmate: ok');
