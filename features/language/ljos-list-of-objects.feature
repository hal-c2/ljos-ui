# Sources:
#   docs/DIALECT.md (§4.23: `.ljos` and `.qml` files; ts-no-null)
#   https://github.com/hal-c2/ljos-ui/issues/1817
# `.ljos` files are Ljós's own: Qt reads none, so there is nothing to compare with. What a `list<Item>` of a
# `.qml` file takes, as on Qt, is in list-of-objects-types.feature.

@ljos-only @headless
Feature: A list of objects a `.ljos` file declares is not given null for a value that is no object
  On Qt a value that is no object, given to a `list<Item>` as the whole
  list, makes a list of one `null`, and a `.qml` file's list does so
  here. Ljós's API has no `null`, so a list that a `.ljos` file declares
  refuses such a value and stays as it was. A `null` from a `.qml` file
  empties it. The file that declares the list decides, and not the one
  that makes the object or the one that writes to it.

  Background:
    Given the file "Writer.qml":
      """qml
      import QtQuick
      Item {
        property var target
        property string seen
        property string thrown
        readonly property Item a: Item { objectName: "a" }
        readonly property Item b: Item { objectName: "b" }
        function write(value) {
          target.l = [a, b]
          thrown = "nothing"
          try { target.l = value } catch (e) { thrown = "" + e }
          const names = []
          for (let i = 0; i < target.l.length; ++i) names.push(target.l[i] ? target.l[i].objectName : "" + target.l[i])
          seen = names.join()
        }
      }
      """
    And the file "Holder.ljos":
      """ljos
      import Ljos.Ui
      Item { property list<Item> l }
      """
    And the file "QmlHolder.qml":
      """qml
      import QtQuick
      Item { property list<Item> l }
      """

  Rule: A list a `.ljos` file declares refuses what is no object

    Scenario Outline: The whole list given <value>, in an object a `.ljos` file makes
      Given the file "Write.qml":
        """qml
        import QtQuick
        Writer { function run() { write(<value>) } }
        """
      And the QML:
        """ljos
        import Ljos.Ui
        Item {
          Holder { id: holder }
          Write { objectName: "writer"; target: holder }
        }
        """
      When the method "run" of "writer" is called
      Then the property "seen" of "writer" is "<list>"
      And the property "thrown" of "writer" is "<thrown>"
      And the log has no warnings

      Examples:
        | value     | list   | thrown                                                           |
        | 1         | a,b    | Error: Cannot assign int to QQmlListProperty<QQuickItem>         |
        | "x"       | a,b    | Error: Cannot assign QString to QQmlListProperty<QQuickItem>     |
        | true      | a,b    | Error: Cannot assign bool to QQmlListProperty<QQuickItem>        |
        | undefined | a,b    | Error: Cannot assign [undefined] to QQmlListProperty<QQuickItem> |
        | null      |        | nothing                                                          |
        | b         | b      | nothing                                                          |
        | [a, 1]    | a,null | nothing                                                          |

    Scenario Outline: The whole list given <value>, in an object a `.qml` file makes
      Given the QML:
        """qml
        import QtQuick
        Item {
          Holder { id: holder }
          Writer {
            objectName: "writer"
            target: holder
            function run() { write(<value>) }
          }
        }
        """
      When the method "run" of "writer" is called
      Then the property "seen" of "writer" is "<list>"
      And the property "thrown" of "writer" is "<thrown>"
      And the log has no warnings

      Examples:
        | value | list | thrown                                                       |
        | 1     | a,b  | Error: Cannot assign int to QQmlListProperty<QQuickItem>     |
        | "x"   | a,b  | Error: Cannot assign QString to QQmlListProperty<QQuickItem> |
        | null  |      | nothing                                                      |

    Scenario: An object of another type is null in it, and a warning
      Given the QML:
        """qml
        import QtQuick
        Item {
          Holder { id: holder }
          Timer { id: timer }
          Writer {
            objectName: "writer"
            target: holder
            function run() { write(timer) }
          }
        }
        """
      When the method "run" of "writer" is called
      Then the property "seen" of "writer" is "null"
      And the log has 1 warnings matching "Cannot append QQmlTimer"

  Rule: A list a `.qml` file declares takes null, in an object a `.ljos` file makes too

    Scenario Outline: The whole list given <value>, in an object a `.ljos` file makes
      Given the file "Write.qml":
        """qml
        import QtQuick
        Writer { function run() { write(<value>) } }
        """
      And the QML:
        """ljos
        import Ljos.Ui
        Item {
          QmlHolder { id: holder }
          Write { objectName: "writer"; target: holder }
        }
        """
      When the method "run" of "writer" is called
      Then the property "seen" of "writer" is "null"
      And the property "thrown" of "writer" is "nothing"
      And the log has no warnings

      Examples:
        | value |
        | 1     |
        | null  |
