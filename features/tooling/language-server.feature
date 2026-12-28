# Sources:
#   https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/
#   docs/DIALECT.md (§4.21: what tools read of Ljós's syntax; §5.1: ts-lts-syntax)
# `ljos lsp` is Ljós's own: Qt has nothing to compare it with.
# A file given here is written without the spaces its doc string is indented by, so the
# first column of a line is 1. A finding is said as `ljos check` says it, at the line and
# column the editor shows: the protocol's own count from 0, plus one.

@ljos-only @headless
Feature: An editor reads Ljós through `ljos lsp`
  `ljos lsp` speaks the language server protocol over its standard input
  and output. An editor that opens a QML file, a `.ts` module or an
  `.lts` module is told what `ljos check` finds in it, at the place in
  the text it shows, and told again as the text changes. Where the
  finding is a `.ts` module that uses Ljós's syntax, the editor is
  offered the rename to `.lts`. A saved `.lts` module's declaration is
  written again. Between messages the server waits; it looks at nothing.

  Scenario: An opened QML file is told what the check finds in it
    Given the file "Pad.ljos":
      """ljos
      import Ljos.Ui
      Item {
          property real gap: 4
          function grow() { gap = "8" }
      }
      """
    When the language server opens "Pad.ljos"
    Then the language server publishes for "Pad.ljos":
      """
      4:23: error: `gap` is a real; this gives it a string [ts-assign-type]
      """

  Scenario: A component made from a computed address is told where the address is
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
          property string page: "Page"
          Component.onCompleted: Qt.createComponent(page + ".qml")
      }
      """
    When the language server opens "Main.qml"
    Then the language server publishes for "Main.qml":
      """
      4:47: warning: this `Qt.createComponent` address is computed; a shaken build cannot see which file it names. Name the component (`Page.createObject(parent)`) or keep the files it may load (`--keep "*.qml"`) [dynamic-reach]
      """

  Scenario: A Loader made from a component of the project is told its computed source
    Given the file "AsyncLoader.qml":
      """qml
      import QtQuick
      Loader { asynchronous: true }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      Item {
          property string page: "Page"
          AsyncLoader { source: page + ".qml" }
      }
      """
    When the language server opens "Main.qml"
    Then the language server publishes for "Main.qml":
      """
      4:27: warning: this AsyncLoader's source is computed; a shaken build cannot see which files it names. Name the component (`sourceComponent: Page`) or keep the files it may load (`--keep "*.qml"`) [dynamic-reach]
      """

  Scenario: A file nothing reaches from Main is told so as a hint
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item { }
      """
    And the file "Old.qml":
      """qml
      import QtQuick
      Item { }
      """
    When the language server opens "Old.qml"
    Then the language server publishes for "Old.qml":
      """
      1:1: hint: nothing reaches this file from Main [unreached-file]
      """

  Scenario: An application's Main is found in a directory beside its manifest
    Given the file "lamp/Cargo.toml":
      """toml
      [package]
      name = "lamp"
      """
    And the file "lamp/qml/Main.qml":
      """qml
      import QtQuick
      Item { }
      """
    And the file "lamp/qml/parts/Old.qml":
      """qml
      import QtQuick
      Item { }
      """
    When the language server opens "lamp/qml/parts/Old.qml"
    Then the language server publishes for "lamp/qml/parts/Old.qml":
      """
      1:1: hint: nothing reaches this file from Main [unreached-file]
      """

  Scenario Outline: <what> is not told that nothing reaches it from Main
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
          property string page: "Home"
          Loader { source: "pages/" + page + ".qml" }
      }
      """
    And the file "tst_lamp.qml":
      """qml
      import QtQuick
      Item { Lamp { } }
      """
    And the file "Lamp.qml":
      """qml
      import QtQuick
      Item { }
      """
    And the file "pages/Home.qml":
      """qml
      import QtQuick
      Item { }
      """
    When the language server opens "<file>"
    Then the language server publishes nothing for "<file>"

    Examples:
      | what                               | file           |
      | A test                             | tst_lamp.qml   |
      | A component a test places          | Lamp.qml       |
      | A page a computed address may name | pages/Home.qml |

  Scenario: No file is told it is unreached while a module Main imports does not compile
    Given the file "Main.qml":
      """qml
      import QtQuick
      import "width.lts" as W
      Item { width: W.gap }
      """
    And the file "width.lts":
      """ts
      export const gap = [1].length
      """
    And the file "Old.qml":
      """qml
      import QtQuick
      Item { }
      """
    When the language server opens "Old.qml"
    Then the language server publishes nothing for "Old.qml"

  Scenario: A `.ts` module's Ljós syntax is reported where it is, with its rename offered
    Given the file "size.ts":
      """ts
      export function margin(big: boolean): number {
        return match (big) {
          when true: 12;
          when false: 4;
        }
      }
      """
    When the language server is asked for the actions on "size.ts"
    Then the language server publishes for "size.ts":
      """
      2:10: error: `match` is Ljós syntax, which stock TypeScript tools cannot read in a `.ts` file; rename `size.ts` to `size.lts` [ts-lts-syntax]
      """
    And the language server offers the action "Rename size.ts to size.lts"
    And the action "Rename size.ts to size.lts" renames "size.ts" to "size.lts"

  Scenario: An `.lts` module's finding after a `match` is where it is
    Given the file "width.lts":
      """ts
      export function width(thick: boolean): number {
        return match (thick) {
          when true: 3;
          when false: 1;
        }
      }
      export const gap = [1].length
      """
    When the language server opens "width.lts"
    Then the language server publishes for "width.lts":
      """
      7:14: error: `gap` is exported from an `.lts` module, so its value needs a declared type for the module's declaration [lts-export-type]
      """

  Scenario: An `.lts` module with a custom matcher and an extractor has nothing to publish
    Given the file "shape.lts":
      """ts
      export function name(v: unknown): string {
        const Point = {
          [Symbol.customMatcher](subject: unknown, hint: string): false | number[] {
            return typeof subject === "number" ? [subject, 0] : false;
          }
        };
        return match (v) {
          when Point(Number, 0): "on the axis";
          default: "other";
        };
      }
      """
    When the language server opens "shape.lts"
    Then the language server publishes nothing for "shape.lts"

  Scenario: An `.lts` module is told where a `using` declaration is given what cannot be disposed of
    Given the file "pool.lts":
      """ts
      export function open(): number {
        using none = undefined;
        using stack = new DisposableStack();
        using n = 1;
        return stack.disposed ? 0 : 1;
      }
      """
    When the language server opens "pool.lts"
    Then the language server publishes for "pool.lts":
      """
      4:13: error: `using` disposes of what it is given, and this is a number with no `[Symbol.dispose]()` method: give an object with one, or `undefined` [ts-assign-type]
      """

  Scenario: A change is checked as the editor has it, not as it is on disk
    Given the file "width.lts":
      """ts
      export const gap = [1].length
      """
    When the language server opens "width.lts" and it is changed to:
      """ts
      export const gap: number = [1].length
      """
    Then the language server publishes nothing for "width.lts"

  Scenario: Saving an `.lts` module writes its declaration
    Given the file "width.lts":
      """ts
      export const gap: number = 4
      """
    And the file "tsconfig.json":
      """json
      { "extends": "./.ljos/tsconfig.base.json" }
      """
    When the language server opens "width.lts" and saves it
    Then the language server publishes nothing for "width.lts"
    And the file ".ljos/types/width.d.lts.ts" is:
      """ts
      // Generated by ljos check from width.lts; do not edit.
      export declare const gap: number;
      """

  Scenario: The rename edits an importer the editor has open as the editor has it, unsaved
    Given the file "size.ts":
      """ts
      export function margin(big: boolean): number {
        return match (big) {
          when true: 12;
          when false: 4;
        }
      }
      """
    And the file "Pad.ljos":
      """ljos
      import Ljos.Ui
      import "size.ts" as Size
      Item {
          property real gap: Size.margin(true)
      }
      """
    And the editor has "Pad.ljos" open, changed to:
      """qml
      import Ljos.Ui
      import "size.ts" as Size
      Item {
          property real gap: Size.margin(true)
          property real inset: Size.margin(false)
      }
      """
    When the language server is asked for the actions on "size.ts"
    Then the action "Rename size.ts to size.lts" leaves "Pad.ljos" in the editor as:
      """qml
      import Ljos.Ui
      import "size.lts" as Size
      Item {
          property real gap: Size.margin(true)
          property real inset: Size.margin(false)
      }
      """

  Scenario: A file is checked with the other files the editor has open as it has them
    Given the file "width.lts":
      """ts
      export const gap: number = 4
      """
    And the file "line.ts":
      """ts
      import { gap } from "./width.lts"
      export const wide: number = gap
      """
    And the file "tsconfig.json":
      """json
      { "extends": "./.ljos/tsconfig.base.json" }
      """
    And the editor has "width.lts" open, changed to:
      """ts
      export const gap: string = "4"
      """
    When the language server opens "line.ts"
    Then the language server publishes for "line.ts":
      """
      2:14: error: `wide` is a number; this gives it a string [ts-assign-type]
      """

  Scenario: Saving a module checks again the open files that import it
    Given the file "width.lts":
      """ts
      export const gap: number = 4
      """
    And the file "line.ts":
      """ts
      import { gap } from "./width.lts"
      export const wide: number = gap
      """
    And the file "tsconfig.json":
      """json
      { "extends": "./.ljos/tsconfig.base.json" }
      """
    And the editor has "line.ts" open
    When the language server opens "width.lts", it is changed to this and saved:
      """ts
      export const gap: string = "4"
      """
    Then the language server publishes nothing for "width.lts"
    And the language server publishes for "line.ts":
      """
      2:14: error: `wide` is a number; this gives it a string [ts-assign-type]
      """

  Scenario: Closing a module unsaved checks again the open files that import it
    Given the file "width.lts":
      """ts
      export const gap: number = 4
      """
    And the file "line.ts":
      """ts
      import { gap } from "./width.lts"
      export const wide: number = gap
      """
    And the file "tsconfig.json":
      """json
      { "extends": "./.ljos/tsconfig.base.json" }
      """
    And the editor has "width.lts" open, changed to:
      """ts
      export const gap: string = "4"
      """
    When the language server opens "line.ts", then "width.lts" is closed
    Then the language server publishes nothing for "line.ts"
