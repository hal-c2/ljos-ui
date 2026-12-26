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
  declare it alike. The declarations of one name are one interface, and what
  they repeat has to go together. A generic interface, or a generic type alias, is read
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

    # TypeScript: TS2744 at 1, 5, 7, 9, 10 and each name of 11, TS2706 at 16, TS2322 elsewhere. The
    # name that is not declared yet lets anything by, and the rest of the default holds: `d.a` is an
    # array still, and the `B` of 12 is the function type's own. An `extends` may name a later one (14).
    Scenario: A type parameter's default reads only the type parameters before it
      Given the file "objects.ts" without its indentation:
        """ts
        interface Pair<A = B, B = number> { a: A; b: B }
        export const a: Pair = { a: "x", b: 1 }
        export const b: Pair = { a: "x", b: "y" }
        export const c: Pair<string> = { a: 1, b: 1 }
        type List<A = B[], B = number> = { a: A; b: B }
        export const d: List = { a: 0, b: "y" }
        type Self<A = { of: A }> = { a: A }
        export const e: Self = { a: { of: 1 } }
        export function f<A = B, B = number>(a: A, b: B): A | B { return a ?? b }
        export const g = <A = { x: B }, B = string>(a: A, b: B): A => a
        type Three<A = B | C, B = C, C = number> = { a: A; b: B; c: C }
        type Made<A = <B>(b: B) => B, B = string> = { a: A; b: B }
        export const h: Made = { a: (b) => b, b: 1 }
        type Bound<A extends B, B = string> = { a: A; b: B }
        export const i: Bound<"a"> = { a: "b", b: "c" }
        type Two<A = string, B> = { a: A; b: B }
        export const j: Two<string, number> = { a: 1, b: 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:20: error: `B` is not declared yet where this default is read: a type parameter's default reads only those before it [ts-assign-type]
        objects.ts:3:34: error: `b.b` is a number; this gives it a string [ts-assign-type]
        objects.ts:4:34: error: `c.a` is a string; this gives it a number [ts-assign-type]
        objects.ts:5:15: error: `B` is not declared yet where this default is read: a type parameter's default reads only those before it [ts-assign-type]
        objects.ts:6:26: error: `d.a` is an error[]; this gives it a number [ts-assign-type]
        objects.ts:6:32: error: `d.b` is a number; this gives it a string [ts-assign-type]
        objects.ts:7:21: error: `A` is not declared yet where this default is read: a type parameter's default reads only those before it [ts-assign-type]
        objects.ts:9:23: error: `B` is not declared yet where this default is read: a type parameter's default reads only those before it [ts-assign-type]
        objects.ts:10:28: error: `B` is not declared yet where this default is read: a type parameter's default reads only those before it [ts-assign-type]
        objects.ts:11:16: error: `B` is not declared yet where this default is read: a type parameter's default reads only those before it [ts-assign-type]
        objects.ts:11:20: error: `C` is not declared yet where this default is read: a type parameter's default reads only those before it [ts-assign-type]
        objects.ts:11:27: error: `C` is not declared yet where this default is read: a type parameter's default reads only those before it [ts-assign-type]
        objects.ts:13:39: error: `h.b` is a string; this gives it a number [ts-assign-type]
        objects.ts:15:32: error: `i.a` is `"a"`; this gives it `"b"` [ts-assign-type]
        objects.ts:16:22: error: `B` has no default, and `A` before it has one: give `B` a default, or declare it first [ts-assign-type]
        objects.ts:17:41: error: `j.a` is a string; this gives it a number [ts-assign-type]
        2 files, 16 errors, 0 warnings
        ljos: 16 errors
        """

    # TypeScript: TS2314 at 4 and 5, TS2707 at 8 and 9, TS2315 at 11, 13 and 14, TS2322 at 3 and 16.
    Scenario: A type that reads none of its type parameters takes as many arguments still, and one with none takes none
      Given the file "objects.ts" without its indentation:
        """ts
        type Id<T> = number
        export const a: Id<string> = 1
        export const b: Id<string> = "a"
        export const c: Id = 1
        export const d: Id<string, number> = 1
        type Kept<T, U = string> = { kept: number }
        export const e: Kept<boolean> = { kept: 1 }
        export const f: Kept = { kept: 1 }
        export const g: Kept<1, 2, 3> = { kept: 1 }
        type Plain = { size: number }
        export const h: Plain<string> = { size: "a" }
        interface Own { size: number }
        export const i: Own<string, number> = { size: 1 }
        export function j<T>(x: T<string>): T { return x }
        type Rows<T> = Id<T>[]
        export const k: Rows<string> = ["a"]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `b` is a number; this gives it a string [ts-assign-type]
        objects.ts:4:17: error: `Id` takes 1 type argument, and is given 0 [ts-assign-type]
        objects.ts:5:17: error: `Id` takes 1 type argument, and is given 2 [ts-assign-type]
        objects.ts:8:17: error: `Kept` takes 1 or 2 type arguments, and is given 0 [ts-assign-type]
        objects.ts:9:17: error: `Kept` takes 1 or 2 type arguments, and is given 3 [ts-assign-type]
        objects.ts:11:17: error: `Plain` takes no type arguments, and is given 1 [ts-assign-type]
        objects.ts:13:17: error: `Own` takes no type arguments, and is given 2 [ts-assign-type]
        objects.ts:14:25: error: `T` takes no type arguments, and is given 1 [ts-assign-type]
        objects.ts:16:33: error: `k[0]` is a number; this gives it a string [ts-assign-type]
        2 files, 9 errors, 0 warnings
        ljos: 9 errors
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

  Rule: A type reads the types it names wherever they are declared

    # TypeScript 7.0.2: TS2322 at 4:29, 6:29, 9:14, 12:24, 14:14, 15:26, 18:23, 20:104, 20:114, 24:44. The other lines are accepted.
    Scenario: A type, a function and a block's type name what is declared after them
      Given the file "objects.ts" without its indentation:
        """ts
        interface A1 { b: B1; list: B1[] }
        interface B1 { x: string; f: (n: number) => number }
        export const a: A1 = { b: { x: "a", f: n => n }, list: [] };
        export const b: A1 = { b: { x: 1, f: n => n }, list: [] };
        type A2 = { b: B2 | undefined }; type B2 = { x: string };
        export const c: A2 = { b: { x: 1 } };
        type U3 = K3 | "z";
        type K3 = "x" | "y";
        export const d: U3 = "q";
        type W4 = Wrap4<string>;
        type Wrap4<T> = { v: T };
        export const e: W4 = { v: 1 };
        export function early(v: Late): Late { return v; }
        export const g: number = early({ x: "a" }).x;
        export const h = early({ x: 1 });
        type R = ReturnType<typeof give>;
        export function give(): Late { return { x: "a" }; }
        export const i: R = { x: 1 };
        interface Late { x: string }
        export function block(): number { type In = { v: Out }; type Out = { w: string }; const o: In = { v: { w: 1 } }; return o.v.w; }
        interface Mid extends Base { own: string }
        interface Base { back?: Mid; other: Far }
        interface Far { z: string }
        export const m: Mid = { own: "a", other: { z: 1 } };
        export const count: number = 1;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:29: error: `b.b.x` is a string; this gives it a number [ts-assign-type]
        objects.ts:6:29: error: `c.b.x` is a string; this gives it a number [ts-assign-type]
        objects.ts:9:14: error: `d` is `"x" | "y" | "z"`; this gives it `"q"` [ts-assign-type]
        objects.ts:12:24: error: `e.v` is a string; this gives it a number [ts-assign-type]
        objects.ts:14:14: error: `g` is a number; this gives it a string [ts-assign-type]
        objects.ts:15:26: error: `v.x` is a string; this gives it a number [ts-assign-type]
        objects.ts:18:23: error: `i.x` is a string; this gives it a number [ts-assign-type]
        objects.ts:20:104: error: `o.v.w` is a string; this gives it a number [ts-assign-type]
        objects.ts:20:114: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:24:44: error: `m.other.z` is a string; this gives it a number [ts-assign-type]
        2 files, 10 errors, 0 warnings
        ljos: 10 errors
        """

  Rule: A type may refer to itself, on its own or through others

    # TypeScript 7.0.2: TS2322 at 8, 10, 11 and 13 to 18, and TS2353 at 9.
    Scenario: What is inside a type that refers to itself is held to it however deep it is
      Given the file "objects.ts" without its indentation:
        """ts
        interface Item { title: string; items: Item[] }
        type Tree<T> = { value: T; kids: Tree<T>[] }
        interface Even { odd?: Odd; count: number }
        interface Odd { even?: Even; name: string }
        type Json = string | number | boolean | Json[] | { [key: string]: Json }
        interface Nest<T> { head: T; tail?: Nest<T[]> }
        export const item: Item = { title: "a", items: [{ title: "b", items: [] }] };
        export const deep: Item = { title: "a", items: [{ title: "b", items: [{ title: 3, items: [] }] }] };
        export const more: Item = { title: "a", items: [{ title: "b", items: [], extra: 1 }] };
        export const tree: Tree<number> = { value: 1, kids: [{ value: "a", kids: [] }] };
        export const even: Even = { count: 1, odd: { name: "", even: { count: 1, odd: { name: 1 } } } };
        export const json: Json = { a: [1, "b", { c: true }], d: { e: [[]] } };
        export const call: Json = { a: () => 1 };
        export const nest: Nest<number> = { head: 1, tail: { head: [1], tail: { head: [1] } } };
        export const kids = (item: Item): number => item.items.map(kid => kid.items.map(kid => kid.title));
        export const name = (tree: Tree<string>): number[] => tree.kids.map(kid => kid.kids.map(kid => kid.value).join());
        export const odd = (even: Even): number => even.odd?.even?.odd?.name ?? 0;
        export const tail = (nest: Nest<number>): number => nest.tail?.tail?.head ?? 0;
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:8:73: error: `deep.items[0].items[0].title` is a string; this gives it a number [ts-assign-type]
        objects.ts:9:74: error: `more.items[0]` is `Item`, which has no `extra` [ts-assign-type]
        objects.ts:10:56: error: `tree.kids[0].value` is a number; this gives it a string [ts-assign-type]
        objects.ts:11:81: error: `even.odd.even.odd.name` is a string; this gives it a number [ts-assign-type]
        objects.ts:13:32: error: `call.a` is a string or a number or a boolean or a (Json)[] or `{ [key: string]: Json }`; this gives it a function [ts-assign-type]
        objects.ts:14:80: error: `nest.tail.tail.head[0]` is a number[]; this gives it a number [ts-assign-type]
        objects.ts:15:45: error: this function returns a number; this gives it a string[][] [ts-assign-type]
        objects.ts:16:55: error: this function returns a number[]; this gives it a string[] [ts-assign-type]
        objects.ts:17:44: error: this function returns a number; this gives it a string or a number [ts-assign-type]
        objects.ts:18:53: error: this function returns a number; this gives it a number or a number[][] [ts-assign-type]
        2 files, 10 errors, 0 warnings
        ljos: 10 errors
        """

    # TypeScript 7.0.2: TS2322 at 10, 11, 12, 13, 15, 17 and 18.
    Scenario: Types that refer to themselves are compared by what is in them
      Given the file "objects.ts" without its indentation:
        """ts
        interface Item { title: string; items: Item[] }
        interface Row { title: string; items: Row[]; at?: number }
        interface Cell { title: number; items: Cell[] }
        type Tree<T> = { value: T; kids: Tree<T>[] }
        interface Left { right: Right; size: number }
        interface Right { left: Left }
        interface Low { right: High; size: string }
        interface High { left: Low }
        export const row = (row: Row): Item => row;
        export const cell = (cell: Cell): Item => cell;
        export const text = (tree: Tree<string>): Tree<number> => tree;
        export const low = (low: Low): Left => low;
        export const high = (high: High): Right => high;
        export const both = (both: Item & { items: Row[] }): Item => both;
        export const list = (items: Cell[]): readonly Item[] => items;
        export const first = <T>(tree: Tree<T>): T => tree.value;
        export const given: string = first({ value: 1, kids: [{ value: 2, kids: [] }] });
        export const taken = (tree: Tree<string>): number => first(tree);
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:10:43: error: this function returns `Item`; this gives it `Cell`, whose `title` is a number, not a string [ts-assign-type]
        objects.ts:11:59: error: this function returns `Tree<number>`; this gives it `Tree<string>`, whose `value` is a string, not a number [ts-assign-type]
        objects.ts:12:40: error: this function returns `Left`; this gives it `Low`, whose `right` is `High`, not `Right` [ts-assign-type]
        objects.ts:13:44: error: this function returns `Right`; this gives it `High`, whose `left` is `Low`, not `Left` [ts-assign-type]
        objects.ts:15:57: error: this function returns a readonly Item[]; this gives it a Cell[] [ts-assign-type]
        objects.ts:17:14: error: `given` is a string; this gives it a number [ts-assign-type]
        objects.ts:18:54: error: this function returns a number; this gives it a string [ts-assign-type]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    # TypeScript 7.0.2: TS2322 at 14.
    Scenario: An empty list in a literal takes the type the call makes of its place
      Given the file "objects.ts" without its indentation:
        """ts
        type Tree<T> = { value: T; kids: Tree<T>[] }
        type List<T> = { value: T; items: T[] }
        function first<T>(tree: Tree<T>): T { return tree.value }
        function second<T>(at: number, list: List<T>): T { return list.value }
        function count1<T>(of: { items: T[] }): number { return of.items.length }
        function each<T>(of: { rows: { items: T[] }[] }): number { return of.rows.length }
        function by<T>(of: { items: T[] }, use: (item: T) => string): string { return of.items.map(use).join() }
        export const leaf: number = first({ value: 1, kids: [] })
        export const tree: number = first({ value: 1, kids: [{ value: 2, kids: [] }] })
        export const list: string = second(0, { value: "a", items: [] })
        export const none: number = count1({ items: [] })
        export const rows: number = each({ rows: [{ items: [] }, { items: [1] }] })
        export const used: string = by({ items: [] }, item => "a")
        export const wrong: string = first({ value: 1, kids: [] })
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:14:14: error: `wrong` is a string; this gives it a number [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript 7.0.2: TS2456 at 1 to 4, TS2322 at 10 and 11, and TS1062 at 11's `await` too.
    Scenario: A type that is itself with nothing between has no type
      Given the file "objects.ts" without its indentation:
        """ts
        type Only = Only
        type Some = Some | string
        type Here = There
        type There = Here
        type Later = number | Promise<Later>
        type Fine = { fine?: Fine } | number
        type List = List[]
        export const only: Only = 1;
        export const list: List = [[], [[]]];
        export const wrong: List = [[], [1]];
        export const later = async (later: Later): Promise<string> => await later;
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:6: error: `Only` has no type: it is declared as itself: name it only inside an object, an array or a function [ts-no-any]
        objects.ts:2:6: error: `Some` has no type: it is declared as itself: name it only inside an object, an array or a function [ts-no-any]
        objects.ts:3:6: error: `Here` has no type: it is declared as itself: name it only inside an object, an array or a function [ts-no-any]
        objects.ts:4:6: error: `There` has no type: it is declared as itself: name it only inside an object, an array or a function [ts-no-any]
        objects.ts:10:34: error: `wrong[1][0]` is a List; this gives it a number [ts-assign-type]
        objects.ts:11:63: error: this function returns a string; this gives it a number [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

  Rule: The declarations of one interface are one type

    # TypeScript 7.0.2: TS2741 at 6, TS2353 at 7, TS2322 at 8, 11, 12, 20 and 23, TS2430 at the first name of
    # `Taken` (13) and TS2411 at the member the index signature of the other declaration does not hold (15).
    Scenario: An interface declared again has the members and the bases of each declaration
      Given the file "objects.ts" without its indentation:
        """ts
        interface Base { id: string }
        interface Other { name: string }
        export interface Row extends Base { size: number }
        export interface Row extends Other { tag: string }
        export const make = (): Row => ({ id: "a", name: "b", size: 1, tag: "c" })
        export const less = (): Row => ({ id: "a", name: "b", tag: "c" })
        export const more = (): Row => ({ id: "a", name: "b", size: 1, tag: "c", none: 1 })
        export const wrong = (row: Row): string => row.size
        export interface Box<T> { value: T }
        export interface Box<T> { list: readonly T[] }
        export const first = (box: Box<number>): string => box.value
        export const listed = (box: Box<number>): string | undefined => box.list[0]
        export interface Taken extends Base { size: number }
        export interface Taken { id: number }
        export interface Indexed { size: string }
        export interface Indexed { [key: string]: number }
        interface Early { next: Late; one: string }
        interface Late { early: string }
        interface Early { two: number }
        export const two = (early: Early): string => early.two
        export const block = (): string => {
          interface Local { a: number } interface Local { b: number }
          return ((local: Local) => local.b)({ a: 1, b: 2 })
        }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:6:32: error: this function returns `Row`; this gives it `{ id: "a"; name: "b"; tag: "c" }`, which has no `size` [ts-assign-type]
        objects.ts:7:74: error: this function returns `Row`, which has no `none` [ts-assign-type]
        objects.ts:8:44: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:11:52: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:12:65: error: this function returns a string or undefined; this gives it a number or undefined [ts-assign-type]
        objects.ts:13:18: error: `Taken` extends `Base`, where `id` is a string; this makes it a number [ts-assign-type]
        objects.ts:15:28: error: `size` is a string, and every string key of this object type is a number [ts-assign-type]
        objects.ts:20:46: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:23:3: error: this function returns a string; this gives it a number [ts-assign-type]
        2 files, 9 errors, 0 warnings
        ljos: 9 errors
        """

    # TypeScript 7.0.2: TS2687 at 1, 3:46 and both of `tag`, TS2717 at each later type of `id` and of `a`,
    # TS2300 on 4 to 6, TS2386 at 5:40, TS2374 at 8 and 9 and TS2428 at each name on 10 to 15. At 3:60 it says
    # TS2717 as well. The last two go together: a default may be left out, and `1 | 2` is `2 | 1`.
    Scenario: A declaration that does not go with those before it is refused
      Given the file "objects.ts" without its indentation:
        """ts
        export interface Row { id: string; size: number }
        export interface Row { id: number; size: number; tag?: string }
        export interface Row { id: boolean; readonly size: number; tag: string }
        export interface Shape { area(): number; at?(x: number): string }
        export interface Shape { area: number; at(name: string): number }
        export interface Twice { a: string; a: string }
        export interface Twice { a: number; b: string }
        export interface Table { [key: string]: number }
        export interface Table { [name: string]: number }
        export interface Box<T> { value: T }
        export interface Box<U> { other: U }
        export interface List<T extends string> { first: T }
        export interface List<T extends number> { last: T }
        export interface Pair<T = string> { one: T }
        export interface Pair<T = number> { two: T }
        export interface Same<T extends string = "a"> { one: T; at: 1 | 2 }
        export interface Same<T extends string> { two: T; at: 2 | 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:36: error: All declarations of 'size' must have identical modifiers. [ts-duplicate-member]
        objects.ts:2:24: error: Subsequent property declarations must have the same type. Property 'id' must be of type 'string', but here has type 'number'. [ts-duplicate-member]
        objects.ts:2:50: error: All declarations of 'tag' must have identical modifiers. [ts-duplicate-member]
        objects.ts:3:24: error: Subsequent property declarations must have the same type. Property 'id' must be of type 'string', but here has type 'boolean'. [ts-duplicate-member]
        objects.ts:3:46: error: All declarations of 'size' must have identical modifiers. [ts-duplicate-member]
        objects.ts:3:60: error: All declarations of 'tag' must have identical modifiers. [ts-duplicate-member]
        objects.ts:4:26: error: Duplicate identifier 'area'. [ts-duplicate-member]
        objects.ts:5:26: error: Duplicate identifier 'area'. [ts-duplicate-member]
        objects.ts:5:40: error: Overload signatures must all be optional or required. [ts-duplicate-member]
        objects.ts:6:26: error: Duplicate identifier 'a'. [ts-duplicate-member]
        objects.ts:6:37: error: Duplicate identifier 'a'. [ts-duplicate-member]
        objects.ts:7:26: error: Subsequent property declarations must have the same type. Property 'a' must be of type 'string', but here has type 'number'. [ts-duplicate-member]
        objects.ts:8:26: error: Duplicate index signature for type 'string'. [ts-duplicate-member]
        objects.ts:9:26: error: Duplicate index signature for type 'string'. [ts-duplicate-member]
        objects.ts:10:18: error: All declarations of 'Box' must have identical type parameters. [ts-assign-type]
        objects.ts:11:18: error: All declarations of 'Box' must have identical type parameters. [ts-assign-type]
        objects.ts:12:18: error: All declarations of 'List' must have identical type parameters. [ts-assign-type]
        objects.ts:13:18: error: All declarations of 'List' must have identical type parameters. [ts-assign-type]
        objects.ts:14:18: error: All declarations of 'Pair' must have identical type parameters. [ts-assign-type]
        objects.ts:15:18: error: All declarations of 'Pair' must have identical type parameters. [ts-assign-type]
        2 files, 20 errors, 0 warnings
        ljos: 20 errors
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
