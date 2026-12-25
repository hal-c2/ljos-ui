# Sources:
#   docs/ARCHITECTURE.md sections 5 (the parser is a tool's, never the runtime's) and 19.3
#   https://doc.qt.io/qt-6/qml-codingconventions.html
#   https://doc.qt.io/qt-6/qtqml-syntax-basics.html
# `ljos fmt` is Ljós's own program: Qt has nothing to compare it with.
# The layout itself is described in mcp/author-format.feature, which asks the same formatter
# through the authoring tools. A file given here is written without the spaces its doc string
# is indented by.

@ljos-only @headless
Feature: Formatting QML from the command line
  `ljos fmt` lays out the files it is given (`.ljos` and `.qml` files,
  `.lts` and `.ts` modules), or says what it would change without
  changing it. A script can tell from the exit status
  whether every file is laid out, and a file that does not parse is never
  touched.

  Background:
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item { width: 10 }
      """
    And the file "parts/Label.qml":
      """qml
      import QtQuick

      Text {
          text: "hi"
      }
      """

  Rule: Files are rewritten in place

    Scenario: A file that is not laid out is rewritten
      When the author runs "ljos fmt Main.qml"
      Then the command prints:
        """text
        formatted Main.qml
        1 files, 1 formatted
        """
      And the command exits with status 0
      And the file "Main.qml" is:
        """qml
        import QtQuick

        Item {
            width: 10
        }
        """

    Scenario: A directory stands for every QML file below it
      When the author runs "ljos fmt ."
      Then the command prints:
        """text
        formatted Main.qml
        2 files, 1 formatted
        """
      And the command exits with status 0

    Scenario: A second run finds nothing to do
      Given the author has run "ljos fmt ."
      When the author runs "ljos fmt ."
      Then the command prints:
        """text
        2 files, 0 formatted
        """
      And the command exits with status 0

  Rule: A script is indented by how deeply it nests

    A typed module, and the script of a `.ljos` file (its functions and the
    code of its bindings), are indented four spaces a level by the brackets
    they nest in, and a line that carries on the expression above it (a
    `|>`, a `.` or a `?` that starts it) one level more. Only the white space
    at the start and end of a line, and empty lines, change: every token,
    and the dialect's own forms (`match`, `|>`, `` t`…` ``), stay as they
    were written. The lines of text that runs over lines (a template
    literal) are not touched, and a comment keeps its place and its
    distance to the code. One empty line is kept where the author left one
    or more, none after a `{` or before a `}`. A `.qml` file's script is
    still copied as it was written, as Qt Creator leaves it.

    Scenario: A typed module is indented by the brackets it nests in
      Given the file "app/Model.lts":
        """ts
        // What a row reads.
        export type Row = { title: string, done: boolean }


        export function count(rows: Row[], filter: string): number {
          const kept = rows.filter((row) => {

                  return match (filter) {
              when "done": row.done;
              when "open": !row.done;
              default: true;
                  }
          })
          /* Every row
             that is kept. */
          return kept.length
        }
        """
      When the author runs "ljos fmt app/Model.lts"
      Then the command prints:
        """text
        formatted app/Model.lts
        1 files, 1 formatted
        """
      And the command exits with status 0
      And the file "app/Model.lts" is:
        """ts
        // What a row reads.
        export type Row = { title: string, done: boolean }

        export function count(rows: Row[], filter: string): number {
            const kept = rows.filter((row) => {
                return match (filter) {
                    when "done": row.done;
                    when "open": !row.done;
                    default: true;
                }
            })
            /* Every row
               that is kept. */
            return kept.length
        }
        """

    Scenario: A line that carries the one above on goes one level deeper, and a template literal is left alone
      Given the file "app/Summary.lts":
        """ts
        export function summary(count: number): string {
          if (count === 0) {
          return t`no rows`
          }
            const label = `rows:
          ${count}`
          return count
          |> Math.max(%, 1)
          |> label + String(%)
        }
        """
      When the author runs "ljos fmt app/Summary.lts"
      Then the command exits with status 0
      And the file "app/Summary.lts" is:
        """ts
        export function summary(count: number): string {
            if (count === 0) {
                return t`no rows`
            }
            const label = `rows:
          ${count}`
            return count
                |> Math.max(%, 1)
                |> label + String(%)
        }
        """

    Scenario: A directory stands for its modules too, and a second run finds nothing to do
      # A Qt Linguist translation is a `.ts` file too; it is not a module
      # and is left out.
      Given the file "app/i18n/app_is.ts":
        """xml
        <?xml version="1.0" encoding="utf-8"?>
        <TS version="2.1" language="is_IS"></TS>
        """
      And the file "app/clamp.ts":
        """ts
        export function clamp(value: number, low: number, high: number): number {
                return Math.min(Math.max(value, low), high)
        }
        """
      And the file "app/limits.ts":
        """ts
        export const limits = {
            low: 0,
            high: 10,
        }
        """
      And the author has run "ljos fmt app"
      When the author runs "ljos fmt --check app"
      Then the command prints:
        """text
        2 files, 0 would be formatted
        """
      And the command exits with status 0
      And the file "app/clamp.ts" is:
        """ts
        export function clamp(value: number, low: number, high: number): number {
            return Math.min(Math.max(value, low), high)
        }
        """

    Scenario: The script of a .ljos file is laid out
      Given the file "Counter.ljos":
        """ljos
        import Ljos.Ui

        Item {
            property int count: 0
            function bump(by: number): void {
              if (by > 0) {
                      count += by
              }
            }
            onCountChanged: {
                    console.log(count)
            }
        }
        """
      When the author runs "ljos fmt Counter.ljos"
      Then the command prints:
        """text
        formatted Counter.ljos
        1 files, 1 formatted
        """
      And the file "Counter.ljos" is:
        """ljos
        import Ljos.Ui

        Item {
            property int count: 0
            function bump(by: number): void {
                if (by > 0) {
                    count += by
                }
            }
            onCountChanged: {
                console.log(count)
            }
        }
        """

    Scenario: The script of a .qml file is copied as it was written
      Given the file "Counter.qml":
        """qml
        import QtQuick

        Item {
            property int count: 0
            function bump(by) {
              if (by > 0) {
                      count += by
              }
            }
        }
        """
      When the author runs "ljos fmt --check Counter.qml"
      Then the command prints:
        """text
        1 files, 0 would be formatted
        """
      And the command exits with status 0

    Scenario: A cast on a line of its own stays the cast it is
      Given the file "Main.qml":
        """qml
        import QtQuick

        Item {
            property Item held: null
            function found() {
                return held
                    as Item
            }
        }
        """
      And the file "Held.ljos":
        """ljos
        pragma Scripts: JavaScript
        import Ljos.Ui

        Item {
            property Item held: null
            function found() {
                return held
                    as Item
            }
        }
        """
      When the author runs "ljos fmt --check ."
      Then the command prints:
        """text
        3 files, 0 would be formatted
        """
      And the command exits with status 0

    Scenario: A module that does not parse is reported and left alone
      Given the file "app/Broken.lts":
        """ts
        export const broken = (
        """
      When the author runs "ljos fmt app/Broken.lts"
      Then the command prints:
        """text
        app/Broken.lts:2:1: error: Expected `)` but found `EOF`
        1 files, 0 formatted, 1 not parsed
        """
      And the command exits with status 2
      And the file "app/Broken.lts" is:
        """ts
        export const broken = (
        """

  Rule: A check changes nothing and fails when a file is not laid out

    Scenario: The files that would change are named
      When the author runs "ljos fmt --check ."
      Then the command prints:
        """text
        would format Main.qml
        2 files, 1 would be formatted
        """
      And the command exits with status 1
      And the file "Main.qml" is:
        """qml
        import QtQuick
        Item { width: 10 }
        """

    Scenario: A check of files that are laid out passes
      When the author runs "ljos fmt --check parts"
      Then the command prints:
        """text
        1 files, 0 would be formatted
        """
      And the command exits with status 0

    Scenario: The change can be shown as a diff
      When the author runs "ljos fmt --diff Main.qml"
      Then the command prints:
        """text
        --- a/Main.qml
        +++ b/Main.qml
        @@ -1,2 +1,5 @@
         import QtQuick
        -Item { width: 10 }
        +
        +Item {
        +    width: 10
        +}
        1 files, 1 would be formatted
        """
      And the command exits with status 0
      And the file "Main.qml" is:
        """qml
        import QtQuick
        Item { width: 10 }
        """

  Rule: A file that does not parse is reported and left alone

    Background:
      Given the file "Broken.qml":
        """qml
        import QtQuick
        Item {
            width: 10 +
        }
        """

    Scenario: The mistake is reported where it is and the other files are still formatted
      When the author runs "ljos fmt ."
      Then the command prints:
        """text
        Broken.qml:4:1: error: Unexpected token
        formatted Main.qml
        3 files, 1 formatted, 1 not parsed
        """
      And the command exits with status 2
      And the file "Broken.qml" is:
        """qml
        import QtQuick
        Item {
            width: 10 +
        }
        """

    Scenario: A file that is not there is an error
      When the author runs "ljos fmt Missing.qml"
      Then the command exits with status 2
      And the command's output mentions "Missing.qml"
