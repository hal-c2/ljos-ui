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
