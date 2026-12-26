# Sources:
#   docs/DIALECT.md (§4.4: TypeScript modules)
#   https://www.typescriptlang.org/docs/handbook/2/objects.html#index-signatures
#   https://www.typescriptlang.org/tsconfig/#noUncheckedIndexedAccess
#   https://tc39.es/ecma262/2024/#sec-canonicalnumericindexstring (a number key is the string of the number)
# Qt imports only JavaScript: a `.ts` module is Ljós's own, so there is nothing to compare it with.
# Each verdict was checked against TypeScript 7.0.2 with Ljós's options (`--strict
# --noUncheckedIndexedAccess --exactOptionalPropertyTypes`); the comment above a scenario gives
# TypeScript's codes by line.

@ljos-only @headless
Feature: Index signatures and number keys in a TypeScript module's object types
  An object type may say what every key of it reads, `{ [key: string]: T }`
  for any key and `{ [key: number]: T }` for a number key, and may name a
  member by a number, `{ 0: T }`. The checker holds a module to those types
  wherever it holds one to an object type: an object or an array given to
  one, a read or a write through `x[key]`, and one object type given to
  another. A read through an index signature may find no such key, so it is
  `T | undefined`.

  Background:
    Given the file "Use.ljos":
      """ljos
      import Ljos.Ui
      import "keys.ts" as Keys
      Item {
        property int count: Keys.count
      }
      """

  # TypeScript: TS2322 at 3 and 8; 1, 2, 4, 5, 6 and 7 are accepted.
  Scenario: An object given to an index signature or to number keys is checked by key
    Given the file "keys.ts" without its indentation:
      """ts
      export const counts: { [key: string]: number } = { a: 1, b: 2 }
      export const none: { [key: string]: number } = {}
      export const named: { [key: string]: number } = { a: "x" }
      export const byIndex: { [key: number]: string } = { 0: "x", "1": "y" }
      export const both: { a: number; [key: string]: number } = { a: 1, b: 2 }
      export const first: { 0: number } = { "0": 1 }
      export const hex: { 0x10: number } = { 16: 1 }
      export const wrong: { 0: string } = { 0: 1 }
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:3:51: error: `named.a` is a number; this gives it a string [ts-assign-type]
      keys.ts:8:39: error: `wrong.0` is a string; this gives it a number [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # TypeScript: TS2322 at 3, 4, 9, 14 and 17, TS2741 at 6, 7 and 13, TS2559 at 15.
  Scenario: An array given to an index signature or to number keys is checked as one
    Given the file "keys.ts" without its indentation:
      """ts
      export const names: { [key: number]: string } = ["a", "b"]
      export const empty: { [key: number]: string } = []
      export const numbers: { [key: number]: string } = [1]
      export const words: { [key: string]: string } = []
      export const one: { 0: number } = [1]
      export const missing: { 0: number } = []
      export const pair: { 0: number; 1: string } = [1]
      export const sized: { length: 1; 0: number } = [1]
      export const short: { length: 2; 0: number } = [1]
      const list: number[] = [1, 2]
      export const listed: { [key: number]: number } = list
      export const counted: { length: number; [key: number]: number } = list
      export const firstOf: { 0: number } = list
      export const keyed: { [key: string]: number } = list
      export const maybe: { 0?: number } = list
      export const constant: { 0: number } = [1] as const
      export const constWrong: { 0: string } = [1] as const
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:3:52: error: `numbers[0]` is a string; this gives it a number [ts-assign-type]
      keys.ts:4:14: error: `words` is `{ [key: string]: string }`; this gives it a never[] [ts-assign-type]
      keys.ts:6:14: error: `missing` is `{ 0: number }`; this gives it a never[] [ts-assign-type]
      keys.ts:7:14: error: `pair` is `{ 0: number; 1: string }`; this gives it a number[] [ts-assign-type]
      keys.ts:9:14: error: `short` is `{ length: 2; 0: number }`; this gives it a number[] [ts-assign-type]
      keys.ts:13:14: error: `firstOf` is `{ 0: number }`; this gives it a number[] [ts-assign-type]
      keys.ts:14:14: error: `keyed` is `{ [key: string]: number }`; this gives it a number[] [ts-assign-type]
      keys.ts:15:14: error: `maybe` is `{ 0?: number }`; this gives it a number[] [ts-assign-type]
      keys.ts:17:43: error: `constWrong[0]` is a string; this gives it a number [ts-assign-type]
      2 files, 9 errors, 0 warnings
      ljos: 9 errors
      """

  # TypeScript: TS2322 at 6, 7 and 8 (a read through an index signature may be undefined),
  # TS7015 at 10, TS7053 at 14 and 15.
  Scenario: A read through `x[key]` is what the key reads, and may be undefined
    Given the file "keys.ts" without its indentation:
      """ts
      const totals: { [key: string]: number } = { a: 1 }
      const byIndex: { [key: number]: string } = ["a"]
      const point: { x: number; 0: string } = { x: 1, 0: "a" }
      const key: string = "a"
      export const a: number | undefined = totals["a"]
      export const b: number = totals["b"]
      export const c: number = totals.c
      export const d: string | undefined = totals.d
      export const e: string | undefined = byIndex[0]
      export const f: string | undefined = byIndex["x"]
      export const g: number | undefined = totals[key]
      export const x: number = point["x"]
      export const zero: string = point[0]
      export const y: number = point["y"]
      export const z: number = point[key]
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:6:14: error: `totals["b"]` may be undefined, as the object may not have the key: check it first [ts-index-undefined]
      keys.ts:7:14: error: `c` is a number; this gives it a number or undefined [ts-assign-type]
      keys.ts:8:14: error: `d` is a string or undefined; this gives it a number or undefined [ts-assign-type]
      keys.ts:10:46: error: `byIndex["x"]` has no type: `{ [key: number]: string }` has no member `x`, nor an index signature of its keys [ts-no-any]
      keys.ts:14:26: error: `point["y"]` has no type: `{ x: number; 0: string }` has no member `y`, nor an index signature of its keys [ts-no-any]
      keys.ts:15:26: error: `point[key]` has no type: `{ x: number; 0: string }` has no index signature of string keys [ts-no-any]
      2 files, 6 errors, 0 warnings
      ljos: 6 errors
      """

  # TypeScript: TS2322 at 10, 12 and 14, TS7053 at 15 and 16; 9, 11 and 13 are accepted. A
  # template key reads every index signature whose keys hold its own at once, else the string
  # one; a symbol key reads the symbol one.
  Scenario: A read through a template or symbol key is what the index signatures of its keys read
    Given the file "keys.ts" without its indentation:
      """ts
      const rows: { [key: `row-${number}`]: number; [key: `row-${string}`]: string | number } = {}
      const tags: { [key: string]: boolean; [key: `t-${string}`]: true } = {}
      const marks: { [key: symbol]: string } = {}
      const plain: { x: number } = { x: 1 }
      const id: `row-${number}` = "row-1"
      const name: `row-${string}` = "row-a"
      const tag: `t-${string}` = "t-a"
      const other: `x-${string}` = "x-a"
      export const a: number | undefined = rows[id]
      export const b: number | undefined = rows[name]
      export const c: true | undefined = tags[tag]
      export const d: true | undefined = tags[other]
      export function e(mark: symbol): string | undefined { return marks[mark] }
      export function f(mark: symbol): number { return marks[mark] }
      export const g: number | undefined = plain[other]
      export function h(mark: symbol): number | undefined { return plain[mark] }
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:10:14: error: `b` is a number or undefined; this gives it a string or a number or undefined [ts-assign-type]
      keys.ts:12:14: error: `d` is `true | undefined`; this gives it `boolean | undefined` [ts-assign-type]
      keys.ts:14:43: error: this function returns a number; this gives it a string or undefined [ts-assign-type]
      keys.ts:15:38: error: `plain[other]` has no type: `{ x: number }` has no index signature of the keys of `x-${string}` [ts-no-any]
      keys.ts:16:62: error: `plain[mark]` has no type: `{ x: number }` has no index signature of symbol keys [ts-no-any]
      2 files, 5 errors, 0 warnings
      ljos: 5 errors
      """

  # TypeScript 7.0.2: TS7015 at 1:60, 2:60, 4:68, 5:60, 10:63; TS2538 at 3:61, 7:68, 8:69, 9:76;
  # TS2322 at 6:63. The other lines are accepted.
  Scenario: A key that is no key of what it reads is said at the key
    Given the file "keys.ts" without its indentation:
      """ts
      export const text = (l: number[], k: string): unknown => l[k]
      export const mark = (l: number[], k: symbol): unknown => l[k]
      export const flag = (l: number[], k: boolean): unknown => l[k]
      export const pair = (l: [number, string], k: string): unknown => l[k]
      export const letter = (s: string, k: string): unknown => s[k]
      export const digit = (l: number[], k: `${number}`): string => l[k]
      export const record = (r: { a: number }, k: boolean): unknown => r[k]
      export const object = (r: { a: number }, k: { b: 1 }): unknown => r[k]
      export const either = (r: { a: number }, k: "a" | undefined): unknown => r[k]
      export const bytes = (b: Uint8Array, k: string): unknown => b[k]
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:1:60: error: `l[k]` has no type: `number[]` has no index signature of string keys; index it by a number [ts-no-any]
      keys.ts:2:60: error: `l[k]` has no type: `number[]` has no index signature of symbol keys; index it by a number [ts-no-any]
      keys.ts:3:61: error: `l[k]` has no type: a key is a string or a number, and this is a boolean [ts-no-any]
      keys.ts:4:68: error: `l[k]` has no type: `[number, string]` has no index signature of string keys; index it by a number [ts-no-any]
      keys.ts:5:60: error: `s[k]` has no type: `string` has no index signature of string keys; index it by a number [ts-no-any]
      keys.ts:6:63: error: this function returns a string; this gives it a number or undefined [ts-assign-type]
      keys.ts:7:68: error: `r[k]` has no type: a key is a string or a number, and this is a boolean [ts-no-any]
      keys.ts:8:69: error: `r[k]` has no type: a key is a string or a number, and this is `{ b: 1 }` [ts-no-any]
      keys.ts:9:76: error: `r[k]` has no type: a key is a string or a number, and this is undefined [ts-no-any]
      keys.ts:10:63: error: `b[k]` has no type: `Uint8Array` has no index signature of string keys; index it by a number [ts-no-any]
      2 files, 10 errors, 0 warnings
      ljos: 10 errors
      """

  # TypeScript 7.0.2: TS2322 at 2:43, 4:46, 6:71, 7:54, 8:58, 12:42, 12:69. The other lines are
  # accepted.
  Scenario: A member of JavaScript's Object is read before an index signature, but in brackets on a type of string keys alone
    Given the file "keys.ts" without its indentation:
      """ts
      type Totals = { [k: string]: number }
      export const dot = (t: Totals): number => t.toString
      export const key = (t: Totals): number | undefined => t["toString"]
      export const called = (t: Totals): string => t["toString"]
      export const places = (t: { [k: number]: number }): string => t["toString"]()
      export const pattern = (t: { [k: `to${string}`]: number }): number => t.toString
      export const met = (t: Totals & { a: 1 }): number => t["toString"]
      export const own = (t: { toString: 1 } & Row): string => t.toString
      type Row = { a: number }
      export const other = (t: Totals): number | undefined => t.toText
      export function put(t: Totals): void { t["toString"] = 1; t.toString = () => "a" }
      export function wrong(t: Totals): void { t["toString"] = () => "a"; t.toString = 1 }
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:2:43: error: this function returns a number; this gives it a function [ts-assign-type]
      keys.ts:4:46: error: this function returns a string; this gives it a number or undefined [ts-assign-type]
      keys.ts:6:71: error: this function returns a number; this gives it a function [ts-assign-type]
      keys.ts:7:54: error: this function returns a number; this gives it a function [ts-assign-type]
      keys.ts:8:58: error: this function returns a string; this gives it a number [ts-assign-type]
      keys.ts:12:42: error: `t["toString"]` is a number; this gives it a function [ts-assign-type]
      keys.ts:12:69: error: `toString` is a function; this gives it a number [ts-assign-type]
      2 files, 7 errors, 0 warnings
      ljos: 7 errors
      """

  # TypeScript 7.0.2: TS2322 at 3:39, 4:39, 10:79; TS2542 at 5:41; TS2365 at 6:39. The other lines are
  # accepted.
  Scenario: A write in brackets to a member of JavaScript's Object is held to the member, as reading it is
    Given the file "keys.ts" without its indentation:
      """ts
      type Fixed = { readonly [k: string]: number; a: number }
      type Open = { [k: string]: number; a: number }
      export function put(x: Fixed): void { x["toString"] = 1 }
      export function open(x: Open): void { x["toString"] = 1 }
      export function other(x: Fixed): void { x["other"] = 1 }
      export function plus(x: Open): void { x["toString"] += 1 }
      export function good(x: Open): void { x["toString"] = () => "" }
      export function dotted(x: Fixed): void { x.toString = () => "" }
      export function pure(x: { [k: string]: number }): void { x["toString"] = 1 }
      export function to(x: { [k: string]: number; [k: `to${string}`]: 1 }): void { x["toString"] = 1 }
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:3:39: error: `x["toString"]` is a function; this gives it a number [ts-assign-type]
      keys.ts:4:39: error: `x["toString"]` is a function; this gives it a number [ts-assign-type]
      keys.ts:5:41: error: `x["other"]` is readonly: build a new object with the value it should have [ts-readonly]
      keys.ts:6:39: error: `+` needs numbers or a string, and this is a function [ts-assign-type]
      keys.ts:10:79: error: `x["toString"]` is a function; this gives it a number [ts-assign-type]
      2 files, 5 errors, 0 warnings
      ljos: 5 errors
      """

  # TypeScript 7.0.2: TS2322 at 1:70, 2:76, 3:60, 4:78, and TS2542 at the first three; the array or
  # the string is what is said here. Line 5 is accepted.
  Scenario: A key that may be an element of a readonly array or of a string is refused there, whatever else it may be
    Given the file "keys.ts" without its indentation:
      """ts
      export function put(a: readonly number[], k: 0 | "toString"): void { a[k] = 1 }
      export function many(a: readonly number[], k: number | "toString"): void { a[k] = 1 }
      export function text(s: string, k: 0 | "toString"): void { s[k] = "a" }
      export function named(a: readonly number[], k: "slice" | "toString"): void { a[k] = 1 }
      export function good(a: readonly number[]): void { a["toString"] = () => "" }
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:1:70: error: `a` is a readonly number[]: build a new array rather than change it [ts-readonly]
      keys.ts:2:76: error: `a` is a readonly number[]: build a new array rather than change it [ts-readonly]
      keys.ts:3:60: error: `s` is a string: build a new string rather than change it [ts-readonly]
      keys.ts:4:78: error: `a[k]` is a function; this gives it a number [ts-assign-type]
      2 files, 4 errors, 0 warnings
      ljos: 4 errors
      """

  # TypeScript: TS2322 at 6, 9, 10, 11, 12 and 13, TS2532 at 7. Without
  # `--noUncheckedIndexedAccess` only 11 and 13 are accepted: an optional member is undefined
  # where it is missing whatever the flag says.
  Scenario: A read through `x[key]` of an optional member says the member is optional
    Given the file "keys.ts" without its indentation:
      """ts
      const options: { a?: number; b: number } = { b: 1 }
      const counts: { a?: number; [key: string]: number } = {}
      const holder: { m: number | undefined } = { m: undefined }
      const list: number[] = [1]
      const pick: "a" | "b" = "a"
      export const a: number = options["a"]
      export const fixed: string = options["a"].toFixed()
      export const b: number = options["b"]
      export const picked: number = options[pick]
      export const field: number = counts["a"]
      export const other: number = counts["z"]
      export const m: number = holder["m"]
      export const first: number = list[0]
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:6:14: error: `options["a"]` may be undefined, as `a` is optional: compare it with `undefined` first [ts-assign-type]
      keys.ts:7:30: error: `options["a"]` may be undefined, as `a` is optional: compare it with `undefined` first [ts-assign-type]
      keys.ts:9:14: error: `options[pick]` may be undefined, as `a` is optional: compare it with `undefined` first [ts-assign-type]
      keys.ts:10:14: error: `counts["a"]` may be undefined, as `a` is optional: compare it with `undefined` first [ts-assign-type]
      keys.ts:11:14: error: `counts["z"]` may be undefined, as the object may not have the key: check it first [ts-index-undefined]
      keys.ts:12:14: error: `m` is a number; this gives it a number or undefined [ts-assign-type]
      keys.ts:13:14: error: `list[0]` may be undefined, as an index may be past the end: check it first [ts-index-undefined]
      2 files, 7 errors, 0 warnings
      ljos: 7 errors
      """

  # TypeScript: TS2322 at 4, 7 and 12, TS2542 at 9 and 10.
  Scenario: A write through `x[key]` takes what the key reads, and not through a readonly one
    Given the file "keys.ts" without its indentation:
      """ts
      export function fill(): void {
        const totals: { [key: string]: number } = {}
        totals["a"] = 1
        totals.b = "x"
        const byIndex: { [key: number]: string } = []
        byIndex[0] = "a"
        byIndex[1] = 2
        const fixed: { readonly [key: string]: number } = { a: 1 }
        fixed.a = 2
        fixed["b"] = 2
        const list: number[] = [1]
        list[0] = "x"
      }
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:4:3: error: `b` is a number; this gives it a string [ts-assign-type]
      keys.ts:7:3: error: `byIndex[1]` is a string; this gives it a number [ts-assign-type]
      keys.ts:9:3: error: `a` is readonly: build a new object with the value it should have [ts-readonly]
      keys.ts:10:3: error: `fixed["b"]` is readonly: build a new object with the value it should have [ts-readonly]
      keys.ts:12:3: error: `list[0]` is a number; this gives it a string [ts-assign-type]
      2 files, 5 errors, 0 warnings
      ljos: 5 errors
      """

  # TypeScript: TS2322 twice at 9, 11 and 12, and at 10, 13 and 14; 2 to 8 are accepted. A read may
  # find nothing at the key, which is no reason to write undefined there.
  Scenario: A write through `x[key]` takes undefined only where each member it may be is declared to hold it
    Given the file "keys.ts" without its indentation:
      """ts
      type Gaps = { [name: string]: number | undefined }
      export function list(xs: (number | undefined)[]): void { xs[0] = undefined; [xs[1]] = [undefined] }
      export function each(xs: (number | undefined)[]): void { for (xs[0] of [undefined, 1]) xs.length }
      export function map(m: Gaps, k: string): void { m[k] = undefined; [m[k]] = [undefined]; [m.x] = [undefined] }
      export function key(o: { a?: number | undefined }, k: "a"): void { o[k] = undefined; [o[k]] = [undefined] }
      export function place(t: [number, (number | undefined)?]): void { t[1] = undefined; [t[1]] = [undefined] }
      export function some(xs: (number | undefined)[] | number[]): void { xs[0] = undefined }
      export function both(o: { a?: number | undefined } & { c: 1 }, k: "a"): void { o[k] = undefined }
      export function plain(xs: number[]): void { xs[0] = undefined; [xs[0]] = [undefined] }
      export function counted(m: { [name: string]: number }, k: string): void { m[k] = undefined }
      export function part(o: { a?: number }, k: "a"): void { o[k] = undefined; [o[k]] = [undefined] }
      export function pair(t: [number, number?]): void { t[1] = undefined; [t[1]] = [undefined] }
      export function either(o: { a: number; b: number | undefined }, k: "a" | "b"): void { o[k] = undefined }
      export function joined(o: { a?: number } & { c: 1 }, k: "a"): void { o[k] = undefined }
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:9:45: error: `xs[0]` is a number; this gives it undefined [ts-assign-type]
      keys.ts:9:65: error: `xs[0]` is a number; this gives it undefined [ts-assign-type]
      keys.ts:10:75: error: `m[k]` is a number; this gives it undefined [ts-assign-type]
      keys.ts:11:57: error: `o[k]` is a number; this gives it undefined [ts-assign-type]
      keys.ts:11:76: error: `o[k]` is a number; this gives it undefined [ts-assign-type]
      keys.ts:12:52: error: `t[1]` is a number; this gives it undefined [ts-assign-type]
      keys.ts:12:71: error: `t[1]` is a number; this gives it undefined [ts-assign-type]
      keys.ts:13:87: error: `o[k]` is a number; this gives it undefined [ts-assign-type]
      keys.ts:14:70: error: `o[k]` is a number; this gives it undefined [ts-assign-type]
      2 files, 9 errors, 0 warnings
      ljos: 9 errors
      """

  # TypeScript: TS2532 and TS18048 at each `+=`, `-=` and `++` of 1 to 4 and 15, TS2322 and TS2412
  # at the others of 1 to 5, TS2322 at 6, 7 and the read of 15; 8 to 14 are accepted. A compound
  # assignment reads what it writes, so it is held to what a read finds there, and leaves the next
  # read as it was; a logical one writes its right side alone.
  # Ljós joins no text to what may be undefined, `xs[i] + "s"` as `xs[i] += "s"`, so 8 is refused.
  Scenario: What writes a member after reading it is held to what the read may miss
    Given the file "keys.ts" without its indentation:
      """ts
      export function list(xs: number[], i: number): void { xs[i] += 1; xs[0] -= 1; xs[i]++; xs[i] ??= undefined; xs[i] &&= undefined }
      export function map(m: { [key: string]: number }, k: string): void { m.x += 1; m["y"] += 1; m[k] += 1; m.z ??= undefined; m[k] ||= "s" }
      export function part(o: { a?: number }): void { o.a += 1; o.a ??= undefined; o.a &&= undefined }
      export function union(o: { a?: number } | { a: number }): void { o.a += 1; o.a = undefined }
      export function ofParam<T extends { a?: number }>(o: T): void { o.a = undefined }
      export function kept(m: { [key: string]: number }): number { m.x &&= 1; return m.x }
      export function some(m: { [key: string]: number }, on: boolean): number { if (on) { m.x = 1 } return m.x }
      export function text(xs: string[], i: number): void { xs[i] += "s" }
      export function whole(m: { [key: string]: number }): void { if (m.x !== undefined) m.x += 1; m.y = 1; m.y += 1 }
      export function filled(xs: number[], o: { a?: number }, i: number): number { xs[i] ??= 1; xs[i] ||= 1; xs[i] &&= 1; return o.a ??= 1 }
      export function either(o: { a?: number } | { a: number | undefined }): void { o.a = undefined }
      export function gives(o: { a?: number }): number { return o.a &&= 1 }
      export function every(m: { [key: string]: number }, on: boolean): number { if (on) { m.x = 1 } else { m.x = 2 } return m.x }
      export function tested(xs: number[], i: number): void { if (xs[i] !== undefined) xs[i] += 1 }
      export function after(m: { [key: string]: number }): number { m.x += 1; return m.x }
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:1:55: error: `+` needs numbers or a string, and this is a number or undefined [ts-assign-type]
      keys.ts:1:67: error: `-` needs numbers, and this is a number or undefined [ts-assign-type]
      keys.ts:1:79: error: `++` needs numbers, and this is a number or undefined [ts-assign-type]
      keys.ts:1:88: error: `xs[i]` is a number; this gives it undefined [ts-assign-type]
      keys.ts:1:109: error: `xs[i]` is a number; this gives it undefined [ts-assign-type]
      keys.ts:2:70: error: `+` needs numbers or a string, and this is a number or undefined [ts-assign-type]
      keys.ts:2:80: error: `+` needs numbers or a string, and this is a number or undefined [ts-assign-type]
      keys.ts:2:93: error: `+` needs numbers or a string, and this is a number or undefined [ts-assign-type]
      keys.ts:2:104: error: `z` is a number; this gives it undefined [ts-assign-type]
      keys.ts:2:123: error: `m[k]` is a number; this gives it a string [ts-assign-type]
      keys.ts:3:49: error: `+` needs numbers or a string, and this is a number or undefined [ts-assign-type]
      keys.ts:3:59: error: `a` is optional: leave it out rather than set it to undefined [ts-optional-exact]
      keys.ts:3:78: error: `a` is optional: leave it out rather than set it to undefined [ts-optional-exact]
      keys.ts:4:66: error: `+` needs numbers or a string, and this is a number or undefined [ts-assign-type]
      keys.ts:4:76: error: `a` is optional: leave it out rather than set it to undefined [ts-optional-exact]
      keys.ts:5:65: error: `a` is optional: leave it out rather than set it to undefined [ts-optional-exact]
      keys.ts:6:73: error: this function returns a number; this gives it a number or undefined [ts-assign-type]
      keys.ts:7:95: error: this function returns a number; this gives it a number or undefined [ts-assign-type]
      keys.ts:8:55: error: `+` needs numbers or a string, and this is a string or undefined [ts-assign-type]
      keys.ts:15:63: error: `+` needs numbers or a string, and this is a number or undefined [ts-assign-type]
      keys.ts:15:73: error: this function returns a number; this gives it a number or undefined [ts-assign-type]
      2 files, 21 errors, 0 warnings
      ljos: 21 errors
      """

  # TypeScript: TS2542 at 4, 8 and 10; 3, 6 and 7 are accepted. A key reads as readonly only where
  # every index signature it reads through is: a symbol key through the symbol one, a template key
  # through each whose keys hold its own, else the string one.
  Scenario: A write through a template or symbol key is readonly only where each index signature it reads is
    Given the file "keys.ts" without its indentation:
      """ts
      export function fill(mark: symbol, key: `a${string}`, other: `b${string}`): void {
        const marks: { readonly [key: string]: number; [key: symbol]: number } = {}
        marks[mark] = 1
        marks["x"] = 1
        const tagged: { readonly [key: string]: number; [key: `a${string}`]: number } = {}
        tagged[key] = 1
        tagged["ab"] = 1
        tagged[other] = 1
        const locked: { [key: string]: number; readonly [key: symbol]: number } = {}
        locked[mark] = 1
      }
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:4:3: error: `marks["x"]` is readonly: build a new object with the value it should have [ts-readonly]
      keys.ts:8:3: error: `tagged[other]` is readonly: build a new object with the value it should have [ts-readonly]
      keys.ts:10:3: error: `locked[mark]` is readonly: build a new object with the value it should have [ts-readonly]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # TypeScript: TS2322 at 5, 7 and 8; 4, 6 and 10 are accepted. Two template index signatures
  # neither of which holds the other may both cover a key, and a value written through it goes
  # into each; tsc reads it as their intersection, which is never empty.
  Scenario: A write through a key two template index signatures cover goes into both
    Given the file "keys.ts" without its indentation:
      """ts
      type Both = { [key: `a${string}`]: `x${string}`; [key: `${string}b`]: `${string}y` }
      type Apart = { [key: `a${string}`]: `x${string}`; [key: `${string}b`]: `y${string}` }
      export function fill(both: Both, apart: Apart, key: `a${string}b`): void {
        both["ab"] = "xy"
        both["ab"] = "x"
        both[key] = "xy"
        both[key] = "y"
        apart["ab"] = "xy"
      }
      export function read(both: Both): `x${string}` | undefined { return both["ab"] }
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:5:3: error: `both["ab"]` is a string of `x${string}` & `${string}y`; this gives it a string [ts-assign-type]
      keys.ts:7:3: error: `both[key]` is a string of `x${string}` & `${string}y`; this gives it a string [ts-assign-type]
      keys.ts:8:3: error: `apart["ab"]` is a string of `x${string}` & `y${string}`; this gives it a string [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # TypeScript: TS2322 at 4; 3 and 5 are accepted. A key written after a dot reads what every
  # index signature of it reads, as one written in brackets does. The checker says it at the
  # target, as tsc does.
  Scenario: A write by a dot key two template index signatures cover goes into both
    Given the file "keys.ts" without its indentation:
      """ts
      type Both = { [key: `a${string}`]: `x${string}`; [key: `${string}b`]: `${string}y` }
      export function fill(both: Both): void {
        both.ab = "xy"
        both.ab = "xx"
        both.ax = "xx"
      }
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:4:3: error: `ab` is a string of `x${string}` & `${string}y`; this gives it a string [ts-assign-type]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # TypeScript: TS2353 at 3; 2, 4 and 5 are accepted. JavaScript writes a number
  # of 22 digits or more before the point, or 6 zeros or more after it, with an
  # exponent (Number::toString), so that is the key a number index covers.
  Scenario: A number key is the text JavaScript writes of it, with an exponent past 21 digits
    Given the file "keys.ts" without its indentation:
      """ts
      type Numbers = { [key: number]: number }
      export const big: Numbers = { "1e+21": 1, "1e-7": 2, "2.5e-30": 3 }
      export const long: Numbers = { "1000000000000000000000": 4 }
      const named = { 1e21: 1, 1e-7: 2 }
      export const read: number = named["1e+21"] + named["1e-7"]
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:3:32: error: `long` is `{ [key: number]: number }`, which has no `1000000000000000000000` [ts-assign-type]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # TypeScript: TS2741 at 4, TS2322 at 7 and 9.
  Scenario: An object type with an index signature is given to another, and takes one
    Given the file "keys.ts" without its indentation:
      """ts
      type Totals = { [key: string]: number }
      const totals: Totals = { a: 1 }
      const pair: { a: number; b: number } = { a: 1, b: 2 }
      export const named: { a: number } = totals
      export const maybe: { a?: number } = totals
      export const wider: { [key: string]: number | string } = totals
      export const narrower: { [key: string]: string } = totals
      export const fromPair: Totals = pair
      export const words: { [key: string]: string } = pair
      export const byNumber: { [key: number]: number } = totals
      export const anything: object = totals
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:4:14: error: `named.a` is a number, and this leaves it out [ts-assign-type]
      keys.ts:7:14: error: `narrower` is `{ [key: string]: string }`; this gives it `{ [key: string]: number }` [ts-assign-type]
      keys.ts:9:14: error: `words` is `{ [key: string]: string }`; this gives it `{ a: number; b: number }` [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # TypeScript: TS2411 at 1 and 3, TS2413 at 5. A member that may be missing fits an index
  # signature under `--exactOptionalPropertyTypes`.
  Scenario: A member that does not fit the object type's index signature is an error
    Given the file "keys.ts" without its indentation:
      """ts
      export type Named = { a: string; [key: string]: number }
      export type Maybe = { a?: number; [key: string]: number }
      export type Numbered = { 0: string; [key: number]: number }
      export type Other = { a: string; [key: number]: number }
      export type Both = { [key: string]: string; [key: number]: number }
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:1:23: error: `a` is a string, and every string key of this object type is a number [ts-assign-type]
      keys.ts:3:26: error: `0` is a string, and every number key of this object type is a number [ts-assign-type]
      keys.ts:5:45: error: a number key of this object type is a number, and every string key is a string: a number key is a string key too [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # TypeScript: TS2345 at Rows.ljos 4, where a model's row, declared `unknown`, is given to an
  # object type with an index signature; at 5 a guard has narrowed it first. Ljós casts nothing
  # (decoders.feature), so a guard is how such a row gets there.
  Scenario: An unknown value is given to an index signature once a guard has narrowed it
    Given the file "keys.ts" without its indentation:
      """ts
      export type Row = { readonly [field: string]: unknown }
      export function isRow(v: unknown): v is Row { return typeof v === "object" && v !== null }
      export function size(row: Row): number { return row.n === 1 ? 1 : 0 }
      export const count: number = 0
      """
    And the file "Rows.ljos":
      """ljos
      import Ljos.Ui
      import "keys.ts" as Keys
      Item {
        function plain(row: unknown): number { return Keys.size(row) }
        function guarded(row: unknown): number { return Keys.isRow(row) ? Keys.size(row) : 0 }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Rows.ljos:4:65: error: `row` is `{ readonly [key: string]: unknown }`; this gives it an unknown value [ts-assign-type]
      3 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # TypeScript: TS2322 at 3 and 8, TS2741 at 4.
  Scenario: A spread, `Object.values` and a generic keep what an index signature reads
    Given the file "keys.ts" without its indentation:
      """ts
      const totals: { [key: string]: number } = { a: 1 }
      export const copy: { [key: string]: number } = { ...totals }
      export const words: { [key: string]: string } = { ...totals }
      export const named: { a: number } = { ...totals }
      export const values: number[] = Object.values(totals)
      function valuesOf<T>(of: { [key: string]: T }): T[] { return Object.values(of) }
      export const read: number[] = valuesOf(totals)
      export const wrong: string[] = valuesOf({ a: 1 })
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:3:14: error: `words` is `{ [key: string]: string }`; this gives it `{ [key: string]: number }` [ts-assign-type]
      keys.ts:4:14: error: `named.a` is a number, and this leaves it out [ts-assign-type]
      keys.ts:8:14: error: `wrong` is a string[]; this gives it a number[] [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # TypeScript: TS2322 at 4; 5, 6 and 7 are accepted.
  Scenario: An object of spreads keeps an index signature only where each spread has one of its key, and none beside its own members
    Given the file "keys.ts" without its indentation:
      """ts
      const dict: { [key: string]: number } = {}
      const nums: { [key: number]: string } = {}
      const mixed = { ...dict, bad: "x" }
      export const result: { [key: string]: number } = mixed
      export const both: { [key: string]: number } = { ...dict, ...nums }
      export const copied: { [key: string]: number } = { ...dict }
      export const twice: { [key: number]: string } = { ...nums, ...nums }
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      keys.ts:4:14: error: `result` is `{ [key: string]: number }`; this gives it `{ bad: string }` [ts-assign-type]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # TypeScript: 4, 5 and 7 are accepted.
  Scenario: A generic reads a number or template key from a string index signature only where no other index signature reads it
    Given the file "keys.ts" without its indentation:
      """ts
      function first<T>(o: { [key: number]: T }): T[] { return Object.values(o) }
      function data<T>(o: { [key: `${number}`]: T }): T[] { return Object.values(o) }
      const both: { [key: number]: number; [key: string]: string | number } = {}
      export const inferred: number[] = first(both)
      export const numbered: number[] = data(both)
      const words: { [key: string]: string } = {}
      export const read: string[] = first(words)
      export const count: number = 0
      """
    When the files are checked
    Then the check reports:
      """
      2 files, 0 errors, 0 warnings
      """
