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
        objects.ts:4:44: error: `wrong[0]` is a number; this gives it a string [ts-assign-type]
        objects.ts:5:14: error: `many` is a [number, (string | undefined)?]; this gives it a [number, string, number] [ts-assign-type]
        objects.ts:6:14: error: `arrow` is a string; this gives it a number [ts-assign-type]
        objects.ts:8:14: error: `spread` is a string[]; this gives it a (number | string)[] [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 2 and 5; 1, 4 and 6 are accepted (an optional parameter takes undefined).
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
        objects.ts:6:31: error: `p[1]` may be undefined, as `1` is optional: compare it with `undefined` first [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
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
        objects.ts:3:60: error: `args[0]` is an object or a Headers or a readonly (readonly string[])[] or undefined; this gives it a number [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

  Rule: Awaited, NoInfer, ThisType and the this-parameter types say what TypeScript's library says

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
        objects.ts:4:14: error: `either` is a number or a string; this gives it a boolean [ts-assign-type]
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
