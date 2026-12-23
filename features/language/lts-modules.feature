# Sources:
#   https://tc39.es/ecma262/#sec-string.prototype.normalize
#   docs/DIALECT.md (§4.4: TypeScript modules; §4.21: compiled away; §4.27: a script's Object; §5.1: ts-lts-syntax, module-clash, lts-export-type)
#   https://tc39.es/ecma262/#sec-properties-of-the-object-constructor
#   https://github.com/tc39/proposal-pattern-matching
#   https://github.com/tc39/proposal-pipeline-operator
# Qt imports only JavaScript: `.lts` and `.ts` modules are Ljós's own, so there is nothing to compare with.

@ljos-only @headless
Feature: `.lts` modules hold the new syntax, and `.ts` modules stay TypeScript
  A module that uses `match`, `is` or `|>` ends in `.lts`, for "Ljós
  TypeScript". It is imported, typed and checked as a `.ts` module is,
  and the desugar compiles its syntax away before anything reads it. A
  `.ts` module stays a file that stock `tsc` and editors read, so the new
  syntax in one is an error whose fix renames the file to `.lts`.

  Scenario: An `.lts` module with a `match` compiles and runs
    Given the file "size.lts":
      """ts
      export type Size = "small" | "large"
      export function margin(size: Size): number {
        return match (size) {
          when "small": 4;
          when "large": 12;
        }
      }
      """
    And the QML:
      """ljos
      import Ljos.Ui
      import "size.lts" as Size
      Item {
        objectName: "root"
        property real gap: Size.margin("large")
      }
      """
    Then the property "gap" of "root" is 12

  Scenario: The new syntax in a `.ts` module is an error that names the rename
    Given the file "size.ts" without its indentation:
      """ts
      export type Size = "small" | "large"
      export function margin(size: Size): number {
        return match (size) {
          when "small": 4;
          when "large": 12;
        }
      }
      """
    And the file "Pad.ljos":
      """ljos
      import Ljos.Ui
      import "size.ts" as Size
      Item {
        property real gap: Size.margin("large")
      }
      """
    When the files are checked
    Then the check reports:
      """
      size.ts:3:10: error: `match` is Ljós syntax, which stock TypeScript tools cannot read in a `.ts` file; rename `size.ts` to `size.lts` [ts-lts-syntax]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: Migrating renames such a module to `.lts` and the imports that name it
    Given the file "size.ts" without its indentation:
      """ts
      export function half(n: number): number {
        return n |> % / 2
      }
      """
    And the file "line.ts" without its indentation:
      """ts
      import { half } from "./size.ts"
      export const quarter: number = half(half(8))
      """
    And the file "qmldir" without its indentation:
      """
      Size 1.0 size.ts
      """
    And the file "Pad.ljos" without its indentation:
      """ljos
      import Ljos.Ui
      import "size.ts" as Size
      Item {
        property real gap: Size.half(8)
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      renamed size.ts to size.lts, and the imports that name it in Pad.ljos, line.ts, qmldir; files outside . were not looked in
      wrote tsconfig.json
      0 files, 0 lowered, 0 kept
      2 files, 0 errors, 0 warnings
      """
    And the migrated file "line.ts" is:
      """ts
      import { half } from "./size.lts"
      export const quarter: number = half(half(8))
      """
    And the migrated file "qmldir" is:
      """
      Size 1.0 size.lts
      """
    And the migrated file "Pad.ljos" is:
      """ljos
      import Ljos.Ui
      import "size.lts" as Size
      Item {
        property real gap: Size.half(8)
      }
      """

  # The types are read before anything is written, so a description that
  # cannot be read leaves the project as it was, not half migrated.
  Scenario: Migrating with types it cannot read renames and writes nothing
    Given the file "size.ts" without its indentation:
      """ts
      export function half(n: number): number {
        return n |> % / 2
      }
      """
    And the file "ljostypes.json":
      """json
      { "types": [
      """
    When the author runs "ljos migrate --write ."
    Then the command exits with status 2
    And the command's output mentions "ljostypes.json"
    And the project has no "size.lts"
    And the project has no "tsconfig.json"
    And the project has no ".ljos"
    And the file "size.ts" is:
      """ts
      export function half(n: number): number {
        return n |> % / 2
      }
      """

  Scenario: `.ts` and `.lts` modules import each other's values and types
    Given the file "kinds.ts":
      """ts
      export type Kind = "dot" | "dash"
      export const fallback: Kind = "dot"
      """
    And the file "width.lts":
      """ts
      import { type Kind, fallback } from "./kinds.ts"
      export type Width = 1 | 3
      export function width(kind: Kind | undefined): Width {
        return match (kind ?? fallback) {
          when "dot": 1;
          when "dash": 3;
        }
      }
      """
    And the file "line.ts":
      """ts
      import { type Width, width } from "./width.lts"
      export function total(): number {
        const thin: Width = width("dot")
        return thin + width("dash")
      }
      """
    And the QML:
      """ljos
      import Ljos.Ui
      import "line.ts" as Line
      Item {
        objectName: "root"
        property real total: Line.total()
      }
      """
    Then the property "total" of "root" is 4

  Scenario: A type an `.lts` module exports is checked where a `.ts` module uses it
    Given the file "width.lts":
      """ts
      export type Width = 1 | 3
      export function width(thick: boolean): Width {
        return match (thick) {
          when true: 3;
          when false: 1;
        }
      }
      """
    And the file "line.ts" without its indentation:
      """ts
      import { type Width } from "./width.lts"
      export const wide: Width = 2
      """
    And the file "Line.ljos":
      """ljos
      import Ljos.Ui
      import "line.ts" as Line
      Item {
        property real w: Line.wide
      }
      """
    And the file "tsconfig.json":
      """json
      { "extends": "./.ljos/tsconfig.base.json" }
      """
    When the files are checked
    Then the check reports:
      """
      line.ts:2:14: error: `wide` is `1 | 3`; this gives it `2` [ts-assign-type]
      3 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # S7: `--tsc` types the importer against the `.lts` module's declaration.
  Scenario: TypeScript types a `.ts` module against the `.lts` module it imports
    Given the file "width.lts":
      """ts
      export type Width = 1 | 3
      export function width(thick: boolean): Width {
        return match (thick) {
          when true: 3;
          when false: 1;
        }
      }
      """
    And the file "line.ts" without its indentation:
      """ts
      import { type Width } from "./width.lts"
      export const wide: Width = 2
      """
    And the file "Line.ljos":
      """ljos
      import Ljos.Ui
      import "line.ts" as Line
      Item {
        property real w: Line.wide
      }
      """
    When the files are checked with TypeScript
    Then TypeScript reports the lines:
      """
      line.ts:2:14: error: Type '2' is not assignable to type 'Width'. [TS2322]
      """

  # S5: one module name, one file.
  Scenario: A `.ts` and an `.lts` module of the same name are an error
    Given the file "size.ts":
      """ts
      export const gap: number = 4
      """
    And the file "size.lts":
      """ts
      export const gap: number = 12
      """
    And the file "Pad.ljos":
      """ljos
      import Ljos.Ui
      import "size.lts" as Size
      Item {
        property real gap: Size.gap
      }
      """
    And the file "tsconfig.json":
      """json
      { "extends": "./.ljos/tsconfig.base.json" }
      """
    When the files are checked
    Then the check reports:
      """
      size.lts:1:1: error: `size.ts` and `size.lts` are one module name; keep one file [module-clash]
      size.ts:1:1: error: `size.ts` and `size.lts` are one module name; keep one file [module-clash]
      3 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # S7: the declaration stock TypeScript reads for an `.lts` module.
  Scenario: Checking emits a declaration for an `.lts` module in the generated directory
    Given the file "width.lts":
      """ts
      export type Width = 1 | 3
      export function width(thick: boolean): Width {
        return match (thick) {
          when true: 3;
          when false: 1;
        }
      }
      """
    And the file "Line.ljos":
      """ljos
      import Ljos.Ui
      import "width.lts" as W
      Item {
        property real w: W.width(true)
      }
      """
    And the file "tsconfig.json":
      """json
      { "extends": "./.ljos/tsconfig.base.json" }
      """
    When the files are checked
    Then the check reports:
      """
      2 files, 0 errors, 0 warnings
      """
    And the file ".ljos/types/width.d.lts.ts" is:
      """ts
      // Generated by ljos check from width.lts; do not edit.
      export type Width = 1 | 3;
      export declare function width(thick: boolean): Width;
      """

  # S5: the rename is withheld when its target is taken.
  Scenario: The rename is not offered when an `.lts` module of the name is already there
    Given the file "size.ts" without its indentation:
      """ts
      export function margin(big: boolean): number {
        return match (big) {
          when true: 12;
          when false: 4;
        }
      }
      """
    And the file "size.lts":
      """ts
      export const margin: number = 4
      """
    And the file "tsconfig.json":
      """json
      { "extends": "./.ljos/tsconfig.base.json" }
      """
    When the files are checked
    Then the check reports:
      """
      size.lts:1:1: error: `size.ts` and `size.lts` are one module name; keep one file [module-clash]
      size.ts:1:1: error: `size.ts` and `size.lts` are one module name; keep one file [module-clash]
      size.ts:2:10: error: `match` is Ljós syntax, which stock TypeScript tools cannot read in a `.ts` file; it would be renamed to `size.lts`, but `size.lts` is in the way [ts-lts-syntax]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # S7: the declaration is TypeScript's own emit, so an export needs its type.
  Scenario: An `.lts` module's export without a declared type is an error
    Given the file "width.lts" without its indentation:
      """ts
      export function width(thick: boolean) {
        return match (thick) {
          when true: 3;
          when false: 1;
        }
      }
      """
    And the file "Line.ljos":
      """ljos
      import Ljos.Ui
      import "width.lts" as W
      Item {
        property real w: W.width(true)
      }
      """
    And the file "tsconfig.json":
      """json
      { "extends": "./.ljos/tsconfig.base.json" }
      """
    When the files are checked
    Then the check reports:
      """
      width.lts:1:17: error: `width` is exported from an `.lts` module, so its result needs a declared type for the module's declaration [lts-export-type]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # docs/DIALECT.md §4.27: a script's `Object` is ECMAScript's, in a module as in a `.ljos` file's
  # script. `Object.keys(o)` is `string[]` and `Object.values(row)` holds what the row's fields do, as
  # TypeScript's lib types them.
  Scenario: Object's static functions are in scope in an `.lts` module, with their types
    Given the file "rows.lts":
      """ts
      export function names(row: { a: number; b: number }): string[] {
        return Object.keys(row)
      }
      export function sizes(row: { a: number; b: number }): number[] {
        return Object.values(row)
      }
      export function same(a: number, b: number): boolean {
        return Object.is(a, b)
      }
      export function wrong(row: { a: number }): string[] {
        return Object.values(row)
      }
      """
    And the file "Rows.ljos":
      """ljos
      import Ljos.Ui
      import "rows.lts" as Rows
      Item {
        property int n: Rows.names({ a: 1, b: 2 }).length
      }
      """
    And the file "tsconfig.json":
      """json
      { "extends": "./.ljos/tsconfig.base.json" }
      """
    When the files are checked
    Then the check reports:
      """
      rows.lts:11:9: error: this function returns a string[]; this gives it a number[] [ts-assign-type]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: An `.lts` module's Object.keys and Object.values run
    Given the file "rows.lts":
      """ts
      export function count(row: { a: number; b: number }): number {
        return Object.keys(row).length + Object.values(row).reduce((sum, v) => sum + v, 0)
      }
      """
    And the QML:
      """ljos
      import Ljos.Ui
      import "rows.lts" as Rows
      Item {
        objectName: "root"
        property real n: Rows.count({ a: 3, b: 4 })
      }
      """
    Then the property "n" of "root" is 9

  # §4.27: `Object.entries(o)` is an array of pairs, let by until the checker has tuples;
  # `Object.freeze(x)` is `x` read-only, as lib's `Readonly<T>` is; `Object.assign(t, …)` is its
  # target, which it writes, so a frozen target is ts-readonly.
  Scenario: Object.entries, Object.freeze and Object.assign have their types in an `.lts` module
    Given the file "rows.lts":
      """ts
      export function count(row: { a: number; b: number }): number {
        let n = 0
        for (const [k, v] of Object.entries(row)) {
          n += k.length + v
        }
        return n
      }
      export function frozen(row: { a: number }): number {
        const kept = Object.freeze(row)
        kept.a = 2
        return kept.a
      }
      export function frozenList(xs: number[]): void {
        const kept = Object.freeze(xs)
        kept[0] = 1
      }
      export function merged(row: { a: number }): { a: number } {
        return Object.assign(row, { a: 2 })
      }
      export function mergedWrong(row: { a: number }): string {
        return Object.assign(row, { a: 2 })
      }
      export function mergeFrozen(row: { a: number }): void {
        Object.assign(Object.freeze(row), { a: 2 })
      }
      """
    And the file "Rows.ljos":
      """ljos
      import Ljos.Ui
      import "rows.lts" as Rows
      Item {
        property real n: Rows.count({ a: 1, b: 2 })
      }
      """
    And the file "tsconfig.json":
      """json
      { "extends": "./.ljos/tsconfig.base.json" }
      """
    When the files are checked
    Then the check reports:
      """
      rows.lts:10:14: error: `a` is readonly: build a new object with the value it should have [ts-readonly]
      rows.lts:15:9: error: `kept` is a readonly number[]: build a new array rather than change it [ts-readonly]
      rows.lts:21:9: error: this function returns a string; this gives it `{ a: number }` [ts-assign-type]
      rows.lts:24:23: error: `Object.assign` writes `a` of `Object.freeze(row)`, which is readonly: build a new object rather than change it [ts-readonly]
      2 files, 4 errors, 0 warnings
      ljos: 4 errors
      """

  # Object.assign writes only the fields its sources give: a target with a readonly field is
  # ts-readonly only where a source writes that field.
  Scenario: Object.assign on a partly readonly target is reported only for the readonly fields it writes
    Given the file "rows.lts":
      """ts
      export function mutable(row: { readonly a: number; b: number }): void {
        Object.assign(row, { b: 1 })
      }
      export function both(row: { readonly a: number; b: number }): void {
        Object.assign(row, { b: 1 }, { a: 2 })
      }
      """
    And the file "Rows.ljos":
      """ljos
      import Ljos.Ui
      import "rows.lts" as Rows
      Item {
        Component.onCompleted: Rows.mutable({ a: 1, b: 2 })
      }
      """
    And the file "tsconfig.json":
      """json
      { "extends": "./.ljos/tsconfig.base.json" }
      """
    When the files are checked
    Then the check reports:
      """
      rows.lts:5:23: error: `Object.assign` writes `a` of `row`, which is readonly: build a new object rather than change it [ts-readonly]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # Object.assign's target is lib's `target: {}`, so a nullish one is reported; a frozen array is
  # reported only when a source writes something to it.
  Scenario: Object.assign needs an object to write, and a frozen array only a source that writes
    Given the file "rows.lts":
      """ts
      export function nothing(): void {
        Object.assign(undefined, { a: 1 })
      }
      export function empty(): void {
        Object.assign(Object.freeze([1, 2]), {})
      }
      export function items(): void {
        Object.assign(Object.freeze([1, 2]), [3])
      }
      """
    And the file "Rows.ljos":
      """ljos
      import Ljos.Ui
      import "rows.lts" as Rows
      Item {
        Component.onCompleted: Rows.empty()
      }
      """
    And the file "tsconfig.json":
      """json
      { "extends": "./.ljos/tsconfig.base.json" }
      """
    When the files are checked
    Then the check reports:
      """
      rows.lts:2:23: error: `target` is an unknown value that is not null or undefined; this gives it undefined [ts-assign-type]
      rows.lts:8:23: error: `Object.assign` writes `Object.freeze([1, 2])`, which is a readonly number[]: build a new array rather than change it [ts-readonly]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  Scenario: An `.lts` module's Object.entries and Object.assign run
    Given the file "rows.lts":
      """ts
      export function count(row: { a: number; b: number }): number {
        let n = 0
        for (const [k, v] of Object.entries(row)) {
          n += k.length + v
        }
        return n + Object.assign(row, { a: 10 }).a
      }
      """
    And the QML:
      """ljos
      import Ljos.Ui
      import "rows.lts" as Rows
      Item {
        objectName: "root"
        property real n: Rows.count({ a: 3, b: 4 })
      }
      """
    Then the property "n" of "root" is 19

  # S7: the tsconfig that lets stock TypeScript resolve `.lts` imports.
  Scenario: A project with an `.lts` module and no tsconfig.json is told to get one
    Given the file "width.lts":
      """ts
      export function width(thick: boolean): number {
        return match (thick) {
          when true: 3;
          when false: 1;
        }
      }
      """
    And the file "Line.ljos":
      """ljos
      import Ljos.Ui
      import "width.lts" as W
      Item {
        property real w: W.width(true)
      }
      """
    When the files are checked
    Then the check reports:
      """
      width.lts:1:1: warning: no `tsconfig.json` extends `.ljos/tsconfig.base.json`, so stock TypeScript cannot resolve an import of `width.lts`; `ljos migrate` writes one [tsconfig-lts]
      2 files, 0 errors, 1 warnings
      """

  # S7: the tsconfig that lets stock TypeScript resolve `.lts` imports.
  Scenario: Migrating writes a tsconfig.json that extends the base
    Given the file "width.lts":
      """ts
      export function width(thick: boolean): number {
        return match (thick) {
          when true: 3;
          when false: 1;
        }
      }
      """
    And the file "Line.ljos":
      """ljos
      import Ljos.Ui
      import "width.lts" as W
      Item {
        property real w: W.width(true)
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      wrote tsconfig.json
      0 files, 0 lowered, 0 kept
      2 files, 0 errors, 0 warnings
      """
    And the file "tsconfig.json" is:
      """json
      {
        "extends": "./.ljos/tsconfig.base.json"
      }
      """

  # S7: the tsconfig that lets stock TypeScript resolve `.lts` imports.
  Scenario: A tsconfig.json that does not extend the base is a warning
    Given the file "width.lts":
      """ts
      export function width(thick: boolean): number {
        return match (thick) {
          when true: 3;
          when false: 1;
        }
      }
      """
    And the file "Line.ljos":
      """ljos
      import Ljos.Ui
      import "width.lts" as W
      Item {
        property real w: W.width(true)
      }
      """
    And the file "tsconfig.json":
      """json
      {
        "compilerOptions": { "strict": true }
      }
      """
    When the files are checked
    Then the check reports:
      """
      tsconfig.json:1:1: warning: `tsconfig.json` does not extend `./.ljos/tsconfig.base.json`, so stock TypeScript cannot resolve an import of `width.lts` [tsconfig-lts]
      2 files, 0 errors, 1 warnings
      """

  # S7: the tsconfig that lets stock TypeScript resolve `.lts` imports.
  Scenario: Migrating adds the base as the tsconfig.json's first key
    Given the file "width.lts":
      """ts
      export function width(thick: boolean): number {
        return match (thick) {
          when true: 3;
          when false: 1;
        }
      }
      """
    And the file "Line.ljos":
      """ljos
      import Ljos.Ui
      import "width.lts" as W
      Item {
        property real w: W.width(true)
      }
      """
    And the file "tsconfig.json":
      """json
      {
        // The project's own options.
        "compilerOptions": { "strict": true }
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      extended tsconfig.json with ./.ljos/tsconfig.base.json
      0 files, 0 lowered, 0 kept
      2 files, 0 errors, 0 warnings
      """
    And the file "tsconfig.json" is:
      """json
      {
        "extends": "./.ljos/tsconfig.base.json",
        // The project's own options.
        "compilerOptions": { "strict": true }
      }
      """

  # S7: the tsconfig that lets stock TypeScript resolve `.lts` imports.
  Scenario: Migrating puts the base last after the tsconfig.json's own extends
    Given the file "width.lts":
      """ts
      export function width(thick: boolean): number {
        return match (thick) {
          when true: 3;
          when false: 1;
        }
      }
      """
    And the file "Line.ljos":
      """ljos
      import Ljos.Ui
      import "width.lts" as W
      Item {
        property real w: W.width(true)
      }
      """
    And the file "tsconfig.json":
      """json
      {
        "extends": "@tsconfig/strictest/tsconfig.json"
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      extended tsconfig.json with ./.ljos/tsconfig.base.json
      0 files, 0 lowered, 0 kept
      2 files, 0 errors, 0 warnings
      """
    And the file "tsconfig.json" is:
      """json
      {
        "extends": ["@tsconfig/strictest/tsconfig.json", "./.ljos/tsconfig.base.json"]
      }
      """

  # S7: the tsconfig that lets stock TypeScript resolve `.lts` imports.
  Scenario: Migrating appends the generated directory to the tsconfig.json's own rootDirs
    Given the file "width.lts":
      """ts
      export function width(thick: boolean): number {
        return match (thick) {
          when true: 3;
          when false: 1;
        }
      }
      """
    And the file "Line.ljos":
      """ljos
      import Ljos.Ui
      import "width.lts" as W
      Item {
        property real w: W.width(true)
      }
      """
    And the file "tsconfig.json":
      """json
      {
        "extends": "./.ljos/tsconfig.base.json",
        "compilerOptions": { "rootDirs": ["src", "gen"] }
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      added "." and ".ljos/types" to the rootDirs of tsconfig.json
      0 files, 0 lowered, 0 kept
      2 files, 0 errors, 0 warnings
      """
    And the file "tsconfig.json" is:
      """json
      {
        "extends": "./.ljos/tsconfig.base.json",
        "compilerOptions": { "rootDirs": ["src", "gen", ".", ".ljos/types"] }
      }
      """

  # S7: no `.lts` module, no tsconfig to ask for.
  Scenario: A project with no `.lts` module is not told about its tsconfig.json
    Given the file "width.ts":
      """ts
      export function width(thick: boolean): number {
        return thick ? 3 : 1
      }
      """
    And the file "tsconfig.json":
      """json
      {
        "compilerOptions": { "strict": true }
      }
      """
    And the file "Line.ljos":
      """ljos
      import Ljos.Ui
      import "width.ts" as W
      Item {
        property real w: W.width(true)
      }
      """
    When the files are checked
    Then the check reports:
      """
      2 files, 0 errors, 0 warnings
      """

  # The directory checked is the project: every file below it is read, and
  # nothing above it. A script past it is never loaded, so an import of one
  # is an error, not a value of no type whose every use goes unchecked.
  Scenario: A script imported from outside the checked directory is an error that names it
    Given the file "shared/x.lts":
      """ts
      export function hello(): string { return "from outside" }
      """
    And the file "app/Main.ljos":
      """ljos
      import Ljos.Ui
      import * as X from "../shared/x.lts"
      Item { Text { text: X.nothing() } }
      """
    When the files in "app" are checked
    Then the check reports:
      """
      Main.ljos:2:7: error: the script "../shared/x.lts" is unavailable: it is outside the project's directory, and only the files below that directory are read; move it in, or check and run the directory that holds both [script-unavailable]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: A module that imports one from outside the checked directory is an error that names it
    Given the file "b.lts":
      """ts
      export function b(): number { return 1 }
      """
    And the file "app/a.lts":
      """ts
      import { b } from "../b.lts"
      export function a(): number { return b() }
      """
    When the files in "app" are checked
    Then the check reports:
      """
      a.lts:1:25: error: the module "../b.lts" is unavailable: it is outside the project's directory, and only the files below that directory are read; move it in, or check and run the directory that holds both [script-unavailable]
      a.lts:1:1: warning: no `tsconfig.json` extends `.ljos/tsconfig.base.json`, so stock TypeScript cannot resolve an import of `a.lts`; `ljos migrate` writes one [tsconfig-lts]
      1 files, 1 errors, 1 warnings
      ljos: 1 errors
      """

  Scenario: A script that imports one from outside the checked directory leaves its importer an error that names both
    Given the file "b.lts":
      """ts
      export function b(): string { return "b" }
      """
    And the file "app/a.lts":
      """ts
      import { b } from "../b.lts"
      export function a(): string { return b() }
      """
    And the file "app/Main.ljos":
      """ljos
      import Ljos.Ui
      import * as A from "a.lts"
      Item { Text { text: A.a() } }
      """
    When the files in "app" are checked
    Then the check reports:
      """
      Main.ljos:2:7: error: the script "a.lts" is unavailable: "a.lts" imports "../b.lts", which is outside the project's directory, and only the files below that directory are read; move it in, or check and run the directory that holds both [script-unavailable]
      a.lts:1:25: error: the module "../b.lts" is unavailable: it is outside the project's directory, and only the files below that directory are read; move it in, or check and run the directory that holds both [script-unavailable]
      a.lts:1:1: warning: no `tsconfig.json` extends `.ljos/tsconfig.base.json`, so stock TypeScript cannot resolve an import of `a.lts`; `ljos migrate` writes one [tsconfig-lts]
      2 files, 2 errors, 1 warnings
      ljos: 2 errors
      """

  Scenario: A Worker's module outside the checked directory is an error that names it
    Given the file "w.lts":
      """ts
      export function onMessage(n: number): number { return n }
      """
    And the file "app/Work.ljos":
      """ljos
      import Ljos.Ui
      Item { Worker { module: "../w.lts" } }
      """
    When the files in "app" are checked
    Then the check reports:
      """
      Work.ljos:2:31: error: the worker module "../w.lts" is unavailable: it is outside the project's directory, and only the files below that directory are read; move it in, or check and run the directory that holds both [worker-module]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: A module that imports one that cannot be read is an error that names it
    Given the file "a.lts":
      """ts
      import { b } from "./b.lts"
      export function a(): number { return b() }
      """
    And the file "b.lts" with bytes that are not text
    When the files are checked
    Then the check reports:
      """
      b.lts:0:0: warning: not UTF-8 [left-out]
      a.lts:1:25: error: the module "./b.lts" is unavailable: it is not UTF-8 [script-unavailable]
      a.lts:1:1: warning: no `tsconfig.json` extends `.ljos/tsconfig.base.json`, so stock TypeScript cannot resolve an import of `a.lts`; `ljos migrate` writes one [tsconfig-lts]
      2 files, 2 errors, 1 warnings
      ljos: 2 errors
      """

  Scenario: A script that imports one that cannot be read leaves its importer an error that names both
    Given the file "calc.js" with bytes that are not text
    And the file "names.js":
      """js
      .import "calc.js" as Calc
      function side() { return Calc.side() }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      import "names.js" as Names
      Item { width: Names.side() }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:2:7: error: the script "names.js" is unavailable: "names.js" imports "calc.js", which is not UTF-8 [script-unavailable]
      calc.js:0:0: warning: not UTF-8 [left-out]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  Scenario: A Worker's module that cannot be read is an error that names it
    Given the file "w.lts" with bytes that are not text
    And the file "Work.ljos":
      """ljos
      import Ljos.Ui
      Item { Worker { module: "./w.lts" } }
      """
    When the files are checked
    Then the check reports:
      """
      Work.ljos:2:31: error: the worker module "./w.lts" is unavailable: it is not UTF-8 [worker-module]
      w.lts:0:0: warning: not UTF-8 [left-out]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  Scenario: The same script checked from the directory that holds both is read
    Given the file "shared/x.lts":
      """ts
      export function hello(): string { return "from outside" }
      """
    And the file "app/Main.ljos":
      """ljos
      import Ljos.Ui
      import * as X from "../shared/x.lts"
      Item { Text { text: X.nothing() } }
      """
    When the files are checked
    Then the check reports:
      """
      app/Main.ljos:3:29: error: `nothing` is not exported by shared/x.lts: it exports `hello` [unknown-member]
      shared/x.lts:1:1: warning: no `tsconfig.json` extends `.ljos/tsconfig.base.json`, so stock TypeScript cannot resolve an import of `shared/x.lts`; `ljos migrate` writes one [tsconfig-lts]
      2 files, 1 errors, 1 warnings
      ljos: 1 errors
      """

  Scenario: A module folds accents away with normalize
    Given the file "fold.lts":
      """ts
      export function fold(text: string): string {
        return text.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase()
      }
      export function parts(text: string): number {
        return text.normalize("NFD").length
      }
      export function composed(text: string): string {
        return text.normalize()
      }
      """
    And the QML:
      """ljos
      import Ljos.Ui
      import * as Fold from "fold.lts"
      Item {
        objectName: "root"
        property string folded: Fold.fold("Café")
        property real parts: Fold.parts("é")
        property bool same: Fold.composed("é") === "é"
      }
      """
    Then the property "folded" of "root" is "cafe"
    And the property "parts" of "root" is 2
    And the property "same" of "root" is true

  Scenario: normalize takes no form but the four Unicode names
    Given the file "fold.lts":
      """ts
      export function fold(text: string): string {
        return text.normalize("NFX")
      }
      export function folded(text: string): string {
        return text.normalize("NFKD")
      }
      """
    When the files are checked
    Then the check reports:
      """
      fold.lts:2:31: error: `form` is `"NFC" | "NFD" | "NFKC" | "NFKD"`; this gives it `"NFX"` [ts-assign-type]
      fold.lts:1:1: warning: no `tsconfig.json` extends `.ljos/tsconfig.base.json`, so stock TypeScript cannot resolve an import of `fold.lts`; `ljos migrate` writes one [tsconfig-lts]
      1 files, 1 errors, 1 warnings
      ljos: 1 errors
      """
