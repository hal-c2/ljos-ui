# Sources:
#   docs/DIALECT.md section 4.4
#   https://www.typescriptlang.org/docs/handbook/release-notes/typescript-4-9.html#the-satisfies-operator
#   https://tc39.es/proposal-type-annotations/
# Qt runs no types in a script, so there is nothing to compare it with.

@ljos-only @headless
Feature: What runs is the script without its types, line for line
  A script's types are for the checker, and are taken out before it runs.
  What is left has each statement on the line it was written on, and ends
  each where TypeScript does.

  Scenario: An error after types of several lines is told at its own line
    Given the file "Main.ljos":
      """ljos
      import Ljos.Ui
      Item {
        function read(
          a: {
            x: number
          }
        ): {
          x: number
        } {
          const kept = a satisfies {
            x: number
          }
          const made = (): {
            x: number
          } => kept
          throw new Error("after " + made().x)
        }
        Component.onCompleted: { read({ x: 1 }) }
      }
      """
    When "Main.ljos" is loaded
    Then the log has a warning matching "Main.ljos:16: Error: after 1"

  # `tsc` writes `let b = a;` for each.
  Scenario Outline: A statement a type ends does not go on into a line that starts with <what>
    Given the file "marks.ts":
      """ts
      export function marked(a: string): string {
        let b = a satisfies string
        <next>
        return b
      }
      """
    And the file "Main.ljos":
      """ljos
      import Ljos.Ui
      import "marks.ts" as Marks
      Item {
        objectName: "root"
        property string inModule: Marks.marked("ab")
        property string inFile: marked("ab")
        function marked(a: string): string {
          let b = a satisfies string
          <next>
          return b
        }
      }
      """
    When "Main.ljos" is loaded
    Then the property "inModule" of "root" is "ab!"
    And the property "inFile" of "root" is "ab!"

    Examples:
      | what          | next                                        |
      | a bracket     | [1].forEach(() => { b += "!" })             |
      | a parenthesis | (() => { b += "!" })()                      |
      | a template    | `x`.split(",").forEach(() => { b += "!" })  |

  Scenario: A module's arrow function has its types over several lines
    Given the file "made.ts":
      """ts
      export const made = (a: number): {
        x: number
      } => ({ x: a })
      export const same = <
        T
      >(a: T): T => a
      """
    And the file "Main.ljos":
      """ljos
      import Ljos.Ui
      import "made.ts" as Made
      Item {
        objectName: "root"
        property int count: Made.made(3).x
        property int same: Made.same(4)
      }
      """
    When "Main.ljos" is loaded
    Then the property "count" of "root" is 3
    And the property "same" of "root" is 4
