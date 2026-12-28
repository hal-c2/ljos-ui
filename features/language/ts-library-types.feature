# Sources:
#   docs/DIALECT.md (§4.4: TypeScript modules)
#   https://www.typescriptlang.org/docs/handbook/utility-types.html
#   https://www.typescriptlang.org/docs/handbook/2/typeof-types.html
#   https://www.typescriptlang.org/docs/handbook/2/template-literal-types.html#intrinsic-string-manipulation-types
#   https://www.typescriptlang.org/docs/handbook/2/objects.html#property-modifiers
# Qt imports only JavaScript: a `.ts` module is Ljós's own, so there is nothing to compare it with.
# Each verdict was checked against TypeScript 7.0.2 with Ljós's options (`--strict
# --noUncheckedIndexedAccess --exactOptionalPropertyTypes`, and `--lib es2024,dom` where a web
# class is named); the comment above a scenario gives TypeScript's codes by line.

@ljos-only @headless
Feature: The library's types of functions, promises, strings and array-likes in a TypeScript module
  `typeof` names the type of a value. `ReturnType`, `Parameters`,
  `ConstructorParameters`, `InstanceType`, `ThisParameterType`,
  `OmitThisParameter`, `Awaited`, `NoInfer`, `ThisType`, `ArrayLike` and the
  string types `Uppercase`, `Lowercase`, `Capitalize` and `Uncapitalize`
  make the types TypeScript's library says. A string, number or boolean
  goes where an object type is wanted by the members it has, as TypeScript
  reads it: a string has a `length`.

  Background:
    Given the file "Use.ljos":
      """ljos
      import Ljos.Ui
      import "objects.ts" as Objects
      Item {
        property int count: Objects.count
      }
      """

  Rule: The types of a function are read through `typeof`

    # TypeScript: TS2322 at 2, 4, 5, 6 and 8; 3 is accepted.
    Scenario: ReturnType is what a function returns, and Parameters a tuple of what it takes
      Given the file "objects.ts" without its indentation:
        """ts
        function f(a: number, b?: string): boolean { return a > 0 }
        export const result: ReturnType<typeof f> = "s"
        export const args: Parameters<typeof f> = [1]
        export const wrong: Parameters<typeof f> = ["a"]
        export const many: Parameters<typeof f> = [1, "a", 2]
        export const arrow: ReturnType<(x: number) => string> = 1
        function g(...rest: string[]): void {}
        export const spread: Parameters<typeof g> = ["a", 1]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:14: error: `result` is a boolean; this gives it a string [ts-assign-type]
        objects.ts:4:45: error: `wrong[0]` is a number; this gives it a string [ts-assign-type]
        objects.ts:5:14: error: `many` is a [number, (string | undefined)?]; this gives it a [number, string, number] [ts-assign-type]
        objects.ts:6:14: error: `arrow` is a string; this gives it a number [ts-assign-type]
        objects.ts:8:51: error: `spread[1]` is a string; this gives it a number [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 3 and 6; 4, 5 and 7 are accepted (an optional parameter takes undefined).
    Scenario: An optional parameter is an optional element that takes undefined
      Given the file "objects.ts" without its indentation:
        """ts
        function f(a: number, b?: string): boolean { return a > 0 }
        type Args = Parameters<typeof f>
        export const shown: Args = [1, "a", 2]
        export const loose: Args = [1, undefined]
        const p: Args = [1]
        export const second: string = p[1]
        export const kept: string | undefined = p[1]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `shown` is a [number, (string | undefined)?]; this gives it a [number, string, number] [ts-assign-type]
        objects.ts:6:14: error: `p[1]` may be undefined, as `1` is optional: compare it with `undefined` first [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2322 at 3, 6, 10 and 13.
    Scenario: typeof in a type alias reads a value declared before it in the block
      Given the file "objects.ts" without its indentation:
        """ts
        const value = 1
        type T = typeof value
        export const x: T = "s"
        let other = "a"
        type U = typeof other
        export const y: U = 2
        function inner(): void {
          const local = true
          type V = typeof local
          const z: V = false
        }
        interface Held { v: typeof value }
        export const held: Held = { v: 2 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `x` is `1`; this gives it `"s"` [ts-assign-type]
        objects.ts:6:14: error: `y` is a string; this gives it a number [ts-assign-type]
        objects.ts:10:9: error: `z` is `true`; this gives it `false` [ts-assign-type]
        objects.ts:13:29: error: `held.v` is `1`; this gives it `2` [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2411 at 1, 3, 5, 7 and 9.
    Scenario: typeof in a type reads a value declared anywhere in its scope, and the type is checked with it
      Given the file "objects.ts" without its indentation:
        """ts
        interface Early { v: typeof n; [k: string]: string }
        const n = 1
        type Named = { v: typeof n; [k: string]: string }
        type Value = typeof n
        interface Via { v: Value; [k: string]: string }
        export function inner(): void {
          interface Inside { v: typeof m; [k: string]: string }
          const m = 1
          type Also = { v: typeof m; [k: string]: string }
        }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:19: error: `v` is a number, and every string key of this object type is a string [ts-assign-type]
        objects.ts:3:16: error: `v` is a number, and every string key of this object type is a string [ts-assign-type]
        objects.ts:5:17: error: `v` is a number, and every string key of this object type is a string [ts-assign-type]
        objects.ts:7:22: error: `v` is a number, and every string key of this object type is a string [ts-assign-type]
        objects.ts:9:17: error: `v` is a number, and every string key of this object type is a string [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript (`--lib es2024,esnext.disposable`): TS2322 at 3, 4, 7, 8, 11 and 14, TS2339 at 9, TS2532 at 17; 5, 13 and 16 are accepted.
    Scenario: typeof reads a member of a value, and an object literal's symbol member is in its type
      Given the file "objects.ts" without its indentation:
        """ts
        const both = { a: 1, [Symbol.dispose](): void {} }
        type B = typeof both
        export const five: B = 5
        export const kept: Omit<typeof both, "a"> = 5
        export const same: Omit<typeof both, "a"> = { [Symbol.dispose](): void {} }
        const deep = { x: { y: "a" } }
        export const d: typeof deep.x = { y: 1 }
        export const d2: typeof deep.x.y = 5
        export const missing: typeof deep.z = 1
        const n = 1
        export const s: typeof n = "x"
        let m = 1
        export const t: typeof m = 2
        export const t2: typeof m = "x"
        declare const x: { a?: { b: number } }
        export const q1: typeof x.a = undefined
        export const q2: typeof x.a.b = 1
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `five` is `{ a: number; [Symbol.dispose]: () => void }`; this gives it a number [ts-assign-type]
        objects.ts:4:14: error: `kept` is `{ [Symbol.dispose]: () => void }`; this gives it a number [ts-assign-type]
        objects.ts:7:35: error: `d.y` is a string; this gives it a number [ts-assign-type]
        objects.ts:8:14: error: `d2` is a string; this gives it a number [ts-assign-type]
        objects.ts:9:35: error: `z` has no type: `{ x: { y: string } }` has no member of that name [ts-no-any]
        objects.ts:11:14: error: `s` is `1`; this gives it `"x"` [ts-assign-type]
        objects.ts:14:14: error: `t2` is a number; this gives it a string [ts-assign-type]
        objects.ts:17:25: error: `x.a` may be undefined: compare it with `undefined` first [ts-assign-type]
        2 files, 8 errors, 0 warnings
        ljos: 8 errors
        """

    # TypeScript (`--lib es2024,dom`): TS2322 at 2 and 3; 1 is accepted.
    Scenario: InstanceType and ConstructorParameters read a web class
      Given the file "objects.ts" without its indentation:
        """ts
        export const made: InstanceType<typeof AbortController> = new AbortController()
        export const wrong: InstanceType<typeof AbortController> = 1
        export const args: ConstructorParameters<typeof Headers> = [1]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:14: error: `wrong` is an AbortController; this gives it a number [ts-assign-type]
        objects.ts:3:61: error: `args[0]` is an object or a Headers or a readonly (readonly string[])[] or undefined; this gives it a number [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

  Rule: Awaited, NoInfer, ThisType and the this-parameter types say what TypeScript's library says

    # TypeScript: TS2345 at 4 and 6, TS2322 at 8; 5 and 7 are accepted.
    Scenario: NoInfer keeps a parameter's place out of what a call infers
      Given the file "objects.ts" without its indentation:
        """ts
        function f<T>(x: T, y: NoInfer<T>): T { return x }
        function g<T extends string>(xs: T[], y: NoInfer<T>): T { return y }
        function m<T extends string>(xs: T[], y: T): T { return y }
        export const a = f("a", "b")
        export const b = f<string>("a", "b")
        export const c = g(["a", "b"], "c")
        export const d: "a" | "b" = g(["a", "b"], "b")
        export const e: "a" | "b" = m(["a", "b"], "c")
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:25: error: `y` is `"a"`; this gives it `"b"` [ts-assign-type]
        objects.ts:6:32: error: `y` is `"a" | "b"`; this gives it `"c"` [ts-assign-type]
        objects.ts:8:14: error: `e` is `"a" | "b"`; this gives it `"a" | "b" | "c"` [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2322 at 1, 3, 4, 5, 7 and 10; 2, 8 and 9 are accepted.
    Scenario: Awaited unwraps promises, and the others keep the type they are given
      Given the file "objects.ts" without its indentation:
        """ts
        export const n: Awaited<Promise<number>> = "s"
        export const deep: Awaited<Promise<Promise<string>>> = "s"
        export const plain: Awaited<number> = "s"
        export const either: Awaited<Promise<number> | string> = true
        export const kept: NoInfer<number> = "s"
        function f(x: string): number { return 1 }
        export const same: OmitThisParameter<typeof f> = (x: number) => 1
        export const self: ThisParameterType<typeof f> = 1
        export const marked: ThisType<number> = 1
        export const empty: ThisType<number> = undefined
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:14: error: `n` is a number; this gives it a string [ts-assign-type]
        objects.ts:3:14: error: `plain` is a number; this gives it a string [ts-assign-type]
        objects.ts:4:14: error: `either` is a string or a number; this gives it a boolean [ts-assign-type]
        objects.ts:5:14: error: `kept` is a number; this gives it a string [ts-assign-type]
        objects.ts:7:14: error: `same` is `(x: string) => number`; this gives it `(x: number) => number` [ts-assign-type]
        objects.ts:10:14: error: `empty` is an unknown value that is not null or undefined; this gives it undefined [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript: TS2322 at 1 and 4; 2, 3 and 5 are accepted.
    Scenario: The string types change the case of each string literal type
      Given the file "objects.ts" without its indentation:
        """ts
        export const up: Uppercase<"ab"> = "ab"
        export const fine: Uppercase<"ab"> = "AB"
        export const cap: Capitalize<"ab" | "cd"> = "Ab"
        export const low: Uncapitalize<"AB"> = "AB"
        export const lower: Lowercase<"Ab" | "C"> = "c"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:14: error: `up` is `"AB"`; this gives it `"ab"` [ts-assign-type]
        objects.ts:4:14: error: `low` is `"aB"`; this gives it `"AB"` [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2322 at 3, 4, 12, 15 and 19; the rest are accepted. Over a template, Uppercase
    # and Lowercase change each text and hold each hole to the strings they leave as they are, and
    # Capitalize and Uncapitalize change the first text, or hold the first hole where the template
    # starts with one: tsc's `Uppercase<string>` and the like.
    Scenario: The string types change the case of a template and of a string
      Given the file "objects.ts" without its indentation:
        """ts
        type U = Uppercase<`pre-${string}`>
        export const a: U = "PRE-X"
        export const b: U = "pre-x"
        export const c: U = "PRE-x"
        type L = Lowercase<`PRE-${string}`>
        export const d: L = "pre-x"
        type C = Capitalize<`pre-${string}`>
        export const e: C = "Pre-x"
        type N = Uncapitalize<`PRE-${string}`>
        export const f: N = "pRE-x"
        type H = Capitalize<`${string}-x`>
        export const g: H = "a-x"
        export const h: H = "A-x"
        type S = Uppercase<string>
        export const i: S = "a"
        export const j: S = "A"
        type M = Uppercase<`n${number}`>
        export const k: M = "N1E5"
        export const l: M = "N1e5"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `b` is a string of `PRE-${Uppercase<string>}`; this gives it a string [ts-assign-type]
        objects.ts:4:14: error: `c` is a string of `PRE-${Uppercase<string>}`; this gives it a string [ts-assign-type]
        objects.ts:12:14: error: `g` is a string of `${Capitalize<string>}-x`; this gives it a string [ts-assign-type]
        objects.ts:15:14: error: `i` is a string of `Uppercase<string>`; this gives it a string [ts-assign-type]
        objects.ts:19:14: error: `l` is a string of `N${Uppercase<`${number}`>}`; this gives it a string [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript 7.0.2: TS2322 at 4 and 5; the rest are accepted. One string type inside another
    # changes the case of what the inner one leaves, so a string is of both where the inner one and
    # then the outer one leave it as it is.
    Scenario: A string type inside another changes the case of what the inner one leaves
      Given the file "objects.ts" without its indentation:
        """ts
        export const a: Uppercase<Lowercase<string>> = "ABC"
        export const b: Lowercase<Uppercase<string>> = "abc"
        export const c: Capitalize<Lowercase<string>> = "Abc"
        export const d: Capitalize<Lowercase<string>> = "ABc"
        export const e: Uppercase<Lowercase<string>> = "aBC"
        export const f: Uncapitalize<Uppercase<string>> = "aBC"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:14: error: `d` is a string of `Capitalize<Lowercase<string>>`; this gives it a string [ts-assign-type]
        objects.ts:5:14: error: `e` is a string of `Uppercase<Lowercase<string>>`; this gives it a string [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

  Rule: A value goes where an object type is wanted by the members it has

    # TypeScript: TS2741 at 1, TS2322 at 3; 4, 5 and 6 are accepted.
    Scenario: ArrayLike is a readonly length and number index
      Given the file "objects.ts" without its indentation:
        """ts
        export const none: ArrayLike<string> = {}
        const xs: number[] = [1]
        export const nums: ArrayLike<string> = xs
        export const ok: ArrayLike<number> = xs
        export const text: ArrayLike<string> = "abc"
        export const shaped: ArrayLike<number> = { length: 1, 0: 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:14: error: `none.length` is a number, and this leaves it out [ts-assign-type]
        objects.ts:3:14: error: `nums` is `ArrayLike<string>`; this gives it a number[] [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2322 at 1, 3 and 5; 2 and 6 are accepted. Its type is written `ArrayLike<…>` with
    # what stands in it there, a type parameter or what a call or an alias gives it.
    Scenario: ArrayLike in a generic is named by its type argument
      Given the file "objects.ts" without its indentation:
        """ts
        export function whole<T>(xs: ArrayLike<T>): number { return xs }
        export function same<T>(xs: ArrayLike<T>, x: T): ArrayLike<T> { return xs }
        export const other = (xs: ArrayLike<number>): ArrayLike<string> => same(xs, 1)
        type Holder<T> = { list: ArrayLike<T> }
        export const held = (h: Holder<number>): string => h.list
        export const fits = (h: Holder<number>): ArrayLike<number> => h.list
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:54: error: this function returns a number; this gives it `ArrayLike<T>` [ts-assign-type]
        objects.ts:3:68: error: this function returns `ArrayLike<string>`; this gives it `ArrayLike<number>` [ts-assign-type]
        objects.ts:5:52: error: this function returns a string; this gives it `ArrayLike<number>` [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2345 at 3, TS2322 at 5 and 9, TS2559 at 8; 2, 4, 6, 7 and 10 are accepted.
    Scenario: A string, number or boolean has the members TypeScript gives it
      Given the file "objects.ts" without its indentation:
        """ts
        function size(x: { length: number }): number { return x.length }
        export const n: number = size("abc")
        export const bad: number = size(1)
        export const sized: { length: number } = "abc"
        export const exact: { length: 3 } = "abc"
        export const shout: { toUpperCase(): string } = "abc"
        export const digits: { toFixed(d: number): string } = 1
        export const weak: { foo?: number } = "abc"
        export const keyed: { [k: string]: string } = "abc"
        export const indexed: { readonly [k: number]: string } = "abc"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:33: error: `x` is `{ length: number }`; this gives it a number [ts-assign-type]
        objects.ts:5:14: error: `exact` is `{ length: 3 }`; this gives it a string [ts-assign-type]
        objects.ts:8:14: error: `weak` is `{ foo?: number }`; this gives it a string [ts-assign-type]
        objects.ts:9:14: error: `keyed` is `{ [key: string]: string }`; this gives it a string [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript 7.0.2: TS2322 at 5, 8, 9 and 11, TS2559 at 10; 2, 3, 4, 6 and 7 are accepted.
    Scenario: A symbol has the members TypeScript gives it: a description that may be missing, toString and a valueOf that gives the symbol
      Given the file "objects.ts" without its indentation:
        """ts
        export function put(s: symbol): number {
          const a: {} = s
          const b: { description?: string } = s
          const c: { readonly description: string | undefined } = s
          const d: { description: string } = s
          const e: { toString(): string; toLocaleString(): string } = s
          const f: { valueOf(): symbol; hasOwnProperty(k: string): boolean } = s
          const g: { valueOf(): number } = s
          const h: { length: number } = s
          const i: { x?: number } = s
          const j: { [k: string]: unknown } = s
          return [a, b, c, d, e, f, g, h, i, j].length
        }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:9: error: `d` is `{ description: string }`; this gives it a symbol [ts-assign-type]
        objects.ts:8:9: error: `g` is `{ valueOf: () => number }`; this gives it a symbol [ts-assign-type]
        objects.ts:9:9: error: `h` is `{ length: number }`; this gives it a symbol [ts-assign-type]
        objects.ts:10:9: error: `i` is `{ x?: number }`; this gives it a symbol [ts-assign-type]
        objects.ts:11:9: error: `j` is `{ [key: string]: unknown }`; this gives it a symbol [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 1, 3, 4 and 5; 6, 7 and 8 are accepted.
    Scenario: A primitive goes where an object type wants a method only by the method's signature
      Given the file "objects.ts" without its indentation:
        """ts
        function bad(): { toFixed: () => number } { return 1 }
        function accept(x: { toFixed: () => number }): void {}
        accept(1)
        export const nested: { v: { toFixed: () => number } } = { v: 1 }
        export const indexed: { [n: number]: string; charAt: (n: number) => number } = "abc"
        export const fine: { toFixed: (digits?: number) => string } = 1
        export const also: { v: { charAt: (n: number) => string } } = { v: "a" }
        export const flag: { valueOf: () => boolean } = true
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:45: error: this function returns `{ toFixed: () => number }`; this gives it a number [ts-assign-type]
        objects.ts:3:8: error: `x` is `{ toFixed: () => number }`; this gives it a number [ts-assign-type]
        objects.ts:4:59: error: `nested.v` is `{ toFixed: () => number }`; this gives it a number [ts-assign-type]
        objects.ts:5:14: error: `indexed` is `{ [key: number]: string; charAt: (n: number) => number }`; this gives it a string [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript 7.0.2: TS2322 at 16:42, 17:41, 20:50; TS2339 at 18:44, 19:44; TS2554 at 21:52. The
    # other lines are accepted.
    Scenario: Every value but undefined has the members of JavaScript's Object
      Given the file "objects.ts" without its indentation:
        """ts
        type Row = { a: number }
        export const text = (r: Row): string => r.toString()
        export const keyed = (r: Row): string => r["toString"]()
        export const owns = (r: Row): boolean => r.hasOwnProperty("a")
        export const made = (r: Row): string => r.constructor.name
        export const map = (m: Map<string, number>): string => m.toString()
        export const later = (p: Promise<number>): boolean => p.hasOwnProperty("a")
        export const bytes = (b: Uint8Array): string => b.toString()
        export const sum = (): string => Math.toString()
        export const digits = (n: number): boolean => n.hasOwnProperty("a")
        export const either = (r: Row | number[]): string => r.toString()
        export const list = (l: number[]): string => l.toString()
        export const wide = (o: object): string => o.toString()
        export const empty = (o: {}): string => o.toString()
        export const generic = <T extends Row>(t: T): string => t.toString()
        export const wrong = (r: Row): number => r.toString()
        export const flag = (r: Row): number => r.hasOwnProperty("a")
        export const none = (r: Row): unknown => r.toFixed
        export const bare = <T>(t: T): string => t.toString()
        export const same = (n: "a" | "b"): "a" | "b" => n.valueOf()
        export const many = (r: Row): string => r.toString(1)
        export const mine = (r: { toString: number }): number => r.toString
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:16:42: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:17:41: error: this function returns a number; this gives it a boolean [ts-assign-type]
        objects.ts:18:44: error: `toFixed` has no type: `{ a: number }` has no member of that name [ts-no-any]
        objects.ts:19:44: error: `toString` has no type: a `T` has no member of that name [ts-no-any]
        objects.ts:20:50: error: this function returns `"a" | "b"`; this gives it `string` [ts-assign-type]
        objects.ts:21:52: error: this call takes 0 arguments, and is given 1 [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript 7.0.2: TS2322 at 10:62, 11:72, 12:66, 13:86; TS2353 at 14:60. The other lines are
    # accepted.
    Scenario: What wants a member of JavaScript's Object takes every value that has it
      Given the file "objects.ts" without its indentation:
        """ts
        type Row = { a: 1 }
        export const text = (r: Row): { toString: () => string } => r
        export const both = (r: Row): { toString: () => string; a: number } => r
        export const owns = (r: { o: Row }): { o: { hasOwnProperty(k: string): boolean } } => r
        export const list = (r: Row[]): readonly { toString(): string }[] => r
        export const wide = (r: { o: object }): { o: { toString(): string } } => r
        export const index = (r: { [k: string]: number }): { toString: () => string } => r
        export const digits = (n: { n: number }): { n: { valueOf: () => number } } => n
        export const empty = (): { toString: () => string } => ({})
        export const wrong = (r: Row): { toString: () => number } => r
        export const nested = (r: { o: Row }): { o: { valueOf(): string } } => r
        export const letters = (s: string): { valueOf: () => number } => s
        export const maybe = (r: { toString?: () => string }): { toString: () => string } => r
        export const excess = (): { toString: () => string } => ({ a: 1 })
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:10:62: error: this function returns `{ toString: () => number }`; this gives it `{ a: 1 }`, whose `toString` is `() => string`, not `() => number` [ts-assign-type]
        objects.ts:11:72: error: this function returns `{ o: { valueOf: () => string } }`; this gives it `{ o: { a: 1 } }`, whose `o` is `{ a: 1 }`, not `{ valueOf: () => string }` [ts-assign-type]
        objects.ts:12:66: error: this function returns `{ valueOf: () => number }`; this gives it a string [ts-assign-type]
        objects.ts:13:86: error: this function returns `{ toString: () => string }`; this gives it `{ toString?: () => string }` [ts-assign-type]
        objects.ts:14:60: error: this function returns `{ toString: () => string }`, which has no `a` [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript 7.0.2: TS7053 at 2:43, 4:44, 5:53, 8:47, 10:46, 14:55, 16:35, 19:45, 20:60, 21:68;
    # TS2322 at 3:42, 6:67, 12:59, 17:33, 18:49, 22:65; TS7052 at 11:57. The other lines are accepted.
    Scenario: A name in brackets is held to the members of a function, a primitive and a value of the library's
      Given the file "objects.ts" without its indentation:
        """ts
        type Call = (a: string) => boolean
        export const none = (f: Call): unknown => f["c"]
        export const size = (f: Call): string => f["length"]
        export const place = (f: Call): unknown => f[0]
        export const any = (f: Call, k: string): unknown => f[k]
        export const either = (f: Call, k: "length" | "name"): boolean => f[k]
        export const bound = (f: Call): unknown => f["call"]
        export const digits = (n: number): unknown => n["c"]
        export const fixed = (n: number): string => n["toFixed"](1)
        export const flag = (b: boolean): unknown => b["c"]
        export const map = (m: Map<string, number>): unknown => m["c"]
        export const mapped = (m: Map<string, number>): string => m["size"]
        export const got = (m: Map<string, number>): number | undefined => m["get"]("a")
        export const later = (p: Promise<number>): unknown => p["c"]
        export const then = (p: Promise<number>): unknown => p["then"]
        export const sum = (): unknown => Math["c"]
        export const pi = (): string => Math["PI"]
        export const bytes = (b: Uint8Array): string => b[0]
        export const wide = (o: object): unknown => o["c"]
        export const mixed = (f: Call | { c: number }): unknown => f["c"]
        export const generic = <T extends { a: number }>(t: T): unknown => t["c"]
        export const known = <T extends { a: number }>(t: T): string => t["a"]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:43: error: `f["c"]` has no type: `(a: string) => boolean` has no member `c` [ts-no-any]
        objects.ts:3:42: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:4:44: error: `f[0]` has no type: `(a: string) => boolean` has no member `0` [ts-no-any]
        objects.ts:5:53: error: `f[k]` has no type: `(a: string) => boolean` has no index signature of string keys [ts-no-any]
        objects.ts:6:67: error: this function returns a boolean; this gives it a string or a number [ts-assign-type]
        objects.ts:8:47: error: `n["c"]` has no type: `number` has no member `c` [ts-no-any]
        objects.ts:10:46: error: `b["c"]` has no type: `boolean` has no member `c` [ts-no-any]
        objects.ts:11:57: error: `m["c"]` has no type: `Map<string, number>` has no member `c` [ts-no-any]
        objects.ts:12:59: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:14:55: error: `p["c"]` has no type: `Promise<number>` has no member `c` [ts-no-any]
        objects.ts:16:35: error: `Math["c"]` has no type: `Math` has no member `c` [ts-no-any]
        objects.ts:17:33: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:18:49: error: this function returns a string; this gives it a number or undefined [ts-assign-type]
        objects.ts:19:45: error: `o["c"]` has no type: `object` has no member `c` [ts-no-any]
        objects.ts:20:60: error: `f["c"]` has no type: `(a: string) => boolean` has no member `c` [ts-no-any]
        objects.ts:21:68: error: `t["c"]` has no type: `{ a: number }` has no member `c`, nor an index signature of its keys [ts-no-any]
        objects.ts:22:65: error: this function returns a string; this gives it a number [ts-assign-type]
        2 files, 17 errors, 0 warnings
        ljos: 17 errors
        """

    # TypeScript 7.0.2: TS2540 at 2:5, 3:5, 4:5, 5:5, 6:5, 8:5; TS2542 at 7:3; TS7015 at 13:5;
    # TS7053 at 14:3; TS2322 at 18:3. The other lines are accepted.
    Scenario: A member the language keeps readonly is not written, by its name or by its name in brackets
      Given the file "objects.ts" without its indentation:
        """ts
        export function put(f: () => void, m: Map<string, number>, s: string, l: readonly number[]): void {
          f["name"] = "a"
          f.name = "a"
          m["size"] = 1
          m.size = 1
          s["length"] = 1
          s[0] = "a"
          l["length"] = 1
        }
        export function grow(l: number[], k: string, f: () => void): void {
          l["length"] = 1
          l.length = 0
          l[k] = 1
          f["c"] = 1
        }
        export function set<T extends { a: number }>(t: T): void {
          t["a"] = 1
          t["a"] = "x"
        }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:5: error: `f["name"]` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:3:5: error: `name` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:4:5: error: `m["size"]` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:5:5: error: `size` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:6:5: error: `s["length"]` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:7:3: error: `s` is a string: build a new string rather than change it [ts-readonly]
        objects.ts:8:5: error: `l["length"]` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:13:5: error: `l[k]` has no type: `number[]` has no index signature of string keys; index it by a number [ts-no-any]
        objects.ts:14:3: error: `f["c"]` has no type: `() => void` has no member `c` [ts-no-any]
        objects.ts:18:3: error: `t["a"]` is a number; this gives it a string [ts-assign-type]
        2 files, 10 errors, 0 warnings
        ljos: 10 errors
        """

    # TypeScript 7.0.2: TS2540 at 1:47, 2:51, 3:48, 4:70, 5:56, 6:49, 7:46 and 8:48. Line 9 is accepted.
    Scenario: A member the platform's classes keep readonly is not written
      Given the file "objects.ts" without its indentation:
        """ts
        export function status(r: Response): void { r.status = 1 }
        export function aborted(s: AbortSignal): void { s.aborted = true }
        export function size(b: ArrayBuffer): void { b.byteLength = 0 }
        export function signal(c: AbortController, s: AbortSignal): void { c.signal = s }
        export function disposed(s: DisposableStack): void { s.disposed = true }
        export function length(b: Uint8Array): void { b.length = 0 }
        export function named(r: Response): void { r["status"] = 1 }
        export function counted(r: Response): void { r.status++ }
        export function heard(s: AbortSignal, f: () => void): void { s.onabort = f }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:47: error: `status` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:2:51: error: `aborted` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:3:48: error: `byteLength` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:4:70: error: `signal` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:5:56: error: `disposed` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:6:49: error: `length` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:7:46: error: `r["status"]` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:8:48: error: `status` is readonly: a script reads it and never writes it [ts-readonly]
        2 files, 8 errors, 0 warnings
        ljos: 8 errors
        """

    # TypeScript 7.0.2: TS2540 at 1:35, 2:39, 3:38 and 4:42, TS2322 at 5:14.
    Scenario: A constant of Math or Number is not written
      Given the file "objects.ts" without its indentation:
        """ts
        export function pi(): void { Math.PI = 1 }
        export function most(): void { Number.MAX_VALUE = 1 }
        export function named(): void { Math["PI"] = 1 }
        export function counted(): void { Number.EPSILON += 1 }
        export const read: string = Math.PI
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:35: error: `PI` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:2:39: error: `MAX_VALUE` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:3:38: error: `Math["PI"]` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:4:42: error: `EPSILON` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:5:14: error: `read` is a string; this gives it a number [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript 7.0.2: TS2322 at 4:14, TS2769 at 5:49. The other lines are accepted.
    Scenario: A number is written in the locales a script names
      Given the file "objects.ts" without its indentation:
        """ts
        export const price: string = (5).toLocaleString("en-US")
        export const none: string = (5).toLocaleString()
        export const either: string = (5).toLocaleString(["is-IS", "en-US"])
        export const wrong: number = (5).toLocaleString("en-US")
        export const given: string = (5).toLocaleString(5)
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:14: error: `wrong` is a number; this gives it a string [ts-assign-type]
        objects.ts:5:49: error: `locales` is a string or a readonly string[]; this gives it a number [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript 7.0.2: TS2322 at 3, 4, 6, 8, 10, 12 and 13, and TS2559 at 15.
    Scenario: What the library makes goes where an object type wants its methods and constants
      Given the file "objects.ts" without its indentation:
        """ts
        type Ages = Map<string, number>;
        export const reads = (ages: Ages): { get: (name: string) => number | undefined } => ages;
        export const asks = (ages: Ages): { get: (name: number) => number | undefined } => ages;
        export const gives = (ages: Ages): { get: (name: string) => string | undefined } => ages;
        export const sized = (ages: Ages): { size: number, has: (name: string) => boolean } => ages;
        export const lacks = (ages: Ages): { size: number, first: () => number } => ages;
        export const waits = (made: Promise<number>): { catch: (failed: (why: unknown) => number) => Promise<number> } => made;
        export const never = (made: Promise<number>): { catch: (failed: (why: unknown) => number) => string } => made;
        export const bytes = (made: Uint8Array): { length: number, at: (index: number) => number | undefined } => made;
        export const texts = (made: Uint8Array): { length: number, at: (index: number) => string } => made;
        export const maths = (): { PI: number, sqrt: (count: number) => number } => Math;
        export const wrong = (): { PI: string } => Math;
        export const inner = (ages: Ages): { ages: { get: (name: string) => string } } => ({ ages });
        export const maybe = (ages: Ages): { get?: (name: string) => number | undefined } => ages;
        export const alone = (ages: Ages): { first?: number } => ages;
        export const count: number = 0;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:84: error: this function returns `{ get: (name: number) => number | undefined }`; this gives it a Map [ts-assign-type]
        objects.ts:4:85: error: this function returns `{ get: (name: string) => string | undefined }`; this gives it a Map [ts-assign-type]
        objects.ts:6:77: error: this function returns `{ size: number; first: () => number }`; this gives it a Map [ts-assign-type]
        objects.ts:8:106: error: this function returns `{ catch: (failed: (why: unknown) => number) => string }`; this gives it a Promise<number> [ts-assign-type]
        objects.ts:10:95: error: this function returns `{ length: number; at: (index: number) => string }`; this gives it an Uint8Array [ts-assign-type]
        objects.ts:12:44: error: this function returns `{ PI: string }`; this gives it Math [ts-assign-type]
        objects.ts:13:86: error: `ages` is `{ get: (name: string) => string }`; this gives it a Map [ts-assign-type]
        objects.ts:15:58: error: this function returns `{ first?: number }`; this gives it a Map [ts-assign-type]
        2 files, 8 errors, 0 warnings
        ljos: 8 errors
        """

  Rule: A member of a library value has the type TypeScript's es2024 library gives it

    # TypeScript 7.0.2: TS2322 at 2 to 14, TS2345 at 8 too, and TS2339 at 15.
    Scenario: An array's methods give what they take of its items
      Given the file "objects.ts" without its indentation:
        """ts
        type Row = { id: number, tags: string[] };
        export const last = (rows: Row[]): string => rows.at(-1);
        export const where = (rows: Row[]): string => rows.findIndex(row => row.id === 2);
        export const from = (ids: number[]): string => ids.lastIndexOf(2);
        export const again = (ids: number[]): string => ids.includes(3, 1);
        export const sorted = (ids: readonly number[]): string => ids.toSorted((a, b) => b - a);
        export const turned = (ids: readonly number[]): string => ids.toReversed();
        export const other = (ids: readonly number[]): string => ids.with(0, "a");
        export const tags = (rows: Row[]): string => rows.flatMap(row => row.tags);
        export const flat = (nested: number[][]): string => nested.flat();
        export const deep = (nested: number[][][]): string => nested.flat(2);
        export const sum = (ids: number[]): string => ids.reduceRight((a, b) => a + b);
        export const pairs = (ids: string[]): string => [...ids.entries()];
        export const found = (ids: number[]): string => ids.findLast((id, at, all) => id > at + all.length);
        export const none = (ids: number[]): number => ids.first();
        export const good = (rows: Row[]): number => rows.findLastIndex((row, at) => row.id > at);
        export const count: number = 0;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:46: error: this function returns a string; this gives it `{ id: number; tags: string[] }` or undefined [ts-assign-type]
        objects.ts:3:47: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:4:48: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:5:49: error: this function returns a string; this gives it a boolean [ts-assign-type]
        objects.ts:6:59: error: this function returns a string; this gives it a number[] [ts-assign-type]
        objects.ts:7:59: error: this function returns a string; this gives it a number[] [ts-assign-type]
        objects.ts:8:58: error: this function returns a string; this gives it a number[] [ts-assign-type]
        objects.ts:8:70: error: `value` is a number; this gives it a string [ts-assign-type]
        objects.ts:9:46: error: this function returns a string; this gives it a string[] [ts-assign-type]
        objects.ts:10:53: error: this function returns a string; this gives it a number[] [ts-assign-type]
        objects.ts:11:55: error: this function returns a string; this gives it a number[] [ts-assign-type]
        objects.ts:12:47: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:13:49: error: this function returns a string; this gives it a [number, string][] [ts-assign-type]
        objects.ts:14:49: error: this function returns a string; this gives it a number or undefined [ts-assign-type]
        objects.ts:15:52: error: `first` has no type: a number[] has no member of that name [ts-no-any]
        2 files, 15 errors, 0 warnings
        ljos: 15 errors
        """

    # TypeScript 7.0.2: TS2345 at 9:58, 10:72 and 11:73.
    Scenario: A library function's optional parameter takes undefined, as leaving it out does
      Given the file "objects.ts" without its indentation:
        """ts
        export const first = (xs: number[]): number[] => xs.slice(undefined, 2);
        export const parts = (s: string, most?: number): string[] => s.split(",", most);
        export const tail = (s: string, at?: number): string => s.slice(at);
        export const joined = (xs: number[], by: string | undefined): string => xs.join(by);
        export const digits = (n: number, most?: number): string => n.toFixed(most);
        export const where = (s: string, at?: number): number => s.indexOf("a", at);
        export const sorted = (xs: number[], by?: (a: number, b: number) => number): number[] => xs.toSorted(by);
        export const json = (xs: number[], indent?: number): string => JSON.stringify(xs, undefined, indent);
        export const text = (xs: number[]): number[] => xs.slice("a", undefined);
        export const maybe = (xs: number[], at?: string): number[] => xs.slice(at);
        export const held = (xs: number[], at?: number): boolean => xs.includes(undefined, at);
        export const count: number = 0;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:9:58: error: `start` is a number; this gives it a string [ts-assign-type]
        objects.ts:10:72: error: `start` is a number; this gives it a string or undefined [ts-assign-type]
        objects.ts:11:73: error: `value` is a number; this gives it undefined [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript 7.0.2: TS2322 at 1 to 13, and TS2339 at 14.
    Scenario: A string's, a number's and a boolean's methods, and the functions beside them
      Given the file "objects.ts" without its indentation:
        """ts
        export const lower = (text: string): number => text.toLocaleLowerCase();
        export const where = (text: string): string => text.search(/a/);
        export const point = (text: string): string => text.codePointAt(0);
        export const shape = (text: string): string => text.isWellFormed();
        export const order = (a: string, b: string): string => a.localeCompare(b, "is", { numeric: true });
        export const small = (count: number): number => count.toExponential(2);
        export const plain = (count: number): string => count.valueOf();
        export const said = (on: boolean): number => on.toString();
        export const raw = (name: string): number => String.raw`a\n${name}`;
        export const made = (): number => String.fromCodePoint(65, 66);
        export const sign = (count: number): string => Math.sign(Math.fround(count));
        export const own = (row: { id: number }): string => Object.hasOwn(row, "id");
        export const frozen = (row: { id: number }): string => Object.isFrozen(row);
        export const none = (text: string): number => text.count;
        export const good = (text: string): string => text.normalize().toLocaleUpperCase().at(-1) ?? "";
        export const count: number = 0;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:48: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:2:48: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:3:48: error: this function returns a string; this gives it a number or undefined [ts-assign-type]
        objects.ts:4:48: error: this function returns a string; this gives it a boolean [ts-assign-type]
        objects.ts:5:56: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:6:49: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:7:49: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:8:46: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:9:46: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:10:35: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:11:48: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:12:53: error: this function returns a string; this gives it a boolean [ts-assign-type]
        objects.ts:13:56: error: this function returns a string; this gives it a boolean [ts-assign-type]
        objects.ts:14:52: error: `count` has no type: a string has no member of that name [ts-no-any]
        2 files, 14 errors, 0 warnings
        ljos: 14 errors
        """

    # TypeScript 7.0.2: TS2322 at 1 to 6 and 8 to 12, TS2375 at 7, TS2740 at 13, and TS2339 at 14.
    Scenario: A Map is gone over by its keys, its values or both, and bytes are an array of numbers
      Given the file "objects.ts" without its indentation:
        """ts
        export const each = (ages: Map<string, number>): void => ages.forEach((age, name) => { const back: string = age; });
        export const keys = (ages: Map<string, number>): number[] => [...ages.keys()];
        export const values = (ages: Map<string, number>): string[] => Array.from(ages.values());
        export const pairs = (ages: Map<string, number>): string => { for (const [name, age] of ages.entries()) { return age; } return ""; };
        export const whole = (ages: Map<string, number>): number => { for (const [name] of ages) { return name; } return 0; };
        export const doubled = (ages: Map<string, number>): string[] => Array.from(ages.values(), (age, at) => age * at);
        export const walked = (ages: Map<string, number>): IterableIterator<string> => ages.values();
        export const part = (bytes: Uint8Array): number => bytes.slice(1, 2);
        export const first = (bytes: Uint8Array): string => bytes.subarray(1).at(0);
        export const every = (bytes: Uint8Array): string => bytes.every(byte => byte > 1);
        export const total = (bytes: Uint8Array): string => bytes.reduce((a, b) => a + b, 0);
        export const more = (bytes: Uint8Array): void => bytes.set(["a"], 1);
        export const cut = (buffer: ArrayBuffer): Uint8Array => buffer.slice(1);
        export const none = (ages: Map<string, number>): number => ages.length;
        export const good = (ages: Map<string, number>): string[] => [...ages.keys()].toSorted();
        export const count: number = 0;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:94: error: `back` is a string; this gives it a number [ts-assign-type]
        objects.ts:2:62: error: this function returns a number[]; this gives it a string[] [ts-assign-type]
        objects.ts:3:64: error: this function returns a string[]; this gives it a number[] [ts-assign-type]
        objects.ts:4:107: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:5:92: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:6:65: error: this function returns a string[]; this gives it a number[] [ts-assign-type]
        objects.ts:7:80: error: this function returns an IterableIterator<string>; this gives it a MapIterator<number> [ts-assign-type]
        objects.ts:8:52: error: this function returns a number; this gives it an Uint8Array [ts-assign-type]
        objects.ts:9:53: error: this function returns a string; this gives it a number or undefined [ts-assign-type]
        objects.ts:10:53: error: this function returns a string; this gives it a boolean [ts-assign-type]
        objects.ts:11:53: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:12:61: error: `from[0]` is a number; this gives it a string [ts-assign-type]
        objects.ts:13:57: error: this function returns an Uint8Array; this gives it an ArrayBuffer [ts-assign-type]
        objects.ts:14:65: error: `length` has no type: a Map has no member of that name [ts-no-any]
        2 files, 14 errors, 0 warnings
        ljos: 14 errors
        """

    # TypeScript 7.0.2: TS2322 at 1 to 6 and 8 to 19, and TS2740 at 7.
    Scenario: A Uint8Array has the methods of an array of numbers, and those that make one give a Uint8Array
      Given the file "objects.ts" without its indentation:
        """ts
        export const made = (): string => Uint8Array.from([1, 2], byte => byte * 2);
        export const listed = (): string => Uint8Array.of(1, 2);
        export const size = (bytes: Uint8Array): string => Uint8Array.BYTES_PER_ELEMENT;
        export const starts = (bytes: Uint8Array): string => bytes.byteOffset;
        export const moved = (bytes: Uint8Array): number => bytes.copyWithin(0, 1, 2);
        export const filled = (bytes: Uint8Array): number => bytes.fill(0, 1);
        export const mapped = (bytes: Uint8Array): number[] => bytes.map(byte => byte + 1);
        export const words = (bytes: Uint8Array): Uint8Array => bytes.map(byte => `${byte}`);
        export const some = (bytes: Uint8Array): number => bytes.filter(byte => byte > 1);
        export const found = (bytes: Uint8Array): string => bytes.find(byte => byte > 1);
        export const place = (bytes: Uint8Array): string => bytes.findIndex(byte => byte > 1);
        export const keys = (bytes: Uint8Array): string[] => [...bytes.keys()];
        export const values = (bytes: Uint8Array): string[] => [...bytes.values()];
        export const pairs = (bytes: Uint8Array): number[] => [...bytes.entries()];
        export const sorted = (bytes: Uint8Array): number => bytes.sort((a, b) => b - a);
        export const back = (bytes: Uint8Array): number => bytes.toReversed();
        export const order = (bytes: Uint8Array): number => bytes.toSorted();
        export const other = (bytes: Uint8Array): number => bytes.with(0, 1);
        export const total = (bytes: Uint8Array): string => bytes.reduceRight((a, b) => a + b, 0);
        export const good = (bytes: Uint8Array): Uint8Array => bytes.map(byte => byte + 1).with(0, 1).toSorted((a, b) => a - b);
        export const count: number = 0;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:35: error: this function returns a string; this gives it an Uint8Array [ts-assign-type]
        objects.ts:2:37: error: this function returns a string; this gives it an Uint8Array [ts-assign-type]
        objects.ts:3:52: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:4:54: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:5:53: error: this function returns a number; this gives it an Uint8Array [ts-assign-type]
        objects.ts:6:54: error: this function returns a number; this gives it an Uint8Array [ts-assign-type]
        objects.ts:7:56: error: this function returns a number[]; this gives it an Uint8Array [ts-assign-type]
        objects.ts:8:75: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:9:52: error: this function returns a number; this gives it an Uint8Array [ts-assign-type]
        objects.ts:10:53: error: this function returns a string; this gives it a number or undefined [ts-assign-type]
        objects.ts:11:53: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:12:54: error: this function returns a string[]; this gives it a number[] [ts-assign-type]
        objects.ts:13:56: error: this function returns a string[]; this gives it a number[] [ts-assign-type]
        objects.ts:14:55: error: this function returns a number[]; this gives it a [number, number][] [ts-assign-type]
        objects.ts:15:54: error: this function returns a number; this gives it an Uint8Array [ts-assign-type]
        objects.ts:16:52: error: this function returns a number; this gives it an Uint8Array [ts-assign-type]
        objects.ts:17:53: error: this function returns a number; this gives it an Uint8Array [ts-assign-type]
        objects.ts:18:53: error: this function returns a number; this gives it an Uint8Array [ts-assign-type]
        objects.ts:19:53: error: this function returns a string; this gives it a number [ts-assign-type]
        2 files, 19 errors, 0 warnings
        ljos: 19 errors
        """

    # TypeScript 7.0.2: TS2322 at 1 to 4 and 6 to 8, TS2540 at 5 and 10, and TS2345 at 9.
    Scenario: An ArrayBuffer says how long it may grow, and is resized or moved to a new one
      Given the file "objects.ts" without its indentation:
        """ts
        export const view = (value: unknown): string => ArrayBuffer.isView(value);
        export const most = (buffer: ArrayBuffer): string => buffer.maxByteLength;
        export const gone = (buffer: ArrayBuffer): string => buffer.detached;
        export const grows = (buffer: ArrayBuffer): string => buffer.resizable;
        export const held = (bytes: Uint8Array, buffer: ArrayBuffer): void => { bytes.buffer = buffer; };
        export const resized = (buffer: ArrayBuffer): string => buffer.resize(8);
        export const passed = (buffer: ArrayBuffer): string => buffer.transfer();
        export const fixed = (buffer: ArrayBuffer): string => buffer.transferToFixedLength(8);
        export const wrong = (buffer: ArrayBuffer): void => buffer.resize("8");
        export const write = (buffer: ArrayBuffer): void => { buffer.maxByteLength = 8; };
        export const good = (buffer: ArrayBuffer): number => new Uint8Array(buffer.transfer(8)).byteOffset;
        export const count: number = 0;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:49: error: this function returns a string; this gives it a boolean [ts-assign-type]
        objects.ts:2:54: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:3:54: error: this function returns a string; this gives it a boolean [ts-assign-type]
        objects.ts:4:55: error: this function returns a string; this gives it a boolean [ts-assign-type]
        objects.ts:5:79: error: `buffer` is readonly: a script reads it and never writes it [ts-readonly]
        objects.ts:6:57: error: this function returns a string; this gives it undefined [ts-assign-type]
        objects.ts:7:56: error: this function returns a string; this gives it an ArrayBuffer [ts-assign-type]
        objects.ts:8:55: error: this function returns a string; this gives it an ArrayBuffer [ts-assign-type]
        objects.ts:9:67: error: `length` is a number; this gives it a string [ts-assign-type]
        objects.ts:10:62: error: `maxByteLength` is readonly: a script reads it and never writes it [ts-readonly]
        2 files, 10 errors, 0 warnings
        ljos: 10 errors
        """

  Rule: A library type over a call's type parameter is the type a call puts in its place

    # TypeScript: TS2322 at 4, 11 and 20, TS2741 at 5, 7 and 13, TS2540 at 16; 3, 6, 8, 10, 15, 19
    # and 21 are accepted.
    Scenario: Record of a type parameter is the record of the keys a call gives it, Partial and Readonly of it too
      Given the file "objects.ts" without its indentation:
        """ts
        declare function rec<K extends string>(k: K, v: number): Record<K, number>
        declare function each<K extends string>(ks: K[], v: string): Record<K, string>
        export const r1: Record<"a", number> = rec("a", 1)
        export const r2: Record<"a", string> = rec("a", 1)
        export const r3: Record<"a" | "b", string> = each(["a"], "x")
        export const r4: Record<"a" | "b", string> = each(["a", "b"], "x")
        export const r5: { a: number } = rec("b", 1)
        export const n: number = rec("a", 1).a
        declare function part<K extends string>(k: K, r: Partial<Record<K, number>>): void
        part("a", {})
        part("a", { a: "x" })
        declare function whole<K extends string>(k: K, r: Required<Partial<Record<K, number>>>): void
        whole("a", {})
        declare function frozen<K extends string>(k: K): Readonly<Record<K, number>>
        const kept: { readonly a: number } = frozen("a")
        frozen("a").a = 2
        declare function num<K extends number>(k: K): Record<K, number>
        const r0 = num(0)
        export const zero: keyof typeof r0 = 0
        export const text: keyof typeof r0 = "0"
        export const written: keyof Record<0, number> = 0
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:14: error: `r2.a` is a string; this gives it a number [ts-assign-type]
        objects.ts:5:14: error: `r3.b` is a string, and this leaves it out [ts-assign-type]
        objects.ts:7:14: error: `r5.a` is a number, and this leaves it out [ts-assign-type]
        objects.ts:11:13: error: `r.a` is a number or undefined; this gives it a string [ts-assign-type]
        objects.ts:13:12: error: `r.a` is a number, and this leaves it out [ts-assign-type]
        objects.ts:16:13: error: `a` is readonly: build a new object with the value it should have [ts-readonly]
        objects.ts:20:14: error: `text` is `0`; this gives it `"0"` [ts-assign-type]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    # TypeScript: TS2339 at 9 and 10, TS2345 at 11 and 13, TS2322 at 12 and 16, TS2554 at 14 and 15; it
    # accepts every other line.
    Scenario: groupBy gives its callback the items it goes over, and names the groups by what that gives
      Given the file "objects.ts" without its indentation:
        """ts
        const xs: number[] = [1, 2, 3]
        const names = new Map<string, number>()
        export const parity = Object.groupBy(xs, n => n % 2 === 0 ? "even" : "odd")
        export const even: number[] | undefined = parity.even
        export const placed = Object.groupBy(["a", "b"], (s, i) => s.length + i)
        export const pairs = Object.groupBy(names, ([key, n]) => n > 1 ? key : "few")
        export const byMap: Map<string, number[]> = Map.groupBy(xs, n => n > 1 ? "big" : "small")
        export const byText: Map<"a", number[]> = Map.groupBy(xs, n => "a")
        export const none = parity.other
        export const long = Object.groupBy(xs, n => n.length)
        export const what = Object.groupBy(5, n => "a")
        export const key = Object.groupBy(xs, n => ({ n }))
        export const written = Object.groupBy(xs, (n: string) => n)
        export const few = Object.groupBy(xs)
        export const more = Object.groupBy(xs, n => "a", 1)
        export const sure: number[] = parity.odd
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:9:28: error: `other` has no type: `{ even?: number[]; odd?: number[] }` has no member of that name [ts-no-any]
objects.ts:10:47: error: `length` has no type: a number has no member of that name [ts-no-any]
objects.ts:11:36: error: `Object.groupBy` takes what `for…of` goes over, as an array, a string or a `Map`; this gives it a number [ts-assign-type]
objects.ts:12:44: error: this function returns a string or a number or a symbol; this gives it `{ n: number }` [ts-assign-type]
objects.ts:13:43: error: `keySelector` is `(item: number, index: number) => string | number | symbol`; this gives it `(n: string) => string` [ts-assign-type]
objects.ts:14:27: error: this call needs 2 arguments, and is given 1 [ts-assign-type]
objects.ts:15:50: error: this call takes 2 arguments, and is given 3 [ts-assign-type]
objects.ts:16:14: error: `sure` is a number[]; this gives it a number[] or undefined [ts-assign-type]
2 files, 8 errors, 0 warnings
ljos: 8 errors
        """

    # TypeScript: TS2322 at 13 and 15, TS2339 at 14, TS2554 at 16, TS2345 at 17, TS2339 and TS7006 at 18
    # and 19; it accepts every other line.
    Scenario: An iterator's methods give their callbacks what it goes over
      Given the file "objects.ts" without its indentation:
        """ts
        const xs: number[] = [1, 2, 3]
        const names = new Map<string, number>()
        const isBig = (n: number): n is 5 => n > 4
        function* made() { for (const x of xs) yield x }
        export const doubled: number[] = xs.values().map(n => n * 2).toArray()
        export const texts: string[] = names.keys().filter(k => k.length > 1).map((k, i) => k + i).toArray()
        export const flat: number[] = names.entries().flatMap(([key, n]) => [key.length, n]).toArray()
        export const total: number = made().reduce((sum, n) => sum + n, 0)
        export const found: number | undefined = made().find(n => n > 1)
        export const five: 5[] = made().filter(isBig).toArray()
        export const some: boolean = made().take(2).drop(1).some(n => n > 1)
        export const each = (): void => made().forEach((n, i) => { const at: number = n + i })
        export const wrong: string[] = made().map(n => n).toArray()
        export const long = made().map(n => n.length)
        export const flatOf = made().flatMap(n => n)
        export const least = made().map()
        export const what = made().map(1)
        export const plain = (it: Iterator<number>) => it.map(n => n)
        export const over = (it: IterableIterator<number>) => it.map(n => n)
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:13:14: error: `wrong` is a string[]; this gives it a number[] [ts-assign-type]
objects.ts:14:39: error: `length` has no type: a number has no member of that name [ts-no-any]
objects.ts:15:43: error: this function returns `Iterable` or an Iterator<unknown>; this gives it a number [ts-assign-type]
objects.ts:16:29: error: this call needs 1 arguments, and is given 0 [ts-assign-type]
objects.ts:17:32: error: `callback` is a function; this gives it a number [ts-assign-type]
objects.ts:18:51: error: `map` has no type: an Iterator<number> has no member of that name [ts-no-any]
objects.ts:18:55: error: `n` has no type: write its type (`n: number`, say) [ts-no-any]
objects.ts:19:58: error: `map` has no type: an IterableIterator<number> has no member of that name [ts-no-any]
objects.ts:19:62: error: `n` has no type: write its type (`n: number`, say) [ts-no-any]
2 files, 9 errors, 0 warnings
ljos: 9 errors
        """

    # TypeScript: TS2322 at 18 to 21 and at 23; it accepts every other line.
    Scenario: What a callback returns keeps the literals of a type it is given, and widens one written alone
      Given the file "objects.ts" without its indentation:
        """ts
        type Kind = "a" | "b"
        interface Row { kind: Kind; n: number }
        const rows: Row[] = [{ kind: "a", n: 1 }]
        const kept = Map.groupBy(rows, r => { return r.kind })
        const named = Map.groupBy(rows, r => { return "x" })
        const sizes = Map.groupBy(rows, r => r.n > 1 ? "big" : "small")
        export const groups: Map<Kind, Row[]> = kept
        export const names: Map<string, Row[]> = named
        export const sized: Map<"big" | "small", Row[]> = sizes
        export const kinds: Kind[] = rows.values().map(r => r.kind).toArray()
        export const later: Kind[] = rows.values().map(r => { return r.kind }).toArray()
        export const pairs: { kind: Kind; s: string }[] = rows.values().map(r => ({ kind: r.kind, s: "x" })).toArray()
        export const flat: Kind[] = rows.values().flatMap(r => [r.kind]).toArray()
        export const either: ("x" | Kind)[] = rows.values().map(r => r.n > 1 ? "x" : r.kind).toArray()
        export const one: string[] = rows.values().map(r => "x").toArray()
        export const listed: string[] = rows.values().flatMap(r => ["x"]).toArray()
        export const soon: Promise<string>[] = rows.values().map(async r => "x").toArray()
        export const wrong: number[] = rows.values().map(r => r.kind).toArray()
        export const wide: "x"[] = rows.values().map(r => { return "x" }).toArray()
        export const less: Map<"a", Row[]> = kept
        export const text: Map<"x", Row[]> = named
        export const block: Kind[] = rows.values().flatMap(r => { return [r.kind] }).toArray()
        export const both: "a"[] = rows.values().flatMap(r => ["a"]).toArray()
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:18:14: error: `wrong` is a number[]; this gives it a ("a" | "b")[] [ts-assign-type]
        objects.ts:19:14: error: `wide` is a "x"[]; this gives it a string[] [ts-assign-type]
        objects.ts:20:14: error: `less` is `Map<"a", Row[]>`; this gives it `Map<"a" | "b", Row[]>` [ts-assign-type]
        objects.ts:21:14: error: `text` is `Map<"x", Row[]>`; this gives it `Map<string, Row[]>` [ts-assign-type]
        objects.ts:23:14: error: `both` is a "a"[]; this gives it a string[] [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 10, TS2769 at 11, 12, 14, 15 and 16, TS2339 at 13; it accepts every other
    # line. DECISION: what its library calls `any` is `unknown` to a callback that writes no type for it.
    Scenario: A callback of Array.from, replace and JSON.stringify is given what the library gives it
      Given the file "objects.ts" without its indentation:
        """ts
        export const places: number[] = Array.from({ length: 3 }, (_, i) => i)
        export const zeros: number[] = Array.from({ length: 3 }, () => 0)
        export const nothing: number[] = Array.from({ length: 3 }, (v: undefined, i) => i)
        export const letters: string[] = Array.from({ length: 2, 0: "a", 1: "b" }, v => v + "!")
        export const upper: string = "a-b".replace(/-./g, found => found.toUpperCase())
        export const pair: string = "a-b".replaceAll(/(.)-(.)/g, (all, a: string, b: string) => b + a)
        export const kept: string = JSON.stringify({ a: 1 }, (key, value: number) => key === "a" ? value + 1 : value, 2)
        export const only: string = JSON.stringify({ a: 1 }, ["a"], "  ")
        export const plain: string = JSON.stringify([1], undefined, 2)
        export const wrong: string[] = Array.from({ length: 3 }, (_, i) => i)
        export const size = Array.from({ size: 3 })
        export const text = Array.from({ length: "a" })
        export const long = Array.from([1, 2], n => n.length)
        export const written = Array.from([1, 2], (n: string) => n)
        export const gives = "a".replace("a", found => found.length)
        export const names = JSON.stringify([1], 5)
        export const sizes = (s: Set<string>): number[] => Array.from(s, v => v.length)
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:10:14: error: `wrong` is a string[]; this gives it a number[] [ts-assign-type]
objects.ts:11:32: error: `Array.from` takes what `for…of` goes over, as an array, a string or a `Map`; this gives it `{ size: number }` [ts-assign-type]
objects.ts:12:32: error: `Array.from` takes what `for…of` goes over, as an array, a string or a `Map`; this gives it `{ length: string }` [ts-assign-type]
objects.ts:13:47: error: `length` has no type: a number has no member of that name [ts-no-any]
objects.ts:14:43: error: `mapfn` is `(v: number, k: number) => unknown`; this gives it `(n: string) => string` [ts-assign-type]
objects.ts:15:48: error: this function returns a string; this gives it a number [ts-assign-type]
objects.ts:16:42: error: `replacer` is a (string | number)[] or a function or null; this gives it a number [ts-assign-type]
2 files, 7 errors, 0 warnings
ljos: 7 errors
        """

    # TypeScript: TS2339 at 9, TS2322 at 10; it accepts every other line, and four sources give `any`.
    Scenario: Object.assign gives the target and each source together
      Given the file "objects.ts" without its indentation:
        """ts
        export const both: { a: number; b: string } = Object.assign({ a: 1 }, { b: "x" })
        export const three = Object.assign({ a: 1 }, { b: "x" }, { c: true })
        export const read: [number, string, boolean] = [three.a, three.b, three.c]
        export const four: { d: number } = Object.assign({ a: 1 }, { b: 1 }, { c: 1 }, { d: 1 })
        export const tagged = Object.assign((n: number): number => n, { tag: "x" })
        export const called: number = tagged(tagged.tag.length)
        export const list: string = Object.assign([1, 2], { b: "x" }).b
        export const maybe = (o: { p?: string }): string | undefined => Object.assign({ a: 1 }, o).p
        export const none = Object.assign({ a: 1 }, { b: 2 }).c
        export const wrong: string = Object.assign({ a: 1 }, { b: 2 }).b
        export const any: string = Object.assign({ a: 1 }, { b: 1 }, { c: 1 }, { d: 1 }, { e: 1 }).other
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:9:55: error: `c` has no type: `{ a: number } & { b: number }` has no member of that name [ts-no-any]
objects.ts:10:14: error: `wrong` is a string; this gives it a number [ts-assign-type]
2 files, 2 errors, 0 warnings
ljos: 2 errors
        """
