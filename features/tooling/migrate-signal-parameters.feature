# Sources:
#   docs/DIALECT.md §4.2 (a rename follows what a name is where it is read)
#   https://github.com/hal-c2/ljos-ui/issues/2080
#   https://doc.qt.io/qt-6/qtqml-syntax-signals.html
# `ljos migrate` is Ljós's own: Qt has nothing to compare it with. What the
# programs print was seen with Qt's `qml` too.

@ljos-only @headless
Feature: `ljos migrate` renames a member, and not what has its name
  A `Rectangle`'s `color` is `fill` in Ljós's API. A handler's script has the
  parameters of the signal it handles, and one of them may be called `color`
  too: that one is the signal's, and stays.

  Rule: A handler reads its signal's parameter, whoever declares the signal

    Scenario Outline: A `color` given by <a signal> is what the lowered program prints
      Given the file "Picker.qml":
        """qml
        import QtQuick
        Item { signal picked(string color) }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Rectangle {
          id: root
          width: 40; height: 40
          property string shown
          signal picked(string color)
          component Inner: Item { signal picked(string color) }
          color: "red"
          <objects>
          Component.onCompleted: {
            <from>.picked("blue")
            console.log("shown", root.shown, "on", color)
            Qt.quit()
          }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Main.qml"
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "shown blue on #ff0000"

      Examples:
        | a signal              | from  | objects                                                                |
        | the object itself     | root  | onPicked: shown = color                                                |
        | an inline component   | other | Inner { id: other; onPicked: root.shown = color }                      |
        | another file          | other | Picker { id: other; onPicked: root.shown = color }                     |
        | a `Connections` target | other | Picker { id: other } Connections { target: other; onPicked: root.shown = color } |

  Rule: A file whose names cannot be told apart is kept

    Scenario: A handler of a signal nothing seen declares, which reads a renamed name
      Given the file "Main.qml":
        """qml
        import QtQuick
        Rectangle {
          id: root
          property var other
          property string shown
          Connections { target: root.other; onPicked: root.shown = color }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "1 files, 0 lowered, 1 kept"
      And the command's output mentions "`color` may be a parameter of the signal `onPicked` handles, and what declares that signal is not known: write the handler as a function that names its parameters"

    Scenario Outline: Ljós's name for the member is <something else> where it is read
      Given the file "Main.qml":
        """qml
        import QtQuick
        Rectangle {
          color: "red"
          <members>
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "1 files, 0 lowered, 1 kept"
      And the command's output mentions "`fill`"
      And the command's output mentions "<reason>"

      Examples:
        | something else        | reason                                | members                                                     |
        | a parameter           | a variable of the script              | function f(fill) { return color }                           |
        | an id                 | an id of the file                     | Item { id: fill } function f() { return color }             |
        | a nearer object's own | a member of the object that reads it  | Item { property string fill; function f() { return color } } |
