# Sources:
#   docs/DIALECT.md (§4.4: TypeScript modules)
#   https://www.typescriptlang.org/docs/handbook/2/types-from-types.html
#   https://www.typescriptlang.org/docs/handbook/type-inference.html#best-common-type
#   https://www.typescriptlang.org/docs/handbook/type-inference.html#contextual-typing
#   https://www.typescriptlang.org/tsconfig/#exactOptionalPropertyTypes
# Qt imports only JavaScript: a `.ts` module is Ljós's own, so there is nothing to compare it with.
# Each verdict was checked against TypeScript 7.0.2 with Ljós's options (`--strict
# --noUncheckedIndexedAccess --exactOptionalPropertyTypes`); the comment above a scenario gives
# TypeScript's codes by line.

@ljos-only @headless
Feature: A literal beside another value in a TypeScript module
  `said ?? {}` is one of two values, as are `a || b`, `on ? a : b`, an
  array's elements and what a function returns or yields. An object or array
  literal written there is taken in by the other one's type where that has
  each member the literal writes, so that what the other type says of a key
  can still be read. What stands right of `??` and `||` is typed by the left.

  Background:
    Given the file "Use.ljos":
      """ljos
      import Ljos.Ui
      import "joined.ts" as Joined

      Item {
          property string word: Joined.word
      }
      """

  # TypeScript: each line is accepted.
  Scenario: A literal written beside a wider type is taken in by it
    Given the file "joined.ts" without its indentation:
      """ts
      type Said = { [id: string]: string }
      type Part = { a?: number; b?: string }
      type Deep = { p: Part; rows?: Part[]; r?: string }
      export function coalesce(said: Said | undefined, id: string): string | undefined { const during = said ?? {}; return during[id] }
      export function or(said: Said | undefined, id: string): string | undefined { return (said || {})[id] }
      export function either(said: Said, on: boolean, id: string): string | undefined { const during = on ? {} : said; return during[id] }
      export function named(part: Part | undefined): number | undefined { const q = part ?? {}; return q.a }
      export function some(part: Part | undefined): string | undefined { const q = part ?? { a: 1 }; return q.b }
      export function keyed(said: Said | undefined, id: string): string | undefined { const q = said ?? { x: "y" }; return q[id] }
      export function copied(part: Part | undefined, one: { a: number }): string | undefined { const q = part ?? { ...one }; return q.b }
      export function apart(part: Part | undefined): string | undefined { const { b } = part ?? {}; return b }
      export function nested(part: Part, on: boolean, off: boolean): string | undefined { const q = on ? part : off ? {} : { a: 1 }; return q.b }
      export function deep(d: Deep, on: boolean): string | undefined { const q = on ? d : { p: {}, rows: [{}] }; return q.r }
      export function listed(part: Part): number | undefined { const l = [part, {}]; return l[0]?.a }
      function made(said: Said, on: boolean) { if (on) { return {} } return said }
      export function returned(said: Said, on: boolean, id: string): string | undefined { return made(said, on)[id] }
      function* each(part: Part) { yield part; yield {} }
      export function yielded(part: Part): string | undefined { for (const x of each(part)) { return x.b } return undefined }
      export function wrote(said: Said | undefined, id: string): void { const m = said ?? {}; m[id] = "s" }
      export const word: string = "a"
      """
    When the files are checked
    Then the check reports:
      """
      2 files, 0 errors, 0 warnings
      """

  # TypeScript: TS2339 at 5, 7, 8, 10 to 13; TS7053 at 6 and 9.
  Scenario: A literal with a member the other type lacks, and a value that is no literal there, keep their own type
    Given the file "joined.ts" without its indentation:
      """ts
      type Said = { [id: string]: string }
      type Part = { a?: number; b?: string }
      type Full = { a: number; b: string }
      type Deep = { p: Part; r?: string }
      export function full(u: Full | undefined): number | undefined { const q = u ?? {}; return q.a }
      export function other(said: Said | undefined, id: string): string | number | undefined { const q = said ?? { x: 1 }; return q[id] }
      export function excess(part: Part, on: boolean): string | undefined { const q = on ? part : { a: 1, c: 2 }; return q.b }
      export function inner(d: Deep, on: boolean): string | undefined { const q = on ? d : { p: { z: 1 } }; return q.r }
      export function kept(said: Said | undefined, id: string): string | undefined { const e = {}; const q = said ?? e; return q[id] }
      export function given(part: Part | undefined, e: { a: number }): string | undefined { const q = part ?? e; return q.b }
      export function held(d: Deep, e: { a: number }, on: boolean): string | undefined { const q = on ? d : { p: e }; return q.r }
      export function none(part: Part | undefined): string | undefined { const q = part ?? { a: undefined }; return q.b }
      export function fixed(part: Part | undefined): string | undefined { const q = part ?? ({ a: 1 } as const); return q.b }
      export const word: string = "a"
      """
    When the files are checked
    Then the check reports:
      """
      joined.ts:5:93: error: `a` has no type: `{}` has no member of that name [ts-no-any]
      joined.ts:6:125: error: `q[id]` has no type: `{ x: number }` has no index signature of string keys [ts-no-any]
      joined.ts:7:118: error: `b` has no type: `{ a: number; c: number }` has no member of that name [ts-no-any]
      joined.ts:8:112: error: `r` has no type: `{ p: { z: number } }` has no member of that name [ts-no-any]
      joined.ts:9:122: error: `q[id]` has no type: `{}` has no index signature of string keys [ts-no-any]
      joined.ts:10:117: error: `b` has no type: `{ a: number }` has no member of that name [ts-no-any]
      joined.ts:11:122: error: `r` has no type: `{ p: { a: number } }` has no member of that name [ts-no-any]
      joined.ts:12:113: error: `b` has no type: `{ a: undefined }` has no member of that name [ts-no-any]
      joined.ts:13:117: error: `b` has no type: `{ a: 1 }` has no member of that name [ts-no-any]
      2 files, 9 errors, 0 warnings
      ljos: 9 errors
      """

  # TypeScript: TS2322 at 19, TS2339 at 20; the others are accepted, 23 too, whose `never[]` Ljós asks to be written.
  Scenario: The left side types what is written as the right one, and another value what an empty array holds
    Given the file "joined.ts" without its indentation:
      """ts
      type Part = { a?: number; b?: string }
      type Kind = { kind: "a" | "b"; n?: number }
      type Tagged = { tag: "a"; x?: number } | { tag: "b"; y?: number }
      type Runs = { run: (n: number) => string; more?: number }
      export function kind(u: Kind | undefined): "a" | "b" { const q = u ?? { kind: "a" }; return q.kind }
      export function kindOr(u: Kind | undefined): number | undefined { const q = u || { kind: "b" }; return q.n }
      export function tagged(u: Tagged | undefined): number | undefined { const q = u ?? { tag: "a" }; return q.tag === "a" ? q.x : q.y }
      export function list(xs: Part[] | undefined): number | undefined { const q = xs ?? []; return q[0]?.a }
      export function listOr(xs: number[] | undefined): number[] { return xs || [] }
      export function rows(u: { rows: Part[]; more?: number } | undefined): number | undefined { const q = u ?? { rows: [] }; return q.more }
      export function tuple(u: [number, string] | undefined): string { const q = u ?? [1, "a"]; return q[1] }
      export function runs(u: Runs | undefined): string { const q = u ?? { run: n => n.toFixed(1) }; return q.run(1) }
      export function calls(u: ((n: number) => string) | undefined): string { const q = u ?? (n => n.toFixed(1)); return q(1) }
      export function other(u: (() => string) | undefined): string | number { const q = u ?? (() => 1); return q() }
      export function empty(xs: number[], on: boolean): number | undefined { const q = on ? xs : []; return q[0] }
      export function emptyFirst(xs: number[]): number | undefined { const q = [[], xs]; return q[0]?.[0] }
      function made(xs: number[], on: boolean) { if (on) { return [] } return xs }
      export function returned(xs: number[]): number | undefined { return made(xs, true)[0] }
      export function wrongKind(u: Kind | undefined): "a" | "b" { const q = u ?? { kind: "c" }; return q.kind }
      export function eitherKind(u: Kind, on: boolean): number | undefined { const q = on ? u : { kind: "a" }; return q.n }
      function* rowsOf(xs: number[]) { yield []; yield xs }
      export function yielded(xs: number[]): number | undefined { for (const row of rowsOf(xs)) { return row[0] } return undefined }
      function none(on: boolean) { if (on) { return [] } return [] }
      export const word: string = "a"
      """
    When the files are checked
    Then the check reports:
      """
      joined.ts:19:91: error: this function returns `"a" | "b"`; this gives it `"a" | "b" | "c"` [ts-assign-type]
      joined.ts:20:115: error: `n` has no type: `{ kind: string }` has no member of that name [ts-no-any]
      joined.ts:23:47: error: `[]` has no type: write the array's type where it goes (`const xs: number[] = []`) [ts-no-any]
      joined.ts:23:59: error: `[]` has no type: write the array's type where it goes (`const xs: number[] = []`) [ts-no-any]
      2 files, 4 errors, 0 warnings
      ljos: 4 errors
      """

  # TypeScript: each line is accepted.
  Scenario: What `??=` and `||=` give is joined as `??` and `||` are, whichever part is written first
    Given the file "joined.ts" without its indentation:
      """ts
      type Part = { a?: number; b?: string }
      type Deep = { p?: Part; r?: string }
      export function kept(part: Part | undefined): string | undefined { let p = part; return (p ??= {}).b }
      export function either(part: Part | undefined): string | undefined { let p = part; return (p ||= { a: 1 }).b }
      export function member(d: Deep): string | undefined { return (d.p ??= {}).b }
      export function entry(m: { [key: string]: Part }, k: string): string | undefined { return (m[k] ??= {}).b }
      export function assigned(part: Part, on: boolean): string | undefined { let p: Part = part; const q = on ? part : (p = {}); return q.b }
      export function first(u: Part, on: boolean): string | undefined { const q = on ? { p: u } : { p: {} }; return q.p.b }
      export function last(u: Part, on: boolean): string | undefined { const q = on ? { p: {} } : { p: u }; return q.p.b }
      export const word: string = "a"
      """
    When the files are checked
    Then the check reports:
      """
      2 files, 0 errors, 0 warnings
      """

  # TypeScript: TS2532 and TS2339 at 3, TS2339 at 4, 6 and 7, TS2353 at 5,
  # where Ljós says of the read after it too that there is no `b`.
  Scenario: What `=` and `&&=` give is what is written, and `{}` takes in nothing that says more
    Given the file "joined.ts" without its indentation:
      """ts
      type Part = { a?: number; b?: string }
      type Bare = { p: {} }
      export function both(part: Part | undefined): string | undefined { let p = part; return (p &&= {}).b }
      export function alone(part: Part): string | undefined { let p: Part = part; return (p = {}).b }
      export function excess(part: Part | undefined): string | undefined { let p = part; return (p ??= { c: 1 }).b }
      export function declared(w: Bare, u: Part, on: boolean): string | undefined { const q = on ? w : { p: u }; return q.p.b }
      export function listed(u: Part, on: boolean): string | undefined { const q = on ? { p: u } : { p: [{}] }; return q.p.b }
      export const word: string = "a"
      """
    When the files are checked
    Then the check reports:
      """
      joined.ts:3:89: error: `(p &&= {})` may be undefined: compare it with `undefined` first [ts-assign-type]
      joined.ts:3:100: error: `b` has no type: `{}` has no member of that name [ts-no-any]
      joined.ts:4:93: error: `b` has no type: `{}` has no member of that name [ts-no-any]
      joined.ts:5:100: error: `p` is `{ a?: number; b?: string }`, which has no `c` [ts-assign-type]
      joined.ts:5:108: error: `b` has no type: `{ c: number }` has no member of that name [ts-no-any]
      joined.ts:6:119: error: `b` has no type: `{}` has no member of that name [ts-no-any]
      joined.ts:7:118: error: `b` has no type: a {}[] has no member of that name [ts-no-any]
      2 files, 7 errors, 0 warnings
      ljos: 7 errors
      """

  # TypeScript: TS2532 at 3, TS2322 at 10, 11 and 12, TS2375 at 13; the others
  # are accepted, 14 too, whose `never[]` Ljós asks to be written.
  Scenario: An empty array within a literal is of what stands beside it, and a function holds what it says it returns
    Given the file "joined.ts" without its indentation:
      """ts
      type Row = { list: number[]; name?: string }
      export const deep = (): number[] => [[[]], [[1]]].map(rows => rows.length)
      export const inner = (): number[] => [[[]], [[1]]].map(rows => rows[0].length)
      export const lists = (): number[] => [{ list: [] }, { list: [1] }].flatMap(row => row.list)
      export const chosen = (c: boolean, row: Row): number[] => (c ? { list: [] } : row).list
      export const turned = (c: boolean, row: Row): number[] => (c ? row : { list: [] }).list
      export const nested = (c: boolean, row: Row, d: boolean): number[] => (c ? { list: d ? [] : [] } : row).list
      export const first = (c: boolean, row: Row): number[] => { const { list } = c ? { list: [] } : row; return list }
      export const made = (f?: () => number[]): number[] => (f ?? ((): number[] => []))()
      export const wrong = (c: boolean, row: Row): string[] => { const all = c ? { list: [] } : row; return all.list }
      export const words = (): string[] => { const all = [{ list: [] }, { list: [1] }]; return all.flatMap(row => row.list) }
      export const held = (f?: () => number[]): void => { const g = f ?? ((): number[] => ["a"]) }
      export const exact = (f?: () => Row): void => { const g = f ?? ((): Row => ({ list: [], name: undefined })) }
      export const alone = () => [{ list: [] }, { list: [] }]
      export const word: string = "a"
      """
    When the files are checked
    Then the check reports:
      """
      joined.ts:3:64: error: `rows[0]` may be undefined, as an index may be past the end: check it first [ts-index-undefined]
      joined.ts:10:96: error: this function returns a string[]; this gives it a number[] [ts-assign-type]
      joined.ts:11:83: error: this function returns a string[]; this gives it a number[] [ts-assign-type]
      joined.ts:12:86: error: `[0]` is a number; this gives it a string [ts-assign-type]
      joined.ts:13:95: error: `name` is optional: leave it out rather than set it to undefined [ts-optional-exact]
      joined.ts:14:37: error: `[]` has no type: write the array's type where it goes (`const xs: number[] = []`) [ts-no-any]
      joined.ts:14:51: error: `[]` has no type: write the array's type where it goes (`const xs: number[] = []`) [ts-no-any]
      2 files, 7 errors, 0 warnings
      ljos: 7 errors
      """
