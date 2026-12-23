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

    # TypeScript: TS2430 at 3 twice (`x` against `A`, though `y` breaks it too, and `w` against
    # `B`), at 4 for `z`'s type and at 5 for `z` being optional. Ljós says one thing at 3, the
    # first of them.
    Scenario: An interface is told the first member it breaks, by its type before its being optional
      Given the file "objects.ts" without its indentation:
        """ts
        interface A { x: string; y: number; z: number }
        interface B { w: string }
        interface C extends A, B { y: string; x: number; w: number }
        interface D extends A { z?: string }
        interface E extends A { z?: number }
        export type All = C | D | E
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:11: error: `C` extends `A`, where `x` is a string; this makes it a number [ts-assign-type]
        objects.ts:4:11: error: `D` extends `A`, where `z` is a number; this makes it a string [ts-assign-type]
        objects.ts:5:11: error: `E` extends `A`, where `z` is required; this makes it optional [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2320 at 3, and nothing for `y` there; TS2411 at 4.
    Scenario: An interface whose two bases differ is held to nothing else, an index signature neither
      Given the file "objects.ts" without its indentation:
        """ts
        interface A { x: string; [key: string]: string }
        interface B { x: number }
        interface C extends A, B { y: number }
        interface D extends A { y: number }
        export type All = C | D
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:11: error: `C` extends `A` and `B`, which declare `x` differently: declare it in `C` [ts-assign-type]
        objects.ts:4:25: error: `y` is a number, and every string key of this object type is a string [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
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

    # TypeScript: TS2320 at 7; 6 is accepted, the order of an intersection's types being no difference.
    Scenario: Two bases declare a member alike whichever order its intersection is written in
      Given the file "objects.ts" without its indentation:
        """ts
        type A = { a: number }
        type B = { b: number }
        interface One { x: A & B }
        interface Two { x: B & A }
        interface Three { x: { a: number; b: number } }
        export interface Alike extends One, Two { c: number }
        export interface Apart extends One, Three { c: number }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:7:18: error: `Apart` extends `One` and `Three`, which declare `x` differently: declare it in `Apart` [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2320 at each: twice at 5, 6 and 8, once at 7, though `B` is written twice there,
    # four times at 10 (each two bases for `v` and for `w`) and three times at 14. Ljós says one
    # thing at a place, so it names each two bases that differ, with what they declare
    # differently, in one finding.
    Scenario: An interface is told each two of its bases that differ
      Given the file "objects.ts" without its indentation:
        """ts
        interface A { x: string; y: string }
        interface B { x: number }
        interface C { y: number }
        interface D { x: boolean }
        interface Members extends A, B, C {}
        interface Member extends A, B, D {}
        interface Again extends A, B, B {}
        interface Later extends B, C, A {}
        interface G<T> { v: T; w: T }
        interface Generic extends G<string>, G<number>, G<boolean> {}
        interface S { [Symbol.dispose]: string; "y z": string }
        interface S1 { [Symbol.dispose]: number }
        interface S2 { "y z": number }
        interface Keys extends S, S1, S2, B, D {}
        export type All = Members | Member | Again | Later | Generic | Keys
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:11: error: `Members` extends `A` and `B`, which declare `x` differently, and `A` and `C`, which declare `y` differently: declare them in `Members` [ts-assign-type]
        objects.ts:6:11: error: `Member` extends `A` and `B`, which declare `x` differently, and `A` and `D`, which declare `x` differently: declare it in `Member` [ts-assign-type]
        objects.ts:7:11: error: `Again` extends `A` and `B`, which declare `x` differently: declare it in `Again` [ts-assign-type]
        objects.ts:8:11: error: `Later` extends `B` and `A`, which declare `x` differently, and `C` and `A`, which declare `y` differently: declare them in `Later` [ts-assign-type]
        objects.ts:10:11: error: `Generic` extends `G<string>` and `G<number>`, which declare `v` and `w` differently, and `G<string>` and `G<boolean>`, which declare `v` and `w` differently: declare them in `Generic` [ts-assign-type]
        objects.ts:14:11: error: `Keys` extends `S` and `S1`, which declare `[Symbol.dispose]` differently, and `S` and `S2`, which declare `y z` differently, and `B` and `D`, which declare `x` differently: declare them in `Keys` [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript: TS2430 at 3 and 4 twice each (`A`'s number index and `B`'s `x`), at 6 once, for
    # `x`, and at 10, for `T3`'s `b`, beside a TS2411 there for `a`. A base is held to by its
    # members, then by its index signatures, before the next base is. Ljós says one thing at a
    # place, the first of them in the order the bases are written.
    Scenario: An interface is told the first base it breaks, by a member before an index signature
      Given the file "objects.ts" without its indentation:
        """ts
        interface A { [key: number]: string }
        interface B { x: string }
        interface C extends A, B { [key: number]: boolean; x: number }
        interface D extends B, A { [key: number]: boolean; x: number }
        interface AB { [key: number]: string; x: string }
        interface E extends AB { [key: number]: boolean; x: number }
        interface T1 { a: string }
        interface T2 { [key: string]: number }
        interface T3 { a: string; b: string }
        interface F extends T1, T2, T3 { b: number }
        export type All = C | D | E | F
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:11: error: a number key of `C` is a boolean, and every number key of `A`, which it extends, is a string [ts-assign-type]
        objects.ts:4:11: error: `D` extends `B`, where `x` is a string; this makes it a number [ts-assign-type]
        objects.ts:6:11: error: `E` extends `AB`, where `x` is a string; this makes it a number [ts-assign-type]
        objects.ts:10:11: error: `F` extends `T3`, where `b` is a string; this makes it a number [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2411 at 3 twice, for `a` and for `b`, and at each member of 4. The two at 3
    # are both inherited, so the interface's name is the one place for them: Ljós says the first
    # there, and the next once that is mended.
    Scenario: An interface is told the first member of one base that does not fit another's index signature
      Given the file "objects.ts" without its indentation:
        """ts
        interface A { a: string; b: string }
        interface B { [key: string]: number }
        interface Inherited extends A, B {}
        interface Declared extends B { a: string; b: string }
        export type All = Inherited | Declared
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:11: error: `a` is a string, and every string key of this object type is a number [ts-assign-type]
        objects.ts:4:32: error: `a` is a string, and every string key of this object type is a number [ts-assign-type]
        objects.ts:4:43: error: `b` is a string, and every string key of this object type is a number [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2411 at 4, TS2320 at 5, TS2430 at 6; 7 is accepted, as its key is a name
    # spelled as the symbol is written. A member keyed by a well-known symbol is held to a base's
    # as one keyed by a name is.
    Scenario: A symbol's member of an interface is held to each interface it extends
      Given the file "objects.ts" without its indentation:
        """ts
        interface S { [key: symbol]: number }
        interface N { [Symbol.dispose](): void }
        interface M { [Symbol.dispose]: number }
        interface F extends S, N {}
        interface G extends N, M {}
        interface H extends N { [Symbol.dispose]: string }
        interface I extends N { "[Symbol.dispose]": string }
        export type All = F | G | H | I
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:11: error: `[Symbol.dispose]` is a function, and every symbol key of this object type is a number [ts-assign-type]
        objects.ts:5:11: error: `G` extends `N` and `M`, which declare `[Symbol.dispose]` differently: declare it in `G` [ts-assign-type]
        objects.ts:6:11: error: `H` extends `N`, where `[Symbol.dispose]` is a function; this makes it a string [ts-assign-type]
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
        objects.ts:3:31: error: `g.a` is a string; this gives it a number [ts-assign-type]
        objects.ts:4:31: error: `m.x` is a string; this gives it a number [ts-assign-type]
        objects.ts:7:23: error: `h.a` is a string; this gives it a number [ts-assign-type]
        objects.ts:8:23: error: `n.x` is a string; this gives it a number [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2430 at 4 and 9, TS2413 at 5 and 7, TS2411 at 8 and 10, TS2322 at 12; 6 and 11
    # are accepted. An index signature of each kind of key is read with the type arguments, and an
    # interface is held to it so.
    Scenario: A generic interface's index signatures hold what extends it by its type arguments
      Given the file "objects.ts" without its indentation:
        """ts
        interface G<T> { [key: string]: T }
        interface P<T> { [key: `k${string}`]: T }
        interface Y<T> { [key: symbol]: T }
        interface A extends G<string>, G<number> {}
        interface B extends G<string>, P<number> {}
        interface C<T> extends G<T> { [key: `k${string}`]: T }
        interface D<T> extends G<T> { [key: `k${string}`]: string }
        interface E extends Y<string> { [Symbol.dispose]: number }
        interface F<T> extends Y<T> { [key: symbol]: string }
        interface I<T> extends G<string> { a: T }
        interface K<T extends string> extends G<string> { a: T }
        export const c: C<string> = { a: "a", kb: 1 }
        export type All = A | B | D<number> | E | F<number> | I<number> | K<"a">
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:11: error: a string key of `A` is a string, and every string key of `G<number>`, which it extends, is a number [ts-assign-type]
        objects.ts:5:11: error: a `k${string}` key of this object type is a number, and every string key is a string: a `k${string}` key is a string key too [ts-assign-type]
        objects.ts:7:31: error: a `k${string}` key of this object type is a string, and every string key is a `T`: a `k${string}` key is a string key too [ts-assign-type]
        objects.ts:8:33: error: `[Symbol.dispose]` is a number, and every symbol key of this object type is a string [ts-assign-type]
        objects.ts:9:11: error: a symbol key of `F` is a string, and every symbol key of `Y<T>`, which it extends, is a `T` [ts-assign-type]
        objects.ts:10:36: error: `a` is a `T`, and every string key of this object type is a string [ts-assign-type]
        objects.ts:12:39: error: `c.kb` is a string; this gives it a number [ts-assign-type]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    # TypeScript: TS2322 at 3, 4, 5 and 6, each naming the union in the order it is here: one
    # interface given different type arguments goes by them, in the order their own union would.
    Scenario: A union of one generic interface's types is written in the order of their type arguments
      Given the file "objects.ts" without its indentation:
        """ts
        interface Box<T> { item: T }
        interface Zed { z: 1 }
        export const two = (given: Box<number> | Box<string>): number => given
        export const flipped = (given: Box<string> | Box<number>): number => given
        export const many = (given: Zed | Box<boolean> | Box<string> | Box<number>): number => given
        export const nested = (given: Box<Zed> | Box<Box<string>> | Box<number>): number => given
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:66: error: this function returns a number; this gives it `Box<string>` or `Box<number>` [ts-assign-type]
        objects.ts:4:70: error: this function returns a number; this gives it `Box<string>` or `Box<number>` [ts-assign-type]
        objects.ts:5:88: error: this function returns a number; this gives it `Box<string>` or `Box<number>` or `Box<boolean>` or `Zed` [ts-assign-type]
        objects.ts:6:85: error: this function returns a number; this gives it `Box<number>` or `Box<Box<string>>` or `Box<Zed>` [ts-assign-type]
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
        objects.ts:3:47: error: `b.label` is a string; this gives it a number [ts-assign-type]
        objects.ts:6:46: error: `e.second` is a string; this gives it a number [ts-assign-type]
        objects.ts:7:46: error: `f.item.item` is a string; this gives it a number [ts-assign-type]
        objects.ts:9:14: error: `g` is a string; this gives it a number [ts-assign-type]
        objects.ts:11:14: error: `i.item` is a number; this gives it a string [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2314 at 4, 5 and 8, TS2707 at 6 and 7, TS2322 at 10 (naming the type
    # `Labelled<number, string>`, its default written out); 9 is accepted. A type argument left
    # out with no default lets anything by, so nothing else is said where one is.
    Scenario: A generic is given as many type arguments as it declares, from those without a default to all
      Given the file "objects.ts" without its indentation:
        """ts
        interface Box<T> { item: T }
        interface Labelled<T, L = string> { item: T; label: L }
        type Pair<A, B> = { first: A; second: B }
        export const a: Box = { item: 1 }
        export const b: Box<string, number> = { item: "a" }
        export const c: Labelled = { item: 1, label: 2 }
        export const d: Labelled<number, string, boolean> = { item: 1, label: "a" }
        export const e: Pair<string> = { first: "a", second: 1 }
        export const f: Labelled<number> = { item: 1, label: "a" }
        export const g: number = f
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:17: error: `Box` takes 1 type argument, and is given 0 [ts-assign-type]
        objects.ts:5:17: error: `Box` takes 1 type argument, and is given 2 [ts-assign-type]
        objects.ts:6:17: error: `Labelled` takes 1 or 2 type arguments, and is given 0 [ts-assign-type]
        objects.ts:7:17: error: `Labelled` takes 1 or 2 type arguments, and is given 3 [ts-assign-type]
        objects.ts:8:17: error: `Pair` takes 2 type arguments, and is given 1 [ts-assign-type]
        objects.ts:10:14: error: `g` is a number; this gives it `Labelled<number, string>` [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript: TS2322 at 3 and 4, TS2314 at 5.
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
        export const c: Boxes.Box = { item: 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:33: error: `a.item` is a string; this gives it a number [ts-assign-type]
        objects.ts:4:39: error: `b.item` is a number; this gives it a string [ts-assign-type]
        objects.ts:5:17: error: `Boxes.Box` takes 1 type argument, and is given 0 [ts-assign-type]
        3 files, 3 errors, 0 warnings
        ljos: 3 errors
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
        objects.ts:7:33: error: `b.item` is a string; this gives it a number [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """
