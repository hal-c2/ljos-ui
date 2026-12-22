# Sources:
#   docs/DIALECT.md (§4.4: `unknown` enters at a boundary through a decoder; §5.1: ts-no-any, ts-no-cast, ts-boundary)
#   https://www.typescriptlang.org/docs/handbook/2/narrowing.html
#   https://www.typescriptlang.org/docs/handbook/2/narrowing.html#using-type-predicates
#   https://www.typescriptlang.org/docs/handbook/release-notes/typescript-5-5.html#inferred-type-predicates
#   https://www.typescriptlang.org/docs/handbook/release-notes/typescript-4-9.html (unlisted properties with `in`)
# `unknown`, decoders and the typed boundary are Ljós's own API: Qt's QML has nothing to compare them with.
# A reported column counts the characters of the line as it is in the file, and a file given here is
# written with the eight spaces it is indented by: the first visible column is 9.

@ljos-only @headless
Feature: Decoders: what is unknown is narrowed before it is used
  A value whose shape the checker cannot see is `unknown`: a `property
  unknown`, what `JSON.parse` gives, what comes back from a JavaScript
  file. Nothing casts it. A script narrows it with what TypeScript
  narrows with, `typeof`, `=== null`, `in` and `Array.isArray`, or hands
  it to a decoder: a function a TypeScript module exports that says what
  it found, `v is Row`, or throws when it is not there, `asserts v is
  Row`. What has been narrowed is typed from there on.

  Rule: A script narrows unknown with what TypeScript narrows it with

    Scenario: typeof, a comparison with null, in and Array.isArray narrow an unknown value
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property unknown given
          property string label: ""
          property real total: 0
          function take(): void {
            if (typeof given === "object" && given !== null && "label" in given && typeof given.label === "string") { label = given.label }
          }
          function sum(v: unknown): number {
            if (!Array.isArray(v)) { return 0 }
            let all: number = 0
            for (const x of v) { if (typeof x === "number") { all = all + x } }
            return all
          }
          function count(v: unknown): void {
            if (typeof v !== "object" || v === null || !("count" in v)) { return }
            if (typeof v.count === "number") { total = v.count }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A member of an unknown value, and one of an object not known to have it, say how to narrow
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property unknown given
          property string label: ""
          function take(): void { label = given.label }
          function look(): void { if ("label" in given) { label = "found" } }
          function half(): void { if (typeof given === "object" && given !== null) { label = given.label } }
          function loose(): void { if (typeof given === "object" && given !== null && "label" in given) { label = given.label } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:5:43: error: `label` has no type: `given` is unknown: narrow it first (`typeof given === "object" && given !== null && "label" in given`), or decode it with a type guard [ts-no-any]
        Show.ljos:6:50: error: `given` has no type: it is unknown, and `in` looks into an object: check `typeof given === "object" && given !== null` first [ts-no-any]
        Show.ljos:7:100: error: `label` has no type: `given` is an object not known to have it: check `"label" in given` first [ts-no-any]
        Show.ljos:8:107: error: `label` is a string; this gives it an unknown value [ts-assign-type]
        1 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    Scenario: Null ruled out first, or by an early return, still lets typeof narrow to an object
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function first(v: unknown): string {
            if (v !== null && typeof v === "object" && "tag" in v && typeof v.tag === "string") { return v.tag }
            return ""
          }
          function early(v: unknown): string {
            if (v === null) { return "" }
            if (typeof v === "object" && "tag" in v && typeof v.tag === "string") { return v.tag }
            return ""
          }
          function bare(v: unknown): real {
            if (v !== null) { return v.size }
            return 0
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:13:38: error: `v` may be undefined: compare it with `undefined` first [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: String() writes an unknown value as text, as a template literal does
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property unknown given
          property string label: String(given)
          property string shown: `${given}`
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: instanceof is not in the subset
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property unknown given
          property bool listed: false
          function take(): void { listed = given instanceof Array }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:5:50: error: `instanceof` is not in Ljós's API: narrow with `typeof`, `in`, `Array.isArray` or a type guard [ts-forbidden]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: typeof narrows a member to a function, which can then be called
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property unknown given
          property real shown: 0
          function poke(): void {
            if (typeof given === "object" && given !== null && "toggle" in given && typeof given.toggle === "function") { given.toggle() }
          }
          function count(): void {
            if (typeof given === "object" && given !== null && "count" in given && typeof given.count === "function") { shown = given.count().size }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:9:129: error: `size` has no type: `given.count()` is unknown: keep it in a `const` and narrow that, or decode it with a type guard [ts-no-any]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A TypeScript module narrows an unknown value as a script does
      Given the file "read.ts":
        """ts
        export function label(v: unknown): string {
          if (typeof v === "object" && v !== null && "label" in v && typeof v.label === "string") { return v.label }
          return ""
        }
        export function size(v: unknown): number { return v.size }
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "read.ts" as Read
        Item {
          property string shown: Read.label({ label: "one" })
        }
        """
      When the files are checked
      Then the check reports:
        """
        read.ts:5:59: error: `size` has no type: `v` is unknown: narrow it first (`typeof v === "object" && v !== null && "size" in v`), or decode it with a type guard [ts-no-any]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript 7.0.2: TS2322 at 4, 5, 6 and 7; 1, 2, 3 and 8 are accepted.
    Scenario: typeof narrows an unknown value, one neither null nor undefined, and an object type a primitive goes into, to that primitive
      Given the file "read.ts":
        """ts
        export function asSymbol(x: unknown): symbol | undefined { if (typeof x === "symbol") { return x } return undefined }
        export function known(x: {}): symbol | undefined { if (typeof x === "symbol") { return x } return undefined }
        export function present(x: unknown): symbol | undefined { if (x !== undefined) { if (typeof x === "symbol") { return x } } return undefined }
        export function wrong(x: {}): number { if (typeof x === "symbol") { return x } return 0 }
        export function text(x: {}): boolean { if (typeof x === "string") { return x } return false }
        export function sized(x: { length: number }): boolean { if (typeof x === "string") { return x } return false }
        export function flag(x: {} | undefined): string { if (typeof x === "boolean") { return x } return "" }
        export function other(x: { a: number }): boolean { if (typeof x === "number") { return x } return false }
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "read.ts" as Read
        Item {
          property bool none: Read.asSymbol(1) === undefined
        }
        """
      When the files are checked
      Then the check reports:
        """
        read.ts:4:77: error: this function returns a number; this gives it a symbol [ts-assign-type]
        read.ts:5:77: error: this function returns a boolean; this gives it a string [ts-assign-type]
        read.ts:6:94: error: this function returns a boolean; this gives it a string [ts-assign-type]
        read.ts:7:89: error: this function returns a string; this gives it a boolean [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    Scenario: A handler narrows an unknown value it is given, and shows it
      Given the file "read.ts":
        """ts
        export function label(v: unknown): string {
          if (typeof v === "object" && v !== null && "label" in v && typeof v.label === "string") { return v.label }
          return "none"
        }
        """
      And the QML:
        """ljos
        import Ljos.Ui
        import "read.ts" as Read
        Item {
          objectName: "root"
          property unknown given: ({ label: "one" })
          property string shown: ""
          property string other: ""
          property real total: 0
          function show() {
            shown = Read.label(given)
            other = Read.label(3)
            const all: unknown = [1, 2, "three"]
            if (Array.isArray(all)) { for (const x of all) { if (typeof x === "number") { total = total + x } } }
          }
        }
        """
      When the method "show" of "root" is called
      Then the property "shown" of "root" is "one"
      And the property "other" of "root" is "none"
      And the property "total" of "root" is 3

  Rule: A type guard and an assertion function narrow what they are given

    Background:
      Given the file "row.ts":
        """ts
        export interface Row { tag: string; count: number }
        export function isRow(v: unknown): v is Row {
          return typeof v === "object" && v !== null && "tag" in v && typeof v.tag === "string" && "count" in v && typeof v.count === "number"
        }
        export function row(v: unknown): asserts v is Row {
          if (!isRow(v)) { throw new Error("not a row") }
        }
        """

    Scenario: A guard narrows in if, &&, ?:, !, an early return and filter, and an assertion narrows what follows it
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "row.ts" as Rows
        Item {
          property unknown given
          property real shown: 0
          property string label: ""
          function isBig(v: unknown): v is number { return typeof v === "number" && v > 10 }
          function viaIf(): void { if (Rows.isRow(given)) { shown = given.count } }
          function viaAnd(): void { label = Rows.isRow(given) && given.tag === "a" ? "a" : "other" }
          function viaReturn(v: unknown): number { if (!Rows.isRow(v)) { return 0 } return v.count }
          function viaElse(v: unknown): string { return !Rows.isRow(v) ? "none" : v.tag }
          function viaFilter(all: readonly unknown[]): number { const rows: readonly Rows.Row[] = all.filter(Rows.isRow); return rows.length }
          function viaAssert(v: unknown): number { Rows.row(v); return v.count }
          function viaOwn(v: unknown): number { return isBig(v) ? v : 0 }
        }
        """
      When the files are checked
      Then the check reports:
        """
        2 files, 0 errors, 0 warnings
        """

    Scenario: What a guard has not said, a guard that gives no boolean, and one that narrows to what cannot be are reported
      Given the file "bad.ts":
        """ts
        export function isTag(v: unknown): v is string { return 1 }
        export function isCount(v: string): v is number { return false }
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "row.ts" as Rows
        import "bad.ts" as Bad
        Item {
          property unknown given
          property real shown: 0
          function missed(): void { if (!Rows.isRow(given)) { shown = 1 } shown = given.count }
          function wrong(v: unknown): void { Rows.row(v); shown = v.tag }
          function rows(all: readonly unknown[]): void { const kept: readonly Rows.Row[] = all.filter(Bad.isTag) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:7:83: error: `count` has no type: `given` is unknown: narrow it first (`typeof given === "object" && given !== null && "count" in given`), or decode it with a type guard [ts-no-any]
        Show.ljos:8:59: error: `shown` is a real; this gives it a string [ts-assign-type]
        Show.ljos:9:64: error: `kept` is a readonly Row[]; this gives it a string[] [ts-assign-type]
        bad.ts:1:58: error: this function returns a boolean; this gives it a number [ts-assign-type]
        bad.ts:2:50: error: `v is number` narrows `v`, a string, to what it cannot be: a number [ts-assign-type]
        3 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    Scenario: A generic guard narrows what it is given to the type it is called with
      Given the file "maybe.ts":
        """ts
        export interface Box { readonly size: number }
        export type MaybeBox = Box | undefined
        export function given<T extends object>(value: T | undefined): value is T {
          return value !== undefined
        }
        export function first<T>(rows: readonly T[]): T | undefined { return rows[0] }
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "maybe.ts" as Maybe
        Item {
          property Maybe.MaybeBox box
          property real shown: Maybe.given(box) ? box.size : 0
          property real head: Maybe.first([1, 2]) ?? 0
          property real missed: Maybe.given(box) ? 0 : box.size
          property string wrong: Maybe.first([1, 2]) ?? "none"
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:7:56: error: `box` may be undefined: compare it with `undefined` first [ts-assign-type]
        Show.ljos:8:34: error: `wrong` is a string; this gives it a number or a string [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: An assertion function the component declares narrows nothing, as TypeScript says
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "row.ts" as Rows
        Item {
          property real shown: 0
          function check(v: unknown): asserts v is number { if (typeof v !== "number") { throw new Error("no") } }
          function own(v: unknown): void { check(v); shown = v }
          function nested(v: unknown): void {
            function local(w: unknown): asserts w is number { if (typeof w !== "number") { throw new Error("no") } }
            local(v)
            shown = v
          }
          function imported(v: unknown): void { Rows.row(v); shown = v.count }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:6:44: error: `check` asserts, and TypeScript narrows by an assertion only through names declared with a type, which `check` is not (TS2775): move it into a TypeScript module the file imports [ts-assign-type]
        Show.ljos:6:54: error: `shown` is a real; this gives it an unknown value [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript 7.0.2 (`--strict --noUncheckedIndexedAccess --exactOptionalPropertyTypes`): TS2322 at
    # 1, 2, 4, 6, 7, 8 and 11; 3, 5, 9 and 12 are accepted. A wanted assertion returns nothing, so
    # whatever goes there is not asked for one.
    Scenario: A function goes where a guard is wanted only with a guard of the same parameter whose type goes into the wanted one
      Given the file "guards.ts":
        """ts
        export const always: (v: number) => v is 1 = (v: number) => true
        export const other: (v: unknown) => v is string = (v: unknown): v is number => typeof v === "number"
        export const narrower: (v: unknown) => v is string | number = (v: unknown): v is string => typeof v === "string"
        export const wider: (v: unknown) => v is string = (v: unknown): v is string | number => typeof v === "string"
        export const plain: (v: unknown) => boolean = (v: unknown): v is string => typeof v === "string"
        export const moved: (a: unknown, b: unknown) => b is string = (a: unknown, b: unknown): a is string => typeof a === "string"
        export const fewer: (a: unknown, b: unknown) => b is string = (b: unknown): b is string => typeof b === "string"
        export const asserted: (v: unknown) => v is string = (v: unknown): asserts v is string => { if (typeof v !== "string") { throw new Error("no") } }
        export const asserts: (v: unknown) => asserts v is string = (v: unknown): asserts v is number => { if (typeof v !== "number") { throw new Error("no") } }
        function isText(v: unknown): v is string { return typeof v === "string" }
        export const named: (v: unknown) => v is number = isText
        export const same: (v: unknown) => v is string = isText
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "guards.ts" as Guards
        Item {
          property bool shown: Guards.plain(1)
        }
        """
      When the files are checked
      Then the check reports:
        """
        guards.ts:1:22: error: `always` is `(v: number) => v is 1`; this gives it `(v: number) => boolean` [ts-assign-type]
        guards.ts:2:22: error: `other` is `(v: unknown) => v is string`; this gives it `(v: unknown) => v is number` [ts-assign-type]
        guards.ts:4:22: error: `wider` is `(v: unknown) => v is string`; this gives it `(v: unknown) => v is string | number` [ts-assign-type]
        guards.ts:6:22: error: `moved` is `(a: unknown, b: unknown) => b is string`; this gives it `(a: unknown, b: unknown) => a is string` [ts-assign-type]
        guards.ts:7:22: error: `fewer` is `(a: unknown, b: unknown) => b is string`; this gives it `(b: unknown) => b is string` [ts-assign-type]
        guards.ts:8:22: error: `asserted` is `(v: unknown) => v is string`; this gives it `(v: unknown) => asserts v is string` [ts-assign-type]
        guards.ts:11:22: error: `named` is `(v: unknown) => v is number`; this gives it `(v: unknown) => v is string` [ts-assign-type]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    # TypeScript 7.0.2, as above: TS2322 at 4 and 5; the rest is accepted. TypeScript 5.5 and later
    # read a guard from a function with no written return type whose one return is a boolean that,
    # true, narrows a parameter and, false, leaves none of that narrowed type.
    Scenario: A function with one return that narrows a parameter is a guard, as TypeScript infers one
      Given the file "guards.ts":
        """ts
        export const inferred: (v: unknown) => v is string = (v) => typeof v === "string"
        export const block: (v: unknown) => v is string = (v: unknown) => { return typeof v === "string" }
        export const defined: (v: number | undefined) => v is number = (v) => v !== undefined
        export const partly: (v: unknown) => v is string = (v: unknown) => typeof v === "string" && v.length > 0
        export const branches: (v: unknown) => v is string = (v: unknown) => { if (typeof v === "string") { return true } return false }
        export const literal: (v: number) => v is 1 = (v: number) => v === 1
        export const texts: string[] = [1, "a"].filter((v) => typeof v === "string")
        const isNumber = (v: unknown) => typeof v === "number"
        export function twice(v: unknown): number { return isNumber(v) ? v * 2 : 0 }
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "guards.ts" as Guards
        Item {
          property real shown: Guards.twice(1)
        }
        """
      When the files are checked
      Then the check reports:
        """
        guards.ts:4:22: error: `partly` is `(v: unknown) => v is string`; this gives it `(v: unknown) => boolean` [ts-assign-type]
        guards.ts:5:22: error: `branches` is `(v: unknown) => v is string`; this gives it `(v: unknown) => boolean` [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript 7.0.2, as above: TS2322 at 2 and 4; 6 is accepted. A generator's call gives the
    # generator, not what its body returns, so it is no guard and filters nothing out.
    Scenario: A generator that returns a narrowing is no guard
      Given the file "guards.ts":
        """ts
        const pick = function* (v: unknown) { return typeof v === "string" }
        export const texts: string[] = [1, "a"].filter(pick)
        const holder = { *pick(v: unknown) { return typeof v === "string" } }
        export const held: string[] = [1, "a"].filter(holder.pick)
        const plain = function (v: unknown) { return typeof v === "string" }
        export const kept: string[] = [1, "a"].filter(plain)
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "guards.ts" as Guards
        Item {
          property int shown: Guards.kept.length
        }
        """
      When the files are checked
      Then the check reports:
        """
        guards.ts:2:22: error: `texts` is a string[]; this gives it a (string | number)[] [ts-assign-type]
        guards.ts:4:22: error: `held` is a string[]; this gives it a (string | number)[] [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript 7.0.2, the same functions in a module: TS2322 at 3 and 6. A function infers its guard
    # however late it is written, and one that returns another's guard has that guard too.
    Scenario: A member function's guard is read before a function written above it uses it
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function early(): boolean { const g: (v: unknown) => v is number = isText; return g(1) }
          function first(v: unknown) { return isText(v) }
          function isText(v: unknown) { return typeof v === "string" }
          function late(): boolean { const g: (v: unknown) => v is number = first; return g(1) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:3:45: error: `g` is `(v: unknown) => v is number`; this gives it `(v: unknown) => v is string` [ts-assign-type]
        Show.ljos:6:44: error: `g` is `(v: unknown) => v is number`; this gives it `(v: unknown) => v is string` [ts-assign-type]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript 7.0.2, the same functions in a module: TS2322 at 6 and 7. Two functions that call
    # each other, but return neither call, each still infer their guard.
    Scenario: Functions that call each other are each read once and keep the guards they return
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function ping(v: unknown) { if (v === 0) { pong(1) } return isText(v) }
          function pong(v: unknown) { if (v === 0) { ping(1) } return typeof v === "number" }
          function isText(v: unknown) { return typeof v === "string" }
          function early(): boolean { const g: (v: unknown) => v is number = ping; return g(1) }
          function late(): boolean { const g: (v: unknown) => v is string = pong; return g(1) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:6:45: error: `g` is `(v: unknown) => v is number`; this gives it `(v: unknown) => v is string` [ts-assign-type]
        Show.ljos:7:44: error: `g` is `(v: unknown) => v is string`; this gives it `(v: unknown) => v is number` [ts-assign-type]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript 7.0.2, with `o` an object in a module: TS2322 at 5. Reading another object's member
    # of the same name is no call of the function.
    Scenario: A member of another object spelt as a function is not that function
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Item { id: o; property bool early: true }
          function isText(v: unknown) { if (o.early) {} return typeof v === "string" }
          function early() { const g: (v: unknown) => v is number = isText; return g(1) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:5:36: error: `g` is `(v: unknown) => v is number`; this gives it `(v: unknown) => v is string` [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # TypeScript 7.0.2, as above: TS2322 at 1:56, 4 and 7; the rest is accepted. A function declared
    # with no return type is a guard wherever it is used, before it is written or after, at the top
    # of the module or in a block, and so is one that returns another's guard.
    Scenario: A function declaration infers its guard, however late it is written
      Given the file "guards.ts" without its indentation:
        """ts
        export function early(): (v: unknown) => v is number { return isText }
        function isText(v: unknown) { return typeof v === "string" }
        export function size(v: unknown): number { return isText(v) ? v.length : 0 }
        export const wrong: (v: unknown) => v is number = isText
        export function first(v: unknown) { return isNumber(v) }
        function isNumber(v: unknown) { return typeof v === "number" }
        export const late: (v: unknown) => v is string = first
        export function inner(v: unknown): number {
          if (v !== null) { return isWord(v) ? v.length : 0; function isWord(w: unknown) { return typeof w === "string" } }
          return 0
        }
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "guards.ts" as Guards
        Item {
          property real shown: Guards.size(1)
        }
        """
      When the files are checked
      Then the check reports:
        """
        guards.ts:1:56: error: this function returns `(v: unknown) => v is number`; this gives it `(v: unknown) => v is string` [ts-assign-type]
        guards.ts:4:14: error: `wrong` is `(v: unknown) => v is number`; this gives it `(v: unknown) => v is string` [ts-assign-type]
        guards.ts:7:14: error: `late` is `(v: unknown) => v is string`; this gives it `(v: unknown) => v is number` [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript 7.0.2, as above: TS7023 at 1:10, 2:10, 4:10, 10:38, 11:17 and 12:31, TS7022 at
    # 10:14, TS7024 at 11:54, TS2322 at 3; the rest is accepted. What a function returns that needs
    # itself, through its own call or another function's, a variable or a function it passes, is
    # `any`, and the return type is asked for; Ljós names that `any` `error`, as it names every type
    # it could not read. A return of its own call alone, a name of itself and calls that are not
    # returned need nothing.
    Scenario: A function whose returns need itself asks for its return type, and is no guard
      Given the file "guards.ts" without its indentation:
        """ts
        function a(v: unknown) { return typeof v === "string" && b(v) }
        function b(v: unknown) { return a(v) }
        export const ga: (v: unknown) => v is number = a
        function loop(n: number) { return n > 0 ? loop(n - 1) : 0 }
        export const l: string = loop(1)
        export function down(n: number) { if (n > 0) { return down(n - 1) } return 1 }
        export function self() { return self }
        export function ping(v: unknown) { if (v === 0) { pong(1) } return 1 }
        export function pong(v: unknown) { ping(v); return 2 }
        export const held = hold(); function hold() { return held }
        export function mapped(xs: number[]) { return xs.map((x) => mapped([x])) }
        export const named = function n() { return named() }
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "guards.ts" as Guards
        Item {
          property real shown: Guards.down(1)
        }
        """
      When the files are checked
      Then the check reports:
        """
        guards.ts:1:10: error: `a` has no return type, and what it returns depends on itself: write its return type [ts-no-any]
        guards.ts:2:10: error: `b` has no return type, and what it returns depends on itself: write its return type [ts-no-any]
        guards.ts:3:14: error: `ga` is `(v: unknown) => v is number`; this gives it `(v: unknown) => error` [ts-assign-type]
        guards.ts:4:10: error: `loop` has no return type, and what it returns depends on itself: write its return type [ts-no-any]
        guards.ts:10:14: error: `held` has no type, and its value depends on itself: write its type [ts-no-any]
        guards.ts:10:38: error: `hold` has no return type, and what it returns depends on itself: write its return type [ts-no-any]
        guards.ts:11:17: error: `mapped` has no return type, and what it returns depends on itself: write its return type [ts-no-any]
        guards.ts:11:54: error: this function has no return type, and what it returns depends on itself: write its return type [ts-no-any]
        guards.ts:12:31: error: `n` has no return type, and what it returns depends on itself: write its return type [ts-no-any]
        2 files, 9 errors, 0 warnings
        ljos: 9 errors
        """

    # TypeScript 7.0.2, the same functions in a module: TS7023 at 3, 4 and 6, TS2322 at 5, where
    # Ljós names `any` `error` as above.
    Scenario: A member function whose returns need itself asks for its return type, and is no guard
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function a(v: unknown) { return typeof v === "string" && b(v) }
          function b(v: unknown) { return a(v) }
          function early(): boolean { const g: (v: unknown) => v is number = a; return g(1) }
          function loop(n: number) { return n > 0 ? loop(n - 1) : 0 }
          function down(n: number) { if (n > 0) { return down(n - 1) } return 1 }
          property string l: loop(1)
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:3:20: error: `a` has no return type, and what it returns depends on itself: write its return type [ts-no-any]
        Show.ljos:4:20: error: `b` has no return type, and what it returns depends on itself: write its return type [ts-no-any]
        Show.ljos:5:45: error: `g` is `(v: unknown) => v is number`; this gives it `(v: unknown) => error` [ts-assign-type]
        Show.ljos:6:20: error: `loop` has no return type, and what it returns depends on itself: write its return type [ts-no-any]
        1 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    Scenario: A handler decodes what it is given with a guard and an assertion
      Given the QML:
        """ljos
        import Ljos.Ui
        import "row.ts" as Rows
        Item {
          objectName: "root"
          property unknown given: ({ tag: "a", count: 4 })
          property unknown bad: ({ tag: "a" })
          property real shown: 0
          property real fallback: 0
          property string caught: ""
          function show() {
            if (Rows.isRow(given)) { shown = given.count }
            const rows: readonly Rows.Row[] = [given, bad, 3].filter(Rows.isRow)
            fallback = rows.length
            try { Rows.row(bad); fallback = 99 } catch (e) { caught = "not a row" }
          }
        }
        """
      When the method "show" of "root" is called
      Then the property "shown" of "root" is 4
      And the property "fallback" of "root" is 1
      And the property "caught" of "root" is "not a row"

  Rule: What comes in from outside is unknown until it is decoded

    Background:
      Given the file "row.ts":
        """ts
        export interface Row { title: string }
        export function isRow(v: unknown): v is Row {
          return typeof v === "object" && v !== null && "title" in v && typeof v.title === "string"
        }
        """

    Scenario: JSON.parse gives unknown, a native var property is unknown, and JSON.stringify gives a string
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "row.ts" as Rows
        Item {
          property string text: ""
          property string shown: ""
          property unknown given
          Rectangle { id: box }
          function raw(): void { shown = JSON.parse(text).title }
          function decoded(): void { const v = JSON.parse(text); if (Rows.isRow(v)) { shown = v.title } }
          function saved(): void { shown = JSON.stringify(given) }
          function painted(): void { shown = box.gradient.title }
          function revived(): void { given = JSON.parse(text, given) }
          function loaded(): void { shown = JSON.load(text) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:8:42: error: `title` has no type: `JSON.parse(text)` is unknown: keep it in a `const` and narrow that, or decode it with a type guard [ts-no-any]
        Show.ljos:11:46: error: `title` has no type: `box.gradient` is unknown: narrow it first (`typeof box.gradient === "object" && box.gradient !== null && "title" in box.gradient`), or decode it with a type guard [ts-no-any]
        Show.ljos:12:63: error: this call takes 1 arguments, and is given 2 [ts-assign-type]
        Show.ljos:13:50: error: `load` has no type: JSON has no member of that name [ts-no-any]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    Scenario: A handler parses what it is given, decodes it, and shows a field or the fallback
      Given the QML:
        """ljos
        import Ljos.Ui
        import "row.ts" as Rows
        Item {
          objectName: "root"
          property string good: ""
          property string other: ""
          property string broken: ""
          function title(text: string): string {
            try {
              const v = JSON.parse(text)
              return Rows.isRow(v) ? v.title : "untitled"
            } catch (e) {
              return "unreadable"
            }
          }
          function show(): void {
            good = title('{"title": "one"}')
            other = title('{"name": "two"}')
            broken = title("{title")
          }
        }
        """
      When the method "show" of "root" is called
      Then the property "good" of "root" is "one"
      And the property "other" of "root" is "untitled"
      And the property "broken" of "root" is "unreadable"

  Rule: A JavaScript file is reached through the declarations beside it

    Background:
      Given the file "lib.js":
        """js
        function add(a, b) { return a + b }
        var unit = "cm"
        """
      And the file "lib.d.ts":
        """ts
        export declare function add(a: number, b: number): number;
        export declare const unit: string;
        """
      And the file "util.js":
        """js
        function add(a, b) { return a + b }
        var unit = "cm"
        """

    Scenario: A JavaScript file with declarations is typed by them, and one without is ts-boundary at each use
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "lib.js" as Lib
        import "util.js" as Util
        Item {
          property real total: 0
          property string label: ""
          function right(): void { total = Lib.add(1, 2); label = Lib.unit }
          function wrong(): void { total = Lib.add("1", 2); label = Lib.add(1, 2); total = Lib.sub(1, 2) }
          function bare(): void { total = Util.add(1, 2); label = Util.unit }
        }
        """
      And the file "Old.qml":
        """qml
        import QtQuick
        import "util.js" as Util
        Item {
          property real total: Util.add(1, 2)
          function bare() { total = Util.add("1") + Util.unit }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:2:16: warning: `lib.js` is JavaScript, which ljos check does not hold to Ljós's API: write it as `lib.ts`, which it holds as it holds this file [js-script]
        Show.ljos:3:16: warning: `util.js` is JavaScript, which ljos check does not hold to Ljós's API: write it as `util.ts`, which it holds as it holds this file [js-script]
        Show.ljos:8:52: error: `a` is a number; this gives it a string [ts-assign-type]
        Show.ljos:8:61: error: `label` is a string; this gives it a number [ts-assign-type]
        Show.ljos:8:96: error: `sub` is not exported by lib.d.ts: it exports `add` and `unit` [unknown-member]
        Show.ljos:9:48: error: `add` of util.js has no type: util.js has no declarations; write util.d.ts beside it, declaring `add` (and what has no fixed shape as `unknown`, for a decoder to narrow) [ts-boundary]
        Show.ljos:9:72: error: `unit` of util.js has no type: util.js has no declarations; write util.d.ts beside it, declaring `unit` (and what has no fixed shape as `unknown`, for a decoder to narrow) [ts-boundary]
        3 files, 5 errors, 2 warnings
        ljos: 5 errors
        """

    Scenario: Taken apart or read in brackets, a JavaScript file without declarations is ts-boundary too
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "util.js" as Util
        Item {
          property real total: 0
          function parts(): void { const { add } = Util; total = add(1, 2) }
          function brackets(): void { total = Util["add"](1, 2) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:2:16: warning: `util.js` is JavaScript, which ljos check does not hold to Ljós's API: write it as `util.ts`, which it holds as it holds this file [js-script]
        Show.ljos:5:44: error: `add` of util.js has no type: util.js has no declarations; write util.d.ts beside it, declaring `add` (and what has no fixed shape as `unknown`, for a decoder to narrow) [ts-boundary]
        Show.ljos:6:52: error: `add` of util.js has no type: util.js has no declarations; write util.d.ts beside it, declaring `add` (and what has no fixed shape as `unknown`, for a decoder to narrow) [ts-boundary]
        1 files, 2 errors, 1 warnings
        ljos: 2 errors
        """

    Scenario: An ECMAScript module is typed by the .d.mts beside it
      Given the file "esm.mjs":
        """js
        export function add(a, b) { return a + b }
        """
      And the file "esm.d.mts":
        """ts
        export declare function add(a: number, b: number): number;
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "esm.mjs" as Esm
        Item {
          property real total: 0
          function right(): void { total = Esm.add(1, 2) }
          function wrong(): void { total = Esm.add("1", 2) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:2:16: warning: `esm.mjs` is JavaScript, which ljos check does not hold to Ljós's API: write it as `esm.ts`, which it holds as it holds this file [js-script]
        Show.ljos:6:52: error: `a` is a number; this gives it a string [ts-assign-type]
        2 files, 1 errors, 1 warnings
        ljos: 1 errors
        """

    Scenario: A JavaScript file written as an ECMAScript module is checked as one, for it runs as one
      Given the file "clock.js":
        """js
        export function now() {
          return "it is now"
        }
        """
      And the file "clock.d.ts":
        """ts
        export declare function now(): string;
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "clock.js" as Clock
        Item {
          property string label: Clock.now()
          property real wrong: Clock.now()
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:2:16: warning: `clock.js` is JavaScript, which ljos check does not hold to Ljós's API: write it as `clock.ts`, which it holds as it holds this file [js-script]
        Show.ljos:5:32: error: `wrong` is a real; this gives it a string [ts-assign-type]
        2 files, 1 errors, 1 warnings
        ljos: 1 errors
        """

    Scenario: What a JavaScript module imports is held to the subset too
      Given the file "units.js":
        """js
        export function load() { return new XMLHttpRequest() }
        """
      And the file "clock.js":
        """js
        import { load } from "./units.js"
        export function now() { return "it is now" }
        """
      And the file "clock.d.ts":
        """ts
        export declare function now(): string;
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "clock.js" as Clock
        Item {
          property string label: Clock.now()
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:2:16: warning: `clock.js` is JavaScript, which ljos check does not hold to Ljós's API: write it as `clock.ts`, which it holds as it holds this file [js-script]
        units.js:1:45: error: `XMLHttpRequest` is not in Ljós's API: use `fetch` [ts-forbidden]
        3 files, 1 errors, 1 warnings
        ljos: 1 errors
        """

    Scenario: A JavaScript file that does not parse is reported where it stops, for it does not run
      Given the file "clock.js":
        """js
        function now() {
          return "it is now"))
        }
        """
      And the file "clock.d.ts":
        """ts
        export declare function now(): string;
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "clock.js" as Clock
        Item {
          property string label: Clock.now()
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:2:16: warning: `clock.js` is JavaScript, which ljos check does not hold to Ljós's API: write it as `clock.ts`, which it holds as it holds this file [js-script]
        clock.js:2:29: error: the script does not parse as JavaScript: Expected a semicolon or an implicit semicolon after a statement, but found none [script-syntax]
        3 files, 1 errors, 1 warnings
        ljos: 1 errors
        """

    Scenario: An ECMAScript module may import and export, for a .mjs file runs as one
      Given the file "units.mjs":
        """js
        export function metres(feet) { return feet * 0.3048 }
        """
      And the file "clock.mjs":
        """js
        import { metres } from "./units.mjs"
        export function now() { return "it is " + metres(10) }
        """
      And the file "clock.d.mts":
        """ts
        export declare function now(): string;
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "clock.mjs" as Clock
        Item {
          property string label: Clock.now()
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:2:16: warning: `clock.mjs` is JavaScript, which ljos check does not hold to Ljós's API: write it as `clock.ts`, which it holds as it holds this file [js-script]
        2 files, 0 errors, 1 warnings
        """

    # TypeScript: TS7016 at 2:37, the import's specifier; TS2322 at 3:52.
    Scenario: A TypeScript module reaches a JavaScript file by the same rule
      Given the file "steps.ts":
        """ts
        import { add } from "./lib.js"
        import { add as plus } from "./util.js"
        export function twice(n: number): string { return add(n, n) }
        export function more(n: number): number { return plus(n, 1) }
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "steps.ts" as Steps
        Item {
          property string label: Steps.twice(2)
        }
        """
      When the files are checked
      Then the check reports:
        """
        steps.ts:2:37: error: `add` of util.js has no type: util.js has no declarations; write util.d.ts beside it, declaring `add` (and what has no fixed shape as `unknown`, for a decoder to narrow) [ts-boundary]
        steps.ts:3:52: error: this function returns a string; this gives it a number [ts-assign-type]
        3 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS7016 at 1:35, 2:43, 3:50, 4:32 and 5:24, each import and re-export's specifier,
    # once however many names it picks; nothing at 6, where what each gives is `any`.
    Scenario: An import or re-export of a JavaScript file is said once, at the file, naming what it reads
      Given the file "other.js":
        """js
        function add(a, b) { return a + b }
        """
      And the file "third.js":
        """js
        function add(a, b) { return a + b }
        """
      And the file "none.js":
        """js
        var unit = "cm"
        """
      And the file "steps.ts":
        """ts
        import { add, unit } from "./util.js"
        import more, { add as plus } from "./other.js"
        export { add as sum, unit as size } from "./util.js"
        import * as Third from "./third.js"
        import {} from "./none.js"
        export const one: number = Third.add(1, 2) + add(1, 2) + plus(1, 2)
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "steps.ts" as Steps
        Item {
          property real total: Steps.one
        }
        """
      When the files are checked
      Then the check reports:
        """
        steps.ts:1:35: error: `add` and `unit` of util.js have no type: util.js has no declarations; write util.d.ts beside it, declaring `add` and `unit` (and what has no fixed shape as `unknown`, for a decoder to narrow) [ts-boundary]
        steps.ts:2:16: error: a module gives its names, not a default: import them by name (`import { name } from`) [ts-forbidden]
        steps.ts:2:43: error: `default` and `add` of other.js have no type: other.js has no declarations; write other.d.ts beside it, declaring `default` and `add` (and what has no fixed shape as `unknown`, for a decoder to narrow) [ts-boundary]
        steps.ts:3:50: error: `add` and `unit` of util.js have no type: util.js has no declarations; write util.d.ts beside it, declaring `add` and `unit` (and what has no fixed shape as `unknown`, for a decoder to narrow) [ts-boundary]
        steps.ts:4:32: error: `Third` of third.js has no type: third.js has no declarations; write third.d.ts beside it, declaring what `Third` reads (and what has no fixed shape as `unknown`, for a decoder to narrow) [ts-boundary]
        steps.ts:5:24: error: none.js has no type: none.js has no declarations; write none.d.ts beside it, declaring what it exports (and what has no fixed shape as `unknown`, for a decoder to narrow) [ts-boundary]
        2 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    Scenario: TypeScript reads the declarations of a JavaScript file as the checker does
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "lib.js" as Lib
        Item {
          property real total: 0
          function wrong(): void { total = Lib.add("1", 2) }
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports the lines:
        """
        Show.ljos:5:52: error: Argument of type 'string' is not assignable to parameter of type 'number'. [TS2345]
        """

    Scenario: A handler calls a JavaScript file through its declarations, and it runs as it did
      Given the QML:
        """ljos
        import Ljos.Ui
        import "lib.js" as Lib
        Item {
          objectName: "root"
          property real total: 0
          property string label: ""
          function show(): void { total = Lib.add(1, 2); label = Lib.unit }
        }
        """
      When the method "show" of "root" is called
      Then the property "total" of "root" is 3
      And the property "label" of "root" is "cm"
