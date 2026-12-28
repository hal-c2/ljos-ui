# Sources:
#   docs/DIALECT.md (§4.4: TypeScript modules)
#   https://www.typescriptlang.org/docs/handbook/2/objects.html#index-signatures
#   https://www.typescriptlang.org/docs/handbook/2/objects.html#excess-property-checks
#   https://www.typescriptlang.org/docs/handbook/2/objects.html#intersection-types
#   https://www.typescriptlang.org/docs/handbook/utility-types.html
#   https://www.typescriptlang.org/docs/handbook/symbols.html#well-known-symbols
#   https://www.typescriptlang.org/docs/handbook/2/template-literal-types.html
#   https://www.typescriptlang.org/tsconfig/#exactOptionalPropertyTypes
# Qt imports only JavaScript: a `.ts` module is Ljós's own, so there is nothing to compare it with.
# Each verdict was checked against TypeScript 7.0.2 with Ljós's options (`--strict
# --noUncheckedIndexedAccess --exactOptionalPropertyTypes`); the comment above a scenario gives
# TypeScript's codes by line.

@ljos-only @headless
Feature: Object types in a TypeScript module, as TypeScript checks them
  An interface names its members and nothing more: unlike a type written as
  `{ … }`, it has no index signature it was not given. An object written
  where an object type goes may have only the members that type knows of.
  `Record`, `Partial`, `Required`, `Readonly`, `Pick`, `Omit`, `Exclude`,
  `Extract` and `NonNullable` make the types TypeScript's library says, and
  `keyof` names an object type's keys. An index signature's key may be a
  template literal type, `symbol`, or a union of keys, and no literal. A
  value of an intersection, `A & B`, is of each of its types, and a template
  written `as const` is of the strings it can make. What JavaScript itself
  keeps under a well-known symbol, as an array its iterator, is a member
  like any other.

  Background:
    Given the file "Use.ljos":
      """ljos
      import Ljos.Ui
      import "objects.ts" as Objects
      Item {
        property int count: Objects.count
      }
      """

  Rule: An interface has no index signature it was not given

    # TypeScript: TS2322 at 8; the rest is accepted.
    Scenario: An interface does not go where an index signature is wanted
      Given the file "objects.ts" without its indentation:
        """ts
        interface Point { x: number; y: number }
        type Pair = { x: number; y: number }
        interface Keyed { [key: string]: number }
        const point: Point = { x: 1, y: 2 }
        const pair: Pair = { x: 1, y: 2 }
        const keyed: Keyed = { x: 1 }
        export const fromPair: { [key: string]: number } = pair
        export const fromPoint: { [key: string]: number } = point
        export const fromKeyed: { [key: string]: number } = keyed
        export const byNumber: { [key: number]: number } = keyed
        export const plain: { x: number } = point
        export const anyObject: object = point
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:8:14: error: `fromPoint` is `{ [key: string]: number }`; this gives it the interface `Point`, which has no index signature: declare it with `type`, or write one in it [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2322 at 9, 10 and 11, TS2345 at 12.
    Scenario: An interface that extends another, an empty one and one named by an alias have none either
      Given the file "objects.ts" without its indentation:
        """ts
        interface Base { a: number }
        interface Ext extends Base { b: number }
        interface Empty {}
        type Alias = Ext
        function total(values: { [key: string]: number }): number { return values["a"] ?? 0 }
        const ext: Ext = { a: 1, b: 2 }
        const alias: Alias = ext
        const empty: Empty = {}
        export const fromExt: { [key: string]: number } = ext
        export const fromAlias: { [key: string]: number } = alias
        export const fromEmpty: { [key: string]: number } = empty
        export const count: number = total(ext)
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:9:14: error: `fromExt` is `{ [key: string]: number }`; this gives it the interface `Ext`, which has no index signature: declare it with `type`, or write one in it [ts-assign-type]
        objects.ts:10:14: error: `fromAlias` is `{ [key: string]: number }`; this gives it the interface `Ext`, which has no index signature: declare it with `type`, or write one in it [ts-assign-type]
        objects.ts:11:14: error: `fromEmpty` is `{ [key: string]: number }`; this gives it the interface `Empty`, which has no index signature: declare it with `type`, or write one in it [ts-assign-type]
        objects.ts:12:36: error: `values` is `{ [key: string]: number }`; this gives it the interface `Ext`, which has no index signature: declare it with `type`, or write one in it [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2322 at 4; the rest is accepted.
    Scenario: An interface stays one where a variable copies it
      Given the file "objects.ts" without its indentation:
        """ts
        interface Tagged { kind: "a" }
        const tagged: Tagged = { kind: "a" }
        let copy = tagged
        export const keyed: { [key: string]: string } = copy
        export const kind: "a" = copy.kind
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:14: error: `keyed` is `{ [key: string]: string }`; this gives it the interface `Tagged`, which has no index signature: declare it with `type`, or write one in it [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

  Rule: An object written where an object type goes has only the members it knows

    # TypeScript: TS2353 at 2, 3, 4, 5 and 6; 7 to 12 are accepted.
    Scenario: A member the type does not know is refused where the object is written
      Given the file "objects.ts" without its indentation:
        """ts
        const held = { x: 1, y: 2 }
        export const point: { x: number } = { x: 1, y: 2 }
        export const byNumber: { [key: number]: string } = { a: "x" }
        export const maybe: { x?: number } = { y: 1 }
        export const nested: { a: { x: number } } = { a: { x: 1, q: 2 } }
        export const list: { x: number }[] = [{ x: 1, r: 2 }]
        export const fromHeld: { x: number } = held
        export const keyed: { [key: string]: number } = { a: 1, b: 2 }
        export const numbered: { [key: number]: string } = { 0: "x", "1": "y" }
        export const spread: { x: number } = { x: 1, ...{ u: 2 } }
        export const anything: object = { x: 1 }
        export const empty: {} = { x: 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:45: error: `point` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:3:54: error: `byNumber` is `{ [key: number]: string }`, which has no `a` [ts-assign-type]
        objects.ts:4:40: error: `maybe` is `{ x?: number }`, which has no `y` [ts-assign-type]
        objects.ts:5:58: error: `nested.a` is `{ x: number }`, which has no `q` [ts-assign-type]
        objects.ts:6:47: error: `list[0]` is `{ x: number }`, which has no `r` [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2353 at 3, 6, 7, 8, 9 and 11; 10 and 12 are accepted.
    Scenario: A return, an assignment, an argument and satisfies are checked too, against the union member chosen
      Given the file "objects.ts" without its indentation:
        """ts
        function take(point: { x: number }): number { return point.x }
        export function make(flag: boolean): { x: number } {
          return flag ? { x: 1 } : { x: 1, c: 2 }
        }
        let place: { x: number } = { x: 0 }
        export function move(): void { place = { x: 2, y: 3 } }
        export const given = take({ x: 1, z: 3 })
        export const checked = { x: 1, s: 2 } satisfies { x: number }
        export const shape: { kind: "a"; x: number } | { kind: "b"; y: number } = { kind: "a", y: 1 }
        export const either: { x: number } | { y: number } = { x: 1, y: 2 }
        export const neither: { x: number } | { y: number } = { x: 1, t: 2 }
        export const answer: (n: number) => { x: number } = (n) => ({ x: n, w: 1 })
        export const count: number = place.x + given
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:36: error: this function returns `{ x: number }`, which has no `c` [ts-assign-type]
        objects.ts:6:48: error: `place` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:7:35: error: `point` is `{ x: number }`, which has no `z` [ts-assign-type]
        objects.ts:8:32: error: this satisfies `{ x: number }`, which has no `s` [ts-assign-type]
        objects.ts:9:88: error: `shape` is `{ kind: "a"; x: number }`, which has no `y` [ts-assign-type]
        objects.ts:11:63: error: `neither` is `{ x: number } | { y: number }`, which has no `t` [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript: TS2353 at 3, 4, 5, 6 and 7.
    Scenario: A generic's parameter, a literal through satisfies and one in a member of a union are checked too
      Given the file "objects.ts" without its indentation:
        """ts
        function place<T>(point: { x: number }, value: T): T { return value }
        function at<T>(point: { x: T }): T { return point.x }
        export const placed: number = place({ x: 1, typo: 2 }, 0)
        export const got: number = at({ x: 1, typo: 2 })
        export const kept: { x: number } = ({ x: 1, extra: 2 } satisfies { x: number; extra: number })
        export const once: { x: number } = ({ x: 1, extra: 2 } satisfies { x: number })
        export const nested: { a: { x: number } } | { b: number } = { a: { x: 1, typo: 2 } }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:45: error: `point` is `{ x: number }`, which has no `typo` [ts-assign-type]
        objects.ts:4:39: error: `point` is `{ x: 1 }`, which has no `typo` [ts-assign-type]
        objects.ts:5:45: error: `kept` is `{ x: number }`, which has no `extra` [ts-assign-type]
        objects.ts:6:45: error: this satisfies `{ x: number }`, which has no `extra` [ts-assign-type]
        objects.ts:7:74: error: `nested.a` is `{ x: number }`, which has no `typo` [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2353 at 1; 2 is accepted.
    Scenario: A primitive in a union leaves the literal to the object types beside it
      Given the file "objects.ts" without its indentation:
        """ts
        export const u: { a: number } | string = { a: 1, extra: 2 }
        export const o: { a: number } | object = { a: 1, extra: 2 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:50: error: `u` is `string | { a: number }`, which has no `extra` [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2353 at 1, once.
    Scenario: A chain of satisfies is checked once
      Given the file "objects.ts" without its indentation:
        """ts
        export const deep: { a: number } = (({ a: 1, extra: 2 } satisfies { a: number; extra: number }) satisfies { a: number; extra: number })
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:46: error: `deep` is `{ a: number }`, which has no `extra` [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2353 at 1, twice at 2 and 3, three times at 4, at 5: each key is said for the type
    # of the chain that does not name it, however deep in the chain that type is.
    Scenario: A key a chain of satisfies does not name is said for each type the chain holds the literal to
      Given the file "objects.ts" without its indentation:
        """ts
        export const same = ({ a: 1, extra: 2 } satisfies { a: number }) satisfies { a: number }
        export const declared: { extra: number } = ({ a: 1, extra: 2 } satisfies { a: number })
        export const chain = ({ a: 1, extra: 2 } satisfies { a: number }) satisfies { extra: number }
        export const thrice = (({ a: 1, b: 2, c: 3 } satisfies { a: number; b: number }) satisfies { b: number; c: number }) satisfies { a: number; c: number }
        export const named = ({ a: 1, extra: 2 } satisfies { a: number; extra: number }) satisfies { a: number }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:30: error: this satisfies `{ a: number }`, which has no `extra` [ts-assign-type]
        objects.ts:2:47: error: `declared` is `{ extra: number }`, which has no `a` [ts-assign-type]
        objects.ts:2:53: error: this satisfies `{ a: number }`, which has no `extra` [ts-assign-type]
        objects.ts:3:25: error: this satisfies `{ extra: number }`, which has no `a` [ts-assign-type]
        objects.ts:3:31: error: this satisfies `{ a: number }`, which has no `extra` [ts-assign-type]
        objects.ts:4:27: error: this satisfies `{ b: number; c: number }`, which has no `a` [ts-assign-type]
        objects.ts:4:33: error: this satisfies `{ a: number; c: number }`, which has no `b` [ts-assign-type]
        objects.ts:4:39: error: this satisfies `{ a: number; b: number }`, which has no `c` [ts-assign-type]
        objects.ts:5:31: error: this satisfies `{ a: number }`, which has no `extra` [ts-assign-type]
        2 files, 9 errors, 0 warnings
        ljos: 9 errors
        """

    # TypeScript: TS1360 twice at 1, 2 and 6; TS2322 at 3; TS2322 and TS1360 at 4 and 5; TS1360 at 7;
    # TS2741 and TS1360 at 8; TS2304 at 9 alone, as what is not in scope has no type to hold.
    Scenario: Each satisfies of a chain is checked, though one it wraps is refused
      Given the file "objects.ts" without its indentation:
        """ts
        export const c1 = (({ xs: "a" } satisfies { xs: string }) satisfies { xs: number }) satisfies { xs: boolean }
        export const c4 = (1 satisfies string) satisfies boolean
        export const c5 = ({ a: 1 } satisfies { a: string }) satisfies { a: number }
        export const c8 = [({ a: 1 } satisfies { a: string }) satisfies { a: boolean }]
        export const e1 = { m: (1 satisfies string) } satisfies { m: boolean }
        export const f4 = (((x: number) => "s") satisfies (x: number) => number) satisfies (x: number) => boolean
        export const e5 = (((x: number) => "s") satisfies (x: number) => number) satisfies (x: number) => string
        export const c10 = ({ a: "x" } satisfies { a: string; b: number }) satisfies { a: number }
        export const c12 = (nope satisfies string) satisfies number
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:59: error: this is to satisfy `{ xs: number }`; its `xs` is a string, not a number [ts-assign-type]
        objects.ts:1:85: error: this is to satisfy `{ xs: boolean }`; its `xs` is a string, not a boolean [ts-assign-type]
        objects.ts:2:22: error: this is to satisfy a string; it is a number [ts-assign-type]
        objects.ts:2:40: error: this is to satisfy a boolean; it is a number [ts-assign-type]
        objects.ts:3:22: error: `a` is a string; this gives it a number [ts-assign-type]
        objects.ts:4:23: error: `a` is a string; this gives it a number [ts-assign-type]
        objects.ts:4:55: error: this is to satisfy `{ a: boolean }`; its `a` is a number, not a boolean [ts-assign-type]
        objects.ts:5:21: error: `m` is a boolean; this gives it a number [ts-assign-type]
        objects.ts:5:27: error: this is to satisfy a string; it is a number [ts-assign-type]
        objects.ts:6:41: error: this is to satisfy `(x: number) => number`; it is `(x: number) => string` [ts-assign-type]
        objects.ts:6:74: error: this is to satisfy `(x: number) => boolean`; it is `(x: number) => string` [ts-assign-type]
        objects.ts:7:41: error: this is to satisfy `(x: number) => number`; it is `(x: number) => string` [ts-assign-type]
        objects.ts:8:32: error: this is to satisfy `{ a: string; b: number }`; it has no `b` [ts-assign-type]
        objects.ts:8:68: error: this is to satisfy `{ a: number }`; its `a` is a string, not a number [ts-assign-type]
        objects.ts:9:21: error: `nope` has no type: it is not in scope [ts-no-any]
        2 files, 15 errors, 0 warnings
        ljos: 15 errors
        """

    # TypeScript: TS2353 at 1; 2 is accepted.
    Scenario: Each element of a literal array is held to what every array of a union of arrays holds
      Given the file "objects.ts" without its indentation:
        """ts
        export const values: { x: number }[] | { y: number }[] = [{ x: 1, typo: 2 }]
        export const fine: { x: number }[] | { y: number }[] = [{ x: 1 }]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:67: error: `values[0]` is `{ x: number } | { y: number }`, which has no `typo` [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2322 at 1, 2, 3, 5, 7 and 8, TS2353 at 4 and 9.
    Scenario: A member that does not fit is reported before one the type does not know
      Given the file "objects.ts" without its indentation:
        """ts
        export const a: { a: number } = { a: "x", extra: 1 }
        export const b = { a: "x", extra: 1 } satisfies { a: number }
        export const c = { xs: [1, 2, 3], extra: 1 } satisfies { xs: { 0: number; length: 2 } }
        export const d = { xs: [1, 2], extra: 1 } satisfies { xs: { 0: number; length: 2 } }
        export const e: { a: { b: number } } = { a: { b: "x", extra: 1 } }
        function f(o: { a: number }): number { return o.a }
        export const g = f({ a: "x", extra: 1 })
        export function h(): { a: number } { return { a: "x", extra: 1 } }
        export const i: { a: number } = { a: 1, extra: 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:35: error: `a.a` is a number; this gives it a string [ts-assign-type]
        objects.ts:2:20: error: `a` is a number; this gives it a string [ts-assign-type]
        objects.ts:3:20: error: `xs` is `{ 0: number; length: 2 }`; this gives it a number[] [ts-assign-type]
        objects.ts:4:32: error: this satisfies `{ xs: { 0: number; length: 2 } }`, which has no `extra` [ts-assign-type]
        objects.ts:5:47: error: `e.a.b` is a number; this gives it a string [ts-assign-type]
        objects.ts:7:22: error: `o.a` is a number; this gives it a string [ts-assign-type]
        objects.ts:8:47: error: `a` is a number; this gives it a string [ts-assign-type]
        objects.ts:9:41: error: `i` is `{ a: number }`, which has no `extra` [ts-assign-type]
        2 files, 8 errors, 0 warnings
        ljos: 8 errors
        """

    # TypeScript 7.0.2: TS2353 at 3 to 10. A cast to a type and a constant's value are no literal
    # written there, so 11 and 12 are accepted. Ljós takes neither `!` nor a cast to a type.
    Scenario: `as const` and `!` leave a literal held to the keys of what it is given to
      Given the file "objects.ts" without its indentation:
        """ts
        type Spot = { x: number }
        type Held = { spot: Spot; spots: Spot[] }
        export const plain: Spot = { x: 1, y: 2 } as const
        export const list: readonly Spot[] = [{ x: 1 }, { x: 1, y: 2 }] as const
        export function given(): Spot { return ({ x: 1, y: 2 }) as const }
        export function sure(o: Held): void { o.spot = { x: 1, y: 2 }! }
        export function either(o: Held, on: boolean): void { o.spot = on ? { x: 1, y: 2 } as const : o.spot }
        export function element(o: Held): void { [o.spot] = [{ x: 1, y: 2 }] as const }
        export function member(o: Held): void { ({ at: o.spot } = { at: { x: 1, y: 2 } } as const) }
        export function each(o: Held): void { for (o.spot of [{ x: 1, y: 2 }] as const) o.spot.x }
        export function cast(o: Held): void { o.spot = { x: 1, y: 2 } as { x: number; y: number } }
        export function named(o: Held): void { const made = { x: 1, y: 2 } as const; o.spot = made }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:36: error: `plain` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:4:57: error: `list[1]` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:5:49: error: this function returns `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:6:56: error: `spot` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:6:62: error: `!` tells the checker a value is not undefined: compare it with `undefined` first [ts-no-cast]
        objects.ts:7:76: error: `spot` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:8:62: error: `spot` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:9:73: error: `spot` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:10:63: error: `spot` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:11:63: error: `as` tells the checker a type it cannot see: narrow the value with `typeof` or a comparison [ts-no-cast]
        2 files, 10 errors, 0 warnings
        ljos: 10 errors
        """

    # TypeScript 7.0.2: TS2353 at 3:38, 4:41, 6:36, 7:61, 8:57, 9:47, 11:19, 14:56, 15:39; TS2322 at
    # 4:49, 5:34; TS2741 at 7:43, 12:29, 13:38. The other lines are accepted.
    Scenario: A member an object within does not know is said at its key before one it lacks
      Given the file "objects.ts" without its indentation:
        """ts
        interface In { a: number; b: number }
        interface Out { i: In; k: number }
        export const one: Out = { i: { a: 1, c: 2 }, k: 1 }
        export const beside: Out = { i: { a: 1, c: 2 }, k: "s" }
        export const typed: Out = { i: { a: "x", c: 2 }, k: 1 }
        export const list: In[] = [{ a: 1, c: 2 }]
        export const lists: { xs: In[] } = { xs: [{ a: 1 }, { a: 1, c: 2 }] }
        export const deep: { d: { i: In } } = { d: { i: { a: 1, c: 2 } } }
        export const given = (): Out => ({ i: { a: 1, c: 2 }, k: 1 })
        export function take(o: Out): void {}
        take({ i: { a: 1, c: 2 }, k: 1 })
        export const lacks: Out = { i: { a: 1 }, k: 1 }
        export const arrow: () => In = () => ({ a: 1, c: 2 })
        export const pair: { t: [In, number] } = { t: [{ a: 1, c: 2 }, 1] }
        export const satisfied = { i: { a: 1, c: 2 } } satisfies { i: In }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:38: error: `one.i` is `In`, which has no `c` [ts-assign-type]
        objects.ts:4:41: error: `beside.i` is `In`, which has no `c` [ts-assign-type]
        objects.ts:4:49: error: `beside.k` is a number; this gives it a string [ts-assign-type]
        objects.ts:5:34: error: `typed.i.a` is a number; this gives it a string [ts-assign-type]
        objects.ts:6:36: error: `list[0]` is `In`, which has no `c` [ts-assign-type]
        objects.ts:7:43: error: `lists.xs[0].b` is a number, and this leaves it out [ts-assign-type]
        objects.ts:7:61: error: `lists.xs[1]` is `In`, which has no `c` [ts-assign-type]
        objects.ts:8:57: error: `deep.d.i` is `In`, which has no `c` [ts-assign-type]
        objects.ts:9:47: error: `i` is `In`, which has no `c` [ts-assign-type]
        objects.ts:11:19: error: `o.i` is `In`, which has no `c` [ts-assign-type]
        objects.ts:12:29: error: `lacks.i.b` is a number, and this leaves it out [ts-assign-type]
        objects.ts:13:38: error: this function returns `In`; this gives it `{ a: 1; c: number }`, which has no `b` [ts-assign-type]
        objects.ts:14:56: error: `pair.t[0]` is `In`, which has no `c` [ts-assign-type]
        objects.ts:15:39: error: `i` is `In`, which has no `c` [ts-assign-type]
        2 files, 14 errors, 0 warnings
        ljos: 14 errors
        """

  Rule: A member written where a union of object types is wanted is wanted as what each of them has it

    # TypeScript: all accepted. A member's wanted type is the union of what each object type of the
    # union has it as; an empty array there is `never[]`, which goes into whichever array it is, and a
    # union of functions whose parameters are the same gives an arrow those parameters.
    Scenario: An empty array, an object, a literal and a function's parameters are typed in a member of a union
      Given the file "objects.ts" without its indentation:
        """ts
        const text: string = "x"
        export const r: { a: number[] } | { a: string[] } = { a: [] }
        export const o: { a: number[] }[] | { a: string[] }[] = [{ a: [] }, { a: ["a"] }]
        export const n: { a: { b: number[] } } | { a: { b: string[] } } = { a: { b: [] } }
        export const m: { a: number[] } | { b: string[] } = { a: [] }
        export const e: { a: {} } | { a: { x?: number } } = { a: {} }
        export const k: { o: { k: "x" } } | { o: { k: "y" } } = { o: { k: "y" } }
        export const i: { a: { b: number[]; c: number } } | { a: { b: string[]; c: string } } = { a: { b: [], c: "x" } }
        export const b: { a: number[]; b: number } | { a: string[]; b: string } = { a: [], b: text }
        export const p: { a: number[]; n: 1 }[] | { a: string[]; n: 2 }[] = [{ a: [], n: 2 }]
        export const f: { f: (x: number) => void } | { f: (x: number) => string } = { f: (x) => x.toFixed() }
        export const g: ((x: number) => void) | ((x: number) => string) = (x) => { x.toFixed() }
        export const h: ((x: number) => void) | ((x: number) => string) = (x) => 1
        function call(cb: ((x: number) => void) | undefined): number { return cb === undefined ? 0 : 1 }
        export const count: number = call((x) => { x.toFixed() })
        """
      When the files are checked
      Then the check reports:
        """
        2 files, 0 errors, 0 warnings
        """

    # TypeScript: TS7006 at 2:84; TS2322 at 3:84, 4:55 and 5:76, each member and the arrow's body
    # held to what every part of the union has there.
    Scenario: A member of a union is still held to the union, and functions whose parameters differ give an arrow none
      Given the file "objects.ts" without its indentation:
        """ts
        const flag: boolean = true
        export const g: { cb: (x: number) => void } | { cb: (x: string) => void } = { cb: (x) => { } }
        export const b: { a: number[]; b: number } | { a: string[]; b: string } = { a: [], b: flag }
        export const a: { a: number[] } | { a: string[] } = { a: [1, "x"] }
        export const s: ((x: number) => number) | ((x: number) => string) = (x) => true
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:84: error: `x` has no type: write its type (`x: number`, say) [ts-no-any]
        objects.ts:3:84: error: `b.b` is a string or a number; this gives it a boolean [ts-assign-type]
        objects.ts:4:55: error: `a.a` is a string[] or a number[]; this gives it a (string | number)[] [ts-assign-type]
        objects.ts:5:76: error: this function returns a string or a number; this gives it a boolean [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript 7.0.2 (`--strict --noUncheckedIndexedAccess --exactOptionalPropertyTypes`): TS2322 at
    # 3:39, 4:61 and 5:80, the member a spread writes again, and TS2783 at 3:39, 4:61 and 5:75, the
    # member the spread overwrites; 6 and 7 are accepted, a member a spread may leave out keeps the
    # empty array beside what it gives, and one written after a spread replaces it.
    Scenario: A member written empty and then again by a spread is held to what the spread gives it
      Given the file "objects.ts" without its indentation:
        """ts
        const texts: { a: string[] } = { a: ["x"] }
        const maybe: { a?: string[] } = {}
        export const one: { a: number[] } = { a: [], ...{ a: ["x"] } }
        export const spread: { a: number[] } | { a: boolean[] } = { a: [], ...texts }
        export const nested: { a: { b: number[] } } | { a: { b: boolean[] } } = { a: { b: [] }, ...{ a: { b: ["x"] } } }
        export const optional: { a: number[] } | { a: string[] } = { a: [], ...maybe }
        export const later: { a: number[] } | { a: boolean[] } = { ...{ a: ["x"] }, a: [] }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:39: error: `one.a` is a number[]; this gives it a string[] [ts-assign-type]
        objects.ts:3:39: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:4:61: error: `spread.a` is a number[] or a boolean[]; this gives it a string[] [ts-assign-type]
        objects.ts:4:61: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:5:75: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:5:80: error: `nested.a.b` is a number[] or a boolean[]; this gives it a string[] [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript 7.0.2 (`--strict --noUncheckedIndexedAccess --exactOptionalPropertyTypes`): TS2783
    # at 4:22, 4:28, 5:24, 6:24 and 7:24, and TS1117 at 5:30, a member written twice. Each member a
    # spread overwrites is said, one at a time; a member written twice before spreads is said once, at
    # the first, however many spreads overwrite it; a spread that may leave a member out (8) overwrites
    # nothing, and the spread after it does (7).
    Scenario: Each member a spread overwrites is said once, at the first place it is written
      Given the file "objects.ts" without its indentation:
        """ts
        const both: { a: number; b: number } = { a: 1, b: 2 }
        const one: { a: number } = { a: 1 }
        const maybe: { a?: number } = {}
        export const two = { a: 1, b: 2, ...both }
        export const twice = { a: 1, a: 2, ...one, ...one }
        export const again = { a: 1, ...one, ...one }
        export const after = { a: 1, ...maybe, ...one }
        export const kept = { a: 1, ...maybe }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:22: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:4:28: error: `b` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:5:24: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:5:30: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:6:24: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:7:24: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript 7.0.2: TS2783 at 3:69, 4:69, 5:81. Line 6 is accepted: a member is always there where any
    # part of the intersection always has it.
    Scenario: A spread of an intersection always overwrites the members any part of it always has
      Given the file "objects.ts" without its indentation:
        """ts
        type Given = { a: number }
        type May = { a?: number }
        export function copy<T extends Given>(v: T & May): Given { return { a: 1, ...v } }
        export function back<T extends May>(v: T & Given): Given { return { a: 1, ...v } }
        export function two<T extends May, U extends Given>(v: T & U): Given { return { a: 1, ...v } }
        export function both<T extends May>(v: T & May): Given { return { a: 1, ...v } }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:69: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:4:69: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:5:81: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript 7.0.2: TS2322 at 7:88, 8:77. The other lines are accepted: a member several parts have is
    # of what all of them say it is, `2` of `1 | 2` and `2 | 3`.
    Scenario: A spread that may be of nothing gives a member several parts of an intersection have as they all say it is
      Given the file "objects.ts" without its indentation:
        """ts
        type Low = { a: 1 | 2 }
        type High = { a: 2 | 3 }
        type Two = { a: 2 | 5 }
        export function some<T extends Low>(c: boolean, v: T & High): Two { return { a: 5, ...(c && v) } }
        export function back<T extends High>(c: boolean, v: T & Low): Two { return { a: 5, ...(c && v) } }
        export function two<T extends Low, U extends High>(c: boolean, v: T & U): Two { return { a: 5, ...(c && v) } }
        export function wrong<T extends Low>(c: boolean, v: T & High): { a: 1 | 5 } { return { a: 5, ...(c && v) } }
        export function same<T extends Low>(c: boolean, v: T & Low): Two { return { a: 5, ...(c && v) } }
        export function may<T extends Low>(c: boolean, v: T & High): { a?: 2 } { return { ...(c && v) } }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:7:88: error: `a` is `1 | 5`; this gives it `2 | 5` [ts-assign-type]
        objects.ts:8:77: error: `a` is `2 | 5`; this gives it `1 | 2 | 5` [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript 7.0.2, as above: all accepted, as TypeScript lets a mutable array go where a wider
    # one is wanted. Ljós refuses that (ts-variance, docs/DIALECT.md) as it does beside no empty
    # array: the empty one takes its type from the object type the others fit, and they are held to
    # that type as they were read. The array written out at 4 is read again as the object type the
    # empty one takes its type from wants it, so it is no mutable array of another type there.
    Scenario: A mutable array beside an array written empty is held to the object type it fits
      Given the file "objects.ts" without its indentation:
        """ts
        const nums: number[] = [1]
        const text: string = "x"
        export const shared: { a: { xs: number[]; data: number[] }; tag: number } | { a: { xs: string[]; data: (number | string)[] }; tag: string } = { a: { xs: [], data: nums }, tag: text }
        export const fresh: { a: { xs: number[]; data: number[] }; tag: number } | { a: { xs: string[]; data: (number | string)[] }; tag: string } = { a: { xs: [], data: [1] }, tag: text }
        export const listed: { xs: number[]; data: string[] }[] | { xs: string[]; data: (number | string)[] }[] = [{ xs: [], data: nums }]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `shared` is `{ a: { xs: number[]; data: number[] }; tag: number }` or `{ a: { xs: string[]; data: (string | number)[] }; tag: string }`; this gives it `{ a: { xs: string[]; data: number[] }; tag: string }`, and a mutable array holds only its own type: copy it, or make the place readonly [ts-variance]
        objects.ts:5:124: error: `data` is a string[] or a (string | number)[]; this gives it a number[], and a mutable array holds only its own type: copy it, or make the place readonly [ts-variance]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript 7.0.2, as above: TS2488 at 4:49, TS2304 at 5:47 and TS2339 at 6:47, and nothing at
    # the names they are given to. What is wrong inside an array read again where the object type
    # wants it is said where it is written, not again as the object not going into that type.
    Scenario: What is wrong inside an array read again is said once, where it is written
      Given the file "objects.ts" without its indentation:
        """ts
        type U = { a: { xs: number[]; data: number[] }; tag: number } | { a: { xs: string[]; data: (number | string)[] }; tag: string }
        export function f(n: number, text: string): U[] {
          const fresh: U = { a: { xs: [], data: [1] }, tag: text }
          const broken: U = { a: { xs: [], data: [1, ...n] }, tag: text }
          const missing: U = { a: { xs: [], data: [1, nope] }, tag: text }
          const wrong: U = { a: { xs: [], data: [1, n.size] }, tag: text }
          return [fresh, broken, missing, wrong]
        }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:49: error: `...` goes over an array, a string or a generator; this gives it a number [ts-assign-type]
        objects.ts:5:47: error: `nope` has no type: it is not in scope [ts-no-any]
        objects.ts:6:47: error: `size` has no type: a number has no member of that name [ts-no-any]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript 7.0.2, as above: TS2322 at 6:14; the rest is accepted. A literal written as a member
    # widens to its primitive, but one `as const` keeps, in a name's object type, through a spread and
    # in an array's elements alike.
    Scenario: A member keeps a literal written as const, and widens one written bare
      Given the file "objects.ts" without its indentation:
        """ts
        const x = { t: 2 as const }
        export const y: { t: 2 } = x
        export const z: { a: number[], t: 2 } = { a: [], ...{ t: 2 as const } }
        export const w: { t: 2 } = { ...{ t: 2 as const } }
        const plain = { t: 2 }
        export const p: { t: 2 } = plain
        const listed = [1 as const, 2 as const]
        export const l: (1 | 2)[] = listed
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:6:14: error: `p.t` is `2`; this gives it `number` [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

  Rule: An object literal writes each of its members once

    # TypeScript 7.0.2: TS1117 at each member after the first of its name. A quoted name, a number and an
    # escape are the text they stand for (`1.0` and `0x1` are `"1"`), a member written by its name alone
    # is one too, and each object written has names of its own. 10 is accepted: no two are one text.
    Scenario: A name written twice is refused however it is spelt
      Given the file "objects.ts" without its indentation:
        """ts
        const a = 3
        export const names = { a: 1, a: 2 }
        export const quoted = { a: 1, "a": 2, 'a': 3 }
        export const numbers = { 1: "x", "1": "y", 1.0: "z", 0x1: "w" }
        export const short = { a, b: 1, a }
        export const escaped = { a: 1, \u0061: 2 }
        export const nested = { a: { b: 1, b: 2 }, b: { a: 1 } }
        export const listed = [{ a: 1, a: 2 }]
        export function given() { return { a: 1, a: 2 } }
        export const apart = { a: 1, b: 2, A: 3, 1: 4, "01": 5, "1.0": 6 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:30: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:3:31: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:3:39: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:4:34: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:4:44: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:4:54: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:5:33: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:6:32: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:7:36: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:8:32: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:9:42: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        2 files, 11 errors, 0 warnings
        ljos: 11 errors
        """

    # TypeScript 7.0.2: TS1117 at the bracket of 2:31, 3:33, 4:31, 5:33 and 6:30 and at the `a` of 7:34,
    # and TS2300 at the bracket of 9:51: of two methods a symbol names, only the later one is said. `-0`
    # is no `0` (8), and a symbol is no string spelt like it (10). Ljós reads no key in brackets but a
    # string, a number and a symbol, and says so beside it (`ts-no-any`).
    Scenario: A name in brackets is the member it stands for
      Given the file "objects.ts" without its indentation:
        """ts
        const key = "a"
        export const quoted = { a: 1, ["a"]: 2 }
        export const template = { a: 1, [`a`]: 2 }
        export const number = { 1: 1, [1]: 2 }
        export const minus = { "-1": 1, [-1]: 2 }
        export const named = { a: 1, [key]: 2 }
        export const first = { ["a"]: 1, a: 2 }
        export const zero = { 0: 1, [-0]: 2 }
        export const disposed = { [Symbol.dispose]() { }, [Symbol.dispose]() { } }
        export const spelt = { [Symbol.dispose]() { }, "[Symbol.dispose]": 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:31: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:3:33: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:3:34: error: ``a`` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:4:31: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:5:33: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:5:34: error: `-1` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:6:30: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:6:31: error: `key` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:7:34: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:8:30: error: `-0` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:9:51: error: Duplicate identifier '[Symbol.dispose]'. [ts-duplicate-member]
        2 files, 11 errors, 0 warnings
        ljos: 11 errors
        """

    # TypeScript 7.0.2: 1 and 2 are accepted, a getter and its setter; TS1118 at 3:52, 4:56 and 5:76, an
    # accessor written twice, with TS2300 there and at each one before it; TS1119 at 6:46, 7:34, 8:35 and
    # 9:34, an accessor beside a plain member. TypeScript stops at an accessor it refuses: the `b` written
    # twice at 9 is not said. Where TypeScript says two of these at one place, Ljós says the first.
    Scenario: A getter and a setter are one member, and nothing else beside an accessor is
      Given the file "objects.ts" without its indentation:
        """ts
        export const pair = { get a() { return 1 }, set a(value: number) { } }
        export const turned = { set a(value: number) { }, b: 1, get a() { return 1 } }
        export const getters = { get a() { return 1 }, get a() { return 2 } }
        export const setters = { set a(value: number) { }, set a(value: number) { } }
        export const third = { get a() { return 1 }, set a(value: number) { }, get a() { return 2 } }
        export const plain = { get a() { return 1 }, a: 2 }
        export const after = { a: 1, get a() { return 2 } }
        export const quoted = { a: 1, set "a"(value: number) { } }
        export const stops = { a: 1, get a() { return 2 }, b: 1, b: 2 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:30: error: Duplicate identifier 'a'. [ts-duplicate-member]
        objects.ts:3:52: error: An object literal cannot have multiple get/set accessors with the same name. [ts-duplicate-member]
        objects.ts:4:30: error: Duplicate identifier 'a'. [ts-duplicate-member]
        objects.ts:4:56: error: An object literal cannot have multiple get/set accessors with the same name. [ts-duplicate-member]
        objects.ts:5:28: error: Duplicate identifier 'a'. [ts-duplicate-member]
        objects.ts:5:50: error: Duplicate identifier 'a'. [ts-duplicate-member]
        objects.ts:5:76: error: An object literal cannot have multiple get/set accessors with the same name. [ts-duplicate-member]
        objects.ts:6:46: error: An object literal cannot have property and accessor with the same name. [ts-duplicate-member]
        objects.ts:7:34: error: An object literal cannot have property and accessor with the same name. [ts-duplicate-member]
        objects.ts:8:35: error: An object literal cannot have property and accessor with the same name. [ts-duplicate-member]
        objects.ts:9:34: error: An object literal cannot have property and accessor with the same name. [ts-duplicate-member]
        2 files, 11 errors, 0 warnings
        ljos: 11 errors
        """

    # TypeScript 7.0.2: TS2300 at both places, and TS1119 too at the second where only one of the two is a
    # method; 6 is accepted. The name is said as it is written there.
    Scenario: A method written twice is said at each place it is written
      Given the file "objects.ts" without its indentation:
        """ts
        export const methods = { a() { }, a() { } }
        export const plain = { a: 1, a() { } }
        export const after = { a() { }, a: 1 }
        export const quoted = { a() { }, async "a"() { } }
        export const getter = { a() { }, get a() { return 1 } }
        export const one = { a() { }, b() { }, c: () => 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:26: error: Duplicate identifier 'a'. [ts-duplicate-member]
        objects.ts:1:35: error: Duplicate identifier 'a'. [ts-duplicate-member]
        objects.ts:2:24: error: Duplicate identifier 'a'. [ts-duplicate-member]
        objects.ts:2:30: error: An object literal cannot have property and accessor with the same name. [ts-duplicate-member]
        objects.ts:3:24: error: Duplicate identifier 'a'. [ts-duplicate-member]
        objects.ts:3:33: error: An object literal cannot have property and accessor with the same name. [ts-duplicate-member]
        objects.ts:4:25: error: Duplicate identifier 'a'. [ts-duplicate-member]
        objects.ts:4:40: error: Duplicate identifier '"a"'. [ts-duplicate-member]
        objects.ts:5:25: error: Duplicate identifier 'a'. [ts-duplicate-member]
        objects.ts:5:38: error: An object literal cannot have property and accessor with the same name. [ts-duplicate-member]
        2 files, 10 errors, 0 warnings
        ljos: 10 errors
        """

    # TypeScript 7.0.2: TS1117 at the second of each two at 2 to 8, and TS2300 at both methods of 9. Beside
    # it, TS2322 at both places of 2 and 6, as each is held to the type the last one gives, and at neither
    # of 3, whose last one fits; TS2783 at the first `a` of 4 and 5, and at the second method of 9; TS2353
    # at 7:45, the first of the two that `{ a: number }` has not.
    Scenario: A member written twice is said beside what else is wrong with it
      Given the file "objects.ts" without its indentation:
        """ts
        const one: { a: number } = { a: 1 }
        export const wrong: { a: number } = { a: 1, a: "x" }
        export const right: { a: number } = { a: "x", a: 1 }
        export const over = { a: 1, ...one, a: 2, ...one }
        export const both: { a: number } = { a: 1, a: "x", ...one }
        export const held = { a: 1, a: "x" } satisfies { a: number }
        export const extra: { a: number } = { a: 1, b: 1, b: 2 }
        export const empty: { a: number[] } | { a: string[] } = { a: [], a: ["x"] }
        export const method = { a() { }, a() { }, ...one }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:39: error: `wrong.a` is a number; this gives it a string [ts-assign-type]
        objects.ts:2:45: error: `wrong.a` is a number; this gives it a string [ts-assign-type]
        objects.ts:2:45: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:3:47: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:4:23: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:4:37: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:5:38: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:5:44: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:6:23: error: `a` is a number; this gives it a string [ts-assign-type]
        objects.ts:6:29: error: `a` is a number; this gives it a string [ts-assign-type]
        objects.ts:6:29: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:7:45: error: `extra` is `{ a: number }`, which has no `b` [ts-assign-type]
        objects.ts:7:51: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:8:66: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:9:25: error: Duplicate identifier 'a'. [ts-duplicate-member]
        objects.ts:9:34: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:9:34: error: Duplicate identifier 'a'. [ts-duplicate-member]
        2 files, 17 errors, 0 warnings
        ljos: 17 errors
        """

    # TypeScript 7.0.2: TS1117 at 8:26, 12:34, 16:34 and 19:31. A value or a key before a key may have
    # assigned what the key reads.
    Scenario: A computed key is what its name holds where the literal comes to it
      Given the file "objects.ts" without its indentation:
        """ts
        type Key = "a" | "b"
        export function moved(k: Key) {
          k = "a"
          return { a: (k = "b"), [k]: 2 }
        }
        export function now(k: Key) {
          k = "a"
          return { b: (k = "b"), [k]: 2 }
        }
        export function first(k: Key) {
          k = "a"
          return { [k]: (k = "b"), b: 2, a: 3 }
        }
        export function inKey(k: Key) {
          k = "a"
          return { a: 1, [(k = "b")]: 2, [k]: 3 }
        }
        export function rest(k: Key) {
          return { [k]: 1, c: { a: 1, a: 2 } }
        }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:27: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:8:26: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:8:27: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:12:13: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:12:34: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:16:19: error: `(k = "b")` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:16:34: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:19:13: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:19:31: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        2 files, 9 errors, 0 warnings
        ljos: 9 errors
        """

    # TypeScript 7.0.2: TS1117 at 9:27 and 13:31. A spread before a key may have
    # assigned what the key reads; a method's key is read as from inside a function, where an
    # assignment before the literal says nothing if another comes after it.
    Scenario: A computed key after a spread, in a literal within and of a method
      Given the file "objects.ts" without its indentation:
        """ts
        type Key = "a" | "b"
        const same = { c: 1 }
        export function spread(k: Key) {
          k = "a"
          return { a: 1, ...{ c: (k = "b") }, [k]: 2 }
        }
        export function before(k: Key) {
          k = "b"
          return { b: 1, ...same, [k]: 2 }
        }
        export function inner(k: Key) {
          k = "a"
          return { a: { b: (k = "b"), [k]: 1 }, [k]: 2 }
        }
        export function member(o: { k: Key }) {
          o.k = "a"
          return { a: (o.k = "b"), [o.k]: 2 }
        }
        export function method(k: Key) {
          k = "a"
          return { a: 1, [k]() { }, c: (k = "b") }
        }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:40: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:9:27: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:9:28: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:13:31: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:13:32: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:13:42: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:17:29: error: `o.k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:21:19: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        2 files, 8 errors, 0 warnings
        ljos: 8 errors
        """

    # TypeScript 7.0.2: TS1117 at 16:51 and 19:48. Each way to the key leaves one name there.
    Scenario: An assignment that may not have run leaves a computed key either name
      Given the file "objects.ts" without its indentation:
        """ts
        type Key = "a" | "b"
        export function and(k: Key, flag: boolean) {
          k = "a"
          return { a: 1, c: flag && (k = "b"), [k]: 2 }
        }
        export function or(k: Key, flag: boolean) {
          k = "a"
          return { b: 1, c: flag || (k = "b"), [k]: 2 }
        }
        export function choice(k: Key, flag: boolean) {
          k = "a"
          return { a: 1, c: flag ? (k = "b") : 1, [k]: 2 }
        }
        export function both(k: Key, flag: boolean) {
          k = "a"
          return { b: 1, c: flag ? (k = "b") : (k = "b"), [k]: 2 }
        }
        export function tested(k: Key) {
          return { b: 1, c: k === "a" ? (k = "b") : 1, [k]: 2 }
        }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:41: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:8:41: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:12:44: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:16:51: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:16:52: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:19:48: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:19:49: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    # TypeScript 7.0.2: nothing.
    Scenario: An assignment a missing value decides leaves a computed key either name
      Given the file "objects.ts" without its indentation:
        """ts
        type Key = "a" | "b"
        export function missing(k: Key, n: Key | undefined) {
          k = "a"
          return { a: 1, c: n ?? (k = "b"), [k]: 2 }
        }
        export function call(k: Key, o?: { f(key: Key): number }) {
          k = "a"
          return { a: 1, c: o?.f(k = "b"), [k]: 2 }
        }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:38: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:8:37: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript 7.0.2: TS1117 at 16:40, 20:34 and 23:34. The value of 4, 8 and 12 may not have
    # been read; `k ??= "b"` and `k &&= "b"` leave only "b" where "a" is gone or is truthy.
    Scenario: A logical assignment before a computed key may leave it either name
      Given the file "objects.ts" without its indentation:
        """ts
        type Key = "a" | "b"
        export function unset(k: Key, n: Key | undefined) {
          k = "a"
          return { a: 1, c: (n ??= (k = "b")), [k]: 2 }
        }
        export function orSet(k: Key, flag: boolean) {
          k = "a"
          return { a: 1, c: (flag ||= (k = "b") === "b"), [k]: 2 }
        }
        export function andSet(k: Key, flag: boolean) {
          k = "a"
          return { a: 1, c: (flag &&= (k = "b") === "b"), [k]: 2 }
        }
        export function always(k: Key, n: Key | undefined) {
          k = "b"
          return { b: 1, c: (n ??= (k = "b")), [k]: 2 }
        }
        export function own(k: Key | undefined) {
          if (k === "a") return 0
          return { b: 1, c: (k ??= "b"), [k]: 2 }
        }
        export function ownAnd(k: Key) {
          return { b: 1, c: (k &&= "b"), [k]: 2 }
        }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:41: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:8:52: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:12:52: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:16:40: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:16:41: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:20:34: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:20:35: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:23:34: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:23:35: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        2 files, 9 errors, 0 warnings
        ljos: 9 errors
        """

    # TypeScript 7.0.2: TS1117 at 7:32, 8:30, 9:31, 10:31, 11:32 and 14:47. A name with a
    # written type is not worked out, so the templates of 12 and 13 are only strings.
    Scenario: A template names a member where TypeScript works out its text
      Given the file "objects.ts" without its indentation:
        """ts
        type Key = "a" | "b"
        const key = "a"
        const again = key
        const sum = "a" + 1
        const typed: "a" = "a"
        const joined = `${key}b`
        export const literal = { a: 1, [`${"a"}`]: 2 }
        export const named = { a: 1, [`${again}`]: 2 }
        export const added = { a1: 1, [`${sum}`]: 2 }
        export const whole = { ab: 1, [joined]: 2 }
        export const number = { a3: 1, [`a${1 + 2}`]: 2 }
        export const annotated = { a: 1, [`${typed}`]: 2 }
        export function given(k: "a") { return { a: 1, [`${k}`]: 2 } }
        export function held(k: "a") { return { a: 1, [`${k}` as const]: 2 } }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:7:32: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:7:33: error: ``${"a"}`` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:8:30: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:8:31: error: ``${again}`` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:9:31: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:9:32: error: ``${sum}`` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:10:31: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:10:32: error: `joined` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:11:32: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:11:33: error: ``a${1 + 2}`` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:12:35: error: ``${typed}`` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:13:49: error: ``${k}`` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:14:47: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:14:48: error: ``${k}` as const` has no type: write each member of the object as `name: value` [ts-no-any]
        2 files, 14 errors, 0 warnings
        ljos: 14 errors
        """

    # TypeScript 7.0.2: TS1117 at 3:26, 4:26, 7:26, 8:26, 9:26, 10:27, 11:27, 13:27 and 14:27; TS2300 at
    # 15:38.
    Scenario: A key made of a `const` another module exports names the member it is worth
      Given the file "keys.ts" without its indentation:
        """ts
        export const key = "a"
        export const n = 1
        export const wide: string = "a"
        export const made = `a`
        export const sum = "a" + ""
        export let moving = "a"
        export const part = "b"
        export const frozen = { key: "a" } as const
        """
      And the file "objects.ts" without its indentation:
        """ts
        import { key, n, wide, sum, made, moving, frozen, part as other } from "./keys.ts"
        import * as K from "./keys.ts"
        export const a = { a: 1, [key]: 2 }
        export const b = { 1: 1, [n]: 2 }
        export const c = { a: 1, [wide]: 2 }
        export const d = { a: 1, [moving]: 2 }
        export const e = { b: 1, [other]: 2 }
        export const f = { a: 1, [K.key]: 2 }
        export const g = { a: 1, [K.frozen.key]: 2 }
        export const h = { ab: 1, [`${key}b`]: 2 }
        export const i = { ab: 1, [`${K.key}b`]: 2 }
        export const j = { ab: 1, [`${frozen.key}b`]: 2 }
        export const k = { ab: 1, [`${sum}b`]: 2 }
        export const l = { ab: 1, [`${made}b`]: 2 }
        export const m = { a() { return 1 }, [key]() { return 2 } }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:26: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:3:27: error: `key` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:4:26: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:4:27: error: `n` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:5:27: error: `wide` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:6:27: error: `moving` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:7:26: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:7:27: error: `other` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:8:26: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:8:27: error: `K.key` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:9:26: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:9:27: error: `K.frozen.key` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:10:27: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:10:28: error: ``${key}b`` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:11:27: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:11:28: error: ``${K.key}b`` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:12:28: error: ``${frozen.key}b`` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:13:27: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:13:28: error: ``${sum}b`` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:14:27: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:14:28: error: ``${made}b`` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:15:38: error: Duplicate identifier '[key]'. [ts-duplicate-member]
        objects.ts:15:39: error: `key` has no type: write each member of the object as `name: value` [ts-no-any]
        3 files, 23 errors, 0 warnings
        ljos: 23 errors
        """

    # The same, in a file's own script: TypeScript 7.0.2 says TS1117 at each of the three.
    Scenario: A key made of a `const` a file imports names the member it is worth
      Given the file "keys.ts" without its indentation:
        """ts
        export const key = "a"
        """
      And the file "Use.ljos":
        """ljos
        import Ljos.Ui
        import { key } from "./keys.ts"
        import "keys.ts" as Keys
        Item {
          function pairs(): void {
            const plain = { a: 1, [key]: 2 }
            const joined = { ab: 1, [`${key}b`]: 2 }
            const within = { ab: 1, [`${Keys.key}b`]: 2 }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Use.ljos:6:35: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        Use.ljos:6:36: error: `key` has no type: write each member of the object as `name: value` [ts-no-any]
        Use.ljos:7:37: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        Use.ljos:7:38: error: ``${key}b`` has no type: write each member of the object as `name: value` [ts-no-any]
        Use.ljos:8:37: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        Use.ljos:8:38: error: ``${Keys.key}b`` has no type: write each member of the object as `name: value` [ts-no-any]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript 7.0.2: TS1117 at 4:26, 5:26, 6:61, 7:61 and 13:53; TS2300 at 9:79 and 10:76.
    Scenario: A key read from an object, or narrowed by a test, names the member it is there
      Given the file "objects.ts" without its indentation:
        """ts
        const frozen = { key: "a", in: { k: "b" } } as const
        interface O { k: string }
        interface U { k: "a" | "b" }
        export const a = { a: 1, [frozen.key]: 2 }
        export const b = { b: 1, [frozen.in.k]: 2 }
        export function c(o: O) { if (o.k === "a") { return { a: 1, [o.k]: 2 }; } return {}; }
        export function d(o: U) { if (o.k === "a") { return { a: 1, [o.k]: 2 }; } return {}; }
        export function e(o: U) { if (o.k === "a") { return { a() { return 1 }, [o.k]() { return 2 } }; } return {}; }
        export function f(k: "a" | "b") { if (k === "a") { return { a() { return 1 }, [k]() { return 2 } }; } return {}; }
        export function g(k: string) { if (k === "a") { return { a() { return 1 }, [k]() { return 2 } }; } return {}; }
        export function h(k: "a" | "b") { if (k === "a") { const r = { a() { return 1 }, [k]() { return 2 } }; k = "b"; return r; } return {}; }
        export function i(o: O) { o.k = "a"; return { a: 1, [o.k]: 2 }; }
        export function j(o: U) { o.k = "a"; return { a: 1, [o.k]: 2 }; }
        export function k(o: U) { if (o.k === "a") { return { ab: 1, [`${o.k}b`]: 2 }; } return {}; }
        export const kept: { key: "a"; in: { k: "b" } } = frozen
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:26: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:4:27: error: `frozen.key` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:5:26: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:5:27: error: `frozen.in.k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:6:61: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:6:62: error: `o.k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:7:61: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:7:62: error: `o.k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:8:74: error: `o.k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:9:79: error: Duplicate identifier '[k]'. [ts-duplicate-member]
        objects.ts:9:80: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:10:76: error: Duplicate identifier '[k]'. [ts-duplicate-member]
        objects.ts:10:77: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:11:83: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:12:54: error: `o.k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:13:53: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:13:54: error: `o.k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:14:63: error: ``${o.k}b`` has no type: write each member of the object as `name: value` [ts-no-any]
        2 files, 18 errors, 0 warnings
        ljos: 18 errors
        """

    # TypeScript 7.0.2: TS2783 at 3:53, 4:53, 5:69, 6:61, 8:60, 10:53 and 10:69.
    Scenario: A key in brackets that a spread writes again is said by the name it had
      Given the file "objects.ts" without its indentation:
        """ts
        type One = { a: number }
        const one: One = { a: 1 }
        export function a(k: "a" | "b") { k = "a"; return { [k]: (k = "b"), [k]: 2, ...one }; }
        export function b(k: "a" | "b") { k = "a"; return { [k]: 1, ...one }; }
        export function c(k: "a" | "b") { k = "b"; return { [k]: (k = "a"), [k]: 2, ...one }; }
        export function d(k: "a" | "b") { if (k === "a") { return { [k]: (k = "b"), [k]: 2, ...one }; } return {}; }
        export function e(k: "a" | "b") { return { [k]: (k = "b"), [k]: 2, ...one }; }
        export function f(k: "a" | "b") { return { [k]: (k = "a"), [k]: 2, ...one }; }
        export function g(k: string) { k = "a"; return { [k]: (k = "b"), [k]: 2, ...one }; }
        export function h(k: "a" | "b") { k = "a"; return { [k]: (k = "b"), [k]: 2, ...{ a: 1, b: 1 } }; }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:53: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:3:54: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:4:53: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:4:54: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:5:54: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:5:69: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:6:61: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:6:62: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:7:45: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:8:45: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:8:60: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:9:51: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:10:53: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:10:54: error: `k` has no type: write each member of the object as `name: value` [ts-no-any]
        objects.ts:10:69: error: `b` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        2 files, 15 errors, 0 warnings
        ljos: 15 errors
        """

    # TypeScript 7.0.2: TS2353 at 4:52, 6:39, 6:58, 7:41, 7:60, 8:41, 10:39, 11:31 and 13:40,
    # TS1117 at 4:41, 5:47, 6:47, 11:56 and 13:48, TS2322 at 13:48, TS2783 at 9:30 and 12:41.
    # A member's own comes before the literal's, and of one a spread always writes only that is said.
    Scenario: What each writing of a member has too many is said where the last has one
      Given the file "objects.ts" without its indentation:
        """ts
        type Has = { a: { x: number }; b?: { x: number } }
        const one: { a: { x: number } } = { a: { x: 1 } }
        const maybe: { a?: { x: number } } = {}
        export const last: Has = { a: { x: 1 }, a: { x: 1, e: 2 } }
        export const over: Has = { a: { x: 1, e: 2 }, a: { x: 1 } }
        export const each: Has = { a: { x: 1, e: 2 }, a: { x: 1, f: 2 } }
        export const beside: Has = { a: { x: 1, e: 2 }, b: { x: 1, f: 2 } }
        export const within: Has = { a: { x: 1, e: 2 }, extra: 1 }
        export const spread: Has = { a: { x: 1, e: 2 }, ...one }
        export const left: Has = { a: { x: 1, e: 2 }, ...maybe }
        export const unknown: Has = { e: 1, a: { x: 1, f: 2 }, a: { x: 1 } }
        export const covered: { b: number } = { a: 1, b: 2, ...one }
        export const other: Has = { a: { x: 1, e: 2 }, a: 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:41: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:4:52: error: `last.a` is `{ x: number }`, which has no `e` [ts-assign-type]
        objects.ts:5:47: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:6:39: error: `each.a` is `{ x: number }`, which has no `e` [ts-assign-type]
        objects.ts:6:47: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:6:58: error: `each.a` is `{ x: number }`, which has no `f` [ts-assign-type]
        objects.ts:7:41: error: `beside.a` is `{ x: number }`, which has no `e` [ts-assign-type]
        objects.ts:7:60: error: `beside.b` is `{ x: number }`, which has no `f` [ts-assign-type]
        objects.ts:8:41: error: `within.a` is `{ x: number }`, which has no `e` [ts-assign-type]
        objects.ts:9:30: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:10:39: error: `left.a` is `{ x: number }`, which has no `e` [ts-assign-type]
        objects.ts:11:31: error: `unknown` is `{ a: { x: number }; b?: { x: number } }`, which has no `e` [ts-assign-type]
        objects.ts:11:56: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        objects.ts:12:41: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:13:40: error: `other.a` is `{ x: number }`, which has no `e` [ts-assign-type]
        objects.ts:13:48: error: `other.a` is `{ x: number }`; this gives it a number [ts-assign-type]
        objects.ts:13:48: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        2 files, 17 errors, 0 warnings
        ljos: 17 errors
        """

  Rule: An object type whose members may all be missing takes what has one of them

    # TypeScript 7.0.2: TS2559 at 3, 4, 6 and 11 to 15, and TS2322 at 7 to 10, where what is compared holds the two.
    Scenario: An object type that shares no member with one is refused
      Given the file "objects.ts" without its indentation:
        """ts
        export type Paint = { color?: string; width?: number }
        type Colour = { colour: string }
        export const back = (v: Colour): Paint => v
        export const held = (v: Colour): void => { const paint: Paint = v }
        const paint = (options: Paint): void => { }
        export const give = (v: Colour): void => paint(v)
        export const nested = (v: { paint: Colour }): { paint: Paint } => v
        export const list = (v: Colour[]): readonly Paint[] => v
        export const call = (f: (p: Paint) => void): ((p: Colour) => void) => f
        export const one = (v: Colour): Paint | number => v
        export const index = (v: { [key: string]: string; colour: string }): Paint => v
        export const both = (v: Colour): Paint & { size?: number } => v
        export const said = (v: { toString: () => string }): Paint => v
        export const maybe = (v: { colour?: string }): Paint => v
        export const known = (v: Colour, o: Paint): void => { o = v }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:43: error: this function returns `{ color?: string; width?: number }`; this gives it `{ colour: string }` [ts-assign-type]
        objects.ts:4:50: error: `paint` is `{ color?: string; width?: number }`; this gives it `{ colour: string }` [ts-assign-type]
        objects.ts:6:48: error: `options` is `{ color?: string; width?: number }`; this gives it `{ colour: string }` [ts-assign-type]
        objects.ts:7:67: error: this function returns `{ paint: { color?: string; width?: number } }`; this gives it `{ paint: { colour: string } }`, whose `paint` is `{ colour: string }`, not `{ color?: string; width?: number }` [ts-assign-type]
        objects.ts:8:56: error: this function returns a readonly { color?: string; width?: number }[]; this gives it a { colour: string }[] [ts-assign-type]
        objects.ts:9:71: error: this function returns `(p: { colour: string }) => void`; this gives it `(p: { color?: string; width?: number }) => void` [ts-assign-type]
        objects.ts:10:51: error: this function returns a number or `{ color?: string; width?: number }`; this gives it `{ colour: string }` [ts-assign-type]
        objects.ts:11:79: error: this function returns `{ color?: string; width?: number }`; this gives it `{ [key: string]: string; colour: string }` [ts-assign-type]
        objects.ts:12:63: error: this function returns `{ color?: string; width?: number } & { size?: number }`; this gives it `{ colour: string }` [ts-assign-type]
        objects.ts:13:63: error: this function returns `{ color?: string; width?: number }`; this gives it `{ toString: () => string }` [ts-assign-type]
        objects.ts:14:57: error: this function returns `{ color?: string; width?: number }`; this gives it `{ colour?: string }` [ts-assign-type]
        objects.ts:15:55: error: `o` is `{ color?: string; width?: number }`; this gives it `{ colour: string }` [ts-assign-type]
        2 files, 12 errors, 0 warnings
        ljos: 12 errors
        """

    # TypeScript 7.0.2: TS2322 at 11 alone. The members are counted over the whole of an intersection, and an
    # index signature is none.
    Scenario: An object type with no member, or with one of them, goes there
      Given the file "objects.ts" without its indentation:
        """ts
        type Paint = { color?: string; width?: number }
        export const some = (v: { width: number; colour: string }): Paint => v
        export const none = (v: {}): Paint => v
        export const keyed = (v: { [key: string]: never }): Paint => v
        export const part = (v: { size: number }): Paint & { size?: number } => v
        export const deep = (v: { p: { b: 2 } }): { p?: { a?: 1 } } & { p?: { b?: 2 } } => v
        export const text = (v: string): string & { unit?: "px" } => v
        export const any = (v: { colour: string }): Paint | { colour: string } => v
        export const all = (v: { colour: string }): { [key: string]: string } => v
        export const empty = (v: { colour: string }): {} => v
        export const wrong = (v: { width: string }): Paint => v
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:11:55: error: this function returns `{ color?: string; width?: number }`; this gives it `{ width: string }`, whose `width` is a string, not a number [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript 7.0.2: TS2559 at 2 to 5 and 7, and TS2322 at 6.
    Scenario: An intersection shares a member by any of its types
      Given the file "objects.ts" without its indentation:
        """ts
        type Tag = { tag: string }
        export const list = (m: number[] & Tag): { none?: string } => m
        export const word = (m: string & Tag): { none?: string } => m
        export const map = (m: Map<string, number> & Tag): { none?: string } => m
        export const call = (m: (() => void) & Tag): { none?: string } => m
        export const type = <T extends Tag>(m: T): { none?: string } => m
        export const more = <T extends Tag>(m: T & { size: number }): { none?: string } => m
        export const own = (m: Map<string, number> & Tag): { none?: string; tag?: string } => m
        export const size = (m: Map<string, number> & Tag): { size?: number } => m
        export const length = (m: number[] & Tag): { length?: number } => m
        export const given = <T extends Tag>(m: T & { size: number }): { size?: number } => m
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:63: error: this function returns `{ none?: string }`; this gives it `number[] & { tag: string }` [ts-assign-type]
        objects.ts:3:61: error: this function returns `{ none?: string }`; this gives it `string & { tag: string }` [ts-assign-type]
        objects.ts:4:73: error: this function returns `{ none?: string }`; this gives it `Map<string, number> & { tag: string }` [ts-assign-type]
        objects.ts:5:67: error: this function returns `{ none?: string }`; this gives it `(() => void) & { tag: string }` [ts-assign-type]
        objects.ts:6:65: error: this function returns `{ none?: string }`; this gives it a `T` [ts-assign-type]
        objects.ts:7:84: error: this function returns `{ none?: string }`; this gives it `T & { size: number }` [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

  Rule: A name a pattern takes has the type the member has where it is read

    # TypeScript 7.0.2: TS2339 at 2 to 13 and 15, TS2532 at 14, and TS2322 at 16 to 18.
    Scenario: A name the value has no member for is refused where the pattern writes it
      Given the file "objects.ts" without its indentation:
        """ts
        type Pen = { a: number; b?: string }
        export const none = (p: Pen): number => { const { a, size } = p; return a }
        export const again = (p: Pen): number => { const { a, "size": s = 1 } = p; return a }
        export const deep = (p: { pen: Pen }): number => { const { pen: { a, size } } = p; return a }
        export const given = ({ a, size }: Pen): number => a
        export const each = (l: Pen[]): number[] => l.map(({ a, size }) => a)
        export const loop = (l: Pen[]): void => { for (const { a, size } of l) { void a } }
        export const put = (p: Pen): number => { let a = 0; ({ a, size: a } = p); return a }
        export const maybe = (p: Pen | undefined): number => { const { a } = p; return 1 }
        export const nil = (p: Pen | undefined): number => { const { a } = p; return 1 }
        export const known = (u: unknown): number => { const { a } = u; return 1 }
        export const some = (p: Pen | { a: string }): number => { const { a, b } = p; return 1 }
        export const empty = (): number => { const { a } = {}; return 1 }
        export const nothing = (p: Pen | undefined): number => { const {} = p; return 1 }
        export const text = (s: string): number => { const { length, size } = s; return length }
        export const typed = (p: Pen): string => { const { a } = p; return a }
        export const part = (s: string): string => { const { length } = s; return length }
        export const own = <T extends Pen>(p: T): string => { const { a } = p; return a }
        export const fine = (p: Pen): void => { const { a, b, toString } = p; void a }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:54: error: `size` has no type: `{ a: number; b?: string }` has no member of that name [ts-no-any]
        objects.ts:3:55: error: `size` has no type: `{ a: number; b?: string }` has no member of that name [ts-no-any]
        objects.ts:4:70: error: `size` has no type: `{ a: number; b?: string }` has no member of that name [ts-no-any]
        objects.ts:5:28: error: `size` has no type: `{ a: number; b?: string }` has no member of that name [ts-no-any]
        objects.ts:6:57: error: `size` has no type: `{ a: number; b?: string }` has no member of that name [ts-no-any]
        objects.ts:7:59: error: `size` has no type: `{ a: number; b?: string }` has no member of that name [ts-no-any]
        objects.ts:8:59: error: `size` has no type: `{ a: number; b?: string }` has no member of that name [ts-no-any]
        objects.ts:9:64: error: `a` has no type: the value taken apart may be undefined: compare it with `undefined` first [ts-no-any]
        objects.ts:10:62: error: `a` has no type: the value taken apart may be undefined: compare it with `undefined` first [ts-no-any]
        objects.ts:11:56: error: `a` has no type: the value taken apart is unknown: decode it with a type guard first [ts-no-any]
        objects.ts:12:70: error: `b` has no type: `{ a: string }` has no member of that name [ts-no-any]
        objects.ts:13:46: error: `a` has no type: `{}` has no member of that name [ts-no-any]
        objects.ts:14:64: error: the value taken apart may be undefined: compare it with `undefined` first [ts-assign-type]
        objects.ts:15:62: error: `size` has no type: a string has no member of that name [ts-no-any]
        objects.ts:16:61: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:17:68: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:18:72: error: this function returns a string; this gives it a number [ts-assign-type]
        2 files, 17 errors, 0 warnings
        ljos: 17 errors
        """

    # TypeScript 7.0.2: TS2322 at 9 to 14 and 16, and TS2339 at 15. A member a literal beside it in the
    # expression leaves out is `undefined`, and what is written on a parameter is what its default goes into.
    Scenario: A default stands in for what a value leaves out
      Given the file "objects.ts" without its indentation:
        """ts
        type Pen = { a?: number; b: string }
        export const one = (p?: Pen): number => { const { a = 1 } = p ?? {}; return a }
        export const two = (c: boolean): number => { const { a = 1 } = c ? {} : { a: 2 }; return a }
        export const three = (p: Pen): number => { let a = 0; ({ a = 1 } = p); return a }
        export const four = (p: { q?: { b?: number } }): number => { const { q: { b = 1 } = {} } = p; return b }
        export const five = ({ a = 1 } = {}): number => a
        export const six = (): void => { for (const { a = 1 } of [{}, { a: 2 }]) { void a } }
        export const seven = (): 2 => { const { a = 2 } = {}; return a }
        export const eight = (): 2 => { let { a = 2 } = {}; return a }
        export const nine = (p?: Pen): string => { const { a = 1 } = p ?? {}; return a }
        export const ten = (p: Pen): string => { const { a = "x" } = p; return a }
        export const written = ({ a = 1 }: { a?: 3 }): number => a
        export const part = ({ a = "x" }: Pen): number => a
        export const left = (p?: Pen): string => { const { b } = p || {}; return b }
        export const lacks = (p: { b: string }): string => { const { a = 1 } = p; return p.b }
        export const inner = (p: { q?: { b: number } }): string => { const { q: { b } = {} } = p; return b }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:9:53: error: this function returns `2`; this gives it `number` [ts-assign-type]
        objects.ts:10:71: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:11:65: error: this function returns a string; this gives it a number or a string [ts-assign-type]
        objects.ts:12:27: error: `a` is `3`; this gives it `1` [ts-assign-type]
        objects.ts:13:24: error: `a` is a number; this gives it a string [ts-assign-type]
        objects.ts:14:67: error: this function returns a string; this gives it a string or undefined [ts-assign-type]
        objects.ts:15:62: error: `a` has no type: `{ b: string }` has no member of that name [ts-no-any]
        objects.ts:16:91: error: this function returns a string; this gives it a number or undefined [ts-assign-type]
        2 files, 8 errors, 0 warnings
        ljos: 8 errors
        """

    # TypeScript 7.0.2: TS2322 at 2, 5, 6 and 9 to 12 (twice at 12), TS2339 at 3, and TS2700 at 8 and 13. A
    # rest is a new object, whose members may be written.
    Scenario: The rest of a pattern is what its names leave of the value
      Given the file "objects.ts" without its indentation:
        """ts
        type Pen = { a: number; readonly b: number; c?: string; f(): void }
        export const names = (p: Pen): 1 => { const { a, f, ...r } = p; return r }
        export const took = (p: Pen): number => { const { a, ...r } = p; return r.a }
        export const write = (p: Pen): number => { const { a, ...r } = p; r.b = 2; return r.b }
        export const quoted = (p: Pen): 1 => { const { "a": q, ["b"]: s, f, ...r } = p; return r }
        export const each = (p: { a: 1; b: 2 } | { b: 3 }): 1 => { const { b, ...r } = p; return r }
        export const maybe = (p: Pen | undefined): number => { const { ...r } = p; return r.a }
        export const text = (s: string): number => { const { length, ...r } = s; return length }
        export const map = (m: { [key: string]: number }): 1 => { const { a, ...r } = m; return r }
        export const both = (p: { a: 1 } & { b: 2 }): 1 => { const { a, ...r } = p; return r }
        export const given = ({ a, ...r }: Pen): 1 => r
        export const put = (p: { a: 1; b: 2 }): 1 => { let r: { b: 3 }; let a = 1; ({ a, ...r } = p); return r }
        export const known = (u: unknown): number => { const { ...r } = u; return 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:65: error: this function returns `1`; this gives it `{ b: number; c?: string }` [ts-assign-type]
        objects.ts:3:75: error: `a` has no type: `{ b: number; c?: string; f: () => void }` has no member of that name [ts-no-any]
        objects.ts:5:81: error: this function returns `1`; this gives it `{ c?: string }` [ts-assign-type]
        objects.ts:6:83: error: this function returns `1`; this gives it `{ a: 1 } | {}` [ts-assign-type]
        objects.ts:8:65: error: `r` has no type: only an object has a rest, and this is a string [ts-no-any]
        objects.ts:9:82: error: this function returns `1`; this gives it `{ [key: string]: number }` [ts-assign-type]
        objects.ts:10:77: error: this function returns `1`; this gives it `{ b: 2 }` [ts-assign-type]
        objects.ts:11:47: error: this function returns `1`; this gives it `{ b: number; c?: string; f: () => void }` [ts-assign-type]
        objects.ts:12:85: error: `r.b` is `3`; this gives it `2` [ts-assign-type]
        objects.ts:12:95: error: this function returns `1`; this gives it `{ b: 3 }` [ts-assign-type]
        objects.ts:13:59: error: `r` has no type: only an object has a rest, and this is an unknown value [ts-no-any]
        2 files, 11 errors, 0 warnings
        ljos: 11 errors
        """

    # TypeScript 7.0.2: TS2322 at 3, 4, 7 to 13, TS2537 at 5, TS2339 at 6, 8 and 12, and TS2493 at 10.
    Scenario: A pattern's key is a name, a number or a value, as an index is
      Given the file "objects.ts" without its indentation:
        """ts
        type Pen = { a: number; b: string; 1: boolean }
        const a = "a"
        export const by = (p: Pen): string => { const { [a]: v } = p; return v }
        export const either = (p: Pen, k: "a" | "b"): boolean => { const { [k]: v } = p; return v }
        export const text = (p: Pen, k: string): number => { const { [k]: v } = p; return 1 }
        export const none = (p: Pen): number => { const { ["d"]: v } = p; return 1 }
        export const digit = (p: Pen): string => { const { 1: v } = p; return v }
        export const digits = (p: Pen): number => { const { "1": v, 2: w } = p; return v }
        export const list = (l: number[]): string => { const { 0: v, length } = l; return length }
        export const past = (l: [number, string]): boolean => { const { 1: v, 2: w } = l; return v }
        export const map = (m: { [key: string]: number }, k: string): string => { const { [k]: v } = m; return v }
        export const put = (p: Pen): string => { let v = 0; ({ [a]: v, ["d"]: v } = p); return v }
        export const own = <T extends Pen, K extends keyof T>(p: T, k: K): string => { const { [k]: v } = p; return v }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:63: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:4:82: error: this function returns a boolean; this gives it a string or a number [ts-assign-type]
        objects.ts:5:63: error: `k` has no type: `{ a: number; b: string; 1: boolean }` has no index signature of string keys [ts-no-any]
        objects.ts:6:52: error: `d` has no type: `{ a: number; b: string; 1: boolean }` has no member of that name [ts-no-any]
        objects.ts:7:64: error: this function returns a string; this gives it a boolean [ts-assign-type]
        objects.ts:8:61: error: `2` has no type: `{ a: number; b: string; 1: boolean }` has no member `2`, nor an index signature of its keys [ts-no-any]
        objects.ts:8:73: error: this function returns a number; this gives it a boolean [ts-assign-type]
        objects.ts:9:76: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:10:71: error: `2` is past the end: `[number, string]` has no element at index 2 [ts-index-undefined]
        objects.ts:10:83: error: this function returns a boolean; this gives it a string [ts-assign-type]
        objects.ts:11:97: error: this function returns a string; this gives it a number or undefined [ts-assign-type]
        objects.ts:12:65: error: `d` has no type: `{ a: number; b: string; 1: boolean }` has no member of that name [ts-no-any]
        objects.ts:12:81: error: this function returns a string; this gives it a number [ts-assign-type]
        2 files, 13 errors, 0 warnings
        ljos: 13 errors
        """

  Rule: An object type and an interface declare each of their members once

    # TypeScript 7.0.2: TS2300 at each key on 1 to 5, 7 and 8, naming the first as it is written, and TS2374 at
    # each index signature on 6. At the second key on 1 and on 5 it says TS2717 as well, which is not said here.
    Scenario: A property declared twice is refused at each of its declarations
      Given the file "objects.ts" without its indentation:
        """ts
        export interface Row { id: string; id: number }
        export type Named = { "a-b": string; "a-b": string }
        export type Numbered = { 0x10: string; 16: string; "16": string }
        export type Bracketed = { ["x"]: string; x: string; [`x`]: string }
        export type Iterated = { [Symbol.iterator]: string; [Symbol.iterator]: number }
        export type Keyed = { [k: string]: number; [name: string]: number }
        export const inner = (row: { deep: { id: string; id: string } }): string => row.deep.id
        export interface Loose { (): void; id: string; id: string }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:24: error: Duplicate identifier 'id'. [ts-duplicate-member]
        objects.ts:1:36: error: Duplicate identifier 'id'. [ts-duplicate-member]
        objects.ts:2:23: error: Duplicate identifier '"a-b"'. [ts-duplicate-member]
        objects.ts:2:38: error: Duplicate identifier '"a-b"'. [ts-duplicate-member]
        objects.ts:3:26: error: Duplicate identifier '0x10'. [ts-duplicate-member]
        objects.ts:3:40: error: Duplicate identifier '0x10'. [ts-duplicate-member]
        objects.ts:3:52: error: Duplicate identifier '0x10'. [ts-duplicate-member]
        objects.ts:4:27: error: Duplicate identifier '["x"]'. [ts-duplicate-member]
        objects.ts:4:42: error: Duplicate identifier '["x"]'. [ts-duplicate-member]
        objects.ts:4:53: error: Duplicate identifier '["x"]'. [ts-duplicate-member]
        objects.ts:5:26: error: Duplicate identifier '[Symbol.iterator]'. [ts-duplicate-member]
        objects.ts:5:53: error: Duplicate identifier '[Symbol.iterator]'. [ts-duplicate-member]
        objects.ts:6:23: error: Duplicate index signature for type 'string'. [ts-duplicate-member]
        objects.ts:6:44: error: Duplicate index signature for type 'string'. [ts-duplicate-member]
        objects.ts:7:38: error: Duplicate identifier 'id'. [ts-duplicate-member]
        objects.ts:7:50: error: Duplicate identifier 'id'. [ts-duplicate-member]
        objects.ts:8:36: error: Duplicate identifier 'id'. [ts-duplicate-member]
        objects.ts:8:48: error: Duplicate identifier 'id'. [ts-duplicate-member]
        2 files, 18 errors, 0 warnings
        ljos: 18 errors
        """

    # TypeScript 7.0.2: TS2300 at each key of 1 to 5.
    Scenario: A property beside a method or an accessor of its name is refused
      Given the file "objects.ts" without its indentation:
        """ts
        export type Mixed = { size: number; size(): number }
        export type Method = { size(): number; readonly size?: number }
        export type Read = { get size(): number; get size(): number }
        export type Kept = { size: number; get size(): number }
        export type Called = { get size(): number; size(): number }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:23: error: Duplicate identifier 'size'. [ts-duplicate-member]
        objects.ts:1:37: error: Duplicate identifier 'size'. [ts-duplicate-member]
        objects.ts:2:24: error: Duplicate identifier 'size'. [ts-duplicate-member]
        objects.ts:2:49: error: Duplicate identifier 'size'. [ts-duplicate-member]
        objects.ts:3:26: error: Duplicate identifier 'size'. [ts-duplicate-member]
        objects.ts:3:46: error: Duplicate identifier 'size'. [ts-duplicate-member]
        objects.ts:4:22: error: Duplicate identifier 'size'. [ts-duplicate-member]
        objects.ts:4:40: error: Duplicate identifier 'size'. [ts-duplicate-member]
        objects.ts:5:28: error: Duplicate identifier 'size'. [ts-duplicate-member]
        objects.ts:5:44: error: Duplicate identifier 'size'. [ts-duplicate-member]
        2 files, 10 errors, 0 warnings
        ljos: 10 errors
        """

    # TypeScript 7.0.2: TS2322 at 6, 9, 11 and 12, and TS2540 at 8. An accessor is a property of the type its
    # getter gives, and with no setter a readonly one; a method with two signatures goes where either does.
    Scenario: Overloads of a method are one member, and so are a getter and its setter
      Given the file "objects.ts" without its indentation:
        """ts
        export interface Shape { at(x: number): string; at(name: string): number }
        export type Sized = { get size(): number; set size(value: number) }
        export type Beside = { x: string; "X": string; 1: string; "1.0": string }
        export const size = (of: Sized): number => of.size
        export const grow = (of: Sized): void => { of.size = of.size + 1 }
        export const wrong = (of: Sized): string => of.size
        export const read = (of: { get size(): number }): number => of.size
        export const kept = (of: { get size(): number }): void => { of.size = 1 }
        export const taken = (of: { set size(value: number) }): string => of.size
        export const both = (of: Shape): { at(x: number): string } => of
        export const other = (of: Shape): { at(x: boolean): string } => of
        export const made: Sized = { size: "1" }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:6:45: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:8:64: error: `size` is readonly: build a new object with the value it should have [ts-readonly]
        objects.ts:9:67: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:11:65: error: this function returns `{ at: (x: boolean) => string }`; this gives it `Shape`, whose `at` is `((x: number) => string) & ((name: string) => number)`, not a function [ts-assign-type]
        objects.ts:12:30: error: `made.size` is a number; this gives it a string [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript 7.0.2: TS2300 at each key on 5 to 10, TS2717 at 12:26, TS2322 at 13 and 14 and TS2339 at 15.
    Scenario: A constant's key declares the member it names
      Given the file "keys.ts" without its indentation:
        """ts
        export const imported = "there"
        """
      And the file "objects.ts" without its indentation:
        """ts
        import { imported } from "./keys.ts"
        const key = "x"
        const at = 1
        const names = { own: "own" } as const
        export type One = { [key]: number; x: string }
        export type Two = { x: string; [key]: number }
        export type Three = { [key](): number; [key]: string }
        export type Four = { [at]: number; 1: string; "1": string }
        export interface Five { [names.own]: number; own: string }
        export interface Six { [imported]: number; there: string }
        export interface Seven { [key]: number }
        export interface Seven { [key]: string }
        export const read = (of: Seven): string => of.x
        export const there = (of: { [imported]: number }): string => of.there
        export const none = (of: { [key]: number }): number => of.y
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:21: error: Duplicate identifier 'x'. [ts-duplicate-member]
        objects.ts:5:36: error: Duplicate identifier 'x'. [ts-duplicate-member]
        objects.ts:6:21: error: Duplicate identifier 'x'. [ts-duplicate-member]
        objects.ts:6:32: error: Duplicate identifier 'x'. [ts-duplicate-member]
        objects.ts:7:23: error: Duplicate identifier '[key]'. [ts-duplicate-member]
        objects.ts:7:40: error: Duplicate identifier '[key]'. [ts-duplicate-member]
        objects.ts:8:22: error: Duplicate identifier '1'. [ts-duplicate-member]
        objects.ts:8:36: error: Duplicate identifier '1'. [ts-duplicate-member]
        objects.ts:8:47: error: Duplicate identifier '1'. [ts-duplicate-member]
        objects.ts:9:25: error: Duplicate identifier 'own'. [ts-duplicate-member]
        objects.ts:9:46: error: Duplicate identifier 'own'. [ts-duplicate-member]
        objects.ts:10:24: error: Duplicate identifier 'there'. [ts-duplicate-member]
        objects.ts:10:44: error: Duplicate identifier 'there'. [ts-duplicate-member]
        objects.ts:12:26: error: Subsequent property declarations must have the same type. Property '[key]' must be of type 'number', but here has type 'string'. [ts-duplicate-member]
        objects.ts:13:44: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:14:62: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:15:59: error: `y` has no type: `{ x: number }` has no member of that name [ts-no-any]
        3 files, 17 errors, 0 warnings
        ljos: 17 errors
        """

  Rule: The library's utility types make the object types TypeScript says

    # TypeScript: TS2322 at 1, 3 and 6, TS2741 at 2 and 4; 5, 7 and 8 are accepted.
    Scenario: A Record has a member for each key, or an index signature
      Given the file "objects.ts" without its indentation:
        """ts
        export const counts: Record<string, number> = { a: "x" }
        export const pair: Record<"a" | "b", number> = { a: 1 }
        export const byIndex: Record<number, string> = { 0: 1 }
        export const none: Record<"a", number> = {}
        const read: Record<string, number> = { a: 1 }
        export const first: number = read["a"]
        export const fine: Record<string, { x: number }> = { a: { x: 1 } }
        export const both: Record<"a" | "b", number> = { a: 1, b: 2 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:49: error: `counts.a` is a number; this gives it a string [ts-assign-type]
        objects.ts:2:14: error: `pair.b` is a number, and this leaves it out [ts-assign-type]
        objects.ts:3:50: error: `byIndex.0` is a string; this gives it a number [ts-assign-type]
        objects.ts:4:14: error: `none.a` is a number, and this leaves it out [ts-assign-type]
        objects.ts:6:14: error: `read["a"]` may be undefined, as the object may not have the key: check it first [ts-index-undefined]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 2, TS2375 at 4, TS2741 at 5, TS2540 at 8; 3, 6 and 7 are accepted.
    Scenario: Partial, Required and Readonly change each member's modifiers
      Given the file "objects.ts" without its indentation:
        """ts
        type Point = { x: number; y: number }
        export const part: Partial<Point> = { x: "s" }
        export const empty: Partial<Point> = {}
        export const unset: Partial<Point> = { x: undefined }
        export const whole: Required<{ x?: number; y?: number }> = { x: 1 }
        export const full: Required<{ x?: number }> = { x: 1 }
        const frozen: Readonly<Point> = { x: 1, y: 2 }
        export function move(): void { frozen.x = 2 }
        export const count: number = frozen.y
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:39: error: `part.x` is a number or undefined; this gives it a string [ts-assign-type]
        objects.ts:4:14: error: `x` is optional: leave it out rather than set it to undefined [ts-optional-exact]
        objects.ts:5:14: error: `whole.y` is a number, and this leaves it out [ts-assign-type]
        objects.ts:8:39: error: `x` is readonly: build a new object with the value it should have [ts-readonly]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2322 at 1, TS2339 at 4; 2 and 3 are accepted.
    Scenario: Partial and Required of an array change what its elements may be
      Given the file "objects.ts" without its indentation:
        """ts
        export const kept: Required<(number | undefined)[]> = [1, undefined]
        export const loose: Partial<number[]> = [1, undefined]
        export const fixed: Required<readonly number[]> = [1]
        export function grow(): void { fixed.push(2) }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:59: error: `kept[1]` is a number; this gives it undefined [ts-assign-type]
        objects.ts:4:38: error: `push` changes the array, and it is a readonly number[]: build a new one [ts-readonly]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2322 at 2, 5, 6, 7 and 8, TS2353 at 3; 4 and 9 are accepted.
    Scenario: Pick and Omit keep members by name, and Exclude, Extract and NonNullable filter a union
      Given the file "objects.ts" without its indentation:
        """ts
        type Point = { x: number; y: number; z: boolean }
        export const picked: Pick<Point, "x" | "z"> = { x: 1, z: 2 }
        export const extra: Pick<Point, "x"> = { x: 1, y: 2 }
        export const left: Omit<Point, "z"> = { x: 1, y: 2 }
        export const wrong: Omit<Point, "z"> = { x: "s", y: 2 }
        export const some: NonNullable<string | undefined> = undefined
        export const kept: Exclude<"a" | "b", "a"> = "a"
        export const found: Extract<"a" | "b" | 1, string> = 1
        export const fine: Exclude<"a" | "b", "a"> = "b"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:55: error: `picked.z` is a boolean; this gives it a number [ts-assign-type]
        objects.ts:3:48: error: `extra` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:5:42: error: `wrong.x` is a number; this gives it a string [ts-assign-type]
        objects.ts:6:14: error: `some` is a string; this gives it undefined [ts-assign-type]
        objects.ts:7:14: error: `kept` is `"b"`; this gives it `"a"` [ts-assign-type]
        objects.ts:8:14: error: `found` is `"a" | "b"`; this gives it `1` [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript: TS2322 at 2 and 6, TS2540 at 4; 3 is accepted.
    Scenario: Pick of a union gives each key what any member of the union gives it
      Given the file "objects.ts" without its indentation:
        """ts
        type Shape = { kind: "a"; x?: number; readonly y: string } | { kind: "b"; x: string; y: string }
        export const wrong: Pick<Shape, "x" | "y"> = { x: true, y: "" }
        export const some: Pick<Shape, "x" | "y"> = { y: "" }
        export function move(): void { some.y = "b" }
        type Mixed = { [key: string]: number } | { a: string }
        export const either: Pick<Mixed, "a"> = { a: true }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:48: error: `wrong.x` is a string or a number or undefined; this gives it a boolean [ts-assign-type]
        objects.ts:4:37: error: `y` is readonly: build a new object with the value it should have [ts-readonly]
        objects.ts:6:43: error: `either.a` is a string or a number; this gives it a boolean [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2322 at 3 and 8, TS2741 at 5 and 7; 4 and 6 are accepted.
    Scenario: Pick of an array keeps the array's members by name
      Given the file "objects.ts" without its indentation:
        """ts
        const xs: number[] = [1]
        const rs: readonly number[] = [1]
        export const pushed: Pick<string[], "push"> = xs
        export const both: Pick<number[], "push" | "length"> = xs
        export const first: Pick<number[], 0> = xs
        export const sized: Pick<readonly number[], "length"> = xs
        export const frozen: Pick<number[], "push"> = rs
        export const shaped: Pick<number[], "length"> = { length: "a" }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `pushed` is `{ push: (...rest: string[]) => number }`; this gives it a number[] [ts-assign-type]
        objects.ts:5:14: error: `first` is `{ 0: number }`; this gives it a number[] [ts-assign-type]
        objects.ts:7:14: error: `frozen` is `{ push: (...rest: number[]) => number }`; this gives it a readonly number[] [ts-assign-type]
        objects.ts:8:51: error: `shaped.length` is a number; this gives it a string [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2322 at 5, 7, 9, 10, 12, 13 and 16, TS2741 at 6 and 11; 8, 14 and 15 are accepted.
    Scenario: keyof names an object type's keys, which Record, Pick and Omit read
      Given the file "objects.ts" without its indentation:
        """ts
        type O = { a: number; b: string }
        type S = { [k: string]: number; a: number }
        type N = { [k: number]: string; a: number; b: boolean }
        type U = { a: number } | { a: string; b: number }
        export const all: Record<keyof O, boolean> = { a: true, b: 1 }
        export const half: Record<keyof O, boolean> = { a: true }
        export const picked: Pick<O, keyof O> = { a: 1, b: 2 }
        export const odd: Omit<S, "a"> = { x: 1, a: 2 }
        export const text: Omit<S, "a"> = { x: "s" }
        export const kept: Omit<N, "a"> = { b: true, 0: 1 }
        export const lost: Omit<N, "a"> = { 0: "x" }
        export const key: keyof O = "c"
        export const shared: keyof U = "b"
        export const wide: keyof S = 3
        export function read(o: O, k: keyof O): number | string { return o[k] }
        export function named(k: keyof S): string { return k }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:57: error: `all.b` is a boolean; this gives it a number [ts-assign-type]
        objects.ts:6:14: error: `half.b` is a boolean, and this leaves it out [ts-assign-type]
        objects.ts:7:49: error: `picked.b` is a string; this gives it a number [ts-assign-type]
        objects.ts:9:37: error: `text.x` is a number; this gives it a string [ts-assign-type]
        objects.ts:10:46: error: `kept.0` is a string; this gives it a number [ts-assign-type]
        objects.ts:11:14: error: `lost.b` is a boolean, and this leaves it out [ts-assign-type]
        objects.ts:12:14: error: `key` is `"a" | "b"`; this gives it `"c"` [ts-assign-type]
        objects.ts:13:14: error: `shared` is `"a"`; this gives it `"b"` [ts-assign-type]
        objects.ts:16:45: error: this function returns a string; this gives it a string or a number [ts-assign-type]
        2 files, 9 errors, 0 warnings
        ljos: 9 errors
        """

    # TypeScript: TS2741 at 7 and 10; 4 is accepted. Omit keeps each member whose key no index of
    # the type covers and that it does not name: a string names no symbol's member, a symbol index
    # covers each symbol's member and a number index each member named by a number, as tsc's
    # `Exclude<keyof T, K>` reads them.
    Scenario: Omit leaves out a member an index of the type covers, and keeps a symbol's member a string names
      Given the file "objects.ts" without its indentation:
        """ts
        type W = { [Symbol.dispose](): void }
        type S = { [k: number]: unknown; [Symbol.dispose](): void }
        declare const kept: Omit<S, "[Symbol.dispose]">
        export const named: W = kept
        type SI = { [k: symbol]: () => void; [Symbol.dispose](): void }
        declare const si: Omit<SI, "x">
        export const symbolic: W = si
        type NI = { [k: number]: string; 0: "zero"; name: "n" }
        declare const ni: Omit<NI, "x">
        export const zero: { 0: "zero" } = ni
        export const name: { name: "n" } = ni
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:7:14: error: `symbolic.[Symbol.dispose]` is a function, and this leaves it out [ts-assign-type]
        objects.ts:10:14: error: `zero.0` is a string, and this leaves it out [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2322 at 3, 5 and 10; 2, 6, 8 and 9 are accepted.
    Scenario: keyof names a key written as a number by that number
      Given the file "objects.ts" without its indentation:
        """ts
        type K = keyof { 0: string }
        export const k1: K = 0
        export const k2: K = "0"
        type Q = keyof { "0": string }
        export const q1: Q = 0
        export const q2: Q = "0"
        type M = keyof { 1: string; b: number }
        export const m1: M = 1
        export const m2: M = "b"
        export const m3: M = "1"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `k2` is `0`; this gives it `"0"` [ts-assign-type]
        objects.ts:5:14: error: `q1` is `"0"`; this gives it `0` [ts-assign-type]
        objects.ts:10:14: error: `m3` is `"b" | 1`; this gives it `"1"` [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2322 at 1, 5, 8 and 10; 2, 3, 4, 6, 7 and 9 are accepted.
    Scenario: keyof an array is a number and the library's names, and of a tuple its places too
      Given the file "objects.ts" without its indentation:
        """ts
        export const k: keyof string[] = "nope"
        export const k2: keyof string[] = "length"
        export const k3: keyof string[] = 3
        export const k4: keyof string[] = "push"
        export const k5: keyof readonly string[] = "push"
        export const k6: keyof readonly string[] = "at"
        export const t1: keyof [number, string] = "1"
        export const t2: keyof [number, string] = "2"
        export const t3: keyof [number, string] = 5
        export const t4: keyof [number, ...string[]] = "1"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:14: error: `k` is `keyof string[]`; this gives it `"nope"` [ts-assign-type]
        objects.ts:5:14: error: `k5` is `keyof readonly string[]`; this gives it `"push"` [ts-assign-type]
        objects.ts:8:14: error: `t2` is `keyof [number, string]`; this gives it `"2"` [ts-assign-type]
        objects.ts:10:14: error: `t4` is `keyof [number, ...string[]]`; this gives it `"1"` [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript 7.0.2: TS2322 at 1:14, 2:14, 3:14, 4:46, 5:14, 6:14, 7:14. The other lines are
    # accepted.
    Scenario: keyof an array is named as it is written, and a long union is cut
      Given the file "objects.ts" without its indentation:
        """ts
        export const key: keyof string[] = true
        export const fixed: keyof readonly string[] = true
        export const pair: keyof [number, string] = true
        export const held: { k: keyof string[] } = { k: true }
        export const listed: (keyof string[])[] = true
        export const some: Exclude<keyof string[], "at"> = true
        export const names: keyof { a: 1; b: 2 } = true
        export const good: keyof string[] = "length"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:14: error: `key` is `keyof string[]`; this gives it `true` [ts-assign-type]
        objects.ts:2:14: error: `fixed` is `keyof readonly string[]`; this gives it `true` [ts-assign-type]
        objects.ts:3:14: error: `pair` is `keyof [number, string]`; this gives it `true` [ts-assign-type]
        objects.ts:4:46: error: `held.k` is `number | "at" | "concat" | "copyWithin" | "entries" | "every" | "fill" | "filter" | "find" | "findIndex" | "findLast" | "findLastIndex" | "flat" | "flatMap" | "forEach" | "includes" | ... 23 more ... | "with"`; this gives it `true` [ts-assign-type]
        objects.ts:5:14: error: `listed` is a (keyof string[])[]; this gives it a boolean [ts-assign-type]
        objects.ts:6:14: error: `some` is `number | "concat" | "copyWithin" | "entries" | "every" | "fill" | "filter" | "find" | "findIndex" | "findLast" | "findLastIndex" | "flat" | "flatMap" | "forEach" | "includes" | ... 23 more ... | "with"`; this gives it `true` [ts-assign-type]
        objects.ts:7:14: error: `names` is `"a" | "b"`; this gives it `true` [ts-assign-type]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    # TypeScript: TS2322 at 3, 6 and 8; 1, 2, 4, 5 and 7 are accepted.
    Scenario: keyof a union keeps a key one member has where the other's index signature takes it
      Given the file "objects.ts" without its indentation:
        """ts
        export const u1: keyof (number[] | { 0: string }) = 0
        export const u2: keyof ({ 0: string } | number[]) = 0
        export const u3: keyof (number[] | { 0: string }) = 1
        export const u4: keyof (string[] | { [k: string]: number }) = "at"
        export const u5: keyof ({ [k: string]: number } | string[]) = "at"
        export const u6: keyof ({ [k: string]: number } | string[]) = "nope"
        export const u7: keyof ({ [k: string]: number } | { a: 1 }) = "a"
        export const u8: keyof ({ [k: string]: number } | { a: 1 }) = "b"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `u3` is `0`; this gives it `1` [ts-assign-type]
        objects.ts:6:14: error: `u6` is `number | "at" | "concat" | "copyWithin" | "entries" | "every" | "fill" | "filter" | "find" | "findIndex" | "findLast" | "findLastIndex" | "flat" | "flatMap" | "forEach" | "includes" | ... 23 more ... | "with"`; this gives it `"nope"` [ts-assign-type]
        objects.ts:8:14: error: `u8` is `"a"`; this gives it `"b"` [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2322 at 3, TS2741 at 4; 2 is accepted.
    Scenario: Omit of never keeps every member
      Given the file "objects.ts" without its indentation:
        """ts
        type Point = { x: number; y: number }
        export const all: Omit<Point, never> = { x: 1, y: 2 }
        export const five: Omit<Point, never> = 5
        export const half: Omit<Point, never> = { x: 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `five` is `{ x: number; y: number }`; this gives it a number [ts-assign-type]
        objects.ts:4:14: error: `half.y` is a number, and this leaves it out [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2322 at 2 and 4; 1 and 3 are accepted.
    Scenario: Exclude and Extract read a boolean as `true | false`
      Given the file "objects.ts" without its indentation:
        """ts
        export const yes: Extract<boolean, true> = true
        export const no: Exclude<boolean, true> = true
        export const fine: Exclude<boolean, true> = false
        export const mixed: Extract<boolean | "s", true | "s"> = false
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:14: error: `no` is `false`; this gives it `true` [ts-assign-type]
        objects.ts:4:14: error: `mixed` is `"s" | true`; this gives it `false` [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2322 at 1, 2 and 3 (each type is `never`).
    Scenario: A filter that leaves nothing of a union is never, which holds no value
      Given the file "objects.ts" without its indentation:
        """ts
        export const none: Exclude<"a", "a"> = "a"
        export const nothing: NonNullable<undefined> = undefined
        export const gone: Extract<"a" | "b", number> = "a"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:14: error: `none` is never; this gives it a string [ts-assign-type]
        objects.ts:2:14: error: `nothing` is never; this gives it undefined [ts-assign-type]
        objects.ts:3:14: error: `gone` is never; this gives it a string [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2322 at 2 and 3; 4 and 5 are accepted.
    Scenario: NonNullable of unknown is any value but null and undefined
      Given the file "objects.ts" without its indentation:
        """ts
        type Some = NonNullable<unknown>
        export const none: Some = undefined
        export const nothing: Some = null
        export const one: Some = 1
        export const text: Some = "a"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:14: error: `none` is an unknown value that is not null or undefined; this gives it undefined [ts-assign-type]
        objects.ts:3:30: error: `null` is not a value here: a value that may be missing is optional (`?`) [ts-no-null]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

  Rule: An index signature's key may be a template literal type, symbol, or a union of them

    # TypeScript: TS2322 at 2, 5, 6, 7, 8 and 9, TS2353 at 3, TS2418 at 12; 4, 10 and 11 are accepted.
    Scenario: A key is checked against the index signatures whose key types it is of
      Given the file "objects.ts" without its indentation:
        """ts
        type Data = { [key: `data-${string}`]: string }
        export const data: Data = { "data-x": 1 }
        export const other: Data = { other: "y" }
        const set: Data = { "data-a": "a" }
        export const read: string = set["data-z"]
        export const handlers: { x: number; [key: `on${string}`]: () => void } = { x: 1, onHover: 2 }
        export const ends: { [key: `a${string}b`]: number } = { axb: "s", ab: 1 }
        export const ids: { [key: number | `id-${number}`]: number } = { 0: 1, "id-1": "x" }
        export const both: { [key: string | number]: number } = { a: "s" }
        export const fine: { [key: `id-${number}`]: number } = { "id-1": 1, "id-2.5": 2 }
        export const marked: { [key: symbol]: number } = { [Symbol.dispose]: 1 }
        export const wrongMark: { [key: symbol]: number } = { [Symbol.dispose]: "s" }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:29: error: `data.data-x` is a string; this gives it a number [ts-assign-type]
        objects.ts:3:30: error: `other` is `{ [key: `data-${string}`]: string }`, which has no `other` [ts-assign-type]
        objects.ts:5:14: error: `set["data-z"]` may be undefined, as the object may not have the key: check it first [ts-index-undefined]
        objects.ts:6:82: error: `handlers.onHover` is a function; this gives it a number [ts-assign-type]
        objects.ts:7:57: error: `ends.axb` is a number; this gives it a string [ts-assign-type]
        objects.ts:8:72: error: `ids.id-1` is a number; this gives it a string [ts-assign-type]
        objects.ts:9:59: error: `both.a` is a number; this gives it a string [ts-assign-type]
        objects.ts:12:55: error: `wrongMark.[Symbol.dispose]` is a number; this gives it a string [ts-assign-type]
        2 files, 8 errors, 0 warnings
        ljos: 8 errors
        """

    # TypeScript reads a key against a template once, left to right: a hole runs to where the text
    # after it is first found, a hole with another right after it takes one character, and a
    # `${number}` hole holds what `+text` reads as a finite number, white space around it too.
    # TypeScript: TS2353 at 3, 5, 6 and 7; 2, 4 and 8 are accepted.
    Scenario: A key is read against a template once, left to right, as TypeScript reads it
      Given the file "objects.ts" without its indentation:
        """ts
        type Dashed = { [key: `${string}-${number}`]: number }
        export const near: Dashed = { "a-1": 1 }
        export const far: Dashed = { "a-b-1": 1 }
        export const padded: { [key: `id-${number}`]: number } = { "id- 42": 1 }
        export const empty: { [key: `id-${number}`]: number } = { "id-": 1 }
        export const huge: { [key: `id-${number}`]: number } = { "id-1e400": 1 }
        export const pair: { [key: `${string}${string}x`]: number } = { x: 1 }
        export const blank: { [key: `${string}${string}`]: number } = { "": 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:30: error: `far` is `{ [key: `${string}-${number}`]: number }`, which has no `a-b-1` [ts-assign-type]
        objects.ts:5:59: error: `empty` is `{ [key: `id-${number}`]: number }`, which has no `id-` [ts-assign-type]
        objects.ts:6:58: error: `huge` is `{ [key: `id-${number}`]: number }`, which has no `id-1e400` [ts-assign-type]
        objects.ts:7:65: error: `pair` is `{ [key: `${string}${string}x`]: number }`, which has no `x` [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2322 at 8, 10 and 12; 9 and 11 are accepted.
    Scenario: A key two index signatures cover is both of theirs, and a template covers the templates whose keys are of it
      Given the file "objects.ts" without its indentation:
        """ts
        type Data = { [key: `data-${string}`]: string }
        type Numbered = { [key: `data-${number}`]: number }
        interface Wide { [key: `data-${string}`]: number }
        type Both = { [key: `data-${string}`]: number; [key: `${string}-x`]: number | string }
        const data: Data = {}
        const wide: Wide = {}
        const both: Both = {}
        both["data-x"] = "wrong"
        export const read: number | undefined = both["data-x"]
        export const fromData: Numbered = data
        export const fromWide: Numbered = wide
        export const spelt: Record<string, number> = { "[Symbol.dispose]": "wrong" }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:8:1: error: `both["data-x"]` is a number; this gives it a string [ts-assign-type]
        objects.ts:10:14: error: `fromData` is `{ [key: `data-${number}`]: number }`; this gives it `{ [key: `data-${string}`]: string }` [ts-assign-type]
        objects.ts:12:48: error: `spelt.[Symbol.dispose]` is a number; this gives it a string [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2322 at 4, 5, 7 and 9; 10 is accepted.
    Scenario: A key two index signatures cover reads as what both give it, in whichever order they are written
      Given the file "objects.ts" without its indentation:
        """ts
        type T = { [key: `k${number}`]: "b" }
        type S = { [key: `k${string}`]: string; [key: `k${number}`]: "b" | "c" }
        type R = { [key: `k${number}`]: "b" | "c"; [key: `k${string}`]: string }
        export const fromS = (s: S): T => s
        export const fromR = (r: R): T => r
        type Data = { [key: `data-${string}`]: string | boolean; [key: `data-${string}-x`]: "a" | boolean }
        export const fromData = (d: Data): { [key: `data-${string}-x`]: boolean } => d
        type Meet = { [key: `data-${string}`]: string | number; [key: `${string}-x`]: "a" | boolean }
        export const meet = (m: Meet): "b" | undefined => m["data-x"]
        export const met = (m: Meet): "a" | undefined => m["data-x"]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:35: error: this function returns `{ [key: `k${number}`]: "b" }`; this gives it `{ [key: `k${string}`]: string; [key: `k${number}`]: "b" | "c" }` [ts-assign-type]
        objects.ts:5:35: error: this function returns `{ [key: `k${number}`]: "b" }`; this gives it `{ [key: `k${number}`]: "b" | "c"; [key: `k${string}`]: string }` [ts-assign-type]
        objects.ts:7:78: error: this function returns `{ [key: `data-${string}-x`]: boolean }`; this gives it `{ [key: `data-${string}`]: string | boolean; [key: `data-${string}-x`]: "a" | boolean }` [ts-assign-type]
        objects.ts:9:51: error: this function returns `"b" | undefined`; this gives it `"a" | undefined` [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2322 at 2 and 4.
    Scenario: A symbol's member and a string key spelt like it are two members
      Given the file "objects.ts" without its indentation:
        """ts
        const both = { "[Symbol.dispose]": "text", [Symbol.dispose](): void {} }
        export const text: number = both["[Symbol.dispose]"]
        const merged = Object.assign({ "[Symbol.dispose]": "text" }, { [Symbol.dispose](): void {} })
        export const kept: number = merged["[Symbol.dispose]"]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:14: error: `text` is a number; this gives it a string [ts-assign-type]
        objects.ts:4:14: error: `kept` is a number; this gives it a string [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2741 at 2; 4 is accepted.
    Scenario: A symbol's member does not satisfy a string key spelt like it
      Given the file "objects.ts" without its indentation:
        """ts
        const held = { [Symbol.dispose]() {} }
        export const spelt = held satisfies { "[Symbol.dispose]": () => void }
        const named = { "[Symbol.dispose]": () => {} }
        export const symbolic = named satisfies { "[Symbol.dispose]": () => void }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:27: error: this is to satisfy `{ "[Symbol.dispose]": () => void }`; it has no `[Symbol.dispose]` [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2322 at 5:33, 6:31, 7:31 and 10:46, each at the member's key, where the checker
    # says it too; 11 is accepted.
    Scenario: A key named by an alias of symbol or of a template is the key the alias names
      Given the file "objects.ts" without its indentation:
        """ts
        type Mark = symbol
        type Keys = symbol | `data-${string}`
        interface Marked { [key: Mark]: number }
        type Either = { [key: Keys]: number }
        export const marked: Marked = { [Symbol.dispose]() {} }
        export const data: Either = { "data-a": "s" }
        export const both: Either = { [Symbol.dispose]() {}, "data-b": 1 }
        type Data = `data-${string}`
        type Named = { [key: Data | `id-${number}`]: string }
        export const named: Named = { "data-x": "a", "id-1": 2 }
        export const fine: Either = { [Symbol.dispose]: 1, "data-c": 2 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:33: error: `marked.[Symbol.dispose]` is a number; this gives it a function [ts-assign-type]
        objects.ts:6:31: error: `data.data-a` is a number; this gives it a string [ts-assign-type]
        objects.ts:7:31: error: `both.[Symbol.dispose]` is a number; this gives it a function [ts-assign-type]
        objects.ts:10:46: error: `named.id-1` is a string; this gives it a number [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2411 at 2, 4 and 7; 8 and 9 are accepted.
    Scenario: A member an interface has or inherits is held to each index signature it has or inherits
      Given the file "objects.ts" without its indentation:
        """ts
        interface Base { [key: string]: number }
        interface Derived extends Base { bad: string }
        interface Named { bad: string }
        interface Keyed extends Named { [key: string]: number }
        interface Left { bad: string }
        interface Right { [key: string]: number }
        interface Both extends Left, Right {}
        interface Fine extends Base { good: number }
        interface Again extends Derived {}
        export type All = Derived | Keyed | Both | Fine | Again
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:34: error: `bad` is a string, and every string key of this object type is a number [ts-assign-type]
        objects.ts:4:33: error: `bad` is a string, and every string key of this object type is a number [ts-assign-type]
        objects.ts:7:11: error: `bad` is a string, and every string key of this object type is a number [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2322 at 2; 4 is accepted.
    Scenario: A generic is told what each key a template covers reads, and Object.values lists no symbol's member
      Given the file "objects.ts" without its indentation:
        """ts
        function first<T>(values: { [key: `data-${string}`]: T }): T[] { return Object.values(values) }
        export const firsts: string[] = first({ "data-a": 1 })
        const mark: { [key: symbol]: string; a: number } = { a: 1 }
        export const values: number[] = Object.values(mark)
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:14: error: `firsts` is a string[]; this gives it a number[] [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2322 at 6 and 7; 5 is accepted.
    Scenario: A generic is told what a string index reads where a number or template key is wanted
      Given the file "objects.ts" without its indentation:
        """ts
        function first<T>(values: { [key: string]: T }): T[] { return Object.values(values) }
        function read<T>(o: { [key: number]: T }): T[] { return Object.values(o) }
        function readData<T>(o: { [key: `data-${string}`]: T }): T[] { return Object.values(o) }
        const strings: { [key: string]: number } = {}
        export const firsts: number[] = first({ a: 1 })
        export const a: string[] = read(strings)
        export const b: string[] = readData(strings)
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:6:14: error: `a` is a string[]; this gives it a number[] [ts-assign-type]
        objects.ts:7:14: error: `b` is a string[]; this gives it a number[] [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2322 at 3, 4, 5 and 6, TS1360 at 7; 1, 2 and 8 are accepted.
    Scenario: An array goes where a number index or a `${number}` one is wanted, and is a tuple only where a member 0 is
      Given the file "objects.ts" without its indentation:
        """ts
        export const plain: { [key: `${number}`]: number } = [1]
        export const both: { [key: number]: number; [key: `${number}`]: 1 | 2 } = [2]
        export const outside: { [key: number]: number; [key: `${number}`]: 1 | 2 } = [3]
        export const wrong: { [key: `${number}`]: string } = [1]
        export const named: { [key: `a${number}`]: number } = [1]
        export const sized: { [key: number]: number; length: 1 } = [1]
        export const held = [1] satisfies { [key: `${number}`]: number; length: 1 }
        export const tuple: { [key: `${number}`]: number; 0: number; length: 1 } = [1]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `outside` is `{ [key: number]: number; [key: `${number}`]: 1 | 2 }`; this gives it a 3[] [ts-assign-type]
        objects.ts:4:14: error: `wrong` is `{ [key: `${number}`]: string }`; this gives it a number[] [ts-assign-type]
        objects.ts:5:14: error: `named` is `{ [key: `a${number}`]: number }`; this gives it a number[] [ts-assign-type]
        objects.ts:6:14: error: `sized` is `{ [key: number]: number; length: 1 }`; this gives it a number[] [ts-assign-type]
        objects.ts:7:25: error: this is to satisfy `{ [key: `${number}`]: number; length: 1 }`; it is a number[] [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 4, 5 and 9, TS2741 at 8; 2, 3 and 7 are accepted.
    Scenario: A key two template indexes cover reads as an intersection of what they give
      Given the file "objects.ts" without its indentation:
        """ts
        type Both = { [key: `a${string}`]: `x${string}`; [key: `${string}b`]: `${string}y` }
        export function ends(both: Both): `${string}y` { return both["ab"] ?? "y" }
        export function starts(both: Both): `x${string}` { return both["ab"] ?? "x" }
        export function other(both: Both): `z${string}` { return both["ab"] ?? "z" }
        export function one(both: Both): `${string}y` { return both["ac"] ?? "y" }
        type Named = { [key: `a${string}`]: { x: number }; [key: `${string}b`]: { y: string } }
        export function named(of: Named): string { return of["ab"]?.y ?? "" }
        export function lone(of: Named): { y: string } | undefined { return of["ac"] }
        export const half: Named = { ab: { x: 1 } }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:51: error: this function returns a string of `z${string}`; this gives it a string or a string of `x${string}` & `${string}y` [ts-assign-type]
        objects.ts:5:49: error: this function returns a string of `${string}y`; this gives it a string or a string of `x${string}` [ts-assign-type]
        objects.ts:8:62: error: this function returns `{ y: string }` or undefined; this gives it `{ x: number }` or undefined [ts-assign-type]
        objects.ts:9:30: error: `half.ab.y` is a string, and this leaves it out [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS1337 at 1, 2, 6, 9, 10 and 11, TS2322 at 3, 4 and 7; 5 is accepted. The object type
    # keeps its other members.
    Scenario: An index signature's key is no literal and no type parameter
      Given the file "objects.ts" without its indentation:
        """ts
        export const marks: { [k: "a" | "b"]: number } = { a: 1 }
        type One = { [k: "a" | "c"]: number; b: string }
        export const one: One = 5
        export const two: One = { b: 1 }
        export const three: One = { b: "x" }
        type Mixed = { [k: number | "b"]: number }
        export const mixed: Mixed = { 1: "x" }
        type Lit = "a" | "b"
        interface Named { [k: Lit]: number }
        export function of<T extends string>(v: { [k: T]: number }): void {}
        type Shut = { readonly [k: "a" | 1]: number }
        export type All = Named | Shut
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:24: error: an index signature's key is no literal and no type parameter: write `Record<"a" | "b", number>`, which has a member for each [ts-forbidden]
        objects.ts:2:15: error: an index signature's key is no literal and no type parameter: write `Record<"a" | "c", number>`, which has a member for each [ts-forbidden]
        objects.ts:3:14: error: `one` is `{ b: string }`; this gives it a number [ts-assign-type]
        objects.ts:4:27: error: `two.b` is a string; this gives it a number [ts-assign-type]
        objects.ts:6:17: error: an index signature's key is no literal and no type parameter: write `Record<number | "b", number>`, which has a member for each [ts-forbidden]
        objects.ts:7:31: error: `mixed.1` is a number; this gives it a string [ts-assign-type]
        objects.ts:9:20: error: an index signature's key is no literal and no type parameter: write `Record<Lit, number>`, which has a member for each [ts-forbidden]
        objects.ts:10:44: error: an index signature's key is no literal and no type parameter: write `Record<T, number>`, which has a member for each [ts-forbidden]
        objects.ts:11:25: error: an index signature's key is no literal and no type parameter: write `Readonly<Record<"a" | 1, number>>`, which has a member for each [ts-forbidden]
        2 files, 9 errors, 0 warnings
        ljos: 9 errors
        """

    # TypeScript: TS1337 at 1, 2, 3, 5, 6 and 7, TS2322 at 7, 9 and 10; 4 and 8 are accepted. The object
    # type keeps its other members.
    Scenario: An index signature's key waits for no type parameter
      Given the file "objects.ts" without its indentation:
        """ts
        export function bare<T extends string>(at: T, x: { [k: T]: number }) { return x }
        export function holed<T extends string>(at: T, x: { [k: `x${T}`]: number; b: string }) { return x.b }
        export function cased<T extends string>(at: T, x: { [k: Uppercase<T>]: number }) { return x }
        export function either<T extends string>(at: T, x: { [k: string | `x${T}`]: number }) { return x }
        export function inner<T extends string>(at: T, x: { readonly [k: `x${Lowercase<T>}`]: number }) { return x }
        export function keys<T extends object>(at: T, x: { [k: keyof T]: number }) { return x }
        export function open<T>(at: T, x: { [k: `x${T}`]: number }) { return x }
        export function value<T extends string>(at: T, x: { [k: `x${string}`]: T }) { return x }
        const b: number = holed("a", { b: "b" })
        holed("a", { b: 1 })
        export const count = 1
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:53: error: an index signature's key is no literal and no type parameter: write `Record<T, number>`, which has a member for each [ts-forbidden]
        objects.ts:2:54: error: an index signature's key is no literal and no type parameter: write `Record<`x${T}`, number>`, which has a member for each [ts-forbidden]
        objects.ts:3:54: error: an index signature's key is no literal and no type parameter: write `Record<Uppercase<T>, number>`, which has a member for each [ts-forbidden]
        objects.ts:5:63: error: an index signature's key is no literal and no type parameter: write `Readonly<Record<`x${Lowercase<T>}`, number>>`, which has a member for each [ts-forbidden]
        objects.ts:6:53: error: an index signature's key is no literal and no type parameter: write `Record<keyof T, number>`, which has a member for each [ts-forbidden]
        objects.ts:7:38: error: an index signature's key is no literal and no type parameter: write `Record<`x${T}`, number>`, which has a member for each [ts-forbidden]
        objects.ts:7:45: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is a `T` [ts-assign-type]
        objects.ts:9:7: error: `b` is a number; this gives it a string [ts-assign-type]
        objects.ts:10:14: error: `x.b` is a string; this gives it a number [ts-assign-type]
        2 files, 9 errors, 0 warnings
        ljos: 9 errors
        """

    # TypeScript: TS1337 at 1, 2 and 3, TS2322 at 4. The type keeps its other members.
    Scenario: The type parameter of a generic alias or interface is no index signature's key
      Given the file "objects.ts" without its indentation:
        """ts
        export type Bare<T extends string> = { [k: T]: number }
        export type Holed<T extends string> = { [k: `x${T}`]: number; b: string }
        export interface Face<T extends string> { [k: T]: number; a: number }
        export const holed: Holed<"a"> = { b: 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:41: error: an index signature's key is no literal and no type parameter: write `Record<T, number>`, which has a member for each [ts-forbidden]
        objects.ts:2:42: error: an index signature's key is no literal and no type parameter: write `Record<`x${T}`, number>`, which has a member for each [ts-forbidden]
        objects.ts:3:44: error: an index signature's key is no literal and no type parameter: write `Record<T, number>`, which has a member for each [ts-forbidden]
        objects.ts:4:36: error: `holed.b` is a string; this gives it a number [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS1268 at 1 and 2; 3 is accepted.
    Scenario: An index signature's key is a string, a number, a symbol or a template
      Given the file "objects.ts" without its indentation:
        """ts
        type Flag = { [k: string | boolean]: number }
        type Either = { [k: string | undefined]: number }
        type Wide = { [k: string | number]: number }
        export type All = Flag | Either | Wide
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:16: error: an index signature's key is `string`, `number`, `symbol` or a template literal type; this is a string or a boolean [ts-forbidden]
        objects.ts:2:18: error: an index signature's key is `string`, `number`, `symbol` or a template literal type; this is a string or undefined [ts-forbidden]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript 7.0.2: TS2411 at 3:40, 5:52, 6:47; TS2322 at 8:31. The other lines are accepted.
    Scenario: A member written as a bare number is under no template index signature
      Given the file "objects.ts" without its indentation:
        """ts
        interface Rows { [k: `${number}`]: number }
        export interface Bare extends Rows { 1: boolean }
        export interface Quoted extends Rows { "1": boolean }
        export interface Own { [k: `1${string}`]: number; 1: boolean }
        export interface Text { [k: `1${string}`]: number; "1": boolean }
        export interface Every { [k: string]: number; 1: boolean }
        export const bare: Rows = { 1: "x" }
        export const quoted: Rows = { "1": "x" }
        const held = { 1: "x" }
        export const given: Rows = held
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:40: error: `1` is a boolean, and every `${number}` key of this object type is a number [ts-assign-type]
        objects.ts:5:52: error: `1` is a boolean, and every `1${string}` key of this object type is a number [ts-assign-type]
        objects.ts:6:47: error: `1` is a boolean, and every string key of this object type is a number [ts-assign-type]
        objects.ts:8:31: error: `quoted.1` is a number; this gives it a string [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

  Rule: A value of an intersection is of each of its types

    # TypeScript: TS2322 at 4, 5, 7, 9, 12 and 13, TS2353 at 8 and TS2345 at 11; 6, 10
    # and 14 are accepted.
    Scenario: A value given to an intersection has what each of its types wants
      Given the file "objects.ts" without its indentation:
        """ts
        type A = { a: number }
        type B = { b: string }
        type Both = A & B
        export const half: Both = { a: 1 }
        export const wrong: Both = { a: 1, b: 2 }
        export const whole: Both = { a: 1, b: "x" }
        export const bare: A & B = 5
        export const more: A & B = { a: 1, b: "x", c: 2 }
        export const shapes: { x: number } & { y: string } = { x: 1 }
        export function take(both: Both): string { return both.b }
        take({ b: "x" })
        export function give(a: A): Both { return a }
        export const list: Both[] = [{ a: 1, b: "x" }, { b: "y" }]
        export const back: A = whole
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:14: error: `half.b` is a string, and this leaves it out [ts-assign-type]
        objects.ts:5:36: error: `wrong.b` is a string; this gives it a number [ts-assign-type]
        objects.ts:7:14: error: `bare` is `{ a: number } & { b: string }`; this gives it a number [ts-assign-type]
        objects.ts:8:44: error: `more` is `{ a: number } & { b: string }`, which has no `c` [ts-assign-type]
        objects.ts:9:14: error: `shapes.y` is a string, and this leaves it out [ts-assign-type]
        objects.ts:11:6: error: `both.a` is a number, and this leaves it out [ts-assign-type]
        objects.ts:12:36: error: this function returns `{ a: number } & { b: string }`; this gives it `{ a: number }`, which has no `b` [ts-assign-type]
        objects.ts:13:48: error: `list[1].a` is a number, and this leaves it out [ts-assign-type]
        2 files, 8 errors, 0 warnings
        ljos: 8 errors
        """

    # TypeScript: TS2322 at 5, 6, 9 and 14, TS2339 at 7, TS2540 at 12; 4, 8 and 10 are accepted. A member is
    # readonly, or may be missing, only where it is so in each. No value is of both types of `Off`.
    Scenario: A member of more than one type of an intersection is of each of theirs
      Given the file "objects.ts" without its indentation:
        """ts
        interface I { readonly i: number; both: string | number }
        interface J { i: number; both: number | boolean; maybe?: string }
        type Met = I & J
        export const met = (m: Met): number => m.both
        export const wrong = (m: Met): string => m.both
        export const maybe = (m: Met): string => m.maybe
        export const none = (m: Met): number => m.other
        export const set = (m: Met): void => { m.i = 2 }
        export const key: keyof Met = "c"
        export const named: keyof Met = "maybe"
        type Kept = { readonly r: number } & { readonly r: number; s: 1 }
        export const held = (k: Kept): void => { k.r = 2 }
        type Off = { on: "a" } & { on: "b" }
        export const off: Off = { on: "a" }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:42: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:6:42: error: this function returns a string; this gives it a string or undefined [ts-assign-type]
        objects.ts:7:43: error: `other` has no type: `I & J` has no member of that name [ts-no-any]
        objects.ts:9:14: error: `key` is `"both" | "i" | "maybe"`; this gives it `"c"` [ts-assign-type]
        objects.ts:12:44: error: `r` is readonly: build a new object with the value it should have [ts-readonly]
        objects.ts:14:27: error: `off.on` is never; this gives it a string [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript: TS2322 at 4; 3 and 5 are accepted. A member that is a literal in both tells the types
    # apart, so no value is of the two; one that is not only holds no value itself.
    Scenario: An intersection is never where a literal member tells its types apart
      Given the file "objects.ts" without its indentation:
        """ts
        type Off = { on: "a" } & { on: "b" }
        type Both = { on: string } & { on: number }
        export const never = (x: Off): never => x
        export const still = (x: Both): never => x
        export const member = (x: Both): never => x.on
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:42: error: this function returns never; this gives it `{ on: string } & { on: number }` [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2322 at 13 to 18; 3 to 12 are accepted.
    Scenario: A string, a function or an array beside types that a literal member tells apart is never
      Given the file "objects.ts" without its indentation:
        """ts
        type A = { kind: "a" }
        type B = { kind: "b" }
        export const text = (x: string & A & B): number => x
        export const call = (x: (() => void) & A & B): never => x
        export const list = (x: number[] & A & B): never => x
        export const pair = (x: [number, string] & A & B): never => x
        export const map = (x: Map<string, number> & A & B): never => x
        export const held = <T>(x: T & A & B): never => x
        export const bound = <T extends A>(x: T & B): never => x
        export const either = (x: (string & A & B) | number): number => x
        export const own = (x: string & { length: "a" }): never => x
        export const places = (x: [1] & [2]): never => x
        export const one = (x: string & A): never => x
        export const wide = (x: string & { at: number } & { at: string }): never => x
        export const maybe = (x: string & { k?: "a" } & { k?: "b" }): never => x
        export const sized = (x: string & { length: 5 }): never => x
        export const still = <T extends A | B>(x: T & B): never => x
        export const plain = (s: string): string & A & B => s
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:13:46: error: this function returns never; this gives it `string & { kind: "a" }` [ts-assign-type]
        objects.ts:14:77: error: this function returns never; this gives it `string & { at: number } & { at: string }` [ts-assign-type]
        objects.ts:15:72: error: this function returns never; this gives it `string & { k?: "a" } & { k?: "b" }` [ts-assign-type]
        objects.ts:16:60: error: this function returns never; this gives it `string & { length: 5 }` [ts-assign-type]
        objects.ts:17:60: error: this function returns never; this gives it `T & { kind: "b" }` [ts-assign-type]
        objects.ts:18:53: error: this function returns `string & { kind: "a" } & { kind: "b" }`; this gives it a string [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript: TS2322 at 9 to 14; 1 to 8 are accepted. DECISION: the checker does not type
    # `Set`, `RegExp` and `Error`, so 6 to 8 are let by and not found to be never.
    Scenario: A library value beside a type that one of its own members cannot meet is never
      Given the file "objects.ts" without its indentation:
        """ts
        export const bytes = (x: Uint8Array & { byteLength: "a" }): never => x
        export const buffer = (x: ArrayBuffer & { byteLength: "a" }): never => x
        export const symbol = (x: symbol & { description: 5 }): never => x
        export const map = (x: Map<string, number> & { size: "a" }): never => x
        export const request = (x: Request & { url: 5 }): never => x
        export const set = (x: Set<string> & { size: "a" }): never => x
        export const pattern = (x: RegExp & { source: 5 }): never => x
        export const error = (x: Error & { message: 5 }): never => x
        export const sized = (x: Uint8Array & { byteLength: 5 }): never => x
        export const told = (x: symbol & { description: "a" }): never => x
        export const wide = (x: Uint8Array & { byteLength: string }): never => x
        export const method = (x: Uint8Array & { slice: 5 }): never => x
        export const then = (x: Promise<number> & { then: 5 }): never => x
        export const two = (x: Uint8Array & Map<string, number>): never => x
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:9:68: error: this function returns never; this gives it `Uint8Array & { byteLength: 5 }` [ts-assign-type]
objects.ts:10:66: error: this function returns never; this gives it `symbol & { description: "a" }` [ts-assign-type]
objects.ts:11:72: error: this function returns never; this gives it `Uint8Array & { byteLength: string }` [ts-assign-type]
objects.ts:12:64: error: this function returns never; this gives it `Uint8Array & { slice: 5 }` [ts-assign-type]
objects.ts:13:66: error: this function returns never; this gives it `Promise<number> & { then: 5 }` [ts-assign-type]
objects.ts:14:68: error: this function returns never; this gives it `Uint8Array & Map<string, number>` [ts-assign-type]
2 files, 6 errors, 0 warnings
ljos: 6 errors
        """

    # TypeScript: TS2322 at 2, 3, 10 and the second of 15, TS2375 at 12 and 13, and TS2412 at the
    # first of 15; the rest is accepted.
    Scenario: A member that only one type of an intersection makes optional may be left unset
      Given the file "objects.ts" without its indentation:
        """ts
        type M = { k?: 5 } & { k: number | undefined }
        export const wide = (x: symbol & { description?: 5 }): never => x
        export const both = (x: { k?: "a" } & { k: 5 | undefined }): never => x
        export const symbol = (x: symbol & { description: 5 }): never => x
        export const plain = (x: { k?: "a" } & { k: 5 }): never => x
        export const text = (x: string & { length?: "a" }): never => x
        export const list = (x: number[] & { length?: "a" | undefined }): never => x
        export const said = (x: symbol & { description?: 5 }): undefined => x.description
        export const none = (x: { k?: 5 } & { k: string | undefined }): undefined => x.k
        export const some = (x: { k?: 5 } & { k: unknown }): number => x.k
        export const given = (v: { k: 5 }): M => v
        export const gone = (v: { k: undefined }): M => v
        export const made: M = { k: undefined }
        export const kept: M = { k: 5 }
        export function set(m: M): void { m.k = 5; m.k = undefined; m["k"] = undefined }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:2:65: error: this function returns never; this gives it `symbol & { description?: 5 }` [ts-assign-type]
objects.ts:3:71: error: this function returns never; this gives it `{ k?: "a" } & { k: 5 | undefined }` [ts-assign-type]
objects.ts:10:64: error: this function returns a number; this gives it a number or undefined [ts-assign-type]
objects.ts:12:49: error: this function returns `{ k?: 5 } & { k: number | undefined }`; this gives it `{ k: undefined }`, whose `k` is `undefined`, not `5` [ts-assign-type]
objects.ts:13:14: error: `made.k` is `5`; this gives it `undefined` [ts-assign-type]
objects.ts:15:44: error: `k` is optional: leave it out rather than set it to undefined [ts-optional-exact]
objects.ts:15:61: error: `m["k"]` is `5`; this gives it `undefined` [ts-assign-type]
2 files, 7 errors, 0 warnings
ljos: 7 errors
        """

    # TypeScript: TS2412 at 2, 3 and 6, TS2322 at the other two of 3; 4, 5 and 7 are accepted.
    Scenario: A union takes undefined for a member only where each of its types is declared to, an intersection too
      Given the file "objects.ts" without its indentation:
        """ts
        type M = { k?: 5 } & { k: number | undefined }
        export function one(m: M | { k: 5 }): void { m.k = undefined }
        export function other(m: { k: 5 } | M): void { m.k = undefined; [m.k] = [undefined]; m["k"] = undefined }
        export function takes(m: M | { k: 5 }): void { m.k = 5 }
        export function wide(m: M | { k: number | undefined }): void { m.k = undefined }
        export function param<T extends M>(m: T): void { m.k = undefined }
        export function kept(m: M): number { m.k ??= 5; return m.k }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:2:46: error: `k` is optional: leave it out rather than set it to undefined [ts-optional-exact]
objects.ts:3:48: error: `k` is optional: leave it out rather than set it to undefined [ts-optional-exact]
objects.ts:3:66: error: `k` is optional: leave it out rather than set it to undefined [ts-optional-exact]
objects.ts:3:86: error: `m["k"]` is `5`; this gives it `undefined` [ts-assign-type]
objects.ts:6:50: error: `k` is optional: leave it out rather than set it to undefined [ts-optional-exact]
2 files, 5 errors, 0 warnings
ljos: 5 errors
        """

    # TypeScript: TS2339 at each line but 13 to 15 and 18, which is TS18048.
    Scenario: A never has no member to read or to write
      Given the file "objects.ts" without its indentation:
        """ts
        type A = { kind: "a", at: number }
        type B = { kind: "b", at: number }
        export const kind = (x: A & B): string => x.kind
        export const text = (x: string & A & B): number => x.length
        export const bound = <T extends { k: "a" }>(x: T & { k: "b" }): string => x.k
        export const plain = (x: never): number => x.at
        export const maybe = (x: A & B): number | undefined => x?.at
        export const link = (x: never): string => x.a?.b
        export const given = (x: A & B) => `${x.at}`
        export const inner = (x: { p: never }): number => x.p.q
        export const write = (x: A & B): void => { x.at = "a" }
        export const step = (x: never): void => { x.at++ }
        export const left = (x: "a" | "b"): number => {
          if (x === "a") { return 1 }
          if (x === "b") { return 2 }
          return x.length
        }
        export const said = (x: undefined): number => x.at
        export const listed = (x: never): void => { [x.at] = [1] }
        export const taken = (x: A & B): void => { ({ a: x.at } = { a: 1 }) }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:3:45: error: `kind` has no type: `x` is never: no value is of its type [ts-no-any]
objects.ts:4:54: error: `length` has no type: `x` is never: no value is of its type [ts-no-any]
objects.ts:5:77: error: `k` has no type: `x` is never: no value is of its type [ts-no-any]
objects.ts:6:46: error: `at` has no type: `x` is never: no value is of its type [ts-no-any]
objects.ts:7:59: error: `at` has no type: `x` is never: no value is of its type [ts-no-any]
objects.ts:8:45: error: `a` has no type: `x` is never: no value is of its type [ts-no-any]
objects.ts:9:41: error: `at` has no type: `x` is never: no value is of its type [ts-no-any]
objects.ts:10:55: error: `q` has no type: `x.p` is never: no value is of its type [ts-no-any]
objects.ts:11:46: error: `at` has no type: `x` is never: no value is of its type [ts-no-any]
objects.ts:12:45: error: `at` has no type: `x` is never: no value is of its type [ts-no-any]
objects.ts:16:12: error: `length` has no type: `x` is never: no value is of its type [ts-no-any]
objects.ts:18:47: error: `x` may be undefined: compare it with `undefined` first [ts-assign-type]
objects.ts:19:48: error: `at` has no type: `x` is never: no value is of its type [ts-no-any]
objects.ts:20:52: error: `at` has no type: `x` is never: no value is of its type [ts-no-any]
2 files, 14 errors, 0 warnings
ljos: 14 errors
        """

    # TypeScript: TS2349 at 3 to 6, TS2488 at 7, 8, 10 to 13, 16 and 17, TS2504 at 9, TS2698 at 14,
    # TS2700 at 15.
    Scenario: A never is not called, gone over or spread
      Given the file "objects.ts" without its indentation:
        """ts
        type A = { kind: "a", at: number }
        type B = { kind: "b", at: number }
        export const called = (x: (() => void) & A & B): void => { x() }
        export const plain = (x: never): void => { x() }
        export const maybe = (x: never): void => { x?.() }
        export const key = (x: never): void => { x["at"]() }
        export const list = (x: number[] & A & B): void => { for (const y of x) { console.log(y) } }
        export const each = (x: never): void => { for (const y of x) { console.log(y) } }
        export const wait = async (x: never): Promise<void> => { for await (const y of x) { console.log(y) } }
        export const pass = function* (x: never) { yield* x }
        export const taken = (x: never): string => { const [q] = x; return q }
        export const over = (x: never): string => { let q = ""; [q] = x; return q }
        export const given = (x: never): number => Math.max(...x)
        export const spread = (x: A & B) => ({ ...x })
        export const rest = (x: A & B) => { const { ...y } = x; return y }
        export const five = (x: number): string => { const [q] = x; return q }
        export const lone = (x: { a: 1 }): string => { const [q] = x; return q }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:3:60: error: `x` has no type: it is never: no value is of its type [ts-no-any]
objects.ts:4:44: error: `x` has no type: it is never: no value is of its type [ts-no-any]
objects.ts:5:44: error: `x` has no type: it is never: no value is of its type [ts-no-any]
objects.ts:6:42: error: `x["at"]` has no type: it is never: no value is of its type [ts-no-any]
objects.ts:7:70: error: `for…of` goes over an array, a string or a generator; this gives it `number[] & { kind: "a"; at: number } & { kind: "b"; at: number }` [ts-assign-type]
objects.ts:8:59: error: `for…of` goes over an array, a string or a generator; this gives it never [ts-assign-type]
objects.ts:9:80: error: `for await` goes over an array, a string or a generator; this gives it never [ts-assign-type]
objects.ts:10:51: error: `yield*` goes over an array, a string or a generator; this gives it never [ts-assign-type]
objects.ts:11:52: error: `[…]` goes over an array, a string or a generator; this gives it never [ts-assign-type]
objects.ts:12:57: error: `[…]` goes over an array, a string or a generator; this gives it never [ts-assign-type]
objects.ts:13:56: error: `...` goes over an array, a string or a generator; this gives it never [ts-assign-type]
objects.ts:14:40: error: `...x` has no type: only an object of a `{ … }` type spreads [ts-no-any]
objects.ts:15:48: error: `y` has no type: only an object has a rest, and this is never [ts-no-any]
objects.ts:16:52: error: `[…]` goes over an array, a string or a generator; this gives it a number [ts-assign-type]
objects.ts:17:54: error: `[…]` goes over an array, a string or a generator; this gives it `{ a: 1 }` [ts-assign-type]
2 files, 15 errors, 0 warnings
ljos: 15 errors
        """

    # TypeScript: TS2322 at 10 to 12, 14 and 15.
    Scenario: What a never gives by a key or a pattern is never, and goes anywhere
      Given the file "objects.ts" without its indentation:
        """ts
        type A = { kind: "a", at: number }
        type B = { kind: "b", at: number }
        export const key = (x: A & B): string => x["at"]
        export const none = (x: never): string => x["none"]
        export const taken = (x: A & B): string => { const { at } = x; return at }
        export const deep = (x: never): string => { const { a: { b } } = x; return b }
        export const either = (x: string | (A & B)): number => x.length
        export const items = (x: number[] & A & B): string[] => [...x]
        export const text = (x: never): string => `${x}`
        export const write = (x: A & B): void => { x["at"] = 5 }
        export const add = (x: A & B): void => { x["at"] += 1 }
        export const named = (x: never): void => { x["none"] = 5 }
        export const step = (x: A & B): void => { x["at"]++ }
        export const target = (x: A & B): void => { [x["at"]] = [1] }
        export const keyed = (x: A & B, k: "at" | "kind"): void => { x[k] = 5 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:10:44: error: `x["at"]` is never; this gives it a number [ts-assign-type]
objects.ts:11:42: error: `x["at"]` is never; this gives it a number [ts-assign-type]
objects.ts:12:44: error: `x["none"]` is never; this gives it a number [ts-assign-type]
objects.ts:14:46: error: `x["at"]` is never; this gives it a number [ts-assign-type]
objects.ts:15:62: error: `x[k]` is never; this gives it a number [ts-assign-type]
2 files, 5 errors, 0 warnings
ljos: 5 errors
        """

    # TypeScript accepts every line. DECISION: a member the API leaves out is refused in a pattern
    # over a `never` too, as `x.prototype` is.
    Scenario: A pattern over a never names no member the API leaves out
      Given the file "objects.ts" without its indentation:
        """ts
        type Off = { k: "a" } & { k: "b" }
        export const proto = (x: never): void => { const { __proto__: p } = x }
        export const type = (x: never): void => { const { prototype: p } = x }
        export const key = (x: never): void => { const { ["__proto__"]: p } = x }
        export const deep = (x: never): void => { const { a: { prototype: p } } = x }
        export const off = (x: Off): void => { const { __proto__: p } = x }
        export const taken = ({ __proto__: p }: never): void => {}
        export function set(x: never): void { let p = 0; ({ prototype: p } = x) }
        export const other = (x: never): number => { const { a, constructor: b, valueOf: c } = x; return a }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:2:52: error: `__proto__` is not in Ljós's API: write a function that takes the object [ts-forbidden]
objects.ts:3:51: error: `prototype` is not in Ljós's API: write a function that takes the object [ts-forbidden]
objects.ts:4:51: error: `__proto__` is not in Ljós's API: write a function that takes the object [ts-forbidden]
objects.ts:5:56: error: `prototype` is not in Ljós's API: write a function that takes the object [ts-forbidden]
objects.ts:6:48: error: `__proto__` is not in Ljós's API: write a function that takes the object [ts-forbidden]
objects.ts:7:25: error: `__proto__` is not in Ljós's API: write a function that takes the object [ts-forbidden]
objects.ts:8:53: error: `prototype` is not in Ljós's API: write a function that takes the object [ts-forbidden]
2 files, 7 errors, 0 warnings
ljos: 7 errors
        """

    # TypeScript: TS2322 at 4, 5, 6, 9 and 12; 3 and 8 are accepted.
    Scenario: An intersection with a union is the union of what each of its types makes
      Given the file "objects.ts" without its indentation:
        """ts
        type Shape = { kind: "a"; a: number } | { kind: "b"; b: string }
        type Named = Shape & { id: number }
        export const one: Named = { kind: "a", a: 1, id: 1 }
        export const two: Named = { kind: "b", b: "x" }
        export const three: Named = { kind: "a", a: "x", id: 1 }
        export const five: Named = 5
        export function read(named: Named): number {
          if (named.kind === "a") return named.a
          return named.b
        }
        type Maybe = (Shape | undefined) & { id: number }
        export const none: Maybe = undefined
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:14: error: `two` is `{ kind: "a"; a: number } & { id: number }` or `{ kind: "b"; b: string } & { id: number }`; this gives it `{ kind: "b"; b: "x" }` [ts-assign-type]
        objects.ts:5:42: error: `three.a` is a number; this gives it a string [ts-assign-type]
        objects.ts:6:14: error: `five` is `{ kind: "a"; a: number } & { id: number }` or `{ kind: "b"; b: string } & { id: number }`; this gives it a number [ts-assign-type]
        objects.ts:9:3: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:12:14: error: `none` is `{ kind: "a"; a: number } & { id: number }` or `{ kind: "b"; b: string } & { id: number }`; this gives it undefined [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 1, 2, 5, 7 and 9; 3, 4, 8 and 10 are accepted.
    Scenario: A string that is an object type's too, and types that no value is of both of
      Given the file "objects.ts" without its indentation:
        """ts
        export const never: string & number = "x"
        export const literal: string & "a" = "b"
        export const same: string & "a" = "a"
        export const ends: `a${string}` & `${string}b` = "ab"
        export const start: `a${string}` & `${string}b` = "ac"
        type Px = string & { unit: "px" }
        export const plain: Px = "1px"
        export const text = (px: Px): string => px
        export const unit = (px: Px): number => px.unit
        export const long = (px: Px): number => px.length
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:14: error: `never` is never; this gives it a string [ts-assign-type]
        objects.ts:2:14: error: `literal` is `"a"`; this gives it `"b"` [ts-assign-type]
        objects.ts:5:14: error: `start` is a string of `a${string}` & `${string}b`; this gives it a string [ts-assign-type]
        objects.ts:7:14: error: `plain` is `string & { unit: "px" }`; this gives it a string [ts-assign-type]
        objects.ts:9:41: error: this function returns a number; this gives it a string [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 2, 3, 7 and 8, TS2345 at 4; 5 and 9 are accepted.
    Scenario: A function or an array with members of its own is called and gone over as one without
      Given the file "objects.ts" without its indentation:
        """ts
        type Tagged = ((n: number) => string) & { tag: string }
        export const bare: Tagged = (n) => `${n}`
        export const call = (f: Tagged): number => f(1)
        export const wrong = (f: Tagged): string => f("x")
        export const goes = (f: Tagged): ((n: number) => string) => f
        type Listed = number[] & { total: number }
        export const listed: Listed = [1]
        export const first = (l: Listed): string => l.map((n) => n)[0] ?? ""
        export const total = (l: Listed): number => l.total + l.length
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:14: error: `bare` is `((n: number) => string) & { tag: string }`; this gives it a function [ts-assign-type]
        objects.ts:3:44: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:4:47: error: `n` is a number; this gives it a string [ts-assign-type]
        objects.ts:7:14: error: `listed` is `number[] & { total: number }`; this gives it a number[] [ts-assign-type]
        objects.ts:8:45: error: this function returns a string; this gives it a number or a string [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 4 and 6, TS2769 at 5; 2 and 3 are accepted.
    # DECISION: the checker resolves no overloads, so a call of an intersection of several functions
    # is let by, whatever it is given and wherever its result goes (4 and 5). One of a single
    # function is held to that function (6).
    Scenario: A call of an intersection of several functions is let by
      Given the file "objects.ts" without its indentation:
        """ts
        type Told = ((n: number) => string) & ((s: string) => number)
        export const first = (f: Told): string => f(1)
        export const second = (f: Told): number => f("a")
        export const wrong = (f: Told): number => f(1)
        export const neither = (f: Told): string => f(true)
        export const one = (f: ((n: number) => string) & { tag: string }): number => f(1)
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:6:78: error: this function returns a number; this gives it a string [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2322 at 2, 3 and 9, TS7053 at 4, 5, 6, 7 and 10, TS7015 at 12; 13 is accepted.
    Scenario: A key none of an intersection's types has is refused, a function's and a Map's too
      Given the file "objects.ts" without its indentation:
        """ts
        type Named = (() => void) & { a: number }
        export const has = (x: Named): string => x["a"]
        export const own = (x: Named): string => x["length"]
        export const text = (x: Named): unknown => x["c"]
        export const digit = (x: Named): unknown => x[1]
        export const either = (x: Named, k: "a" | "c"): unknown => x[k]
        export const any = (x: Named, k: string): unknown => x[k]
        type Mapped = Map<string, number> & { a: number }
        export const size = (x: Mapped): string => x["size"]
        export const none = (x: Mapped): unknown => x["c"]
        type Listed = string[] & { a: number }
        export const listed = (x: Listed): unknown => x["c"]
        export const first = (x: Listed): string | undefined => x[0]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:42: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:3:42: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:4:44: error: `x["c"]` has no type: `(() => void) & { a: number }` has no member `c`, nor an index signature of its keys [ts-no-any]
        objects.ts:5:45: error: `x[1]` has no type: `(() => void) & { a: number }` has no member `1`, nor an index signature of its keys [ts-no-any]
        objects.ts:6:60: error: `x[k]` has no type: `(() => void) & { a: number }` has no member `c`, nor an index signature of its keys [ts-no-any]
        objects.ts:7:54: error: `x[k]` has no type: `(() => void) & { a: number }` has no index signature of string keys [ts-no-any]
        objects.ts:9:44: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:10:45: error: `x["c"]` has no type: `Map<string, number> & { a: number }` has no member `c`, nor an index signature of its keys [ts-no-any]
        objects.ts:12:49: error: `x["c"]` has no type: `string[]` has no member `c`; index it by a number [ts-no-any]
        2 files, 9 errors, 0 warnings
        ljos: 9 errors
        """

    # TypeScript: TS2322 at 2, 3, 4, 8 and 9, TS2339 at 7 and 11; 5, 6 and 10 are accepted.
    Scenario: A function has the members the language gives it, in an intersection too
      Given the file "objects.ts" without its indentation:
        """ts
        type Named = (() => void) & { a: number }
        export const counted = (x: () => void): string => x.length
        export const named = (x: () => void): number => x.name
        export const text = (x: () => void): number => x.toString()
        export const bound = (x: () => void): unknown => x.bind({})
        export const owns = (x: () => void): unknown => x.hasOwnProperty("a")
        export const none = (x: () => void): unknown => x.c
        export const met = (x: Named): string => x.length
        export const keyed = (x: Named): number => x["name"]
        export const called = (x: Named): unknown => x["call"]
        export const lacks = (x: Named): unknown => x.c
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:51: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:3:49: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:4:48: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:7:51: error: `c` has no type: a function has no member of that name [ts-no-any]
        objects.ts:8:42: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:9:44: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:11:47: error: `c` has no type: `(() => void) & { a: number }` has no member of that name [ts-no-any]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    # TypeScript: TS2322 at 3, 6, 9, 12, 15, 21 and 24; 18 is accepted, as no value is of `K1 & K2`.
    Scenario: An intersection of types that name themselves is worked out to its end
      Given the file "objects.ts" without its indentation:
        """ts
        interface A { self: A; a: number }
        interface B { self: B; b: string }
        export const both = (c: A & B): boolean => c.a
        interface P { q: Q; a: number }
        interface Q { p: P; b: string }
        export const mutual = (c: P & Q): boolean => c.b
        interface L { all: L[]; a: number }
        interface M { all: M[]; b: string }
        export const list = (c: L & M): boolean => c.a
        interface F { of: (f: F) => F; a: number }
        interface G { of: (g: G) => G; b: string }
        export const call = (c: F & G): boolean => c.a
        interface D { self: D; c: boolean }
        type Three = A & B & D
        export const three = (c: Three): string => c.c
        interface K1 { k: "a"; next: K1 }
        interface K2 { k: "b"; next: K2 }
        export const none = (c: K1 & K2): number => c
        interface T1<T> { self: T1<T>; v: T }
        interface T2<T> { self: T2<T>; w: T }
        export const inner = (c: T1<number> & T2<string>): boolean => c.self.self.w
        type R1 = { self: R1; a: number }; type R2 = { self: R2; b: string }
        type R = R1 & R2
        export const alias = (c: R): boolean => c.b
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:44: error: this function returns a boolean; this gives it a number [ts-assign-type]
        objects.ts:6:46: error: this function returns a boolean; this gives it a string [ts-assign-type]
        objects.ts:9:44: error: this function returns a boolean; this gives it a number [ts-assign-type]
        objects.ts:12:44: error: this function returns a boolean; this gives it a number [ts-assign-type]
        objects.ts:15:44: error: this function returns a string; this gives it a boolean [ts-assign-type]
        objects.ts:21:63: error: this function returns a boolean; this gives it a string [ts-assign-type]
        objects.ts:24:41: error: this function returns a boolean; this gives it a string [ts-assign-type]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    # TypeScript: TS2322 at 4, 5 and 12; 3 and 6 to 11 are accepted. The two orders are two types to it, written
    # as they are, and hold the same values.
    Scenario: The types of an intersection in another order hold the same values
      Given the file "objects.ts" without its indentation:
        """ts
        interface A { a: number }
        interface B { b: string }
        export const back = (x: A & B): B & A => x
        export const first = (x: A & B): number => x
        export const last = (x: B & A): number => x
        export const map = (m: Map<string, A & B>): Map<string, B & A> => m
        export const keyed = (m: Map<A & B, number>): Map<B & A, number> => m
        export const list = (m: (A & B)[]): (B & A)[] => m
        export const later = (m: Promise<A & B>): Promise<B & A> => m
        export const held = (m: Map<string, { v: (A & B)[] }>): Map<string, { v: (B & A)[] }> => m
        export const call = (m: (v: A & B) => A & B): ((v: B & A) => B & A) => m
        export const wider = (m: Map<string, A>): Map<string, A & B> => m
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:44: error: this function returns a number; this gives it `A & B` [ts-assign-type]
        objects.ts:5:43: error: this function returns a number; this gives it `B & A` [ts-assign-type]
        objects.ts:12:65: error: this function returns `Map<string, A & B>`; this gives it `Map<string, A>` [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2322 at 5, 7, 9, 11, 13, 15 and 17, TS2741 at 6; the rest are accepted.
    Scenario: A value of the library's with members of its own goes where the members of both are wanted
      Given the file "objects.ts" without its indentation:
        """ts
        function* counts(n: number) { yield n }
        type Tag = { tag: string }
        type Tagged<T> = { [Symbol.toStringTag]: T; tag: string }
        export const size = (m: Map<string, number> & Tag): { size: number; tag: string } => m
        export const text = (m: Map<string, number> & Tag): { size: string; tag: string } => m
        export const none = (m: Map<string, number> & Tag): { nope: number; tag: string } => m
        export const maybe = (m: Map<string, number> & Tag): { size?: string; tag: string } => m
        export const map = (m: Map<string, number> & Tag): Tagged<string> => m
        export const mapped = (m: Map<string, number> & Tag): Tagged<number> => m
        export const later = (m: Promise<number> & Tag): Tagged<string> => m
        export const promised = (m: Promise<number> & Tag): Tagged<number> => m
        export const bytes = (m: Uint8Array & Tag): Tagged<string> => m
        export const byte = (m: Uint8Array & Tag): Tagged<number> => m
        export const maths = (m: typeof Math & Tag): Tagged<string> => m
        export const math = (m: typeof Math & Tag): Tagged<number> => m
        export const made = (m: ReturnType<typeof counts> & Tag): { [Symbol.iterator]: () => Iterator<number>; tag: string } => m
        export const wrong = (m: ReturnType<typeof counts> & Tag): { [Symbol.iterator]: () => Iterator<string>; tag: string } => m
        export const inside = (m: { v: Map<string, number> & Tag }): { v: { size: number; tag: string } } => m
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:86: error: this function returns `{ size: string; tag: string }`; this gives it `Map<string, number> & { tag: string }` [ts-assign-type]
        objects.ts:6:86: error: this function returns `{ nope: number; tag: string }`; this gives it `Map<string, number> & { tag: string }` [ts-assign-type]
        objects.ts:7:88: error: this function returns `{ size?: string; tag: string }`; this gives it `Map<string, number> & { tag: string }` [ts-assign-type]
        objects.ts:9:73: error: this function returns `{ [Symbol.toStringTag]: number; tag: string }`; this gives it `Map<string, number> & { tag: string }` [ts-assign-type]
        objects.ts:11:71: error: this function returns `{ [Symbol.toStringTag]: number; tag: string }`; this gives it `Promise<number> & { tag: string }` [ts-assign-type]
        objects.ts:13:62: error: this function returns `{ [Symbol.toStringTag]: number; tag: string }`; this gives it `Uint8Array & { tag: string }` [ts-assign-type]
        objects.ts:15:63: error: this function returns `{ [Symbol.toStringTag]: number; tag: string }`; this gives it `Math & { tag: string }` [ts-assign-type]
        objects.ts:17:122: error: this function returns `{ [Symbol.iterator]: () => Iterator<string>; tag: string }`; this gives it `Generator<number, void, unknown> & { tag: string }` [ts-assign-type]
        2 files, 8 errors, 0 warnings
        ljos: 8 errors
        """

    # TypeScript: TS2322 at 3, 4, 6, 8, 10, 11 and 13; the rest are accepted.
    Scenario: A type parameter in an intersection is each of the types it extends
      Given the file "objects.ts" without its indentation:
        """ts
        type Tag = { tag: string }
        export const each = <T extends { a: 1 } | { a: 2 }>(m: T & Tag): { a: number; tag: string } => m
        export const lacks = <T extends { a: 1 } | { b: 2 }>(m: T & Tag): { a: number; tag: string } => m
        export const maybe = <T extends { a: "x" } | { b: 1 }>(m: T & Tag): { a?: number; tag: string } => m
        export const unit = <T extends string & { u: 1 }>(m: T & Tag): { u: number; length: number; tag: string } => m
        export const text = <T extends string & { u: 1 }>(m: T & Tag): { u: string; tag: string } => m
        export const size = <T extends Map<string, number> | { size: number }>(m: T & Tag): { size: number; tag: string } => m
        export const sized = <T extends Map<string, number> | { size: string }>(m: T & Tag): { size: number; tag: string } => m
        export const further = <T extends { a: 1 }, U extends T>(m: U & Tag): { a: number; tag: string } => m
        export const other = <T extends { a: 1 }, U extends T>(m: U & Tag): { a: string; tag: string } => m
        export const open = <T>(m: T & Tag): { a: number; tag: string } => m
        export const some = <T extends { a: 1 } | undefined>(m: T & Tag): { a: number; tag: string } => m
        export const long = <T extends string | number>(m: T & Tag): { length: number; tag: string } => m
        export const either = <T extends { a: 1 } | { b: 2 }>(m: T & Tag): { a: number; tag: string } | { b: number; tag: string } => m
        export const two = <T extends { a: 1 } | { a: 2 }, U extends { b: 1 } | { b: 2 }>(m: T & U): { a: number; b: number } => m
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:97: error: this function returns `{ a: number; tag: string }`; this gives it `T & { tag: string }` [ts-assign-type]
        objects.ts:4:100: error: this function returns `{ a?: number; tag: string }`; this gives it `T & { tag: string }` [ts-assign-type]
        objects.ts:6:94: error: this function returns `{ u: string; tag: string }`; this gives it `T & { tag: string }` [ts-assign-type]
        objects.ts:8:119: error: this function returns `{ size: number; tag: string }`; this gives it `T & { tag: string }` [ts-assign-type]
        objects.ts:10:99: error: this function returns `{ a: string; tag: string }`; this gives it `U & { tag: string }` [ts-assign-type]
        objects.ts:11:68: error: this function returns `{ a: number; tag: string }`; this gives it `T & { tag: string }` [ts-assign-type]
        objects.ts:13:97: error: this function returns `{ length: number; tag: string }`; this gives it `T & { tag: string }` [ts-assign-type]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    # TypeScript: TS2375 at 3, 5 and 6, TS2322 at 4 and 9; the rest are accepted.
    Scenario: A member that may be missing is held to what any type of an intersection has of it
      Given the file "objects.ts" without its indentation:
        """ts
        type Maybe = { unit?: number }
        export const same = (m: number[] & Maybe): { unit?: number; length: number } => m
        export const other = (m: number[] & Maybe): { unit?: string; length: number } => m
        export const there = (m: number[] & Maybe): { unit: number; length: number } => m
        export const text = (m: string & Maybe): { unit?: string } => m
        export const map = (m: Map<string, number> & Maybe): { unit?: string; size: number } => m
        export const shared = (m: Map<string, number> & { tag: string }): { none?: string; tag?: string } => m
        type Want = { t: number; s?: string }
        export const objects = (m: { t: number } & { s: number }): Want => m
        export const itself = (m: Want & { s: number }): Want => m
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:82: error: this function returns `{ unit?: string; length: number }`; this gives it `number[] & { unit?: number }` [ts-assign-type]
        objects.ts:4:81: error: this function returns `{ unit: number; length: number }`; this gives it `number[] & { unit?: number }` [ts-assign-type]
        objects.ts:5:63: error: this function returns `{ unit?: string }`; this gives it `string & { unit?: number }` [ts-assign-type]
        objects.ts:6:89: error: this function returns `{ unit?: string; size: number }`; this gives it `Map<string, number> & { unit?: number }` [ts-assign-type]
        objects.ts:9:68: error: this function returns `{ t: number; s?: string }`; this gives it `{ t: number } & { s: number }`, whose `s` is a number, not a string [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 2, 4, 6 and 7, TS2345 at 9; 3, 5 and 8 are accepted.
    Scenario: An intersection of a type parameter is of what the call puts in its place
      Given the file "objects.ts" without its indentation:
        """ts
        export function first<T>(boxed: T & { page: number }): number { return boxed.page }
        export function named<T>(boxed: T & { page: number }): string { return boxed.page }
        export function unwrap<T>(boxed: T & { page: number }): T { return boxed }
        export function wrap<T>(value: T): T & { page: number } { return value }
        export function same<T>(boxed: T & { page: number }): T & { page: number } { return boxed }
        export const kept: { name: number } = unwrap({ name: "a", page: 1 })
        export const paged: { name: string; page: string } = same({ name: "a", page: 1 })
        export const whole: { name: string; page: number } = same({ name: "a", page: 1 })
        first({ name: "a" })
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:65: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:4:59: error: this function returns `T & { page: number }`; this gives it a `T` [ts-assign-type]
        objects.ts:6:14: error: `kept.name` is a number; this gives it a string [ts-assign-type]
        objects.ts:7:14: error: `paged.page` is a string; this gives it a number [ts-assign-type]
        objects.ts:9:7: error: `boxed.page` is a number, and this leaves it out [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 3, 4, 7 and 8; 2 is accepted.
    Scenario: A generic alias of an intersection is held to each part with its type arguments
      Given the file "objects.ts" without its indentation:
        """ts
        type Page<T> = { a: T } & { b: number }
        export const good: Page<string> = { a: "x", b: 1 }
        export const wrongA: Page<string> = { a: 1, b: 2 }
        export const wrongB: Page<string> = { a: "x", b: "y" }
        interface Box<T> { v: T }
        type Tagged<T> = Box<T> & { tag: string }
        export const read = (t: Tagged<number>): string => t.v
        export const whole = (t: Tagged<number>): string => t
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:39: error: `wrongA.a` is a string; this gives it a number [ts-assign-type]
        objects.ts:4:47: error: `wrongB.b` is a number; this gives it a string [ts-assign-type]
        objects.ts:7:52: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:8:53: error: this function returns a string; this gives it `Box<number> & { tag: string }` [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2741 at 3 and 6, TS2322 at 4 and 5, TS1360 at 7.
    Scenario: An interface that extends an intersection, and a utility type of one, have all its members
      Given the file "objects.ts" without its indentation:
        """ts
        type A = { a: number } & { b: string }
        interface Wide extends A { c: boolean }
        export const wide: Wide = { a: 1, c: true }
        export const some: Partial<A> = { b: 1 }
        export const only: Pick<A, "b"> = { b: 1 }
        export const less: Omit<A, "a"> = {}
        export const checked = { a: 1 } satisfies A
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `wide.b` is a string, and this leaves it out [ts-assign-type]
        objects.ts:4:35: error: `some.b` is a string or undefined; this gives it a number [ts-assign-type]
        objects.ts:5:37: error: `only.b` is a string; this gives it a number [ts-assign-type]
        objects.ts:6:14: error: `less.b` is a string, and this leaves it out [ts-assign-type]
        objects.ts:7:33: error: this is to satisfy `{ a: number } & { b: string }`; it has no `b` [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2353 at 2, TS2322 at 3 and 4, TS2741 at 9; 6, 7 and 8 are accepted.
    Scenario: A value written at a key that two types of an intersection index is held to each of theirs
      Given the file "objects.ts" without its indentation:
        """ts
        type Parted = { [key: string]: { x: number } } & { [key: `a${string}`]: { y: string } }
        export const both: Parted = { ab: { x: 1, y: "a" } }
        export const only: Parted = { ab: { y: "a" } }
        export const five: Parted = { ab: 5 }
        const given = { x: 1, y: "a" }
        export const from: Parted = { ab: given, b: { x: 1 } }
        export function read(of: Parted): string { return of["ab"]?.y ?? "" }
        export function wide(of: Parted): number { return of["b"]?.x ?? 0 }
        export function lone(of: Parted): { y: string } | undefined { return of["b"] }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:37: error: `both.ab` is `{ y: string }`, which has no `x` [ts-assign-type]
        objects.ts:3:14: error: `only` is `{ [key: string]: { x: number } } & { [key: `a${string}`]: { y: string } }`; this gives it `{ ab: { y: "a" } }` [ts-assign-type]
        objects.ts:4:31: error: `five.ab` is `{ y: string }`; this gives it a number [ts-assign-type]
        objects.ts:9:63: error: this function returns `{ y: string }` or undefined; this gives it `{ x: number }` or undefined [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

  # TypeScript has no type for a spread that waits for a call: it keeps the type parameter, met with what is
  # written beside it, and works a union out type by type.
  Rule: An object literal is of all that it spreads

    # TypeScript 7.0.2: TS2322 at 8:61, 9:72, 10:80, 11:86, 14:81; TS2339 at 12:99; TS2698 at 13:66.
    # The other lines are accepted.
    Scenario: A spread of a type parameter's value is of the type parameter and of what is written beside it
      Given the file "objects.ts" without its indentation:
        """ts
        type Row = { a: number }
        export function copy<T extends object>(v: T): T { return { ...v } }
        export function over<T extends Row>(v: T): T { return { ...v, a: 2 } }
        export function more<T extends Row>(v: T): T & { b: number } { return { ...v, b: 2 } }
        export function wide<T extends Row>(v: T): Row { return { ...v, b: 2 } }
        export function two<T extends object, U extends object>(v: T, w: U): T & U { return { ...v, ...w } }
        export function read<T extends { a: string }>(v: T): string { const o = { ...v, b: 1 }; return o.a + o.b }
        export function wrong<T extends Row>(v: T): { a: string } { return { ...v } }
        export function lacks<T extends Row>(v: T): { a: number; b: number } { return { ...v } }
        export function named<T extends Row>(v: T): number { const o = { ...v, b: 1 }; return o }
        export function first<T extends Row>(v: T): number { const o = { c: 1, ...v, b: 1 }; return o }
        export function none<T extends { a: string }>(v: T): unknown { const o = { ...v, b: 1 }; return o.zz }
        export function text<T extends string>(v: T): unknown { return { ...v } }
        export function maybe<T extends Row>(v?: T): number { const o = { ...v, b: 1 }; return o }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:8:61: error: this function returns `{ a: string }`; this gives it a `T` [ts-assign-type]
        objects.ts:9:72: error: this function returns `{ a: number; b: number }`; this gives it a `T` [ts-assign-type]
        objects.ts:10:80: error: this function returns a number; this gives it `T & { b: number }` [ts-assign-type]
        objects.ts:11:86: error: this function returns a number; this gives it `{ c: number } & T & { b: number }` [ts-assign-type]
        objects.ts:12:99: error: `zz` has no type: `T & { b: number }` has no member of that name [ts-no-any]
        objects.ts:13:66: error: `...v` has no type: only an object of a `{ … }` type spreads [ts-no-any]
        objects.ts:14:81: error: this function returns a number; this gives it `{ a?: number; b: number }` [ts-assign-type]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    # TypeScript 7.0.2: TS2353 at 11:83, 13:80, 14:80, 15:76, 16:91; TS2322 at 12:72. The other lines
    # are accepted: what they make is of the type parameter too, which may have the name.
    Scenario: What is written beside a type parameter's value is not held to the names wanted
      Given the file "objects.ts" without its indentation:
        """ts
        type Row = { a: number };
        declare const c: boolean;
        export const count: number = 0;
        export function a<T extends Row>(v: T): Row { return { ...v, b: 2 }; }
        export function b<T extends Row>(v: T, w: Row): Row { return { ...w, ...v, b: 2 }; }
        export function d<T extends Row>(v: T, w: Row): Row { return { ...v, ...w, b: 2 }; }
        export function e<T extends Row>(v: T): { r: Row } { return { r: { ...v, b: 2 } }; }
        export function f<T extends Row>(v: T): Row[] { return [{ ...v, b: 2 }]; }
        export function g<T extends Row>(v: T): Row { return { ...{ ...v }, b: 2 }; }
        export function h<T extends Row>(v: T): Row | string { return { ...v, b: 2 }; }
        export function i<T extends object>(v: T): { r: Row } { return { ...v, r: { a: 1, z: 2 } }; }
        export function j<T extends Row>(v: T): { b: string } { return { ...v, b: 2 }; }
        export function k<T extends Row>(v: T, w: Row): Row { return { ...(c ? v : w), b: 2 }; }
        export function l<T extends Row>(v: T | undefined): Row { return { a: 1, ...v, b: 2 }; }
        export function m<T extends Row>(v: { t: T }): { t: Row } { return { ...v, b: 2 }; }
        export function n<T extends Row>(v: T, w: Row): Row { return c ? { ...v, b: 2 } : { ...w, b: 2 }; }
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:11:83: error: `r` is `{ a: number }`, which has no `z` [ts-assign-type]
        objects.ts:12:72: error: `b` is a string; this gives it a number [ts-assign-type]
        objects.ts:13:80: error: this function returns `{ a: number }`, which has no `b` [ts-assign-type]
        objects.ts:14:80: error: this function returns `{ a: number }`, which has no `b` [ts-assign-type]
        objects.ts:15:76: error: this function returns `{ t: { a: number } }`, which has no `b` [ts-assign-type]
        objects.ts:16:91: error: this function returns `{ a: number }`, which has no `b` [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript 7.0.2: TS2322 at 5:83, 6:79, 7:85, 8:78, 9:86, 10:75. The other lines are accepted.
    Scenario: A spread of a union is each of its types with what is written beside it
      Given the file "objects.ts" without its indentation:
        """ts
        type Row = { a: number }
        type Shape = { k: "a"; n: number } | { k: "b"; s: string }
        export function copy(v: Shape): Shape { return { ...v } }
        export function both(v: Shape, w: Row): Shape & Row { return { ...v, ...w } }
        export function wrong(v: { a: 1 } | { b: 2 }): string { const o = { ...v, c: 1 }; return o }
        export function maybe(v: Row | undefined): string { const o = { ...v, c: 1 }; return o }
        export function under(v: { a: 1 } | { b: 2 }): string { const o = { a: "s", ...v }; return o }
        export function pick(v: boolean): string { const o = { ...(v && { a: 1 }) }; return o }
        export function letters(v: string): string { const o = { ...(v && { a: 1 }), b: 1 }; return o }
        export function first(v?: Row[]): string { const o = { ...v?.[0], b: 1 }; return o }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:83: error: this function returns a string; this gives it `{ a: 1; c: number }` or `{ b: 2; c: number }` [ts-assign-type]
        objects.ts:6:79: error: this function returns a string; this gives it `{ a?: number; c: number }` [ts-assign-type]
        objects.ts:7:85: error: this function returns a string; this gives it `{ a: 1 }` or `{ a: string; b: 2 }` [ts-assign-type]
        objects.ts:8:78: error: this function returns a string; this gives it `{ a?: number }` [ts-assign-type]
        objects.ts:9:86: error: this function returns a string; this gives it `{ a?: number; b: number }` [ts-assign-type]
        objects.ts:10:75: error: this function returns a string; this gives it `{ a?: number; b: number }` [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript 7.0.2: TS2322 at 1:71, 2:80, 3:73, 4:69, 5:81; TS2698 at 6:53, 7:55, 8:69, 9:57,
    # 10:62. The other lines are accepted.
    Scenario: A spread takes what has members and refuses what has none
      Given the file "objects.ts" without its indentation:
        """ts
        export function list(v: string[]): string { const o = { ...v, b: 1 }; return o.length }
        export function place(v: [number, string]): string { const o = { ...v, b: 1 }; return o[0] }
        export function call(v: () => void): string { const o = { ...v, b: 1 }; return o }
        export function wide(v: object): string { const o = { ...v, b: 1 }; return o }
        export function map(v: Map<string, number>): string { const o = { ...v, b: 1 }; return o.size }
        export function text(v: string): unknown { return { ...v } }
        export function digits(v: number): unknown { return { ...v } }
        export function branded(v: string & { tag: 1 }): unknown { return { ...v } }
        export function unknown(v: unknown): unknown { return { ...v } }
        export function flag(v: true | { a: 1 }): unknown { return { ...v } }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:71: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:2:80: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:3:73: error: this function returns a string; this gives it `{ b: number }` [ts-assign-type]
        objects.ts:4:69: error: this function returns a string; this gives it `{ b: number }` [ts-assign-type]
        objects.ts:5:81: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:6:53: error: `...v` has no type: only an object of a `{ … }` type spreads [ts-no-any]
        objects.ts:7:55: error: `...v` has no type: only an object of a `{ … }` type spreads [ts-no-any]
        objects.ts:8:69: error: `...v` has no type: only an object of a `{ … }` type spreads [ts-no-any]
        objects.ts:9:57: error: `...v` has no type: only an object of a `{ … }` type spreads [ts-no-any]
        objects.ts:10:62: error: `...v` has no type: only an object of a `{ … }` type spreads [ts-no-any]
        2 files, 10 errors, 0 warnings
        ljos: 10 errors
        """

    # TypeScript 7.0.2: TS2322 at 3:73, 4:80, 5:90, 6:77 and 7:75; TS7053 at 8:87, 9:88, 10:90, 11:91,
    # 12:107 and 13:94. The reports of the last four name every member of a list, so the count holds them.
    Scenario: A list spread alone is indexed by a number, and one with a member written beside it is not
      Given the file "objects.ts" without its indentation:
        """ts
        type Pair = [number, string]
        type Names = { [at: number]: string }
        export function pair(t: Pair, n: number): boolean { const o = { ...t }; return o[n] }
        export function twice(t: Pair, n: number): boolean { const o = { ...t, ...t }; return o[n] }
        export function rest(t: [number, ...string[]], n: number): boolean { const o = { ...t }; return o[n] }
        export function list(t: string[], n: number): boolean { const o = { ...t }; return o[n] }
        export function names(t: Names, n: number): boolean { const o = { ...t }; return o[n] }
        export function after(t: Names, n: number): string { const o = { ...t, b: 1 }; return o[n] }
        export function before(t: Names, n: number): string { const o = { b: 1, ...t }; return o[n] }
        export function pairAfter(t: Pair, n: number): string { const o = { ...t, b: 1 }; return o[n] }
        export function pairBefore(t: Pair, n: number): string { const o = { b: 1, ...t }; return o[n] }
        export function restAfter(t: [number, ...string[]], n: number): string { const o = { ...t, b: 1 }; return o[n] }
        export function listAfter(t: string[], n: number): string { const o = { ...t, b: 1 }; return o[n] }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports the lines:
        """
        objects.ts:3:73: error: this function returns a boolean; this gives it a string or a number or undefined [ts-assign-type]
        objects.ts:4:80: error: this function returns a boolean; this gives it a string or a number or undefined [ts-assign-type]
        objects.ts:5:90: error: this function returns a boolean; this gives it a string or a number or undefined [ts-assign-type]
        objects.ts:6:77: error: this function returns a boolean; this gives it a string or undefined [ts-assign-type]
        objects.ts:7:75: error: this function returns a boolean; this gives it a string or undefined [ts-assign-type]
        objects.ts:8:87: error: `o[n]` has no type: `{ b: number }` has no index signature of number keys [ts-no-any]
        objects.ts:9:88: error: `o[n]` has no type: `{ b: number }` has no index signature of number keys [ts-no-any]
        """
      And the check reports the lines:
        """
        2 files, 11 errors, 0 warnings
        ljos: 11 errors
        """

    # TypeScript 7.0.2: TS2322 at 3:9 and 5:9.
    Scenario: The places of a tuple that is spread are keys of text, and one written as a number is a number
      Given the file "objects.ts" without its indentation:
        """ts
        export function first(t: [number, string]): void {
          const o = { ...t, 2: true }
          const place: Extract<keyof typeof o, 0 | "0"> = 0
          const name: Extract<keyof typeof o, 0 | "0"> = "0"
          const own: Extract<keyof typeof o, 2 | "2"> = "2"
        }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports the lines:
        """
        objects.ts:3:9: error: `place` is `"0"`; this gives it `0` [ts-assign-type]
        objects.ts:5:9: error: `own` is `2`; this gives it `"2"` [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript 7.0.2: TS2783 at 2:66, 3:73, 6:75; TS1117 at 7:79. The other lines are accepted.
    Scenario: A member a spread always writes again is said, though what is spread is a type parameter's or a union's
      Given the file "objects.ts" without its indentation:
        """ts
        type Row = { a: number }
        export function generic<T extends Row>(v: T): unknown { return { a: 1, ...v } }
        export function every(v: Row | { a: string; b: 1 }): unknown { return { a: 1, ...v } }
        export function some(v: Row | { b: 1 }): unknown { return { a: 1, ...v } }
        export function maybe(v: Row | undefined): unknown { return { a: 1, ...v } }
        export function later<T extends object>(v: T, w: Row): unknown { return { a: 1, ...v, ...w } }
        export function twice<T extends object>(v: T): unknown { return { a: 1, ...v, a: 2 } }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:66: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:3:73: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:6:75: error: `a` is given again by the spread after it, which always overwrites this one [ts-overwritten]
        objects.ts:7:79: error: An object literal cannot have multiple properties with the same name. [ts-duplicate-member]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

  # What a guard finds is met with what the value was known to be.
  Rule: A type guard leaves a value what it was as well as what the guard found

    # TypeScript 7.0.2: TS2322 at 5:68, 6:68, 7:59, 10:79, 12:87. The other lines are accepted.
    Scenario: A type guard keeps the members the value had beside those of its type
      Given the file "objects.ts" without its indentation:
        """ts
        interface Named { title: string }
        function isNamed(v: unknown): v is Named { return typeof v === "object" && v !== null && "title" in v }
        function hold(v: unknown): asserts v is Named { if (!isNamed(v)) { throw new Error("no") } }
        export function both(v: { a: number }): { a: number; title: string } { if (isNamed(v)) { return v } return { a: 1, title: "" } }
        export function read(v: { a: number }): number { if (isNamed(v)) { return v.title } return v.a }
        export function kept(v: { a: number }): string { if (isNamed(v)) { return v.a } return "" }
        export function held(v: { a: number }): string { hold(v); return v.a }
        export function call(v: () => string): string { if (isNamed(v)) { return v() + v.title } return v() }
        export function generic<T extends { a: number }>(v: T): T & Named | undefined { if (isNamed(v)) { return v } return undefined }
        export function either(v: { a: number } | number): number { if (isNamed(v)) { return v } return 1 }
        export function maybe(v: { a: number; title?: string }): string { if (isNamed(v)) { return v.title } return "" }
        export function never(v: { title: "a"; b: 1 } | { c: 1 }): number { if (isNamed(v)) { return v } return 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:68: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:6:68: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:7:59: error: this function returns a string; this gives it a number [ts-assign-type]
        objects.ts:10:79: error: this function returns a number; this gives it `{ a: number } & Named` or `number & Named` [ts-assign-type]
        objects.ts:12:87: error: this function returns a number; this gives it `{ title: "a"; b: 1 }` [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript 7.0.2: TS2322 at 5:68, 6:73, 7:70, 8:71, 9:79, 10:64. The other lines are accepted.
    Scenario: A type guard gives the narrower of two types where one is of the other
      Given the file "objects.ts" without its indentation:
        """ts
        type Part = { k: string; v?: number }
        function isPart(v: unknown): v is Part { return typeof v === "object" && v !== null && "k" in v }
        function isText(v: unknown): v is string { return typeof v === "string" }
        function isRead(v: unknown): v is readonly string[] { return Array.isArray(v) }
        export function wider(v: { k: string }): number { if (isPart(v)) { return v } return 1 }
        export function same(v: { k: string; w: 1 }): number { if (isPart(v)) { return v } return 1 }
        export function literal(v: "a" | "b" | 1): number { if (isText(v)) { return v } return v }
        export function list(v: string[] | number): number { if (isRead(v)) { return v } return v }
        export function left(v: { a: 1 } | { k: string }): number { if (!isPart(v)) { return v } return 1 }
        export function unknown(v: unknown): number { if (isPart(v)) { return v } return 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:68: error: this function returns a number; this gives it `{ k: string; v?: number }` [ts-assign-type]
        objects.ts:6:73: error: this function returns a number; this gives it `{ k: string; w: 1 }` [ts-assign-type]
        objects.ts:7:70: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:8:71: error: this function returns a number; this gives it a string[] [ts-assign-type]
        objects.ts:9:79: error: this function returns a number; this gives it `{ k: string }` or `{ a: 1 }` [ts-assign-type]
        objects.ts:10:64: error: this function returns a number; this gives it `{ k: string; v?: number }` [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

  Rule: A template literal type is the strings its pattern holds

    # TypeScript: TS2322 at 4, 7, 8, 10 and 13, TS2353 at 12 and 16; 5, 6, 9, 11, 14 and 15 are
    # accepted.
    Scenario: A string goes where a template is wanted only where it is of the template
      Given the file "objects.ts" without its indentation:
        """ts
        type Data = `data-${string}`
        type Id = `id-${number}`
        type Big = `${bigint}`
        export const word: Data = "x"
        export const data: Data = "data-y"
        export const id: Id = "id-1.5"
        export const notId: Id = "id-x"
        export const number: `${number}` = 1
        export const wide: string = data
        export const narrow: `data-${number}` = data
        export const from: Data = `data-${1}`
        export const big: { [key: Big]: number } = { "12": 1, "-0x1f": 2, "1.5": 3 }
        export const off: Data = `x-${word}`
        export const on: Data = `data-${word}`
        export const sum: `${number}` = `${1 + 2}`
        export const euro: { [key: Big]: number } = { "€": 1, "0x€": 2 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:14: error: `word` is a string of `data-${string}`; this gives it a string [ts-assign-type]
        objects.ts:7:14: error: `notId` is a string of `id-${number}`; this gives it a string [ts-assign-type]
        objects.ts:8:14: error: `number` is a string of `${number}`; this gives it a number [ts-assign-type]
        objects.ts:10:14: error: `narrow` is a string of `data-${number}`; this gives it a string of `data-${string}` [ts-assign-type]
        objects.ts:12:67: error: `big` is `{ [key: `${bigint}`]: number }`, which has no `1.5` [ts-assign-type]
        objects.ts:13:14: error: `off` is a string of `data-${string}`; this gives it a string of `x-data-${string}` [ts-assign-type]
        objects.ts:16:47: error: `euro` is `{ [key: `${bigint}`]: number }`, which has no `€` [ts-assign-type]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    # TypeScript: TS2322 at 1, 2, 3, 4, 5 and 6, and at 9, where `${never}` is `never`; 8 and 10
    # are accepted. A hole holds a string, a number, a bigint, a boolean, null or undefined, and a
    # template with another hole is said where it is written, then lets anything by.
    Scenario: A template's hole holds only what JavaScript writes into a string
      Given the file "objects.ts" without its indentation:
        """ts
        type A = `${symbol}`
        type B = `a${object}`
        type C = `${unknown}`
        type D = `${string[]}`
        type E = `${{ x: number }}`
        type F = `${"a" | symbol}-${number}`
        type G = `${never}`
        export const a: A = "x"
        export const g: G = "x"
        export const h: `${boolean}-${undefined}` = "true-undefined"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:13: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is a symbol [ts-assign-type]
        objects.ts:2:14: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is an object [ts-assign-type]
        objects.ts:3:13: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is an unknown value [ts-assign-type]
        objects.ts:4:13: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is a string[] [ts-assign-type]
        objects.ts:5:13: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is `{ x: number }` [ts-assign-type]
        objects.ts:6:13: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is a symbol or a string [ts-assign-type]
        objects.ts:9:14: error: `g` is never; this gives it a string [ts-assign-type]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    # TypeScript: TS2322 at 4 and 5; 1, 2, 3 and 6 are accepted. A type parameter in a hole holds
    # what its constraint holds, and one with no constraint is `unknown`, which no hole takes.
    Scenario: A template's hole of a type parameter holds what the parameter's constraint holds
      Given the file "objects.ts" without its indentation:
        """ts
        export function data<T extends string>(t: T): `data-${T}` { return `data-${t}` }
        export function flag<T extends number | boolean>(t: T): `x${T}` { return `x${t}` }
        export function list<T extends "a" | 1, U extends T>(u: U): `x${U}` { return `x${u}` }
        export function loose<T>(t: T): `x${T}` | undefined { return undefined }
        export function shape<T extends object>(t: T): `x${T}` | undefined { return undefined }
        export const picked: "data-a" = data("a")
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:37: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is a `T` [ts-assign-type]
        objects.ts:5:52: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is a `T` [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript 7.0.2: TS2322 at 4:18. The other lines are accepted. Every value of a string with
    # members is a string, so a hole takes it; a function with members is none.
    Scenario: A template's hole takes a string that is also of an object type
      Given the file "objects.ts" without its indentation:
        """ts
        type Px = string & { unit: "px" };
        type Key = `w-${Px}`;
        type Loud = Uppercase<Px>;
        type Call = `f-${(() => void) & { tag: 1 }}`;

        export const count = 1;
        export const text = (key: Key): string => key;
        export const any = (key: Key): `w-${string}` => key;
        export const loud = (px: Loud): Uppercase<string> => px;
        export const made = (px: Px): Key => `w-${px}`;
        export const sized = <T extends Px>(px: T): `w-${T}` => `w-${px}`;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:18: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is `(() => void) & { tag: 1 }` [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2590 at 6; 2, 4, 5 and 7 are accepted. A template of no hole is a string
    # literal, which `let` widens and `const` keeps. tsc makes a union of at most 100 000 strings.
    Scenario: A template of no hole is a string, and one of too many strings is an error
      Given the file "objects.ts" without its indentation:
        """ts
        let label = `a`
        label = "b"
        const fixed = `a`
        export const kept: "a" = fixed
        type U = "a" | "b" | "c" | "d" | "e" | "f" | "g" | "h" | "i" | "j" | "k"
        type Many = `${U}${U}${U}${U}${U}`
        export const some: `${U}${U}${U}` = "abc"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:6:13: error: this template makes 161051 types, more than the 100000 TypeScript makes a union of: write `string`, or a template of fewer holes [ts-forbidden]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript 7.0.2: TS2590 at 3:21, 5:23, 7:43; TS2322 at 9:14. The other lines are accepted.
    Scenario: A generic template given types that make too many strings of it is an error where they are given
      Given the file "objects.ts" without its indentation:
        """ts
        type Six<T extends string> = `${T}${T}${T}${T}${T}${T}`
        type Ten = "a" | "b" | "c" | "d" | "e" | "f" | "g" | "h" | "i" | "j"
        export const value: Six<Ten> = "wrong"
        export function six<T extends string>(x: T): Six<T> { return `${x}${x}${x}${x}${x}${x}` }
        export const called = six<Ten>("a")
        export function more<T extends string>(x: T): Six<T> { return `${x}${x}${x}${x}${x}${x}` }
        export const told = (ten: Ten): string => more(ten)
        export const small: Six<"a" | "b"> = "aaaaab"
        export const wrong: Six<"a"> = "wrong"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:21: error: this template makes 1000000 types, more than the 100000 TypeScript makes a union of: write `string`, or a template of fewer holes [ts-forbidden]
        objects.ts:5:23: error: this template makes 1000000 types, more than the 100000 TypeScript makes a union of: write `string`, or a template of fewer holes [ts-forbidden]
        objects.ts:7:43: error: this template makes 1000000 types, more than the 100000 TypeScript makes a union of: write `string`, or a template of fewer holes [ts-forbidden]
        objects.ts:9:14: error: `wrong` is `"aaaaaa"`; this gives it `"wrong"` [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2322 at the `object` hole of 1, and at both holes of 2; 3 is accepted. A hole
    # of a type parameter does not keep the holes after it from being checked.
    Scenario: A template's holes after a type parameter's are checked too
      Given the file "objects.ts" without its indentation:
        """ts
        export function tagged<T extends string>(t: T, x: `${T}-${object}`): void {}
        export function loose<T>(x: `${T}-${object}`): void {}
        export function counted<T extends string>(x: `${T}-${number}`): void {}
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:59: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is an object [ts-assign-type]
        objects.ts:2:32: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is a `T` [ts-assign-type]
        objects.ts:2:37: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is an object [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2322 at the `object` hole of 1 and at both of 2; 3 is accepted. A hole that is
    # itself a template of a type parameter, or one already said, does not keep the holes after it
    # from being checked.
    Scenario: A template's holes after a template hole are checked too
      Given the file "objects.ts" without its indentation:
        """ts
        export function nested<T extends string>(x: `${`${T}`}-${object}`): void {}
        export function inner<T extends string>(x: `${`${T}-${object}`}-${object}`): void {}
        export function fine<T extends string>(x: `${`${T}`}-${number}`): void {}
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:58: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is an object [ts-assign-type]
        objects.ts:2:55: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is an object [ts-assign-type]
        objects.ts:2:67: error: a template's hole is a string, a number, a bigint, a boolean, null or undefined; this is an object [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2322 at 6; 2 to 5 are accepted. A `never` hole makes the template no string,
    # however many the holes before it would make; tsc says `never` before it counts. The checker
    # says the error at the name, as tsc does.
    Scenario: A template with a hole of `never` is never, and is no union of too many strings
      Given the file "objects.ts" without its indentation:
        """ts
        type U = "a" | "b" | "c" | "d" | "e" | "f" | "g" | "h" | "i" | "j"
        type Empty = `${U}${U}${U}${U}${U}${U}${never}`
        type First = `${never}${U}${U}${U}${U}${U}${U}`
        export const none: Empty[] = []
        export const first: First[] = []
        export const bad: Empty = "aaaaaa"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:6:14: error: `bad` is never; this gives it a string [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2322 at 2; 1 is accepted. A string member of an object that satisfies a type
    # is held to the template its member wants, as a string literal is. tsc says it at the member,
    # and so does the checker.
    Scenario: An object's string member satisfies a template it is of
      Given the file "objects.ts" without its indentation:
        """ts
        export const id = { id: "id-1" } satisfies { id: `id-${number}` }
        export const bad = { id: "id-x" } satisfies { id: `id-${number}` }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:22: error: `id` is a string of `id-${number}`; this gives it a string [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2322 at 7 and 8; 1 to 6 are accepted. A template is a string: it has a string's
    # members by name, by a dot or in brackets, and goes where an object type of them is wanted. A
    # number in brackets reads one of its characters, which may be past its end.
    Scenario: A template has a string's members and goes where an object type of them is wanted
      Given the file "objects.ts" without its indentation:
        """ts
        export function lengthOf(s: `a${string}`): number { return s["length"] }
        export function upper(s: `a${string}`): string { return s["toUpperCase"]() }
        export function size(s: `a${string}`): number {
          const shaped: { length: number } = s
          return shaped.length
        }
        export function first(s: `a${string}`): string { return s[0] }
        export function wrong(s: `a${string}`): { length: string } { return s }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:7:50: error: this function returns a string; this gives it a string or undefined [ts-assign-type]
        objects.ts:8:62: error: this function returns `{ length: string }`; this gives it a string of `a${string}` [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2322 at 4, 6, 8, 10 and 15; the rest is accepted.
    Scenario: A template written `as const` is of the strings it can make
      Given the file "objects.ts" without its indentation:
        """ts
        export function row(n: number, s: string, b: boolean): void {
          const id = `row-${n}` as const
          const same: `row-${number}` = id
          const other: `col-${number}` = id
          const wrapped: `row-${string}` = (`row-${s}`) as const
          const flag: "row-true" = `row-${b}` as const
          const plain = `row-${n}`
          const bare: `row-${number}` = plain
          const kept = { id: `row-${n}` } as const
          const held: { id: `col-${number}` } = kept
          const all = [`row-${n}`] as const
          const first: `row-${number}` | undefined = all[0]
          const nested: `ab${number}` = `a${`b${n}`}` as const
          let later = `row-${n}` as const
          later = "other"
        }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:9: error: `other` is a string of `col-${number}`; this gives it a string of `row-${number}` [ts-assign-type]
        objects.ts:6:9: error: `flag` is `"row-true"`; this gives it `"row-false" | "row-true"` [ts-assign-type]
        objects.ts:8:9: error: `bare` is a string of `row-${number}`; this gives it a string [ts-assign-type]
        objects.ts:10:9: error: `held.id` is a string of `col-${number}`; this gives it a string of `row-${number}` [ts-assign-type]
        objects.ts:15:3: error: `later` is a string of `row-${number}`; this gives it a string [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 4, 6 and 8; the rest is accepted.
    Scenario: A template whose text TypeScript works out is that string
      Given the file "objects.ts" without its indentation:
        """ts
        const half = "ab"
        export const two: "row-2" = `row-${1 + 1}` as const
        export const named: "ab-3" = `${half}-${3}` as const
        export const wrong: "row-3" = `row-${1 + 1}` as const
        export const wanted: "row-2" = `row-${1 + 1}`
        export const refused: "row-3" = `row-${1 + 1}`
        const kept = { id: `row-${1 + 1}` } as const
        export const id: "row-4" = kept.id
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:14: error: `wrong` is `"row-3"`; this gives it `"row-2"` [ts-assign-type]
        objects.ts:6:14: error: `refused` is `"row-3"`; this gives it `"row-2"` [ts-assign-type]
        objects.ts:8:14: error: `id` is `"row-4"`; this gives it `"row-2"` [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2322 at 1, 2, 3, 5, 6, 9, 10 and 11; 7 and 8 are accepted.
    Scenario: A value outside a template, a case or an object type's keys is refused
      Given the file "objects.ts" without its indentation:
        """ts
        export const start: `a${string}` = "b"
        export const upper: Uppercase<string> = "abc"
        export const member: keyof string[] = "nope"
        type T = { [k: `d-${string}`]: number; b: string }
        export const three: keyof T = 3
        export const other: keyof T = "x"
        export const dashed: keyof T = "d-x"
        export const named: keyof T = "b"
        export const mark: keyof { [k: symbol]: number } = 3
        export const each: keyof ({ [k: `d-${string}`]: number } | { "d-a": 1 }) = "d-b"
        export const made: Record<keyof T, number> = { b: 1, "d-a": "x" }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:14: error: `start` is a string of `a${string}`; this gives it a string [ts-assign-type]
        objects.ts:2:14: error: `upper` is a string of `Uppercase<string>`; this gives it a string [ts-assign-type]
        objects.ts:3:14: error: `member` is `keyof string[]`; this gives it `"nope"` [ts-assign-type]
        objects.ts:5:14: error: `three` is `"b" | `d-${string}``; this gives it `3` [ts-assign-type]
        objects.ts:6:14: error: `other` is `"b" | `d-${string}``; this gives it `"x"` [ts-assign-type]
        objects.ts:9:14: error: `mark` is a symbol; this gives it a number [ts-assign-type]
        objects.ts:10:14: error: `each` is `"d-a"`; this gives it `"d-b"` [ts-assign-type]
        objects.ts:11:54: error: `made.d-a` is a number; this gives it a string [ts-assign-type]
        2 files, 8 errors, 0 warnings
        ljos: 8 errors
        """

    # TypeScript 7.0.2: TS2322 at 7:14, 8:14, 9:14, 10:14, 11:14, 12:14, 13:14, 14:14, 16:14, 17:14,
    # 18:31, 18:43, 18:53; TS2741 at 15:14. The other lines are accepted.
    Scenario: A template or a case of an alias's type parameter is of what the alias is given
      Given the file "objects.ts" without its indentation:
        """ts
        type K<T extends string> = `k${T}`;
        type U<T extends string> = Uppercase<T>;
        type N<T extends string | number | boolean> = `n${T}`;
        type On<T extends string> = Record<`on${Capitalize<T>}`, number>;
        type Pair<T extends string, V extends string> = `${T}/${V}`;
        interface Box<T extends string> { key: `k${T}`; up: Uppercase<T>; both: `${T}-${Lowercase<T>}` }
        export const a: K<"a"> = "kb";
        export const b: K<"a" | "b"> = "kc";
        export const c: K<string> = "xa";
        export const d: U<"a"> = "a";
        export const e: U<"a" | "b"> = "C";
        export const f: U<string> = "a";
        export const g: N<1 | true> = "n2";
        export const h: K<U<"a">> = "ka";
        export const i: On<"tap"> = {};
        export const j: Pair<"a" | "b", "c" | "d"> = "a/e";
        export const k: Pair<"a", string> = "b/x";
        export const l: Box<"aB"> = { key: "kab", up: "aB", both: "aB-aB" };
        export const m: U<"a"> = "A";
        export const n: K<U<"a">> = "kA";
        export const o: On<"tap" | "hold"> = { onTap: 1, onHold: 2 };
        export const p: Box<"aB"> = { key: "kaB", up: "AB", both: "aB-ab" };
        export const count: number = 0;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:7:14: error: `a` is `"ka"`; this gives it `"kb"` [ts-assign-type]
        objects.ts:8:14: error: `b` is `"ka" | "kb"`; this gives it `"kc"` [ts-assign-type]
        objects.ts:9:14: error: `c` is a string of `k${string}`; this gives it a string [ts-assign-type]
        objects.ts:10:14: error: `d` is `"A"`; this gives it `"a"` [ts-assign-type]
        objects.ts:11:14: error: `e` is `"A" | "B"`; this gives it `"C"` [ts-assign-type]
        objects.ts:12:14: error: `f` is a string of `Uppercase<string>`; this gives it a string [ts-assign-type]
        objects.ts:13:14: error: `g` is `"n1" | "ntrue"`; this gives it `"n2"` [ts-assign-type]
        objects.ts:14:14: error: `h` is `"kA"`; this gives it `"ka"` [ts-assign-type]
        objects.ts:15:14: error: `i.onTap` is a number, and this leaves it out [ts-assign-type]
        objects.ts:16:14: error: `j` is `"a/c" | "a/d" | "b/c" | "b/d"`; this gives it `"a/e"` [ts-assign-type]
        objects.ts:17:14: error: `k` is a string of `a/${string}`; this gives it a string [ts-assign-type]
        objects.ts:18:31: error: `l.key` is `"kaB"`; this gives it `"kab"` [ts-assign-type]
        objects.ts:18:43: error: `l.up` is `"AB"`; this gives it `"aB"` [ts-assign-type]
        objects.ts:18:53: error: `l.both` is `"aB-ab"`; this gives it `"aB-aB"` [ts-assign-type]
        2 files, 14 errors, 0 warnings
        ljos: 14 errors
        """

    # TypeScript 7.0.2: TS2741 at 5:14, 12:14, 13:14, 14:14; TS2322 at 7:31, 8:40, 11:40, 19:36;
    # TS2353 at 9:32; TS2540 at 16:31. The other lines are accepted.
    Scenario: A record of a template's keys has the names the type parameter's strings make
      Given the file "objects.ts" without its indentation:
        """ts
        type On<T extends string> = Record<`on${T}`, number>;
        type Two<T extends string> = Record<`on${T}` | "off", number>;
        type Pair<A extends string, B extends string> = Record<`${A}-${B}`, 1>;
        export const count: number = 0;
        export const a: On<"Tap"> = {};
        export const b: On<"Tap" | "Hold"> = { onTap: 1, onHold: 2 };
        export const c: On<"Tap"> = { onTap: "x" };
        export const d: On<string> = { onA: 1, onB: "x" };
        export const e: On<string> = { a: 1 };
        export const f: Partial<On<"Tap">> = {};
        export const g: Partial<On<"Tap">> = { onTap: "x" };
        export const h: Two<"Tap"> = { onTap: 1 };
        export const i: Pair<"a" | "b", "c"> = { "a-c": 1 };
        export const j: Record<"a" | "z", 1> = { a: 1 };
        export const k: Readonly<On<"Tap">> = { onTap: 1 };
        export function l(): void { k.onTap = 2; }
        export function m<T extends string>(name: T, on: On<T>): T { return name; }
        export const n: "Tap" = m("Tap", { onTap: 1 });
        export const o: "Tap" = m("Tap", { onTap: "x" });
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:14: error: `a.onTap` is a number, and this leaves it out [ts-assign-type]
        objects.ts:7:31: error: `c.onTap` is a number; this gives it a string [ts-assign-type]
        objects.ts:8:40: error: `d.onB` is a number; this gives it a string [ts-assign-type]
        objects.ts:9:32: error: `e` is `{ [key: `on${string}`]: number }`, which has no `a` [ts-assign-type]
        objects.ts:11:40: error: `g.onTap` is a number or undefined; this gives it a string [ts-assign-type]
        objects.ts:12:14: error: `h.off` is a number, and this leaves it out [ts-assign-type]
        objects.ts:13:14: error: `i.b-c` is a number, and this leaves it out [ts-assign-type]
        objects.ts:14:14: error: `j.z` is a number, and this leaves it out [ts-assign-type]
        objects.ts:16:31: error: `onTap` is readonly: build a new object with the value it should have [ts-readonly]
        objects.ts:19:36: error: `on.onTap` is a number; this gives it a string [ts-assign-type]
        2 files, 10 errors, 0 warnings
        ljos: 10 errors
        """

    # TypeScript 7.0.2: TS2322 at 1:59, 2:65, 3:53, 4:73, 5:50, 6:55, 7:70, 8:65, 9:54, 10:74;
    # TS2339 at 11:68. The other lines are accepted.
    Scenario: A template of a type parameter goes only where every string a call could make of it goes
      Given the file "objects.ts" without its indentation:
        """ts
        export function a<T extends string>(v: `k${T}`): number { return v; }
        export function b<T extends string>(v: `k${T}`): `x${string}` { return v; }
        export function c<T extends string>(v: `${T}`): T { return v; }
        export function d<T extends string, V extends T>(v: `k${T}`): `k${V}` { return v; }
        export function e<T extends string>(): `k${T}` { return "ka"; }
        export function f<T extends string>(): Uppercase<T> { return "A"; }
        export function g<T extends string>(v: Uppercase<T>): Lowercase<T> { return v; }
        export function h<T extends string>(v: `a${string}`): `a${T}` { return v; }
        export function i<T extends string>(v: T): `b${T}` { return `a${v}`; }
        export function j<T extends string>(v: { k: `k${T}` }): { k: `x${T}` } { return v; }
        export function k<T extends string>(v: `k${T}`): string { return v.zz; }
        export function l<T extends string>(v: `k${T}`): string { return v.charAt(0) + v.toUpperCase(); }
        export function m<T extends string>(v: `k${T}`): `k${string}` { return v; }
        export function n<T extends "a" | "b">(v: `k${T}`): "ka" | "kb" { return v; }
        export function o<T extends number>(v: `k${T}`): `k${number}` { return v; }
        export function p<T extends string, V extends T>(v: `k${V}`): `k${T}` { return v; }
        export function q<T extends string, V extends T>(v: Uppercase<V>): Uppercase<T> { return v; }
        export function r<T extends string>(v: T): `a${T}` { return `a${v}`; }
        export function s<T extends string>(v: readonly `k${T}`[]): readonly `k${string}`[] { return v; }
        export function t<T extends string>(v: `k${T}`): { length: number } { return v; }
        export const count: number = 0;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:59: error: this function returns a number; this gives it a string of `k${T}` [ts-assign-type]
        objects.ts:2:65: error: this function returns a string of `x${string}`; this gives it a string of `k${T}` [ts-assign-type]
        objects.ts:3:53: error: this function returns a `T`; this gives it a string of `${T}` [ts-assign-type]
        objects.ts:4:73: error: this function returns a string of `k${V}`; this gives it a string of `k${T}` [ts-assign-type]
        objects.ts:5:50: error: this function returns a string of `k${T}`; this gives it a string [ts-assign-type]
        objects.ts:6:55: error: this function returns a string of `Uppercase<T>`; this gives it a string [ts-assign-type]
        objects.ts:7:70: error: this function returns a string of `Lowercase<T>`; this gives it a string of `Uppercase<T>` [ts-assign-type]
        objects.ts:8:65: error: this function returns a string of `a${T}`; this gives it a string of `a${string}` [ts-assign-type]
        objects.ts:9:54: error: this function returns a string of `b${T}`; this gives it a string of `a${T}` [ts-assign-type]
        objects.ts:10:74: error: this function returns `{ k: `x${T}` }`; this gives it `{ k: `k${T}` }`, whose `k` is a string of `k${T}`, not a string of `x${T}` [ts-assign-type]
        objects.ts:11:68: error: `zz` has no type: a string of `k${T}` has no member of that name [ts-no-any]
        2 files, 11 errors, 0 warnings
        ljos: 11 errors
        """

    # TypeScript 7.0.2: TS2322 at 3:69, 5:71, 7:60, 10:73, 15:75, 16:63. The other lines are accepted: the
    # text of a number, of `true`, of `false`, of undefined and of null (which only a type of the
    # platform's makes) is known, and is held to the case letter by letter (`1e+21`).
    Scenario: A template of a type parameter goes where a case is wanted when the texts its constraint names are of the case
      Given the file "objects.ts" without its indentation:
        """ts
        export function one<T extends 1>(x: `${T}`): Uppercase<string> { return x }
        export function few<T extends 1 | -2>(x: `${T}`): Lowercase<string> { return x }
        export function big<T extends 1e21>(x: `${T}`): Uppercase<string> { return x }
        export function low<T extends 1e21>(x: `${T}`): Lowercase<string> { return x }
        export function any<T extends number>(x: `${T}`): Uppercase<string> { return x }
        export function num<T extends 1>(x: `${T}`): `${number}` { return x }
        export function int<T extends 1>(x: `${T}`): `${bigint}` { return x }
        export function yes<T extends true>(x: `${T}`): Lowercase<string> { return x }
        export function bool<T extends boolean>(x: `${T}`): Lowercase<string> { return x }
        export function loud<T extends boolean>(x: `${T}`): Uppercase<string> { return x }
        export function within<T extends 1>(x: `a${T}`): `a${Uppercase<string>}` { return x }
        const sent = new Headers().get("a")
        type None = Exclude<typeof sent, string>
        export function gone<T extends undefined>(x: `${T}`): Lowercase<string> { return x }
        export function GONE<T extends undefined>(x: `${T}`): Uppercase<string> { return x }
        export function nil<T extends None>(x: `${T}`): `${number}` { return x }
        export function none<T extends None>(x: `${T}`): Lowercase<string> { return x }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:69: error: this function returns a string of `Uppercase<string>`; this gives it a string of `${T}` [ts-assign-type]
        objects.ts:5:71: error: this function returns a string of `Uppercase<string>`; this gives it a string of `${T}` [ts-assign-type]
        objects.ts:7:60: error: this function returns a string of `${bigint}`; this gives it a string of `${T}` [ts-assign-type]
        objects.ts:10:73: error: this function returns a string of `Uppercase<string>`; this gives it a string of `${T}` [ts-assign-type]
        objects.ts:15:75: error: this function returns a string of `Uppercase<string>`; this gives it a string of `${T}` [ts-assign-type]
        objects.ts:16:63: error: this function returns a string of `${number}`; this gives it a string of `${T}` [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript 7.0.2: TS2322 at 9:14, 10:14, 11:35, 12:14, 13:14, 14:14, 15:14, 16:14, 17:14,
    # 18:14, 19:14, 24:54; TS2345 at 20:22, 21:25, 22:23, 23:24. The other lines are accepted.
    Scenario: A call finds a type parameter in the template it is written in
      Given the file "objects.ts" without its indentation:
        """ts
        declare function key<T extends string>(v: `k${T}`, other?: T[]): { v: T };
        declare function digits<T extends number>(v: `n${T}`): { v: T };
        declare function some<T extends "a" | "b">(v: `k${T}`): { v: T };
        declare function upper<T extends string>(v: Uppercase<T>): { v: T };
        declare function twice<T extends string>(v: `${T}${T}`): { v: T };
        declare function pixels<T extends string>(v: `${T}px` | "auto"): { v: T };
        declare function split<T extends string, U extends string>(v: `${T}-${U}`): { v: T; u: U };
        declare function all<T extends string>(v: readonly `k${T}`[]): { v: T };
        export const a: 0 = key("ka");
        export const b: 0 = key("ka", ["b"]);
        export function c(s: string): 0 { return key(`k${s}`); }
        export const d: 0 = digits("n12");
        export const e: 0 = digits("n01");
        export const f: 0 = upper("A");
        export const g: 0 = twice("ab");
        export const h: 0 = pixels("4px");
        export const i: 0 = pixels("auto");
        export const j: 0 = split("a-b-c");
        export const k: 0 = all(["ka", "kb"]);
        export const l = key("xa");
        export const m = digits("nx");
        export const n = some("kc");
        export const o = upper("a");
        export function p<U extends string>(v: `k${U}`): 0 { return key(v); }
        export const count: number = 0;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:9:14: error: `a` is `0`; this gives it `{ v: "a" }` [ts-assign-type]
        objects.ts:10:14: error: `b` is `0`; this gives it `{ v: "a" | "b" }` [ts-assign-type]
        objects.ts:11:35: error: this function returns `0`; this gives it `{ v: string }` [ts-assign-type]
        objects.ts:12:14: error: `d` is `0`; this gives it `{ v: 12 }` [ts-assign-type]
        objects.ts:13:14: error: `e` is `0`; this gives it `{ v: number }` [ts-assign-type]
        objects.ts:14:14: error: `f` is `0`; this gives it `{ v: string }` [ts-assign-type]
        objects.ts:15:14: error: `g` is `0`; this gives it `{ v: "a" | "b" }` [ts-assign-type]
        objects.ts:16:14: error: `h` is `0`; this gives it `{ v: "4" }` [ts-assign-type]
        objects.ts:17:14: error: `i` is `0`; this gives it `{ v: string }` [ts-assign-type]
        objects.ts:18:14: error: `j` is `0`; this gives it `{ v: "a"; u: "b-c" }` [ts-assign-type]
        objects.ts:19:14: error: `k` is `0`; this gives it `{ v: "a" | "b" }` [ts-assign-type]
        objects.ts:20:22: error: `v` is a string of `k${string}`; this gives it a string [ts-assign-type]
        objects.ts:21:25: error: `v` is a string of `n${number}`; this gives it a string [ts-assign-type]
        objects.ts:22:23: error: `v` is `"ka" | "kb"`; this gives it `"kc"` [ts-assign-type]
        objects.ts:23:24: error: `v` is a string of `Uppercase<string>`; this gives it a string [ts-assign-type]
        objects.ts:24:54: error: this function returns `0`; this gives it `{ v: U }` [ts-assign-type]
        2 files, 16 errors, 0 warnings
        ljos: 16 errors
        """

    # TypeScript 7.0.2: TS2322 at 10:35, 11:47, 12:14, 13:35, 14:14, 15:35, 16:14, 17:14, 18:14,
    # 19:35, 20:14, 21:24, 22:24, 23:30.
    Scenario: A string written where a template with a type parameter stands is kept as written
      Given the file "objects.ts" without its indentation:
        """ts
        declare function same<T extends string>(v: T): { v: T };
        declare function key<T extends string>(v: `k${T}`): { v: T };
        declare function auto<T extends string>(v: readonly (`k${T}` | "auto")[]): { v: T };
        declare function list<T extends string>(v: readonly T[]): { v: T };
        declare function box<T extends string>(v: { k: `k${T}` }): { v: T };
        declare function boxes<T extends string>(v: { k: readonly `k${T}`[] }): { v: T };
        declare function pair<T extends string>(v: readonly [`k${T}`, number]): { v: T };
        declare function give<T extends string>(v: () => `k${T}`): { v: T };
        declare function both<T extends string, U>(v: { k: `k${T}`; u: U }): { v: T; u: U };
        export function a(s: string): 0 { return same(`k${s}`); }
        export function b(s: string, c: boolean): 0 { return key(c ? `k${s}` : "ka"); }
        export const c: 0 = auto(["ka", "auto"]);
        export function d(s: string): 0 { return list([`k${s}`, "a"]); }
        export const e: 0 = box({ k: "ka" });
        export function f(s: string): 0 { return box({ k: `k${s}` }); }
        export const g: 0 = boxes({ k: ["ka", "kb"] });
        export const h: 0 = pair(["ka", 1]);
        export const i: 0 = give(() => "ka");
        export function j(s: string): 0 { return give(() => `k${s}`); }
        export const k: 0 = both({ k: "ka", u: 1 });
        export const l = auto(["xa"]);
        export const m = box({ k: "xa" });
        export const n = pair(["ka", "b"]);
        export const count: number = 0;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:10:35: error: this function returns `0`; this gives it `{ v: `k${string}` }` [ts-assign-type]
        objects.ts:11:47: error: this function returns `0`; this gives it `{ v: string }` [ts-assign-type]
        objects.ts:12:14: error: `c` is `0`; this gives it `{ v: "a" }` [ts-assign-type]
        objects.ts:13:35: error: this function returns `0`; this gives it `{ v: "a" | `k${string}` }` [ts-assign-type]
        objects.ts:14:14: error: `e` is `0`; this gives it `{ v: "a" }` [ts-assign-type]
        objects.ts:15:35: error: this function returns `0`; this gives it `{ v: string }` [ts-assign-type]
        objects.ts:16:14: error: `g` is `0`; this gives it `{ v: "a" | "b" }` [ts-assign-type]
        objects.ts:17:14: error: `h` is `0`; this gives it `{ v: "a" }` [ts-assign-type]
        objects.ts:18:14: error: `i` is `0`; this gives it `{ v: "a" }` [ts-assign-type]
        objects.ts:19:35: error: this function returns `0`; this gives it `{ v: string }` [ts-assign-type]
        objects.ts:20:14: error: `k` is `0`; this gives it `{ v: "a"; u: number }` [ts-assign-type]
        objects.ts:21:24: error: `v[0]` is `"auto" | `k${string}``; this gives it `"xa"` [ts-assign-type]
        objects.ts:22:24: error: `v.k` is a string of `k${string}`; this gives it a string [ts-assign-type]
        objects.ts:23:30: error: `v[1]` is a number; this gives it a string [ts-assign-type]
        2 files, 14 errors, 0 warnings
        ljos: 14 errors
        """

    # TypeScript 7.0.2: TS2322 at 10:14, 11:14, 12:14, 13:14, 14:14, 15:14, 16:14, 17:14, 18:29,
    # 19:33, 20:38, 21:53, 23:14. Line 22 is accepted.
    Scenario: A string a function returns where a template with a type parameter stands is kept too
      Given the file "objects.ts" without its indentation:
        """ts
        declare function give<T extends string>(v: () => `k${T}`): { v: T };
        declare function later<T extends string>(v: () => Promise<`k${T}`>): { v: T };
        declare function deep<T extends string>(v: () => { k: `k${T}` }): { v: T };
        declare function box<T extends string>(v: { k: () => `k${T}` }): { v: T };
        declare function list<T extends string>(v: readonly (() => `k${T}`)[]): { v: T };
        declare function told<T extends string>(v: (n: number) => `k${T}`): { v: T };
        declare function both<T extends string, U>(u: U, v: (u: U) => `k${T}`): { v: T; u: U };
        declare function mixed<T extends string>(v: { k: `k${T}`; f: (n: number) => `k${T}` }): { v: T };
        declare function rows<T extends string>(v: () => readonly `k${T}`[]): { v: T };
        export const a: 0 = give(() => "ka");
        export const b: 0 = later(async () => "ka");
        export const c: 0 = deep(() => ({ k: "ka" }));
        export const d: 0 = box({ k: () => { return "ka"; } });
        export const e: 0 = list([() => "ka", () => "kb"]);
        export const f: 0 = told((n) => { if (n > 1) { return "ka"; } return "kb"; });
        export const g: 0 = both(1, (u) => "ka");
        export const h: 0 = mixed({ k: "ka", f: (n) => "ka" });
        export const i = give(() => "xa");
        export const j = box({ k: () => "xa" });
        export const k = told((n) => { const s: string = n; return "ka"; });
        export const l = mixed({ k: "ka", f: (n) => { const s: string = n; return "ka"; } });
        export const m: () => `k${string}` = () => "ka";
        export const n: 0 = rows(() => ["ka", "kb"]);
        export const count: number = 0;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:10:14: error: `a` is `0`; this gives it `{ v: "a" }` [ts-assign-type]
        objects.ts:11:14: error: `b` is `0`; this gives it `{ v: "a" }` [ts-assign-type]
        objects.ts:12:14: error: `c` is `0`; this gives it `{ v: "a" }` [ts-assign-type]
        objects.ts:13:14: error: `d` is `0`; this gives it `{ v: "a" }` [ts-assign-type]
        objects.ts:14:14: error: `e` is `0`; this gives it `{ v: "a" | "b" }` [ts-assign-type]
        objects.ts:15:14: error: `f` is `0`; this gives it `{ v: "a" | "b" }` [ts-assign-type]
        objects.ts:16:14: error: `g` is `0`; this gives it `{ v: "a"; u: number }` [ts-assign-type]
        objects.ts:17:14: error: `h` is `0`; this gives it `{ v: "a" }` [ts-assign-type]
        objects.ts:18:29: error: this function returns a string of `k${string}`; this gives it a string [ts-assign-type]
        objects.ts:19:33: error: this function returns a string of `k${string}`; this gives it a string [ts-assign-type]
        objects.ts:20:38: error: `s` is a string; this gives it a number [ts-assign-type]
        objects.ts:21:53: error: `s` is a string; this gives it a number [ts-assign-type]
        objects.ts:23:14: error: `n` is `0`; this gives it `{ v: "a" | "b" }` [ts-assign-type]
        2 files, 13 errors, 0 warnings
        ljos: 13 errors
        """

    # TypeScript 7.0.2: TS2322 at 2:42, 3:37, 4:72, 5:52, 6:64, 7:71, 9:72; TS2353 at 8:53. The
    # other lines are accepted.
    Scenario: A cased hole takes the text that casing leaves as it was
      Given the file "objects.ts" without its indentation:
        """ts
        type U = Uppercase<string>;
        export const a = (v: `A${string}`): U => v;
        export const b = (v: `a${U}`): U => v;
        export const c = <T extends string>(v: `${T}A`): Capitalize<string> => v;
        export const d = (v: `1${number}`): `${number}` => v;
        export const e = <T extends "a" | "B">(v: `k${T}`): `k${U}` => v;
        export const f = <T extends `${number}`>(v: `k${T}`): `k${number}` => v;
        export const g: { [k: `k${U}`]: number } = { kA: 1, ka: 2 };
        export const h = (v: { [k: `k${U}`]: string }, k: `kA${U}`): number => v[k];
        export const i = (v: `A${U}`): U => v;
        export const j = (v: `kA${U}`): `k${U}` => v;
        export const k = (v: `A${string}`): Capitalize<string> => v;
        export const l = <T extends string>(v: `A${T}`): Capitalize<string> => v;
        export const m = <T extends string>(v: `kA${Uppercase<T>}`): `k${U}` => v;
        export const n = <T extends "1" | "2">(v: `k${T}`): `k${number}` => v;
        export const o = <T extends "ab">(v: Uppercase<T>): `A${string}` => v;
        export const p = <T extends string>(v: `k${string & T}`): `k${T}` => v;
        export const count: number = 0;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:42: error: this function returns a string of `Uppercase<string>`; this gives it a string of `A${string}` [ts-assign-type]
        objects.ts:3:37: error: this function returns a string of `Uppercase<string>`; this gives it a string of `a${Uppercase<string>}` [ts-assign-type]
        objects.ts:4:72: error: this function returns a string of `Capitalize<string>`; this gives it a string of `${T}A` [ts-assign-type]
        objects.ts:5:52: error: this function returns a string of `${number}`; this gives it a string of `1${number}` [ts-assign-type]
        objects.ts:6:64: error: this function returns a string of `k${Uppercase<string>}`; this gives it a string of `k${T}` [ts-assign-type]
        objects.ts:7:71: error: this function returns a string of `k${number}`; this gives it a string of `k${T}` [ts-assign-type]
        objects.ts:8:53: error: `g` is `{ [key: `k${Uppercase<string>}`]: number }`, which has no `ka` [ts-assign-type]
        objects.ts:9:72: error: this function returns a number; this gives it a string or undefined [ts-assign-type]
        2 files, 8 errors, 0 warnings
        ljos: 8 errors
        """

    # TypeScript 7.0.2: TS2322 at 1:61, 2:66, 3:67, 4:67, 5:66, 6:63, 7:77, 8:62, 10:49, 11:70. The
    # other lines are accepted.
    Scenario: A template of a type parameter keeps the type parameter, and is cased around it
      Given the file "objects.ts" without its indentation:
        """ts
        export const a = <T extends string>(v: `k${T}` | "z"): 0 => v;
        export const b = <T extends string>(v: Uppercase<`k${T}`>): 0 => v;
        export const c = <T extends string>(v: Capitalize<`${T}x`>): 0 => v;
        export const d = <T extends string>(v: Capitalize<`k${T}`>): 0 => v;
        export const e = <T extends string>(v: Uppercase<T> | "A"): 0 => v;
        export const f = <T extends string>(v: `${T}${string}`): 0 => v;
        export const g = <T extends string, V extends string>(v: `${T}-${V}`): 0 => v;
        export const h = <T extends string>(v: "ka" & `k${T}`): 0 => v;
        export const i = <T extends string>(v: "xa" & `k${T}`): 0 => v;
        export const j = <T>(v: `k${T & string}`): 0 => v;
        export const k = <T extends string>(v: `k${T}` | `k${string}`): 0 => v;
        export const count: number = 0;
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:61: error: this function returns `0`; this gives it `"z" | `k${T}`` [ts-assign-type]
        objects.ts:2:66: error: this function returns `0`; this gives it ``K${Uppercase<T>}`` [ts-assign-type]
        objects.ts:3:67: error: this function returns `0`; this gives it ``${Capitalize<T>}x`` [ts-assign-type]
        objects.ts:4:67: error: this function returns `0`; this gives it ``K${T}`` [ts-assign-type]
        objects.ts:5:66: error: this function returns `0`; this gives it `"A" | Uppercase<T>` [ts-assign-type]
        objects.ts:6:63: error: this function returns `0`; this gives it ``${T}${string}`` [ts-assign-type]
        objects.ts:7:77: error: this function returns `0`; this gives it ``${T}-${V}`` [ts-assign-type]
        objects.ts:8:62: error: this function returns `0`; this gives it `"ka" & `k${T}`` [ts-assign-type]
        objects.ts:10:49: error: this function returns `0`; this gives it ``k${T & string}`` [ts-assign-type]
        objects.ts:11:70: error: this function returns `0`; this gives it ``k${string}` | `k${T}`` [ts-assign-type]
        2 files, 10 errors, 0 warnings
        ljos: 10 errors
        """

  Rule: An index signature is held to each wider one whose keys hold its own

    # TypeScript: TS2413 at 1, 2, 3 and 4, twice at the `k${number}` index of 5 and once at its
    # `k${string}` one; 6 and 7 are accepted. A `${number}` index is held to a number one, and a
    # template to `string` and to each template that holds it. The checker says one finding at a
    # place, tsc's first.
    Scenario: An index signature whose value does not fit a wider one's is an error
      Given the file "objects.ts" without its indentation:
        """ts
        type S = { [key: `k${string}`]: "b"; [key: `k${number}`]: string }
        type D = { [key: string]: number; [key: `data-${string}`]: string }
        type N = { [key: number]: "a"; [key: `${number}`]: "b" }
        type Big = { [key: string]: "a"; [key: `${bigint}`]: "a" | "b" }
        type Multi = { [key: string]: "a"; [key: `k${string}`]: "a" | "b"; [key: `k${number}`]: "c" }
        type Fine = { [key: `k${string}`]: string; [key: `k${number}`]: "b"; [key: `${number}`]: number }
        type Apart = { [key: `a${string}`]: "a"; [key: `${number}px`]: "b"; [key: number]: "c"; [key: symbol]: "d" }
        export type All = S | D | N | Big | Multi | Fine | Apart
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:38: error: a `k${number}` key of this object type is `string`, and every `k${string}` key is `"b"`: a `k${number}` key is a `k${string}` key too [ts-assign-type]
        objects.ts:2:35: error: a `data-${string}` key of this object type is a string, and every string key is a number: a `data-${string}` key is a string key too [ts-assign-type]
        objects.ts:3:32: error: a `${number}` key of this object type is `"b"`, and every number key is `"a"`: a `${number}` key is a number key too [ts-assign-type]
        objects.ts:4:34: error: a `${bigint}` key of this object type is `"a" | "b"`, and every string key is `"a"`: a `${bigint}` key is a string key too [ts-assign-type]
        objects.ts:5:36: error: a `k${string}` key of this object type is `"a" | "b"`, and every string key is `"a"`: a `k${string}` key is a string key too [ts-assign-type]
        objects.ts:5:68: error: a `k${number}` key of this object type is `"c"`, and every `k${string}` key is `"a" | "b"`: a `k${number}` key is a `k${string}` key too [ts-assign-type]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript: TS2413 at 2, 3, 6 and 9; 7 is accepted, as its base has said it. Said at an
    # index signature the interface writes, else at its name.
    Scenario: An interface's index signature is held to those it inherits, and inherited ones to each other
      Given the file "objects.ts" without its indentation:
        """ts
        interface Wide { [key: `k${string}`]: "a" }
        interface Narrow extends Wide { [key: `k${number}`]: "b" }
        interface Wider extends Wide { [key: string]: "b" }
        interface Left { [key: string]: "a" }
        interface Right { [key: `k${string}`]: "b" }
        interface Joined extends Left, Right {}
        interface Again extends Narrow {}
        interface Numbered { [key: number]: "c" }
        interface Both extends Left, Numbered {}
        export type All = Narrow | Wider | Joined | Again | Both
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:33: error: a `k${number}` key of this object type is `"b"`, and every `k${string}` key is `"a"`: a `k${number}` key is a `k${string}` key too [ts-assign-type]
        objects.ts:3:32: error: a `k${string}` key of this object type is `"a"`, and every string key is `"b"`: a `k${string}` key is a string key too [ts-assign-type]
        objects.ts:6:11: error: a `k${string}` key of this object type is `"b"`, and every string key is `"a"`: a `k${string}` key is a string key too [ts-assign-type]
        objects.ts:9:11: error: a number key of this object type is `"c"`, and every string key is `"a"`: a number key is a string key too [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2430 at 3, 4, 5 and 12, TS2413 at 7; 9 and 14 are accepted. An interface is
    # held to each base it extends: what it reads by a key of each index signature of a base fits
    # that signature, whether it is its own or another base's, readonly or not. Where it reads
    # more than one, as `S` does an `ab${string}` key, it reads them all at once. tsc says no
    # TS2413 where one base has both signatures, and this is what holds them. Said at its name.
    Scenario: An interface's index signature fits each base it extends that has its key
      Given the file "objects.ts" without its indentation:
        """ts
        interface A { [key: number]: string }
        interface B { [key: string]: number; [key: number]: number }
        interface C extends A, B {}
        interface D extends B, A {}
        interface Own extends A { readonly [key: number]: boolean }
        interface P { [key: `a${string}`]: "p" }
        interface Q extends P { [key: `ab${string}`]: "q" }
        interface R { [key: `ab${string}`]: "p" | "r" }
        interface S extends Q, R {}
        interface Counted { [key: symbol]: number }
        interface Named { [key: symbol]: string }
        interface V extends Counted, Named {}
        interface Text { [key: string]: string }
        interface Fine extends A, Text {}
        export type All = C | D | Own | S | V | Fine
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:11: error: a number key of `C` is a string, and every number key of `B`, which it extends, is a number [ts-assign-type]
        objects.ts:4:11: error: a number key of `D` is a number, and every number key of `A`, which it extends, is a string [ts-assign-type]
        objects.ts:5:11: error: a number key of `Own` is a boolean, and every number key of `A`, which it extends, is a string [ts-assign-type]
        objects.ts:7:25: error: a `ab${string}` key of this object type is `"q"`, and every `a${string}` key is `"p"`: a `ab${string}` key is a `a${string}` key too [ts-assign-type]
        objects.ts:12:11: error: a symbol key of `V` is a number, and every symbol key of `Named`, which it extends, is a string [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2430 at 4, TS2413 at 6 and 7; 3 is accepted. `A` takes its string index from
    # `B` and its number index from `C`, which do not fit each other, yet tsc says nothing there:
    # `C` has both, so TS2413 leaves the pair to TS2430, and TS2430 holds each base's signature
    # alone, which `A` fits. Where no base has both, as for `G`, or the narrower one is its own,
    # as for `F`, TS2413 is said.
    Scenario: An interface whose inherited indexes come from two bases is held as tsc holds it
      Given the file "objects.ts" without its indentation:
        """ts
        interface B { [k: string]: string }
        interface C { [k: string]: unknown; [k: number]: boolean }
        interface A extends B, C {}
        interface D extends C, B {}
        interface E { [k: number]: boolean }
        interface G extends B, E {}
        interface F extends B, C { [k: number]: boolean }
        export type All = A | D | G | F
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:11: error: a string key of `D` is an unknown value, and every string key of `B`, which it extends, is a string [ts-assign-type]
        objects.ts:6:11: error: a number key of this object type is a boolean, and every string key is a string: a number key is a string key too [ts-assign-type]
        objects.ts:7:28: error: a number key of this object type is a boolean, and every string key is a string: a number key is a string key too [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2413 at 8; 7 is accepted. A base's index is held to what the interface reads by
    # its key from every index that covers it at once: `E` reads a `x${string}z` key as `"a" | "b"`
    # from A and `"b" | "c"` from B together, `"b"`, which fits C's. `G` has no base with both of
    # its pair, so the pair is held to each other.
    Scenario: An interface's index is held to a base by all the indexes that read its key together
      Given the file "objects.ts" without its indentation:
        """ts
        interface A { [k: `x${string}`]: "a" | "b" }
        interface B {
          [k: `x${string}`]: unknown
          [k: `x${string}z`]: "b" | "c"
        }
        interface C { [k: `x${string}z`]: "b" | "d" }
        interface E extends A, B, C {}
        interface G extends A, C {}
        export type All = E | G
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:8:11: error: a `x${string}z` key of this object type is `"b" | "d"`, and every `x${string}` key is `"a" | "b"`: a `x${string}z` key is a `x${string}` key too [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2430 at 9; 8 is accepted. What a key reads from indexes of object types at once
    # has each one's members: `E` reads a `x${string}z` key as `{ a }` from A and `{ b }` from B
    # together, which has all C wants; for D, `H` has no `c`.
    Scenario: An interface's index is held to a base by the members of all the object types its key reads
      Given the file "objects.ts" without its indentation:
        """ts
        interface A { [k: `x${string}`]: { a: number } }
        interface B {
          [k: `x${string}`]: unknown
          [k: `x${string}z`]: { b: number }
        }
        interface C { [k: `x${string}z`]: { a: number; b: number } }
        interface D { [k: `x${string}z`]: { a: number; c: number } }
        interface E extends A, B, C {}
        interface H extends A, B, D {}
        export type All = E | H
        export const count: number = 1
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:9:11: error: a `x${string}z` key of `H` is `{ a: number } & { b: number }`, and every `x${string}z` key of `D`, which it extends, is `{ a: number; c: number }` [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2413 at 5, and twice at 7, once for each template of the union. An index
    # signature written with an alias or a union of keys is said where it is written, one finding
    # at a place, tsc's first.
    Scenario: An inherited index signature is held to one written with an alias or a union of keys
      Given the file "objects.ts" without its indentation:
        """ts
        type Num = number
        type Pair = `a${string}` | `b${string}`
        interface Base { [key: string]: string }
        interface Wide { [key: string]: string }
        interface Sub extends Base { [key: Num]: number }
        interface Plain { [key: string]: string }
        interface Paired extends Wide { [key: Pair]: number }
        export type All = Sub | Paired | Plain
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:30: error: a number key of this object type is a number, and every string key is a string: a number key is a string key too [ts-assign-type]
        objects.ts:7:33: error: a `a${string}` key of this object type is a number, and every string key is a string: a `a${string}` key is a string key too [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2413 at 3:11, twice at 3:28 and twice at 6:28, TS2411 and TS2413 at 8. The checker says
    # one finding at a place, the first of TypeScript's: by code, then by its text.
    Scenario: Two indexes that do not fit at one place are said as TypeScript orders them
      Given the file "objects.ts" without its indentation:
        """ts
        interface X { [k: number]: number }
        interface W { [k: `${number}`]: string }
        interface Z extends X, W { [k: string]: boolean }
        interface P { [k: `a${string}`]: number }
        interface Q { [k: `b${string}`]: number }
        interface R extends Q, P { [k: string]: boolean }
        interface S { a: number; [k: `z${string}`]: number }
        interface T extends S { [k: string]: boolean }
        export type All = Z | R | T
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:11: error: a `${number}` key of this object type is a string, and every number key is a number: a `${number}` key is a number key too [ts-assign-type]
        objects.ts:3:28: error: a `${number}` key of this object type is a string, and every string key is a boolean: a `${number}` key is a string key too [ts-assign-type]
        objects.ts:6:28: error: a `a${string}` key of this object type is a number, and every string key is a boolean: a `a${string}` key is a string key too [ts-assign-type]
        objects.ts:8:25: error: `a` is a number, and every string key of this object type is a boolean [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

  Rule: A member of an object type may be keyed by a well-known symbol

    # TypeScript: TS2322 at 2, TS2741 at 3, 5 and 9, TS2418 at 7:36; 6, 10 and 12 are accepted. The
    # checker says a member that is missing at the name and one that does not fit at the member, as
    # it does one with a name and as tsc does.
    Scenario: A type literal or interface that has a symbol's member wants it
      Given the file "objects.ts" without its indentation:
        """ts
        type Disposable = { [Symbol.dispose](): void }
        export const number: Disposable = 5
        export const empty: Disposable = {}
        interface Closer { [Symbol.asyncDispose]: () => Promise<void>; name: string }
        export const closer: Closer = { name: "x" }
        export const closed: Closer = { name: "x", async [Symbol.asyncDispose]() {} }
        export const wrong: Disposable = { [Symbol.dispose]: "s" }
        type Kept = Omit<{ "[Symbol.dispose]": string; [Symbol.dispose](): void }, "[Symbol.dispose]">
        export const kept: Kept = {}
        export const held: Kept = { [Symbol.dispose]() {} }
        type Optional = { readonly [Symbol.dispose]?: () => void }
        export const none: Optional = {}
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:14: error: `number` is `{ [Symbol.dispose]: () => void }`; this gives it a number [ts-assign-type]
        objects.ts:3:14: error: `empty.[Symbol.dispose]` is a function, and this leaves it out [ts-assign-type]
        objects.ts:5:14: error: `closer.[Symbol.asyncDispose]` is a function, and this leaves it out [ts-assign-type]
        objects.ts:7:36: error: `wrong.[Symbol.dispose]` is a function; this gives it a string [ts-assign-type]
        objects.ts:9:14: error: `kept.[Symbol.dispose]` is a function, and this leaves it out [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2411 at the `[Symbol.dispose]` member of 2; 3 is accepted. A member keyed by a
    # well-known symbol that does not fit an inherited symbol index is said at the member, never
    # at a member whose name is spelled the same.
    Scenario: A symbol's member that does not fit an inherited symbol index is said where it is written
      Given the file "objects.ts" without its indentation:
        """ts
        interface Base { [key: symbol]: number }
        interface Child extends Base { "[Symbol.dispose]": string; [Symbol.dispose](): void }
        interface Fits extends Base { [Symbol.asyncDispose]: number }
        export type All = Child | Fits
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:60: error: `[Symbol.dispose]` is a function, and every symbol key of this object type is a number [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2322 at 2, 4, 7, 8 and 9, TS2741 at 5 and 6.
    Scenario: What has no member of a well-known symbol does not go where one is wanted
      Given the file "objects.ts" without its indentation:
        """ts
        type It = { [Symbol.iterator](): number }
        export const number: It = 5
        interface Instance { [Symbol.hasInstance]: boolean }
        export const instance: Instance = 5
        export const untagged: { [Symbol.toStringTag]: string } = [1]
        export const nothing: { [Symbol.iterator](): Iterator<number> } = {}
        export const word: { [Symbol.toStringTag]: string } = "a"
        export const matched: { [Symbol.match]: string } = "a"
        export const key: keyof It = 3
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:14: error: `number` is `{ [Symbol.iterator]: () => number }`; this gives it a number [ts-assign-type]
        objects.ts:4:14: error: `instance` is `Instance`; this gives it a number [ts-assign-type]
        objects.ts:5:14: error: `untagged` is `{ [Symbol.toStringTag]: string }`; this gives it a number[] [ts-assign-type]
        objects.ts:6:14: error: `nothing.[Symbol.iterator]` is a function, and this leaves it out [ts-assign-type]
        objects.ts:7:14: error: `word` is `{ [Symbol.toStringTag]: string }`; this gives it a string [ts-assign-type]
        objects.ts:8:14: error: `matched` is `{ [Symbol.match]: string }`; this gives it a string [ts-assign-type]
        objects.ts:9:14: error: `key` is a symbol; this gives it a number [ts-assign-type]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    # TypeScript: TS2322 at 6 to 10; 2 to 5 are accepted.
    Scenario: What goes over a value of the library's gives what the value holds
      Given the file "objects.ts" without its indentation:
        """ts
        function* counts() { yield 1 }
        export const list: { [Symbol.iterator](): Iterator<number> } = [1, 2]
        export const text: { [Symbol.iterator](): Iterator<string> } = "ab"
        export const pairs: { [Symbol.iterator](): Iterator<[string, number]> } = new Map<string, number>()
        export const from: { [Symbol.iterator](): Iterator<number> } = counts()
        export const listed: { [Symbol.iterator](): Iterator<string> } = [1, 2]
        export const letters: { [Symbol.iterator](): Iterator<number> } = "ab"
        export const values: { [Symbol.iterator](): Iterator<string> } = new Map<string, number>()
        export const wrong: { [Symbol.iterator](): Iterator<string> } = counts()
        export const maybe: { [Symbol.iterator]?: number } = "a"
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:6:14: error: `listed` is `{ [Symbol.iterator]: () => Iterator<string> }`; this gives it a number[] [ts-assign-type]
        objects.ts:7:14: error: `letters` is `{ [Symbol.iterator]: () => Iterator<number> }`; this gives it a string [ts-assign-type]
        objects.ts:8:14: error: `values` is `{ [Symbol.iterator]: () => Iterator<string> }`; this gives it a Map [ts-assign-type]
        objects.ts:9:14: error: `wrong` is `{ [Symbol.iterator]: () => Iterator<string> }`; this gives it a Generator<number, void, unknown> [ts-assign-type]
        objects.ts:10:14: error: `maybe` is `{ [Symbol.iterator]?: number }`; this gives it a string [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 6; 1 to 5 are accepted.
    Scenario: A value of the library's has the members of well-known symbols its type declares
      Given the file "objects.ts" without its indentation:
        """ts
        export const map: { [Symbol.toStringTag]: string } = new Map<string, number>()
        export const maths: { [Symbol.toStringTag]: string } = Math
        export const later: { [Symbol.toStringTag]: string } = Promise.resolve(1)
        export const bytes: { [Symbol.toStringTag]: string } = new Uint8Array(2)
        export const call: { [Symbol.hasInstance](value: unknown): boolean } = () => 1
        export const tagged: { [Symbol.toStringTag]: number } = new Map<string, number>()
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:6:14: error: `tagged` is `{ [Symbol.toStringTag]: number }`; this gives it a Map [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2322 at 12, 13 and 14; it accepts every other line.
    Scenario: What stands beside ?? and || is read as the type of the left, and an empty array as any array
      Given the file "objects.ts" without its indentation:
        """ts
        type Named = { list: string[] }
        export const items = (xs?: number[]): number[] => (xs ?? []).map(n => n + 1)
        export const long = (m: Map<string, string[]>): number => (m.get("a") ?? []).length
        export const spread = (xs?: number[]) => [...(xs ?? []), 1]
        export const either = (xs: number[] | undefined): number => { let sum = 0; for (const n of xs || []) sum += n; return sum }
        export const held = (o?: Named): string[] => (o ?? { list: [] }).list
        export const call = (f?: (n: number) => number): number => (f ?? (n => n + 1))(1)
        export const pair = (t?: [number, string]): string => (t ?? [0, "x"])[1]
        export const kinds = (ks?: ("a" | "b")[]): ("a" | "b")[] => { const all = ks ?? ["a"]; return all }
        export const picked = (c: boolean) => (c ? [1] : []).map(n => n + 1)
        export const rows = [[], [1]].map(row => row.length)
        export const wrong = (xs?: number[]): string[] => { const all = xs ?? []; return all }
        export const text = (xs?: number[]): number[] => { const all = xs ?? ["a"]; return all }
        export const names = (c: boolean): string[] => { const all = c ? [1] : []; return all }
        export const given = (f?: (n: number) => number): void => { const g = f ?? (n => "a") }
        export const member = (s: string[], o?: { ns: (string | number)[]; f: () => number }): void => { const g = o ?? { ns: s, f: () => "a" } }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:12:75: error: this function returns a string[]; this gives it a number[] [ts-assign-type]
objects.ts:13:77: error: this function returns a number[]; this gives it a string[] or a number[] [ts-assign-type]
objects.ts:14:76: error: this function returns a string[]; this gives it a number[] [ts-assign-type]
2 files, 3 errors, 0 warnings
ljos: 3 errors
        """

    # TypeScript: TS2322 at 13, 14 and 15; it accepts every other line.
    Scenario: Library types that no value is both of make never
      Given the file "objects.ts" without its indentation:
        """ts
        type Gone<T> = (x: T) => never
        type Tag = { [Symbol.toStringTag]: 5 }
        export const bytes: Gone<Uint8Array & ArrayBuffer> = x => x
        export const map: Gone<Map<string, number> & Tag> = x => x
        export const promise: Gone<Promise<number> & Tag> = x => x
        export const response: Gone<Response & { type: "a" }> = x => x
        export const request: Gone<Request & { mode: "a" }> = x => x
        export const set: Gone<Set<string> & { size: "a" }> = x => x
        export const pattern: Gone<RegExp & { global: "a" }> = x => x
        export const error: Gone<Error & { message: 5 }> = x => x
        export const typed: Gone<Uint8Array & Int8Array> = x => x
        export const inside = (o: { s: Set<string> & { size: "a" } }): never => o.s
        export const kept: Gone<Response & { type: "basic" }> = x => x
        export const both: Gone<Map<string, number> & Promise<number>> = x => x
        export const named: Gone<Map<string, number> & { [Symbol.toStringTag]: "x" }> = x => x
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:13:62: error: this function returns never; this gives it `Response & { type: "basic" }` [ts-assign-type]
objects.ts:14:71: error: this function returns never; this gives it `Map<string, number> & Promise<number>` [ts-assign-type]
objects.ts:15:86: error: this function returns never; this gives it `Map<string, number> & { [Symbol.toStringTag]: "x" }` [ts-assign-type]
2 files, 3 errors, 0 warnings
ljos: 3 errors
        """
