# Sources:
#   docs/DIALECT.md (§4.4: TypeScript modules)
#   https://www.typescriptlang.org/docs/handbook/2/objects.html
#   https://www.typescriptlang.org/docs/handbook/2/everyday-types.html#union-types
#   https://www.typescriptlang.org/docs/handbook/release-notes/typescript-4-9.html#the-satisfies-operator
# Qt imports only JavaScript: a `.ts` module is Ljós's own, so there is nothing to compare it with.
# Each message was checked against TypeScript 7.0.2 with Ljós's options (`--strict
# --noUncheckedIndexedAccess --exactOptionalPropertyTypes`): the comment above a scenario gives
# TypeScript's codes by line and column. Ljós says it in its own words, but names the types
# TypeScript names and points where TypeScript points.

@ljos-only @headless
Feature: A checker message names the types as TypeScript writes them, where TypeScript says it
  A message about a value that does not go where it is put writes each
  type as TypeScript does: an object type by its members, `{}` when it has
  none, an interface by its name, an array of readonly arrays with its
  parentheses, and a union's parts in TypeScript's order, type parameters
  before object types and `undefined` last. Where the types are objects,
  it names the member that differs. It is said where TypeScript says it: at
  the name a declaration gives, at `return`, at the place an assignment
  writes and at the `satisfies` keyword; at each member's key, each
  element and an arrow's body where an object, an array or an arrow is
  written out, the arrow one of an expression whose parameters are not
  typed, any other function said once where it goes; where a call's
  arguments are missing or past the last; at a readonly member's name; at
  a predicate's type; and at what is read where it may have no members.

  Background:
    Given the file "Messages.ljos":
      """ljos
      import Ljos.Ui
      import "messages.ts" as Messages
      Item {}
      """

  # TypeScript: TS1360 at 2:5; TS2322 at 5:3.
  Scenario: An object type with no members is written {}
    Given the file "messages.ts" without its indentation:
      """ts
      export function empty(x: { a: unknown }): void {
        x satisfies { a: {} }
      }
      export function nothing(o: {}): string {
        return o
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:2:5: error: this is to satisfy `{ a: {} }`; its `a` is an unknown value, not `{}` [ts-assign-type]
      messages.ts:5:3: error: this function returns a string; this gives it `{}` [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # TypeScript: TS2322 at 3:3; TS2741 at 6:3 and 9:3.
  Scenario: Two object types are named, and so is the member they differ by
    Given the file "messages.ts" without its indentation:
      """ts
      interface Point { x: number; y: number }
      export function differs(x: { a: number }): { a: string } {
        return x
      }
      export function lacks(x: { a: number }): { b: number } {
        return x
      }
      export function point(p: { x: number }): Point {
        return p
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:3:3: error: this function returns `{ a: string }`; this gives it `{ a: number }`, whose `a` is a number, not a string [ts-assign-type]
      messages.ts:6:3: error: this function returns `{ b: number }`; this gives it `{ a: number }`, which has no `b` [ts-assign-type]
      messages.ts:9:3: error: this function returns `Point`; this gives it `{ x: number }`, which has no `y` [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # TypeScript: TS2322 at 2:3 and 5:3.
  Scenario: An array of readonly arrays keeps the parentheses around its element
    Given the file "messages.ts" without its indentation:
      """ts
      export function rows(x: number): readonly (readonly number[])[] {
        return x
      }
      export function inner(x: number): (readonly string[])[] {
        return x
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:2:3: error: this function returns a readonly (readonly number[])[]; this gives it a number [ts-assign-type]
      messages.ts:5:3: error: this function returns a (readonly string[])[]; this gives it a number [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # TypeScript: TS2322 at 2:3 and 5:9.
  Scenario: undefined comes last in a union, and an index signature is written out
    Given the file "messages.ts" without its indentation:
      """ts
      export function maybe(x: string): undefined | "a" {
        return x
      }
      export function keyed(xs: number[]): void {
        const byName: { [key: string]: number } = xs
        void byName
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:2:3: error: this function returns `"a" | undefined`; this gives it `string` [ts-assign-type]
      messages.ts:5:9: error: `byName` is `{ [key: string]: number }`; this gives it a number[] [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # TypeScript: TS2322 at 2:3; TS1360 at 4:23.
  Scenario: An assignment is said at its target, and satisfies at its keyword
    Given the file "messages.ts" without its indentation:
      """ts
      export function assigned(totals: { b: number }, x: string): void {
        totals.b = x
      }
      export const fits = 1 satisfies string
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:2:3: error: `b` is a number; this gives it a string [ts-assign-type]
      messages.ts:4:23: error: this is to satisfy a string; it is a number [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # TypeScript: TS18048 at 14:50; TS2322 at 17:3 and 21:3.
  Scenario: An assignment that reads its target first reads what the target holds there
    Given the file "messages.ts" without its indentation:
      """ts
      export function unset(k: "a" | "b" | undefined): "b" {
        if (k === "a") return "b"
        k ??= "b"
        return k
      }
      export function count(n: number | undefined): number {
        if (n === undefined) return 0
        n += 1
        return n
      }
      export const given = (k: "a" | "b"): "b" => (k &&= "b")
      export const truth = (b: boolean): true => (b ||= true)
      export const twice = (n: number | undefined) => (n &&= n * 2)
      export const first = (n: number | undefined) => (n += 1)
      export function kept(n: number | undefined): number {
        n &&= 1
        return n
      }
      export function other(k: "a" | "b"): "a" {
        k &&= "b"
        return k
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:14:50: error: `+` needs numbers or a string, and this is a number or undefined [ts-assign-type]
      messages.ts:17:3: error: this function returns a number; this gives it a number or undefined [ts-assign-type]
      messages.ts:21:3: error: this function returns `"a"`; this gives it `"b"` [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # TypeScript: TS2322 at 1:50, 2:43, 3:49, 4:52, 5:49 and 5:57.
  Scenario: Each member and element that does not fit is said at its key, its element or an arrow's body
    Given the file "messages.ts" without its indentation:
      """ts
      export const point: { a: number; b: string } = { a: "x", b: "y" }
      export const keyed: { "b-c": string } = { ["b-c"]: 1 }
      export const pick: (n: number) => string = n => n
      export const rows: { [k: number]: string } = ["a", 1]
      export const both: { a: number; b: number } = { a: "x", b: "y" }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:1:50: error: `point.a` is a number; this gives it a string [ts-assign-type]
      messages.ts:2:43: error: `keyed.b-c` is a string; this gives it a number [ts-assign-type]
      messages.ts:3:49: error: this function returns a string; this gives it a number [ts-assign-type]
      messages.ts:4:52: error: `rows[1]` is a string; this gives it a number [ts-assign-type]
      messages.ts:5:49: error: `both.a` is a number; this gives it a string [ts-assign-type]
      messages.ts:5:57: error: `both.b` is a number; this gives it a string [ts-assign-type]
      2 files, 6 errors, 0 warnings
      ljos: 6 errors
      """

  # TypeScript: TS2554 at 3:20 and 4:31; TS2558 at 5:27.
  Scenario: A call given too few or too many arguments is said where they are missing or past the last
    Given the file "messages.ts" without its indentation:
      """ts
      function two(a: number, b: number): number { return a + b }
      function same<T>(x: T): T { return x }
      export const few = two(1)
      export const many = two(1, 2, 3)
      export const typed = same<number, string>(1)
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:3:20: error: this call needs 2 arguments, and is given 1 [ts-assign-type]
      messages.ts:4:31: error: this call takes 2 arguments, and is given 3 [ts-assign-type]
      messages.ts:5:27: error: this call takes 1 type arguments, and is given 2 [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # TypeScript: TS2540 at 3:5; TS2542 at 4:3 and 5:3.
  Scenario: A readonly member is said at its name, and a readonly index signature at what is written
    Given the file "messages.ts" without its indentation:
      """ts
      interface Fixed { readonly a: number }
      export function set(f: Fixed, r: { readonly [k: string]: number }): void {
        f.a = 1
        r["x"] = 1
        r.y = 2
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:3:5: error: `a` is readonly: build a new object with the value it should have [ts-readonly]
      messages.ts:4:3: error: `r["x"]` is readonly: build a new object with the value it should have [ts-readonly]
      messages.ts:5:3: error: `y` is readonly: build a new object with the value it should have [ts-readonly]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # TypeScript: TS2677 at 1:41; TS18046 at 3:10; TS18048 at 3:21.
  Scenario: A predicate is said at the type it narrows to, and a read of what may not have members at what is read
    Given the file "messages.ts" without its indentation:
      """ts
      export function isText(x: number): x is string { return typeof x === "number" }
      export function read(x: unknown, y: { a: number } | undefined): number {
        return x.length + y.a
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:1:41: error: `x is string` narrows `x`, a number, to what it cannot be: a string [ts-assign-type]
      messages.ts:3:10: error: `length` has no type: `x` is unknown: narrow it first (`typeof x === "object" && x !== null && "length" in x`), or decode it with a type guard [ts-no-any]
      messages.ts:3:21: error: `y` may be undefined: compare it with `undefined` first [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # TypeScript 7.0.2: TS2339 at 2:47, 3:50, 5:50, 7:51; TS2322 at 6:44; TS2551 at 8:49; TS7053 at
  # 9:45, 10:46. The other lines are accepted.
  Scenario: The last member of an optional chain is held to what is read like any other
    Given the file "messages.ts" without its indentation:
      """ts
      interface Part { a: number; q: { b: number }; o?: { d: number } }
      export const none = (p?: Part): unknown => p?.c
      export const after = (p?: Part): unknown => p?.q.c
      export const has = (p?: Part): number | undefined => p?.q.b
      export const needless = (p: Part): unknown => p?.c
      export const typed = (p?: Part): number => p?.a
      export const twice = (p?: Part): unknown => p?.o?.e
      export const text = (s?: string): unknown => s?.lenght
      export const keyed = (p?: Part): unknown => p?.["c"]
      export const within = (p?: Part): unknown => p?.q["c"]
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:2:47: error: `c` has no type: `Part` has no member of that name [ts-no-any]
      messages.ts:3:50: error: `c` has no type: `{ b: number }` has no member of that name [ts-no-any]
      messages.ts:5:50: error: `c` has no type: `Part` has no member of that name [ts-no-any]
      messages.ts:6:44: error: this function returns a number; this gives it a number or undefined [ts-assign-type]
      messages.ts:7:51: error: `e` has no type: `{ d: number }` has no member of that name [ts-no-any]
      messages.ts:8:49: error: `lenght` has no type: a string has no member of that name [ts-no-any]
      messages.ts:9:45: error: `p?.["c"]` has no type: `Part` has no member `c`, nor an index signature of its keys [ts-no-any]
      messages.ts:10:46: error: `p?.q["c"]` has no type: `{ b: number }` has no member `c`, nor an index signature of its keys [ts-no-any]
      2 files, 8 errors, 0 warnings
      ljos: 8 errors
      """

  # TypeScript: TS2375 at 4:9, 7:36 and 10:3; TS2412 at 5:3; TS2379 at 6:8.
  Scenario: An optional member set to undefined is said where the object goes
    Given the file "messages.ts" without its indentation:
      """ts
      interface Opt { a?: number }
      function take(o: Opt): void { void o }
      export function exact(n: number | undefined, o: Opt): Opt {
        const named: Opt = { a: n }
        o.a = n
        take({ a: n })
        const nested: { inner: Opt } = { inner: { a: n } }
        void named
        void nested
        return { a: n }
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:4:9: error: `a` is optional: leave it out rather than set it to undefined [ts-optional-exact]
      messages.ts:5:3: error: `a` is optional: leave it out rather than set it to undefined [ts-optional-exact]
      messages.ts:6:8: error: `a` is optional: leave it out rather than set it to undefined [ts-optional-exact]
      messages.ts:7:36: error: `a` is optional: leave it out rather than set it to undefined [ts-optional-exact]
      messages.ts:10:3: error: `a` is optional: leave it out rather than set it to undefined [ts-optional-exact]
      2 files, 5 errors, 0 warnings
      ljos: 5 errors
      """

  # TypeScript: TS7015 at 2:13; TS2322 at 5:9.
  Scenario: A text key of what has only number keys is said at the key, and an index past the end at the name
    Given the file "messages.ts" without its indentation:
      """ts
      export function keyed(xs: { [i: number]: string }, k: string): string | undefined {
        return xs[k]
      }
      export function first(xs: string[]): string {
        const x: string = xs[0]
        return x
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:2:13: error: `xs[k]` has no type: `{ [key: number]: string }` has no index signature of string keys [ts-no-any]
      messages.ts:5:9: error: `xs[0]` may be undefined, as an index may be past the end: check it first [ts-index-undefined]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # TypeScript: TS2322 at 3:9 and 4:9, naming `1 | object | T | U | Named | (() => void) | undefined`
  # and `number | "a" | "b" | boolean | T | string[] | Named | { a: number; } | undefined`.
  Scenario: A union is written as TypeScript writes it, type parameters before object types
    Given the file "messages.ts" without its indentation:
      """ts
      interface Named { n: number }
      export function order<T, U>(t: T, u: U): void {
        const v: undefined | U | object | T | Named | (() => void) | 1 = "c"
        const w: undefined | T | { a: number } | Named | boolean | 2 | 1 | "b" | "a" | string[] | number = "c"
        void v
        void w
        void t
        void u
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:3:9: error: `v` is `1 | object | T | U | Named | (() => void) | undefined`; this gives it `"c"` [ts-assign-type]
      messages.ts:4:9: error: `w` is `number | "a" | "b" | boolean | T | string[] | Named | { a: number } | undefined`; this gives it `"c"` [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # TypeScript: TS2322 at 3:9 and 4:9, naming `symbol | 1 | T | Named | (() => void) | `a${string}` |
  # `a${number}` | `b${string}` | Uppercase<string> | undefined` and `symbol | string[] | `x${string}` |
  # `x${bigint}` | `x${string}y` | Lowercase<string> | undefined`.
  Scenario: A union is written as TypeScript writes it, symbol before literals and templates after object types
    Given the file "messages.ts" without its indentation:
      """ts
      interface Named { n: number }
      export function order<T>(t: T): void {
        const v: undefined | `b${string}` | Uppercase<string> | (() => void) | `a${number}` | `a${string}` | symbol | T | Named | 1 = true
        const w: `x${bigint}` | undefined | `x${string}y` | `x${string}` | Lowercase<string> | symbol | string[] = 2
        void v
        void w
        void t
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:3:9: error: `v` is `symbol | 1 | T | Named | (() => void) | `a${string}` | `a${number}` | `b${string}` | Uppercase<string> | undefined`; this gives it `true` [ts-assign-type]
      messages.ts:4:9: error: `w` is a symbol or a string[] or a string of `x${string}` or a string of `x${bigint}` or a string of `x${string}y` or a string of `Lowercase<string>` or undefined; this gives it a number [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # TypeScript: TS2322 at 2:14, 3:14, 4:51 and 8:24; TS2345 at 5:28 and 6:32; TS1360 at 7:42; 9 is
  # accepted, as a literal returned where literals are wanted keeps its type.
  Scenario: A function whose body is not elaborated is said once, where it goes
    Given the file "messages.ts" without its indentation:
      """ts
      function call(cb: (x: number) => number): number { return cb(1) }
      export const typed: (x: number) => number = (x: number) => "s"
      export const block: (x: number) => number = (x) => { return "s" }
      export const method: { m(x: number): number } = { m(x) { return "s" } }
      export const passed = call((x: number) => "s")
      export const expression = call(function (x) { return "s" })
      export const kept = ((x: number) => "s") satisfies (x: number) => number
      export const listed = [(x: number) => "s"] satisfies ((x: number) => number)[]
      export const literal: () => "a" | "b" = () => { return "a" }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:2:14: error: `typed` is `(x: number) => number`; this gives it `(x: number) => string` [ts-assign-type]
      messages.ts:3:14: error: `block` is `(x: number) => number`; this gives it `(x: number) => string` [ts-assign-type]
      messages.ts:4:51: error: `method.m` is `(x: number) => number`; this gives it `(x: number) => string` [ts-assign-type]
      messages.ts:5:28: error: `cb` is `(x: number) => number`; this gives it `(x: number) => string` [ts-assign-type]
      messages.ts:6:32: error: `cb` is `(x: number) => number`; this gives it `(x: number) => string` [ts-assign-type]
      messages.ts:7:42: error: this is to satisfy `(x: number) => number`; it is `(x: number) => string` [ts-assign-type]
      messages.ts:8:24: error: `[0]` is `(x: number) => number`; this gives it `(x: number) => string` [ts-assign-type]
      2 files, 7 errors, 0 warnings
      ljos: 7 errors
      """

  # TypeScript: TS2322 at 2:14, 4:14, 6:14, 8:14, 10:14, 12:14, 14:14 and 15:14; TS7057 at 16:31. A
  # generator's call is its generator, `Generator<Y, R, unknown>` (`AsyncGenerator` of an async
  # one), whatever its body returns: what it yields, `never` where it yields nothing, and what it
  # returns, `void` where it returns nothing. A yield or return of one literal widens, of several
  # keeps them. What a `yield` gives is what `next` is passed, which only a written return type
  # types: one whose value is read asks for it, one whose value is dropped does not.
  Scenario: A generator's call is its generator, named by what it yields and returns
    Given the file "messages.ts" without its indentation:
      """ts
      const make = function* () { return 1 }
      export const n: number = make()
      const o = { *m() { return "a" } }
      export const t: string = o.m()
      function* mixed() { yield 1; yield "x"; return true }
      export const m: number = mixed()
      function* two() { yield 1; yield 2; return }
      export const w: number = two()
      function* bare() { yield }
      export const b: number = bare()
      async function* later() { yield 1 }
      export const a: number = later()
      function* passed() { yield* mixed() }
      export const p: number = passed()
      export const spread: string[] = [...two()]
      function* asked() { const x = yield 1; return x }
      function* typed(): Generator<number, void, string> { const x = yield 1; x.length }
      function* dropped() { yield 1; void (yield 2); (yield 3, 4); for (yield 5; ; yield 6) { break } }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:2:14: error: `n` is a number; this gives it a Generator<never, number, unknown> [ts-assign-type]
      messages.ts:4:14: error: `t` is a string; this gives it a Generator<never, string, unknown> [ts-assign-type]
      messages.ts:6:14: error: `m` is a number; this gives it a Generator<"x" | 1, boolean, unknown> [ts-assign-type]
      messages.ts:8:14: error: `w` is a number; this gives it a Generator<1 | 2, void, unknown> [ts-assign-type]
      messages.ts:10:14: error: `b` is a number; this gives it a Generator<undefined, void, unknown> [ts-assign-type]
      messages.ts:12:14: error: `a` is a number; this gives it an AsyncGenerator<number, void, unknown> [ts-assign-type]
      messages.ts:14:14: error: `p` is a number; this gives it a Generator<"x" | 1, void, unknown> [ts-assign-type]
      messages.ts:15:14: error: `spread` is a string[]; this gives it a (1 | 2)[] [ts-assign-type]
      messages.ts:16:31: error: what this `yield` gives is what `next` is passed, which nothing types: write the generator's return type (`Generator<number, void, string>`, say) [ts-no-any]
      2 files, 9 errors, 0 warnings
      ljos: 9 errors
      """

  # TypeScript: TS7057 at 9:36, 10:36, 10:46 and 10:61; TS2322 at 11:14. A `yield*` is what what it
  # delegates to returns, which is typed, so reading it asks nothing of `next`. A `yield` whose
  # value is dropped asks nothing either, however it is dropped: the last of a comma's
  # expressions is dropped where the comma's value is, in parentheses, under `void` or in a
  # `for`'s first and last parts. One that a condition or `&&` chooses is read.
  Scenario: A yield* whose value is read, and a yield dropped as a comma's last expression, ask no type of next
    Given the file "messages.ts" without its indentation:
      """ts
      function f(): void {}
      function* inner() { yield 1; return "r" }
      function* delegated() { const r = yield* inner(); return r }
      function* items() { const r = yield* [1, 2]; return r }
      function* last() { (f(), yield 1) }
      function* voided() { void (f(), yield 1) }
      function* nested() { (f(), (f(), yield 1)) }
      function* looped() { for ((f(), yield 1); ; (f(), yield 2)) { break } }
      function* read() { const v = (f(), yield 1); return v }
      function* chosen(c: boolean) { c ? yield 1 : yield 2; c && (yield 3) }
      export const n: number = delegated()
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:9:36: error: what this `yield` gives is what `next` is passed, which nothing types: write the generator's return type (`Generator<number, void, string>`, say) [ts-no-any]
      messages.ts:10:36: error: what this `yield` gives is what `next` is passed, which nothing types: write the generator's return type (`Generator<number, void, string>`, say) [ts-no-any]
      messages.ts:10:46: error: what this `yield` gives is what `next` is passed, which nothing types: write the generator's return type (`Generator<number, void, string>`, say) [ts-no-any]
      messages.ts:10:61: error: what this `yield` gives is what `next` is passed, which nothing types: write the generator's return type (`Generator<number, void, string>`, say) [ts-no-any]
      messages.ts:11:14: error: `n` is a number; this gives it a Generator<number, string, unknown> [ts-assign-type]
      2 files, 5 errors, 0 warnings
      ljos: 5 errors
      """

  # TypeScript (with the web's types for `Headers`): TS2322 at 3:14, 7:3 and 13:14; TS2488 at 9:49,
  # 10:27, 11:30, 15:19, 18:19, 19:23 and 19:30; TS18048 at 16:19; TS2531 at 17:19; TS2504 at
  # 21:82. What is gone over without an iterator is said where it is written: a generator that is
  # not async is gone over by `for…of`, `...` and a generator's `yield*`, an async one only by
  # `for await` and an async generator's `yield*`, which take either. `yield*` over an array or a
  # string yields its items. What may be undefined or null is said so first. A `Map` or a `Set`
  # is let by.
  Scenario: What has no iterator is not gone over, and an async generator is gone over only asynchronously
    Given the file "messages.ts" without its indentation:
      """ts
      async function* ticks() { yield 1; yield 2 }
      function* letters() { yield* ["a", "b"]; yield* "cd" }
      export const l: number = letters()
      export async function sum(): Promise<string> {
        let total = 0
        for await (const n of ticks()) total += n
        return total
      }
      export function plain(): void { for (const n of ticks()) n }
      export const spread = [...ticks()]
      function* stepped() { yield* ticks() }
      async function* both() { yield* ticks(); yield* letters() }
      export const b: number = both()
      export function over(n: number, maybe: number[] | undefined, h: Headers, o: { a: number }): number[] {
        for (const x of n) x
        for (const x of maybe) x
        for (const x of h.get("a")) x
        for (const x of o) x
        return [Math.max(...n), ...n]
      }
      export async function awaitNum(n: number): Promise<void> { for await (const x of n) x }
      export function letBy(m: Map<string, number>, s: Set<number>): number[] { for (const [k] of m) k; return [...s] }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:3:14: error: `l` is a number; this gives it a Generator<string, void, unknown> [ts-assign-type]
      messages.ts:7:3: error: this function returns a string; this gives it a number [ts-assign-type]
      messages.ts:9:49: error: `for…of` goes over a generator that is not async; this gives it an AsyncGenerator<1 | 2, void, unknown>, which `for await` goes over [ts-assign-type]
      messages.ts:10:27: error: `...` goes over a generator that is not async; this gives it an AsyncGenerator<1 | 2, void, unknown>, which `for await` goes over [ts-assign-type]
      messages.ts:11:30: error: `yield*` goes over a generator that is not async; this gives it an AsyncGenerator<1 | 2, void, unknown>, which `for await` goes over [ts-assign-type]
      messages.ts:13:14: error: `b` is a number; this gives it an AsyncGenerator<string | 1 | 2, void, unknown> [ts-assign-type]
      messages.ts:15:19: error: `for…of` goes over an array, a string or a generator; this gives it a number [ts-assign-type]
      messages.ts:16:19: error: `maybe` may be undefined: compare it with `undefined` first [ts-assign-type]
      messages.ts:17:19: error: `h.get("a")` may be null: compare it with `null` first [ts-assign-type]
      messages.ts:18:19: error: `for…of` goes over an array, a string or a generator; this gives it `{ a: number }` [ts-assign-type]
      messages.ts:19:23: error: `...` goes over an array, a string or a generator; this gives it a number [ts-assign-type]
      messages.ts:19:30: error: `...` goes over an array, a string or a generator; this gives it a number [ts-assign-type]
      messages.ts:21:82: error: `for await` goes over an array, a string or a generator; this gives it a number [ts-assign-type]
      2 files, 13 errors, 0 warnings
      ljos: 13 errors
      """
