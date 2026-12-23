# Sources:
#   docs/MIGRATION.md sections 1 and 4 (`ljos check --port`, `--ledger`, `--deny-missing`)
#   https://doc.qt.io/qt-6/qtqml-javascript-dynamicobjectcreation.html
#   https://tc39.es/ecma262/#sec-properties-of-the-object-prototype-object
# `ljos check --port` is Ljós's own: Qt has nothing to compare it with.

@ljos-only @headless
Feature: `ljos check --port` asks the ledger about every method a script calls
  A ledger's row says what a port decided of a type or a member, and
  `--deny-missing` fails while the application uses one the row drops. A
  method every object has, such as `destroy()` and `toString()`, is listed
  by no type, and its call is weighed as any other: a row for it is heeded,
  and without a row Ljós has it. A function of the same name that a
  component declares is the application's own.

  Background:
    Given the file "app/Card.qml":
      """qml
      import QtQuick

      Rectangle {
          function toString() { return "card" }
      }
      """
    And the file "app/Main.qml":
      """qml
      import QtQuick

      Item {
          Text { id: label }
          Card { id: card }

          function clear() {
              console.log(label.toString(), card.toString())
              label.destroy()
          }
      }
      """

  Scenario Outline: A dropped row for <member> fails the gate
    Given the file "ledger.toml":
      """toml
      [[row]]
      module = "QtQuick"
      type = "Text"
      member = "<member>"
      kind = "method"
      status = "dropped"
      reason = "the port decided against it"
      """
    When the author runs "ljos check --port --deny-missing --ledger ledger.toml app"
    Then the command exits with status 1
    And the command's output mentions "Text.<member>"
    And the command's output mentions "the port decided against it"

    Examples:
      | member   |
      | destroy  |
      | toString |

  Scenario: Without a row Ljós has them
    When the author runs "ljos check --port --deny-missing app"
    Then the command exits with status 0
    And the command's output does not mention "destroy"
    And the command's output does not mention "toString"

  Scenario: The function a component declares is not the type's
    Given the file "ledger.toml":
      """toml
      [[row]]
      module = "QtQuick"
      type = "Rectangle"
      member = "toString"
      kind = "method"
      status = "dropped"
      reason = "the port decided against it"
      """
    When the author runs "ljos check --port --deny-missing --ledger ledger.toml app"
    Then the command exits with status 0
