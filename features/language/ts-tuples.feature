# Sources:
#   docs/DIALECT.md (§4.4: TypeScript modules)
#   https://www.typescriptlang.org/docs/handbook/2/objects.html#tuple-types
#   https://www.typescriptlang.org/docs/handbook/2/objects.html#readonly-tuple-types
#   https://www.typescriptlang.org/tsconfig/#exactOptionalPropertyTypes
# Qt imports only JavaScript: a `.ts` module is Ljós's own, so there is nothing to compare it with.
# Each verdict was checked against TypeScript 7.0.2 with Ljós's options (`--strict
# --noUncheckedIndexedAccess --exactOptionalPropertyTypes`); the comment above a scenario gives
# TypeScript's codes by line.

@ljos-only @headless
Feature: Tuple types in a TypeScript module, as TypeScript checks them
  A tuple type is an array that knows how many elements it has and the type
  of each: `[number, string]`. An element may be optional (`string?`) or
  the rest of the tuple (`...string[]`), and `readonly` keeps it from
  changing. A tuple is read by index and by destructuring, and goes where
  an array of all its elements' types, or an object of its members, is
  wanted.

  Background:
    Given the file "Use.ljos":
      """ljos
      import Ljos.Ui
      import "objects.ts" as Objects
      Item {
        property int count: Objects.count
      }
      """

  Rule: A tuple holds as many elements as it says, each of its own type

    # TypeScript: TS2322 at 2, 3, 4, 6 and 8; 1 is accepted.
    Scenario: An array goes where a tuple is wanted only with the elements the tuple says
      Given the file "objects.ts" without its indentation:
        """ts
        export const ok: [number, string] = [1, "a"]
        export const wrong: [number, string] = [1, 2]
        export const short: [number, string] = [1]
        export const long: [number, string] = [1, "a", 3]
        const xs: number[] = [1, 2]
        export const list: [number, string] = xs
        const loose = [1, "a"]
        export const guessed: [number, string] = loose
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:44: error: `wrong[1]` is a string; this gives it a number [ts-assign-type]
        objects.ts:3:14: error: `short` is a [number, string]; this gives it a [number] [ts-assign-type]
        objects.ts:4:14: error: `long` is a [number, string]; this gives it a [number, string, number] [ts-assign-type]
        objects.ts:6:14: error: `list` is a [number, string]; this gives it a number[] [ts-assign-type]
        objects.ts:8:14: error: `guessed` is a [number, string]; this gives it a (string | number)[] [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 3, 5 and 7, TS2493 at 5; 2, 4 and 8 are accepted.
    Scenario: An element is read by its index or by destructuring, as the type it has there
      Given the file "objects.ts" without its indentation:
        """ts
        const pair: [number, string] = [1, "a"]
        export const first: number = pair[0]
        export const second: number = pair[1]
        export const size: 2 = pair.length
        export const past: string = pair[2]
        const [n, s] = pair
        export const named: string = n
        export const told: string = s
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `second` is a number; this gives it a string [ts-assign-type]
        objects.ts:5:14: error: `past` is a string; this gives it undefined [ts-assign-type]
        objects.ts:5:34: error: `pair[2]` is past the end: `[number, string]` has no element at index 2 [ts-index-undefined]
        objects.ts:7:14: error: `named` is a string; this gives it a number [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2493 at 2 and 5, TS2322 at 3 and 6; 4 and 7 are accepted.
    Scenario: An element past the end is said at its index, and is read as undefined
      Given the file "objects.ts" without its indentation:
        """ts
        declare const pair: [number, string]
        const [n, s, past] = pair
        export const third: string = past
        export const missing: undefined = past
        const read = pair[2]
        export const kept: number = read
        export const nothing: undefined = read
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:14: error: `past` is past the end: `[number, string]` has no element at index 2 [ts-index-undefined]
        objects.ts:3:14: error: `third` is a string; this gives it undefined [ts-assign-type]
        objects.ts:5:19: error: `pair[2]` is past the end: `[number, string]` has no element at index 2 [ts-index-undefined]
        objects.ts:6:14: error: `kept` is a number; this gives it undefined [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2493 at 2 and 6; 3 and 4 are accepted.
    Scenario: A pattern that writes past the end is told as one that binds is, but for a default there
      Given the file "objects.ts" without its indentation:
        """ts
        declare const pair: [number, string]
        export function written(n: number, s: string, u: undefined): void { [n, s, u] = pair }
        export function short(n: number, s: string): void { [n, , s = "d"] = pair }
        const [, , past = "d"] = pair
        export const told: string = past
        export function taken([n, s, past]: [number, string]): undefined { return past }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:76: error: `u` is past the end: `[number, string]` has no element at index 2 [ts-index-undefined]
        objects.ts:6:30: error: `past` is past the end: `[number, string]` has no element at index 2 [ts-index-undefined]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2322 at 17; 5 and 11 are accepted. What a target is known to be after the
    # pattern is what the pattern gives it, whatever a default beside it writes there or to what
    # the pattern is given.
    Scenario: A default that writes another name leaves what the pattern gives its targets
      Given the file "objects.ts" without its indentation:
        """ts
        export function late(): number {
          let x: number | string
          let unused: string;
          [x, unused = (x = "s")] = [1, undefined]
          return x
        }
        export function before(source: number | string): string {
          let scratch: string
          let result: number | string;
          [scratch = (source = "changed"), result] = [undefined, source]
          return result
        }
        export function first(): string {
          let x: number | string
          let u: string;
          [u = (x = "s"), x] = [undefined, 1]
          return x
        }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:17:3: error: this function returns a string; this gives it a number [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2353 at 3 to 10 and 13 to 15, TS2322 at 12; 11 is accepted, as what a constant
    # holds is not written where it is taken apart, and 16 too: each place of a rest's own pattern
    # takes the element there.
    Scenario: A pattern and the head of a loop hold a literal to the keys of what it is written to
      Given the file "objects.ts" without its indentation:
        """ts
        type Spot = { x: number }
        type Held = { spot: Spot; spots: Spot[]; n: number }
        export function element(o: Held): void { [o.spot] = [{ x: 1, y: 2 }] }
        export function member(o: Held): void { ({ at: o.spot } = { at: { x: 1, y: 2 } }) }
        export function first(o: Held): void { [o.spot = { x: 1, y: 2 }] = [undefined] }
        export function named(spot: Spot): Spot { [spot] = [{ x: 1, y: 2 }]; return spot }
        export function rest(o: Held): void { [o.n, ...o.spots] = [1, { x: 1 }, { x: 1, y: 2 }] }
        export function each(o: Held): void { for (o.spot of [{ x: 1 }, { x: 1, y: 2 }]) o.spot.x }
        export function deep(o: Held): void { for ({ at: o.spot } of [{ at: { x: 1, y: 2 } }]) o.spot.x }
        export function either(o: Held, on: boolean): void { for (o.spot of on ? [{ x: 1, y: 2 }] : o.spots) o.spot.x }
        export function read(o: Held): void { const made = [{ x: 1, y: 2 }]; for (o.spot of made) o.spot.x; [...o.spots] = made }
        export function wrong(o: Held): void { for (o.n of ["a"]) o.n }
        export function once(o: Held): void { for (o.spot of [{ x: 1, y: 2 }, { x: 1, z: 2 }]) o.spot.x }
        export function within(o: Held): void { [o.n, ...[o.spot]] = [1, { x: 1, y: 2 }] }
        export function further(o: Held): void { [o.n, ...[o.n, ...o.spots]] = [1, 2, { x: 1 }, { x: 1, y: 2 }] }
        export function flat(o: Held): void { [o.n, ...[o.n, o.spot]] = [1, 2, { x: 1 }] }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:62: error: `spot` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:4:73: error: `spot` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:5:58: error: `spot` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:6:61: error: `spot` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:7:81: error: `o.spots[1]` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:8:73: error: `spot` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:9:77: error: `spot` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:10:83: error: `spot` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:12:45: error: `n` is a number; this gives it a string [ts-assign-type]
        objects.ts:13:63: error: `spot` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:14:74: error: `spot` is `{ x: number }`, which has no `y` [ts-assign-type]
        objects.ts:15:97: error: `o.spots[1]` is `{ x: number }`, which has no `y` [ts-assign-type]
        2 files, 12 errors, 0 warnings
        ljos: 12 errors
        """

    # TypeScript: TS2322 at 3 and 4; at 2 the method's `v` has the type of what it is written to.
    Scenario: A pattern gives a method to what takes a function, and to nothing else
      Given the file "objects.ts" without its indentation:
        """ts
        export function good(): number { let a: (() => number) | string = "x"; ({ a } = { a() { return 1 } }); return a() }
        export function typed(): number { let a: ((v: number) => number) | string = "x"; ({ a } = { a(v) { return v } }); return a(1) }
        export function wrong(): void { let n = 1; ({ n } = { n() { return 1 } }) }
        export function wide(): void { let o: { x: number } | string = ""; ({ m: o } = { m() { return 1 } }) }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:47: error: `n` is a number; this gives it a function [ts-assign-type]
        objects.ts:4:74: error: `o` is a string or `{ x: number }`; this gives it a function [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2322 at 5, 6, 7, 8, 9, 11, 13 and 14, TS7015 at 10 and 12, TS2493 at 15.
    Scenario: An array, a tuple or a string read by a string key reads the member of that name
      Given the file "objects.ts" without its indentation:
        """ts
        declare const arr: string[]
        declare const pair: [number, string]
        declare const rest: [number, ...string[]]
        declare const s: string
        export const a1: string = arr["length"]
        export const a2: number = arr["0"]
        export const a3: string = s["length"]
        export const a4: number = pair["1"]
        export const a5: number = rest["1"]
        export const a6: number = pair["01"]
        export const a7: (x: number) => number = arr["push"]
        export const a8: number = arr["nope"]
        export const a9: number = "ab"["0"]
        export const a10: 3 = pair["length"]
        export const far: string | undefined = pair["5"]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:14: error: `a1` is a string; this gives it a number [ts-assign-type]
        objects.ts:6:14: error: `a2` is a number; this gives it a string or undefined [ts-assign-type]
        objects.ts:7:14: error: `a3` is a string; this gives it a number [ts-assign-type]
        objects.ts:8:14: error: `a4` is a number; this gives it a string [ts-assign-type]
        objects.ts:9:14: error: `a5` is a number; this gives it a string or undefined [ts-assign-type]
        objects.ts:10:32: error: `pair["01"]` has no type: `[number, string]` has no member `01`; index it by a number [ts-no-any]
        objects.ts:11:14: error: `a7` is `(x: number) => number`; this gives it `(...rest: string[]) => number` [ts-assign-type]
        objects.ts:12:31: error: `arr["nope"]` has no type: `string[]` has no member `nope`; index it by a number [ts-no-any]
        objects.ts:13:14: error: `a9` is a number; this gives it a string or undefined [ts-assign-type]
        objects.ts:14:14: error: `a10` is `3`; this gives it `2` [ts-assign-type]
        objects.ts:15:45: error: `pair["5"]` is past the end: `[number, string]` has no element at index 5 [ts-index-undefined]
        2 files, 11 errors, 0 warnings
        ljos: 11 errors
        """

  Rule: An element may be optional or the rest, and a tuple may be readonly

    # TypeScript: TS4104 at 2 and 9, TS2322 at 5 and 7; 3, 4, 6 and 8 are accepted.
    Scenario: Optional and rest elements, and readonly tuples
      Given the file "objects.ts" without its indentation:
        """ts
        const fixed: readonly [number, string] = [1, "a"]
        export const loose: [number, string] = fixed
        export const view: readonly (number | string)[] = fixed
        export const some: [number, string?] = [1]
        export const none: [number, string?] = [1, undefined]
        export const rest: [number, ...string[]] = [1, "a", "b"]
        export const mixed: [number, ...string[]] = [1, "a", 2]
        export const frozen: Readonly<[number, string]> = [1, "a"]
        export const thawed: [number, string] = frozen
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:14: error: `loose` is a [number, string]; this gives it a readonly [number, string] [ts-assign-type]
        objects.ts:5:14: error: `none[1]` is a string; this gives it undefined [ts-assign-type]
        objects.ts:7:14: error: `mixed[2]` is a string; this gives it a number [ts-assign-type]
        objects.ts:9:14: error: `thawed` is a [number, string]; this gives it a readonly [number, string] [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2322 at 5, 6, 7 and 8, naming the types as written here.
    Scenario: A readonly element in an optional or rest place is written in parentheses
      Given the file "objects.ts" without its indentation:
        """ts
        const rows: [number, ...(readonly string[])[]] = [1, ["a"]]
        const pairs: [number, ...(readonly [string])[]] = [1, ["a"]]
        const maybe: [number, (readonly string[])?] = [1]
        const grid: (readonly [string])[] = [["a"]]
        export const first: number = rows
        export const second: number = pairs
        export const third: number = maybe
        export const fourth: number = grid
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:14: error: `first` is a number; this gives it a [number, ...(readonly string[])[]] [ts-assign-type]
        objects.ts:6:14: error: `second` is a number; this gives it a [number, ...(readonly [string])[]] [ts-assign-type]
        objects.ts:7:14: error: `third` is a number; this gives it a [number, (readonly string[])?] [ts-assign-type]
        objects.ts:8:14: error: `fourth` is a number; this gives it a (readonly [string])[] [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2322 at 4, 7, 14, 15 and 19; the others are accepted.
    Scenario: A rest before the last elements counts them from the end
      Given the file "objects.ts" without its indentation:
        """ts
        declare const ends: [number, ...string[], boolean]
        export const first: number = ends[0]
        export const second: string | boolean = ends[1]
        export const third: string | boolean = ends[2]
        const [, two, three, ...left] = ends
        export const fromTwo: string | boolean = two
        export const fromThree: string | boolean = three
        export const rest: (string | boolean)[] = left
        declare const lead: [...string[], number]
        export const last: string | number = lead[0]
        declare const pair: [string, number]
        declare const open: [string, ...number[]]
        declare const longer: [string, number, ...number[], boolean]
        export const short: [string, ...number[], boolean] = pair
        export const unended: [string, ...number[], boolean] = open
        export const longest: [string, ...number[], boolean] = longer
        export const empty: [string, ...number[], boolean] = ["a", true]
        export const between: [string, ...number[], boolean] = ["a", 1, 2, true]
        export const wrong: [string, ...number[], boolean] = ["a", 1, true, true]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:14: error: `ends[2]` may be undefined, as an index may be past the end: check it first [ts-index-undefined]
        objects.ts:7:14: error: `fromThree` is a string or a boolean; this gives it a string or a boolean or undefined [ts-assign-type]
        objects.ts:14:14: error: `short` is a [string, ...number[], boolean]; this gives it a [string, number] [ts-assign-type]
        objects.ts:15:14: error: `unended` is a [string, ...number[], boolean]; this gives it a [string, ...number[]] [ts-assign-type]
        objects.ts:19:14: error: `wrong` is a [string, ...number[], boolean]; this gives it a [string, number, boolean, boolean] [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 6, 7, 8, 10, 12, 13, 14 and 15, naming the types as written here; 5, 9
    # and 11 are accepted.
    Scenario: Partial and Required change each place and what a rest or an optional place holds
      Given the file "objects.ts" without its indentation:
        """ts
        declare const pair: Partial<[number, string]>
        declare const opened: Required<[number, (string | undefined)?]>
        declare const loose: Partial<readonly [number | undefined, ...boolean[]]>
        declare const closed: Required<[number | undefined, ...(boolean | undefined)[]]>
        export const none: Partial<[number, string]> = []
        export const blank: Partial<[number, string]> = [undefined]
        export const short: Required<[number, string?]> = [1]
        export const unset: Required<[number, (string | undefined)?]> = [1, undefined]
        export const gaps: Partial<[number, ...string[]]> = [1, undefined]
        export const filled: Required<[number, ...(string | undefined)[]]> = [1, undefined]
        export const kept: Required<[number | undefined]> = [undefined]
        export const first: number = pair
        export const second: number = opened
        export const third: number = loose
        export const fourth: number = closed
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:6:14: error: `blank[0]` is a number; this gives it undefined [ts-assign-type]
        objects.ts:7:14: error: `short` is a [number, string]; this gives it a [number] [ts-assign-type]
        objects.ts:8:69: error: `unset[1]` is a string; this gives it undefined [ts-assign-type]
        objects.ts:10:14: error: `filled[1]` is a string; this gives it undefined [ts-assign-type]
        objects.ts:12:14: error: `first` is a number; this gives it a [number?, string?] [ts-assign-type]
        objects.ts:13:14: error: `second` is a number; this gives it a [number, string] [ts-assign-type]
        objects.ts:14:14: error: `third` is a number; this gives it a readonly [(number | undefined)?, ...(boolean | undefined)[]] [ts-assign-type]
        objects.ts:15:14: error: `fourth` is a number; this gives it a [number | undefined, ...boolean[]] [ts-assign-type]
        2 files, 8 errors, 0 warnings
        ljos: 8 errors
        """

    # TypeScript: TS2322 at 4; 3 and 5 are accepted.
    Scenario: An index past any count reads the rest
      Given the file "objects.ts" without its indentation:
        """ts
        declare const t: [number, ...string[]]
        declare const ends: [number, ...string[], boolean]
        export const big: string | undefined = t[1e20]
        export const wrong: number = t[1e20]
        export const far: string | boolean | undefined = ends[1e20]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:14: error: `wrong` is a number; this gives it a string or undefined [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2322 at 9; 6, 7 and 8 are accepted.
    Scenario: A call infers each type parameter from the place it stands in, around a rest
      Given the file "objects.ts" without its indentation:
        """ts
        declare function last<T>(x: [...string[], T]): T
        declare function head<T>(x: [T, ...string[]]): T
        declare function both<A, B>(x: [A, ...string[], B]): [A, B]
        declare const input: [string, string, number]
        declare const wide: [number, string, string, boolean]
        export const r: number = last(input)
        export const h: number = head([1, "a"])
        export const ab: [number, boolean] = both(wide)
        export const wrong: string = last(input)
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:9:14: error: `wrong` is a string; this gives it a number [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript: TS2353 at 1 and 2, TS2322 at 3, each at the member its place has not.
    Scenario: Each element of an array written for a tuple is held to its own place
      Given the file "objects.ts" without its indentation:
        """ts
        export const t: [{ a: number }, { b: number }] = [{ a: 1, b: 2 }, { b: 3 }]
        export const u: [{ a: number }, { b: number }] = [{ a: 1 }, { b: 3, a: 4 }]
        export const v: [{ a: number }, ...{ b: number }[]] = [{ a: 1 }, { b: 2 }, { b: 3, a: 1 }]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:1:59: error: `t[0]` is `{ a: number }`, which has no `b` [ts-assign-type]
        objects.ts:2:69: error: `u[1]` is `{ b: number }`, which has no `a` [ts-assign-type]
        objects.ts:3:84: error: `v[2]` is `{ b: number }`, which has no `a` [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

  Rule: A tuple goes where an array of its elements, or an object of its members, is wanted

    # TypeScript: TS2741 at 3, TS2322 at 5; 2, 4, 6 and 7 are accepted.
    Scenario: A tuple is an array of each of its elements, with a member for each index and its length
      Given the file "objects.ts" without its indentation:
        """ts
        const pair: [number, string] = [1, "a"]
        export const shape: { 0: number; length: 2 } = pair
        export const third: { 2: string } = pair
        export const items: (number | string)[] = pair
        export const nums: number[] = pair
        export const swapped: [string, number] = [pair[1], pair[0]]
        export const copied: [number, string] = [...pair]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `third` is `{ 2: string }`; this gives it a [number, string] [ts-assign-type]
        objects.ts:5:14: error: `nums` is a number[]; this gives it a [number, string] [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2741 at 3, TS2559 at 4; 5 is accepted.
    Scenario: A tuple has a member only for each place before its rest
      Given the file "objects.ts" without its indentation:
        """ts
        declare const ends: [number, ...string[], boolean]
        declare const open: [number, ...string[]]
        export const named: { 1: string | boolean } = ends
        export const maybe: { 1?: string } = open
        export const lead: { 0: number, 1?: string } = open
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:14: error: `named` is `{ 1: string | boolean }`; this gives it a [number, ...string[], boolean] [ts-assign-type]
        objects.ts:4:14: error: `maybe` is `{ 1?: string }`; this gives it a [number, ...string[]] [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2322 at 2, 3, 6 and 9; TS2741 at 10; 4, 7, 12 and 13
    # are accepted.
    Scenario: A tuple or an array in an object's member has the members it has on its own
      Given the file "objects.ts" without its indentation:
        """ts
        declare const ends: { p: [number, ...string[], boolean] }
        export const second: { p: { 1: string | boolean } } = ends
        export const maybe: { p: { 1?: string | boolean } } = ends
        export const first: { p: { 0: number } } = ends
        declare const short: { p: [number, string?] }
        export const kept: { p: { 1: string } } = short
        export const open: { p: { 1?: string | undefined } } = short
        declare const rest: { p: [number, ...string[]] }
        export const past: { p: { 1: string } } = rest
        export const read: { 1: string | boolean } = ends.p
        declare const names: string[]
        export const counted: { 1?: number; length: number } = names
        export const inside: { p: { 1?: number; length: number } } = { p: names }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:14: error: `second.p` is `{ 1: string | boolean }`; this gives it a [number, ...string[], boolean] [ts-assign-type]
        objects.ts:3:14: error: `maybe.p` is `{ 1?: string | boolean }`; this gives it a [number, ...string[], boolean] [ts-assign-type]
        objects.ts:6:14: error: `kept.p` is `{ 1: string }`; this gives it a [number, string?] [ts-assign-type]
        objects.ts:9:14: error: `past.p` is `{ 1: string }`; this gives it a [number, ...string[]] [ts-assign-type]
        objects.ts:10:14: error: `read` is `{ 1: string | boolean }`; this gives it a [number, ...string[], boolean] [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 16, TS2322 and TS2493 at 17; it accepts every other line.
    Scenario: A tuple's length tells which of a union's tuples it is
      Given the file "objects.ts" without its indentation:
        """ts
        type Pair = [number, string] | []
        type Some = [number] | [number, string] | [number, string, boolean]
        export const empty = (s: Pair): number => { if (s.length === 0) return 0; return s[0] }
        export const two = (s: Pair): string => s.length === 2 ? s[1] : ""
        export const not = (s: Some): string => s.length !== 1 ? s[1] : ""
        export const least = (s: readonly [] | readonly [number]): number => s.length === 1 ? s[0] : 0
        export const maybe = (s: [] | [number, string?]): number => { if (s.length === 0) return 0; return s[0] }
        export function by(s: Some): string {
          switch (s.length) {
            case 1: return ""
            case 2: return s[1]
            default: return s[2] ? s[1] : ""
          }
        }
        export const held = (o: { p: Pair }): number => o.p.length === 0 ? 0 : o.p[0]
        export const wrong = (s: Pair): string => s.length === 2 ? s[0] : ""
        export const left = (s: Pair): number => { if (s.length === 2) return 0; return s[0] }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:16:43: error: this function returns a string; this gives it a number or a string [ts-assign-type]
objects.ts:17:74: error: this function returns a number; this gives it undefined [ts-assign-type]
objects.ts:17:83: error: `s[0]` is past the end: `[]` has no element at index 0 [ts-index-undefined]
2 files, 3 errors, 0 warnings
ljos: 3 errors
        """

    # TypeScript: TS2322 at 10, 11 and twice at 12, TS2493 at 13 and 14; it accepts every other line.
    Scenario: An array literal that a pattern takes apart is a tuple, and an empty one leaves each default
      Given the file "objects.ts" without its indentation:
        """ts
        const [n = 3] = []
        const [[a = 1] = []] = []
        const [x, s] = [1, "a"]
        const [one, [two]] = [1, [2]]
        export const sum: number = n + a + x + one + two
        export const text: string = s
        export const given = ([k = 3] = []): number => k
        export const pair = ([k, v] = [1, "a"]): string => v + k
        export function set(): number { let k = 0; [k = 2] = []; return k }
        export const wrong: string = x
        export const other: string = n
        export function swap(): string { let k = 0; let v = "a"; [k, v] = ["b", 1]; return v }
        const [first] = []
        const [at, past] = [1]
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
objects.ts:10:14: error: `wrong` is a string; this gives it a number [ts-assign-type]
objects.ts:11:14: error: `other` is a string; this gives it a number [ts-assign-type]
objects.ts:12:59: error: `k` is a number; this gives it a string [ts-assign-type]
objects.ts:12:62: error: `v` is a string; this gives it a number [ts-assign-type]
objects.ts:13:8: error: `first` is past the end: `[]` has no element at index 0 [ts-index-undefined]
objects.ts:14:12: error: `past` is past the end: `[number]` has no element at index 1 [ts-index-undefined]
2 files, 6 errors, 0 warnings
ljos: 6 errors
        """
