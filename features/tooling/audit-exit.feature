# Sources:
#   docs/site/start/cli.md (`ljos audit`: its exit status and `--max-findings`)
#   docs/design/README.md (the design rules and how each is checked)
# `ljos audit` is Ljós's own: Qt has nothing to compare it with.

@ljos-only @headless
Feature: `ljos audit` exits with what it found, however much it lists
  `ljos audit` is a gate: it exits with status 1 when a finding is an
  error. `--max-findings` limits how many findings are listed, not how
  many are counted, so a scene with an error fails the gate with any limit,
  and the summary counts every finding the audit made.

  Background:
    Given the file "Main.qml":
      """qml
      import QtQuick
      import QtQuick.Controls

      Rectangle {
          width: 400
          height: 300
          color: "white"

          Button {
              x: 360
              y: 120
              text: "Help"
          }
      }
      """

  Scenario Outline: A limit on what is listed keeps the error's exit status
    When the author runs "ljos audit Main.qml --matrix current --rules layout-offscreen <limit>"
    Then the command exits with status 1
    And the command's output mentions "1 error(s), 0 warning(s), 0 hint(s) at 1 point(s)"

    Examples:
      | limit            |
      |                  |
      | --max-findings 1 |
      | --max-findings 0 |

  Scenario: The findings left out are said, and still counted
    When the author runs "ljos audit Main.qml --matrix current --rules layout-offscreen --max-findings 0"
    Then the command's output mentions "(1 more not shown)"
    And the command's output does not mention "Main.qml:9"
