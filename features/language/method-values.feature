# Sources:
#   docs/DIALECT.md (§4.4: TypeScript modules; §4.24 and the checker's rules: `ts-variance`)
#   https://www.typescriptlang.org/docs/handbook/type-compatibility.html (comparing two functions)
#   https://github.com/microsoft/TypeScript/tree/main/src/lib (lib.es5, es2015.core, es2015.collection)
# Qt imports only JavaScript: a `.ts` module is Ljós's own, so there is nothing to compare it with.
# Checked against TypeScript 7.0.2 (`tsc --noEmit --strict --noImplicitAny --target es2024 --lib es2024`):
# each scenario says what it reports of the same lines.

@ljos-only @headless
Feature: A built-in method used as a value
  A method of a string, a number, an array, a Map or a global
  (`xs.push`, `"a".toUpperCase`, `Math.abs`) read without calling it is a
  function, with the parameters and the result its call has. Where a
  function type is wanted, in a declaration, a field, a union, a return
  or an argument, it is held to that type as an arrow is.

  # TypeScript 7 reports TS2322 (TS2345 for the argument) on each of these lines.
  Scenario: A built-in method whose parameters or result do not fit the function type wanted is reported
    Given the file "methods.ts":
      """ts
      const xs: number[] = [1]
      const counts = new Map<string, number>()
      export const pushed: (x: string) => string = xs.push
      export const upper: () => number = "a".toUpperCase
      export const field: { f(): number } = { f: "a".toUpperCase }
      export const either: (() => number) | string = "a".toUpperCase
      export function given(): () => number { return "a".toUpperCase }
      function take(f: (x: number) => string): string { return f(1) }
      export const passed: string = take(xs.push)
      export const abs: (a: number) => string = Math.abs
      export const read: (k: number) => number | undefined = counts.get
      export const found: (x: string) => string = xs.find
      """
    And the file "Methods.ljos":
      """ljos
      import Ljos.Ui
      import "methods.ts" as Methods
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      methods.ts:3:20: error: `pushed` is `(x: string) => string`; this gives it `(...rest: number[]) => number` [ts-assign-type]
      methods.ts:4:20: error: `upper` is `() => number`; this gives it `() => string` [ts-assign-type]
      methods.ts:5:47: error: `field.f` is `() => number`; this gives it `() => string` [ts-assign-type]
      methods.ts:6:54: error: `either` is `string | (() => number)`; this gives it `() => string` [ts-assign-type]
      methods.ts:7:47: error: this function returns `() => number`; this gives it `() => string` [ts-assign-type]
      methods.ts:9:42: error: `f` is `(x: number) => string`; this gives it `(...rest: number[]) => number` [ts-assign-type]
      methods.ts:10:20: error: `abs` is `(a: number) => string`; this gives it `(x: number) => number` [ts-assign-type]
      methods.ts:11:20: error: `read` is `(k: number) => number | undefined`; this gives it `(key: string) => number | undefined` [ts-assign-type]
      methods.ts:12:20: error: `found` is `(x: string) => string`; this gives it `(predicate: (value: number, index: number, array: number[]) => unknown) => number | undefined` [ts-assign-type]
      2 files, 9 errors, 0 warnings
      ljos: 9 errors
      """

  # TypeScript 7 reports nothing here: `Number.isFinite` takes any value, `forEach`'s callback is
  # given the array too, and `split` makes a `string[]`.
  Scenario: A built-in method whose parameters and result fit the function type wanted is taken
    Given the file "methods.ts":
      """ts
      const xs: number[] = [1]
      const n: number = 1.5
      export const pushes: (x: number) => number = xs.push
      function take(f: (x: number) => string): string { return f(1) }
      export const fixed: string = take(n.toFixed)
      export const finite: (x: string) => boolean = Number.isFinite
      export const each: (cb: (v: number, i: number, a: number[]) => void) => void = xs.forEach
      export const parts: (s: string) => string[] = "a,b".split
      """
    And the file "Methods.ljos":
      """ljos
      import Ljos.Ui
      import "methods.ts" as Methods
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      2 files, 0 errors, 0 warnings
      """

  # TypeScript 7 reports TS2322 on `wider` and takes `method`: it compares a method signature's
  # parameters both ways. Ljós holds a method signature's parameters to their variance, for an arrow
  # and a built-in method alike (`ts-variance`).
  Scenario: A built-in method is held to the variance of the function type wanted
    Given the file "methods.ts":
      """ts
      const xs: number[] = [1]
      export const wider: (x: number | string) => number = xs.push
      export const method: { f(x: number | string): number } = { f: xs.push }
      """
    And the file "Methods.ljos":
      """ljos
      import Ljos.Ui
      import "methods.ts" as Methods
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      methods.ts:2:20: error: `wider` is `(x: string | number) => number`; this gives it `(...rest: number[]) => number`, and a function must take everything its place may be given [ts-variance]
      methods.ts:3:69: error: `f` is `(x: string | number) => number`; this gives it `(...rest: number[]) => number`, and a function must take everything its place may be given [ts-variance]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # TypeScript 7 reports TS2322 on `strings` and `words` and takes `pair` and `counted`: a rest
  # parameter is given what each parameter wanted is, as `push`'s `...items` is.
  Scenario: A function with a rest parameter is held to every parameter of the function type wanted
    Given the file "methods.ts":
      """ts
      function sum(...ns: number[]): number { return ns.length }
      export const strings: (x: string) => number = sum
      export const pair: (a: number, b: number) => number = sum
      export const words: (...xs: string[]) => number = sum
      export const counted: (...xs: number[]) => number = sum
      """
    And the file "Methods.ljos":
      """ljos
      import Ljos.Ui
      import "methods.ts" as Methods
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      methods.ts:2:20: error: `strings` is `(x: string) => number`; this gives it `(...rest: number[]) => number` [ts-assign-type]
      methods.ts:4:20: error: `words` is `(...rest: string[]) => number`; this gives it `(...rest: number[]) => number` [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # TypeScript 7 reports TS2322 on each of these lines. A method whose call the checker types by its
  # callbacks or arguments (`map`, `filter`, `reduce`, `Array.from`, `Object.values`, a promise's
  # `then`, `Promise.all`) is, as a value, lib's generic signature: what stands for its type parameters
  # is what the function type wanted makes of them, and what the subset does not write (`any`,
  # `Awaited<T>`, a tuple) lets by.
  Scenario: A method the checker types at its call is held to the function type wanted as lib types it
    Given the file "methods.ts":
      """ts
      const xs: number[] = [1]
      const p: Promise<number> = Promise.resolve(1)
      export const mapped: (x: string) => string = xs.map
      export const mapsTo: (cb: (v: number) => string) => number[] = xs.map
      export const mapsFrom: (cb: (v: string) => string) => string[] = xs.map
      export const filtered: (x: string) => string = xs.filter
      export const reduced: (x: string) => string = xs.reduce
      export const from: (x: number) => number[] = Array.from
      export const of: (...items: number[]) => string[] = Array.of
      export const values: (o: { a: number }) => string = Object.values
      export const entries: (o: { a: number }) => string[] = Object.entries
      export const assigned: (t: undefined) => string = Object.assign
      export const then: (f: (v: string) => string) => Promise<string> = p.then
      export const thenTo: (f: (v: number) => string) => Promise<number> = p.then
      export const caught: (r: (e: unknown) => string) => Promise<number> = p.catch
      export const settled: (f: () => void) => Promise<string> = p.finally
      export const resolved: (x: number) => number = Promise.resolve
      export const all: (xs: Promise<number>[]) => Promise<string> = Promise.all
      export const allSettled: (xs: Promise<number>[]) => Promise<number[]> = Promise.allSettled
      export const withResolvers: () => Promise<number> = Promise.withResolvers
      """
    And the file "Methods.ljos":
      """ljos
      import Ljos.Ui
      import "methods.ts" as Methods
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      methods.ts:3:20: error: `mapped` is `(x: string) => string`; this gives it `(callbackfn: (value: number, index: number, array: number[]) => error) => error[]` [ts-assign-type]
      methods.ts:4:20: error: `mapsTo` is `(cb: (v: number) => string) => number[]`; this gives it `(callbackfn: (value: number, index: number, array: number[]) => string) => string[]` [ts-assign-type]
      methods.ts:5:20: error: `mapsFrom` is `(cb: (v: string) => string) => string[]`; this gives it `(callbackfn: (value: number, index: number, array: number[]) => string) => string[]` [ts-assign-type]
      methods.ts:6:20: error: `filtered` is `(x: string) => string`; this gives it `(predicate: (value: number, index: number, array: number[]) => unknown) => number[]` [ts-assign-type]
      methods.ts:7:20: error: `reduced` is `(x: string) => string`; this gives it `(callbackfn: (previousValue: string, currentValue: number, currentIndex: number, array: number[]) => string, initialValue?: string) => string` [ts-assign-type]
      methods.ts:8:20: error: `from` is `(x: number) => number[]`; this gives it `(iterable: Iterable, mapfn?: (v: error, k: number) => error) => error[]` [ts-assign-type]
      methods.ts:9:20: error: `of` is `(...rest: number[]) => string[]`; this gives it `(...rest: string[]) => string[]` [ts-assign-type]
      methods.ts:10:20: error: `values` is `(o: { a: number }) => string`; this gives it `(o: {}) => error[]` [ts-assign-type]
      methods.ts:11:20: error: `entries` is `(o: { a: number }) => string[]`; this gives it `(o: {}) => error[][]` [ts-assign-type]
      methods.ts:12:20: error: `assigned` is `(t: undefined) => string`; this gives it `(target: {}, ...rest: error[]) => error` [ts-assign-type]
      methods.ts:13:20: error: `then` is `(f: (v: string) => string) => Promise<string>`; this gives it `(onfulfilled?: (value: number) => string | Promise<string>, onrejected?: (reason: error) => string | Promise<string>) => Promise<string>` [ts-assign-type]
      methods.ts:14:20: error: `thenTo` is `(f: (v: number) => string) => Promise<number>`; this gives it `(onfulfilled?: (value: number) => string | Promise<string>, onrejected?: (reason: error) => string | Promise<string>) => Promise<string>` [ts-assign-type]
      methods.ts:15:20: error: `caught` is `(r: (e: unknown) => string) => Promise<number>`; this gives it `(onrejected?: (reason: error) => string | Promise<string>) => Promise<string | number>` [ts-assign-type]
      methods.ts:16:20: error: `settled` is `(f: () => void) => Promise<string>`; this gives it `(onfinally?: () => void) => Promise<number>` [ts-assign-type]
      methods.ts:17:20: error: `resolved` is `(x: number) => number`; this gives it `(value?: error) => Promise<error>` [ts-assign-type]
      methods.ts:18:20: error: `all` is `(xs: Promise<number>[]) => Promise<string>`; this gives it `(values: error) => Promise<error[]>` [ts-assign-type]
      methods.ts:19:20: error: `allSettled` is `(xs: Promise<number>[]) => Promise<number[]>`; this gives it `(values: error) => Promise<({ status: "fulfilled"; value: error } | { status: "rejected"; reason: unknown })[]>` [ts-assign-type]
      methods.ts:20:20: error: `withResolvers` is `() => Promise<number>`; this gives it `() => { promise: Promise<error>; resolve: (value: error) => void; reject: (reason?: unknown) => void }` [ts-assign-type]
      2 files, 18 errors, 0 warnings
      ljos: 18 errors
      """

  # TypeScript 7 reports nothing here: a type parameter is what the function type wanted makes of it,
  # from its parameters first (`(v: number) => string` makes `map`'s `U` a string), and lib's
  # `Promise.resolve` and `Object.freeze` give what tsc does not hold to what is wanted of it.
  # DECISION: one signature stands for lib's overloads, the one that takes what any of them does, so
  # Ljós also takes two that tsc refuses: `reduce` given no initial value where the callback's first
  # parameter is not an element (`(cb: (a: string, b: number) => string) => string`), and `filter`
  # given a predicate that says no guard where a narrower array is wanted
  # (`(p: (v: number) => boolean) => 1[]`).
  Scenario: A method the checker types at its call goes where lib's signature fits the function type wanted
    Given the file "methods.ts":
      """ts
      const xs: number[] = [1]
      const p: Promise<number> = Promise.resolve(1)
      export const mapsStrings: (cb: (v: number) => string) => string[] = xs.map
      export const keeps: (p: (v: number) => boolean) => number[] = xs.filter
      export const narrows: (p: (v: number) => v is 1) => 1[] = xs.filter
      export const sums: (cb: (a: number, b: number) => number) => number = xs.reduce
      export const joins: (cb: (a: string, b: number) => string, init: string) => string = xs.reduce
      export const copies: (xs: number[]) => number[] = Array.from
      export const chars: (s: string) => string[] = Array.from
      export const pairs: (m: Map<string, number>) => [string, number][] = Array.from
      export const bytes: (b: Uint8Array) => number[] = Array.from
      export const items: (...items: number[]) => number[] = Array.of
      export const valuesOf: (o: { a: number }) => number[] = Object.values
      export const frozen: (o: number) => string = Object.freeze
      export const assigns: (t: { a: number }, s: { b: number }) => { a: number } = Object.assign
      export const thens: (f: (v: number) => string) => Promise<string> = p.then
      export const both: (f: (v: number) => number, r: (e: string) => string) => Promise<number | string> = p.then
      export const catches: (r: (e: string) => number) => Promise<number> = p.catch
      export const finallys: (f: () => void) => Promise<number> = p.finally
      export const resolves: (x: number) => Promise<string> = Promise.resolve
      export const rejects: (r: string) => Promise<number> = Promise.reject
      export const races: (xs: string[]) => Promise<number> = Promise.race
      export const allOf: (xs: Promise<number>[]) => Promise<number[]> = Promise.all
      """
    And the file "Methods.ljos":
      """ljos
      import Ljos.Ui
      import "methods.ts" as Methods
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      2 files, 0 errors, 0 warnings
      """

  # Checked with lib `esnext.disposable` added, which holds `DisposableStack`: TypeScript 7 reports
  # TS2322 on `used`, `adopted` and `adoptedFrom` and takes `adopts`. DECISION: what `use` is given
  # is held to being disposable where it is called, so as a value its `T` extends nothing that
  # refuses: `(d: number) => number` goes, where tsc refuses it.
  Scenario: A stack's use and adopt are held to the function type wanted as lib types them
    Given the file "methods.ts":
      """ts
      const stack = new DisposableStack()
      export const used: (d: number) => string = stack.use
      export const adopted: (v: number, f: (v: number) => void) => string = stack.adopt
      export const adoptedFrom: (v: number, f: (v: string) => void) => number = stack.adopt
      export const adopts: (v: number, f: (v: number) => void) => number = stack.adopt
      """
    And the file "Methods.ljos":
      """ljos
      import Ljos.Ui
      import "methods.ts" as Methods
      Item {}
      """
    When the files are checked
    Then the check reports:
      """
      methods.ts:2:20: error: `used` is `(d: number) => string`; this gives it `(value: number) => number` [ts-assign-type]
      methods.ts:3:20: error: `adopted` is `(v: number, f: (v: number) => void) => string`; this gives it `(value: number, onDispose: (value: number) => void) => number` [ts-assign-type]
      methods.ts:4:20: error: `adoptedFrom` is `(v: number, f: (v: string) => void) => number`; this gives it `(value: string | number, onDispose: (value: string | number) => void) => string | number` [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """
