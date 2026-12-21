# Sources:
#   docs/DIALECT.md (§4.4: TypeScript modules)
#   https://www.typescriptlang.org/docs/handbook/2/objects.html
#   https://www.typescriptlang.org/docs/handbook/2/everyday-types.html#union-types
#   https://www.typescriptlang.org/docs/handbook/release-notes/typescript-4-9.html#the-satisfies-operator
# Qt imports only JavaScript: a `.ts` module is Ljós's own, so there is nothing to compare it with.
# Each message was checked against TypeScript 7.0.2 with Ljós's options (`--strict
# --noUncheckedIndexedAccess --exactOptionalPropertyTypes`): the comment above a scenario gives
# TypeScript's codes by line and column. Ljós says it in its own words, but names the types
# TypeScript names and points where TypeScript points.

@ljos-only @headless
Feature: A checker message names the types as TypeScript writes them, where TypeScript says it
  A message about a value that does not go where it is put writes each
  type as TypeScript does: an object type by its members, `{}` when it has
  none, an interface by its name, an array of readonly arrays with its
  parentheses, and `undefined` last in a union. Where the types are objects,
  it names the member that differs. It is said where TypeScript says it: at
  the name a declaration gives, at `return`, at the place an assignment
  writes and at the `satisfies` keyword.

  Background:
    Given the file "Messages.ljos":
      """ljos
      import Ljos.Ui
      import "messages.ts" as Messages
      Item {}
      """

  # TypeScript: TS1360 at 2:5; TS2322 at 5:3.
  Scenario: An object type with no members is written {}
    Given the file "messages.ts" without its indentation:
      """ts
      export function empty(x: { a: unknown }): void {
        x satisfies { a: {} }
      }
      export function nothing(o: {}): string {
        return o
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:2:5: error: this is to satisfy `{ a: {} }`; its `a` is an unknown value, not `{}` [ts-assign-type]
      messages.ts:5:3: error: this function returns a string; this gives it `{}` [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # TypeScript: TS2322 at 3:3; TS2741 at 6:3 and 9:3.
  Scenario: Two object types are named, and so is the member they differ by
    Given the file "messages.ts" without its indentation:
      """ts
      interface Point { x: number; y: number }
      export function differs(x: { a: number }): { a: string } {
        return x
      }
      export function lacks(x: { a: number }): { b: number } {
        return x
      }
      export function point(p: { x: number }): Point {
        return p
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:3:3: error: this function returns `{ a: string }`; this gives it `{ a: number }`, whose `a` is a number, not a string [ts-assign-type]
      messages.ts:6:3: error: this function returns `{ b: number }`; this gives it `{ a: number }`, which has no `b` [ts-assign-type]
      messages.ts:9:3: error: this function returns `Point`; this gives it `{ x: number }`, which has no `y` [ts-assign-type]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # TypeScript: TS2322 at 2:3 and 5:3.
  Scenario: An array of readonly arrays keeps the parentheses around its element
    Given the file "messages.ts" without its indentation:
      """ts
      export function rows(x: number): readonly (readonly number[])[] {
        return x
      }
      export function inner(x: number): (readonly string[])[] {
        return x
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:2:3: error: this function returns a readonly (readonly number[])[]; this gives it a number [ts-assign-type]
      messages.ts:5:3: error: this function returns a (readonly string[])[]; this gives it a number [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # TypeScript: TS2322 at 2:3 and 5:9.
  Scenario: undefined comes last in a union, and an index signature is written out
    Given the file "messages.ts" without its indentation:
      """ts
      export function maybe(x: string): undefined | "a" {
        return x
      }
      export function keyed(xs: number[]): void {
        const byName: { [key: string]: number } = xs
        void byName
      }
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:2:3: error: this function returns `"a" | undefined`; this gives it `string` [ts-assign-type]
      messages.ts:5:9: error: `byName` is `{ [key: string]: number }`; this gives it a number[] [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  # TypeScript: TS2322 at 2:3; TS1360 at 4:23.
  Scenario: An assignment is said at its target, and satisfies at its keyword
    Given the file "messages.ts" without its indentation:
      """ts
      export function assigned(totals: { b: number }, x: string): void {
        totals.b = x
      }
      export const fits = 1 satisfies string
      """
    When the files are checked
    Then the check reports:
      """
      messages.ts:2:3: error: `b` is a number; this gives it a string [ts-assign-type]
      messages.ts:4:23: error: this is to satisfy a string; it is a number [ts-assign-type]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """
