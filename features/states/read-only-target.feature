# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-propertychanges.html
#   https://doc.qt.io/qt-6/qml-qtqml-binding.html
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#implicitWidth-prop
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#read-only-properties
#   https://doc.qt.io/qt-6/qml-qtquick-propertyanimation.html
#   hal-c2/ljos-ui#1615 (a state takes over no implicit size a file may
#   not assign, nor one behind a read-only alias; an animation moves
#   neither)
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A state, a Binding or an animation takes over no property a file may not assign
  What a file may not assign, as the implicit size a text or a positioner
  works out or a read-only alias, a state and a Binding do not take over
  either, nor does an animation move it. Written
  through an id inside a PropertyChanges or a Binding, the file is
  refused, as a binding written in the object is. Named through a
  target, it is warned of when the state is entered or the Binding takes
  hold, and the item keeps the size it works out. An animation that names
  one is warned of when it starts, and moves only the rest; a Behavior
  or an animation set on one refuses the file.

  Scenario Outline: A file that gives a <type>'s implicit width through its id in a <element> is refused
    Given the file "Taken.qml":
      """qml
      import QtQuick
      Item {
        <type> { id: sized }
        <given>
      }
      """
    Then loading "Taken.qml" is rejected

    Examples:
      | type | element         | given                                                          |
      | Text | PropertyChanges | states: State { PropertyChanges { sized.implicitWidth: 500 } } |
      | Row  | PropertyChanges | states: State { PropertyChanges { sized.implicitWidth: 500 } } |
      | Text | Binding         | Binding { sized.implicitWidth: 500 }                           |
      | Row  | Binding         | Binding { sized.implicitWidth: 500 }                           |

  Scenario Outline: A file that sets a <set> on a read-only <what> is refused
    Given the file "Moved.qml":
      """qml
      import QtQuick
      Item {
        Item { id: inner; property real size: 10 }
        <object>
      }
      """
    Then loading "Moved.qml" is rejected

    Examples:
      | set             | what             | object                                                                               |
      | Behavior        | implicit width   | Text { Behavior on implicitWidth { NumberAnimation { duration: 100 } } }             |
      | NumberAnimation | implicit width   | Text { NumberAnimation on implicitWidth { to: 40; duration: 100 } }                  |
      | Behavior        | alias of its own | Item { readonly property alias size: inner.size; Behavior on size { NumberAnimation { duration: 100 } } } |

  Scenario Outline: A state whose PropertyChanges targets a <type> keeps off its implicit width
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        <type> { id: sized; objectName: "sized"; Rectangle { width: 30; height: 10 } }
        states: State { name: "wide"; PropertyChanges { target: sized; implicitWidth: 500 } }
      }
      """
    When the property "state" of "root" is set to "wide"
    Then the log has a warning matching "PropertyChanges: Cannot assign to read-only property .implicitWidth."
    And the property "implicitWidth" of "sized" is 30

    Examples:
      | type   |
      | Row    |
      | Column |

  Scenario: A Binding that targets a Row keeps off its implicit width
    Given the QML:
      """qml
      import QtQuick
      Item {
        Row { id: row; objectName: "row"; Rectangle { width: 30; height: 10 } }
        Binding { target: row; property: "implicitWidth"; value: 99 }
      }
      """
    Then the log has a warning matching "Binding: Property 'implicitWidth' on Row is read-only."
    And the property "implicitWidth" of "row" is 30

  Scenario: A state and a Binding that target a read-only alias leave what it stands for
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property bool bound
        Item { id: inner; objectName: "inner"; property real size: 10 }
        Item { id: holder; readonly property alias size: inner.size }
        states: State { name: "big"; PropertyChanges { target: holder; size: 500 } }
        Binding { target: holder; property: "size"; value: 99; when: root.bound }
      }
      """
    When the property "state" of "root" is set to "big"
    And the property "bound" of "root" is set to true
    Then the log has a warning matching "PropertyChanges: Cannot assign to read-only property .size."
    And the log has a warning matching "Binding: Property 'size' on Item is read-only."
    And the property "size" of "inner" is 10

  Scenario Outline: An animation that names a read-only <what> moves the rest and leaves it
    Given the QML:
      """qml
      import QtQuick
      Item {
        Text { id: label; objectName: "label" }
        Item { id: inner; objectName: "inner"; property real size: 10 }
        Item { id: holder; objectName: "holder"; readonly property alias size: inner.size }
        NumberAnimation { objectName: "anim"; target: <target>; properties: "<name>,x"; to: 40; duration: 50 }
      }
      """
    When the method "start" of "anim" is called
    And 200 milliseconds pass
    Then the log has a warning matching "NumberAnimation: Cannot animate read-only property .<name>."
    And the property "<name>" of "<shown>" is <value>
    And the property "x" of "<moved>" is 40

    Examples:
      | what          | target | name          | shown | value | moved  |
      | implicit size | label  | implicitWidth | label | 0     | label  |
      | alias         | holder | size          | inner | 10    | holder |
