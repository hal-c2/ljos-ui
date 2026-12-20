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
      methods.ts:3:52: error: `pushed` is `(x: string) => string`; this gives it `(...rest: number[]) => number` [ts-assign-type]
      methods.ts:4:42: error: `upper` is `() => number`; this gives it `() => string` [ts-assign-type]
      methods.ts:5:45: error: `field.f` is `() => number`; this gives it `() => string` [ts-assign-type]
      methods.ts:6:54: error: `either` is `string | (() => number)`; this gives it `() => string` [ts-assign-type]
      methods.ts:7:54: error: this function returns `() => number`; this gives it `() => string` [ts-assign-type]
      methods.ts:9:42: error: `f` is `(x: number) => string`; this gives it `(...rest: number[]) => number` [ts-assign-type]
      methods.ts:10:49: error: `abs` is `(a: number) => string`; this gives it `(x: number) => number` [ts-assign-type]
      methods.ts:11:62: error: `read` is `(k: number) => undefined | number`; this gives it `(key: string) => undefined | number` [ts-assign-type]
      methods.ts:12:51: error: `found` is `(x: string) => string`; this gives it `(predicate: (value: number, index?: number, array: number[]) => boolean) => undefined | number` [ts-assign-type]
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
      methods.ts:2:60: error: `wider` is `(x: number | string) => number`; this gives it `(...rest: number[]) => number`, and a function must take everything its place may be given [ts-variance]
      methods.ts:3:69: error: `f` is `(x: number | string) => number`; this gives it `(...rest: number[]) => number`, and a function must take everything its place may be given [ts-variance]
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
      methods.ts:2:53: error: `strings` is `(x: string) => number`; this gives it `(...rest: number[]) => number` [ts-assign-type]
      methods.ts:4:57: error: `words` is `(...rest: string[]) => number`; this gives it `(...rest: number[]) => number` [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # TypeScript 7 reports TS2322 on `mapped`: lib types `map` as a generic method. The checker types
  # `map`, `reduce` and `filter` at their calls, by their callbacks, so one read as a value goes where
  # any function is wanted.
  Scenario: A method the checker types at its call goes where any function is wanted
    Given the file "methods.ts":
      """ts
      const xs: number[] = [1]
      export const mapped: (x: string) => string = xs.map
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
