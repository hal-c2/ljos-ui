# Sources:
#   docs/DIALECT.md (§4.4: TypeScript modules)
#   https://www.typescriptlang.org/docs/handbook/2/objects.html#extending-types
#   https://www.typescriptlang.org/docs/handbook/2/objects.html#generic-object-types
# Qt imports only JavaScript: a `.ts` module is Ljós's own, so there is nothing to compare it with.
# Each verdict was checked against TypeScript 7.0.2 with Ljós's options (`--strict
# --noUncheckedIndexedAccess --exactOptionalPropertyTypes`); the comment above a scenario gives
# TypeScript's codes by line.

@ljos-only @headless
Feature: Interfaces in a TypeScript module, as TypeScript checks them
  An interface that extends another is one: each member it declares again
  is held to the base's, and two bases may give it a member only where they
  declare it alike. A generic interface, or a generic type alias, is read
  with the type arguments it is given, through what extends it too, and
  its own type parameter is the type its name says inside it, whatever
  outside is called the same.

  Background:
    Given the file "Use.ljos":
      """ljos
      import Ljos.Ui
      import "objects.ts" as Objects
      Item {
        property int count: Objects.count
      }
      """

  Rule: An interface is held to each interface it extends

    # TypeScript: TS2430 at 2, 3 and 5; 4 is accepted.
    Scenario: A member an interface declares again goes where the base's goes
      Given the file "objects.ts" without its indentation:
        """ts
        interface A { x: string; y?: number; z: number; f(a: string): void }
        interface Wrong extends A { x: number }
        interface Optional extends A { z?: number }
        interface Narrow extends A { x: "a"; y: number; readonly z: 1 }
        interface Method extends A { f(a: number): void }
        export type All = Wrong | Optional | Narrow | Method
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:11: error: `Wrong` extends `A`, where `x` is a string; this makes it a number [ts-assign-type]
        objects.ts:3:11: error: `Optional` extends `A`, where `z` is required; this makes it optional [ts-assign-type]
        objects.ts:5:11: error: `Method` extends `A`, where `f` is `(a: string) => void`; this makes it `(a: number) => void` [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2320 at 3 (twice, once for `x` and once for `y`), 5 and 7; 4 and 10 are
    # accepted. Ljós says the two at 3 as one, naming both members.
    Scenario: Two bases give an interface a member only where they declare it alike
      Given the file "objects.ts" without its indentation:
        """ts
        interface A { x: string; y: string }
        interface B { x: number; y: number }
        interface Both extends A, B {}
        interface Mended extends A, B { x: never; y: never }
        interface Half extends A, B { x: number }
        interface Fixed { readonly x: string; y: string }
        interface Read extends A, Fixed {}
        interface Left extends A {}
        interface Right extends A {}
        interface Diamond extends Left, Right {}
        export type All = Both | Mended | Half | Read | Diamond
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:11: error: `Both` extends `A` and `B`, which declare `x` and `y` differently: declare them in `Both` [ts-assign-type]
        objects.ts:5:11: error: `Half` extends `A` and `B`, which declare `y` differently: declare it in `Half` [ts-assign-type]
        objects.ts:7:11: error: `Read` extends `A` and `Fixed`, which declare `x` differently: declare it in `Read` [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

  Rule: A generic interface is read with the type arguments it is given

    # TypeScript: TS2322 at 3, 4, 7 and 8.
    Scenario: A generic interface's members and index signatures read its type arguments, through what extends it too
      Given the file "objects.ts" without its indentation:
        """ts
        interface G<T> { [key: string]: T }
        interface M<T> { x: T }
        export const g: G<string> = { a: 1 }
        export const m: M<string> = { x: 1 }
        interface H extends G<string> {}
        interface N extends M<string> {}
        export const h: H = { a: 1 }
        export const n: N = { x: 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `g` is `G<string>`; this gives it `{ a: 1 }` [ts-assign-type]
        objects.ts:4:14: error: `m.x` is a string; this gives it a number [ts-assign-type]
        objects.ts:7:14: error: `h` is `H`; this gives it `{ a: 1 }` [ts-assign-type]
        objects.ts:8:14: error: `n.x` is a string; this gives it a number [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2322 at 3, 6, 7, 9 and 11; 4 and 10 are accepted.
    Scenario: A type argument left out is its default, and an interface given its arguments is named with them
      Given the file "objects.ts" without its indentation:
        """ts
        interface Box<T> { item: T; [key: number]: T }
        interface Labelled<T, L = string> extends Box<T> { label: L }
        export const b: Labelled<number> = { item: 1, label: 2 }
        export const c: Labelled<number, boolean> = { item: 1, label: true }
        interface Pair<A, B = A> { first: A; second: B }
        export const e: Pair<string> = { first: "a", second: 1 }
        export const f: Box<Box<string>> = { item: { item: 2 } }
        function id<T>(x: Box<T>): T { return x.item }
        export const g: string = id({ item: 1 })
        const h: Box<string> = { item: "a" }
        export const i: Box<number> = h
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `b.label` is a string; this gives it a number [ts-assign-type]
        objects.ts:6:14: error: `e.second` is a string; this gives it a number [ts-assign-type]
        objects.ts:7:14: error: `f.item` is `Box<string>`; this gives it `{ item: 2 }` [ts-assign-type]
        objects.ts:9:14: error: `g` is a string; this gives it a number [ts-assign-type]
        objects.ts:11:14: error: `i.item` is a number; this gives it a string [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 3 and 4.
    Scenario: A generic interface another module exports is read with the type arguments it is given here
      Given the file "boxes.ts" without its indentation:
        """ts
        export interface Box<T> { item: T }
        """
      And the file "objects.ts" without its indentation:
        """ts
        import type { Box } from "./boxes.ts"
        import * as Boxes from "./boxes.ts"
        export const a: Box<string> = { item: 1 }
        export const b: Boxes.Box<number> = { item: "a" }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `a.item` is a string; this gives it a number [ts-assign-type]
        objects.ts:4:14: error: `b.item` is a number; this gives it a string [ts-assign-type]
        3 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

  Rule: A generic's type parameter is the type its name says inside it

    # TypeScript: TS2413 at 5, TS2322 at 7; 3 and 8 are accepted.
    Scenario: A type parameter hides a type of the same name declared outside
      Given the file "objects.ts" without its indentation:
        """ts
        interface T { x: number }
        interface G<T> { y: T }
        export const g: G<string> = { y: "a" }
        type U = { x: number }
        type Keyed<U> = { [key: string]: U; [key: number]: string }
        type Box<U> = { item: U }
        export const b: Box<string> = { item: 1 }
        export type All = Keyed<T>
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:37: error: a number key of this object type is a string, and every string key is a `U`: a number key is a string key too [ts-assign-type]
        objects.ts:7:14: error: `b.item` is a string; this gives it a number [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """
