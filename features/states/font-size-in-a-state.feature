# Sources:
#   docs/DIALECT.md §4.13 (`font.size` is a second name for `font.pixelSize` on every font)
#   https://doc.qt.io/qt-6/qml-qtquick-propertychanges.html
#   https://doc.qt.io/qt-6/qml-qtqml-binding.html
# Qt has no `font.size`, so it has nothing to compare these with. What each says of one name is
# held to Qt in value-members-in-a-state.feature and binding.feature.

@ljos-only
Feature: A font's size is one member, whichever of its names a file gives it
  `font.size` and `font.pixelSize` name the same member. A state or a `Binding` that takes it by
  one name takes it from whatever has it by the other, and gives it back there.

  Rule: An edit of the font's own size waits for the state, whichever name each uses

    Scenario Outline: The state gives `<state>` and the file is edited at `<own>: <edited>`
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 12
          readonly property string is: label.font.pixelSize + " " + label.font.size
          property alias size: label.font.size
          property alias pixelSize: label.font.pixelSize
          Text { id: label; <own>: root.n }
          states: State { name: "on"; PropertyChanges { <state>: 33 } }
        }
        """
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "33 33"
      When the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 12
          readonly property string is: label.font.pixelSize + " " + label.font.size
          property alias size: label.font.size
          property alias pixelSize: label.font.pixelSize
          Text { id: label; <own>: <edited> }
          states: State { name: "on"; PropertyChanges { <state>: 33 } }
        }
        """
      And a reload happens
      Then the property "is" of "root" is "33 33"
      When the property "n" of "root" is set to 20
      Then the property "is" of "root" is "33 33"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "<back> <back>"

      Examples:
        | state                | own            | edited     | back |
        | label.font.size      | font.pixelSize | root.n + 1 | 21   |
        | label.font.size      | font.pixelSize | 14         | 14   |
        | label.font.pixelSize | font.size      | root.n + 1 | 21   |
        | label.font.pixelSize | font.size      | 14         | 14   |
        | root.size            | font.pixelSize | root.n + 1 | 21   |
        | root.pixelSize       | font.size      | root.n + 1 | 21   |

  Rule: A state and a Binding that give the size by different names take it one from the other

    Scenario Outline: The state gives `<state>`, then the Binding `<held>`, and the state goes first
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 12
          property bool held: false
          readonly property string is: label.font.pixelSize + " " + label.font.size
          property alias size: label.font.size
          property alias pixelSize: label.font.pixelSize
          Text { id: label; font.pixelSize: root.n }
          Binding { <held>: 50; when: root.held }
          states: State { name: "on"; PropertyChanges { <state>: 33 } }
        }
        """
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "33 33"
      When the property "held" of "root" is set to true
      Then the property "is" of "root" is "50 50"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "50 50"
      When the property "held" of "root" is set to false
      And the property "n" of "root" is set to 20
      Then the property "is" of "root" is "20 20"

      Examples:
        | state                | held                 |
        | label.font.size      | label.font.pixelSize |
        | label.font.pixelSize | label.font.size      |
        | root.size            | label.font.pixelSize |
        | root.pixelSize       | label.font.size      |

    Scenario Outline: The Binding gives `<held>`, then the state `<state>`, and the Binding goes first
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 12
          property bool held: false
          readonly property string is: label.font.pixelSize + " " + label.font.size
          property alias size: label.font.size
          property alias pixelSize: label.font.pixelSize
          Text { id: label; font.pixelSize: root.n }
          Binding { <held>: 50; when: root.held }
          states: State { name: "on"; PropertyChanges { <state>: 33 } }
        }
        """
      When the property "held" of "root" is set to true
      Then the property "is" of "root" is "50 50"
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "33 33"
      When the property "held" of "root" is set to false
      Then the property "is" of "root" is "33 33"
      When the property "state" of "root" is set to ""
      And the property "n" of "root" is set to 20
      Then the property "is" of "root" is "20 20"

      Examples:
        | state                | held                 |
        | label.font.size      | label.font.pixelSize |
        | label.font.pixelSize | label.font.size      |
        | root.size            | label.font.pixelSize |
        | root.pixelSize       | label.font.size      |

  Rule: Two changes of one state give the size once, and the later counts

    Scenario Outline: `<first>`, which stays when the state is left, then `<later>`, which does not
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 12
          readonly property string is: label.font.pixelSize + " " + label.font.size
          Text { id: label; font.pixelSize: root.n }
          states: State {
            name: "on"
            PropertyChanges { restoreEntryValues: false; <first>: root.n * 2 }
            PropertyChanges { <later>: root.n * 3 }
          }
        }
        """
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "36 36"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "12 12"
      When the property "n" of "root" is set to 20
      Then the property "is" of "root" is "20 20"

      Examples:
        | first                | later                |
        | label.font.size      | label.font.pixelSize |
        | label.font.pixelSize | label.font.size      |
        | label.font.size      | label.font.size      |
