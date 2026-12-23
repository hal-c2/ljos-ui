# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-propertychanges.html
#   https://doc.qt.io/qt-6/qml-qtqml-binding.html
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#implicitWidth-prop
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#read-only-properties
#   https://doc.qt.io/qt-6/qml-qtquick-propertyanimation.html
#   https://doc.qt.io/qt-6/qml-qtquick-viewtransition.html
#   hal-c2/ljos-ui#1615 (a state takes over no implicit size a file may
#   not assign, nor one behind a read-only alias; an animation moves
#   neither, on its own or in a transition)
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
  one is warned of when it starts, and moves only the rest, also in the
  transition of a state, a positioner or a view. One that says no end of
  its own, a `to` or a PropertyAction's `value`, leaves it without a
  warning. A Behavior or an animation set on one refuses the file.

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

  Scenario Outline: A file that <writes> is refused
    Given the file "Panel.qml":
      """qml
      import QtQuick
      Item {
        id: panel
        property bool playing
        readonly property real energy: panel.playing ? 1 : 0.18
        property alias textWidth: label.implicitWidth
        property alias level: panel.energy
        property alias whole: label
        property alias chained: holder.level
        Text { id: label }
        Item { id: holder; property alias level: panel.energy }
        <inside>
      }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      Item {
        Panel { id: used; <outside> }
        <beside>
      }
      """
    Then loading "Main.qml" is rejected

    Examples:
      | writes                                                 | inside                                                       | outside        | beside                                                       |
      | sets a Behavior on its own read-only property          | Behavior on energy { NumberAnimation { duration: 100 } }     |                |                                                              |
      | sets a Behavior on its alias of a text's width         | Behavior on textWidth { NumberAnimation { duration: 100 } }  |                |                                                              |
      | sets a Behavior on its alias of a read-only property   | Behavior on level { NumberAnimation { duration: 100 } }      |                |                                                              |
      | sets a Behavior on its alias of such an alias          | Behavior on chained { NumberAnimation { duration: 100 } }    |                |                                                              |
      | gives its alias of a text's width a value              | textWidth: 9                                                 |                |                                                              |
      | gives a component's alias of a text's width a value    |                                                              | textWidth: 9   |                                                              |
      | gives a component's alias of its read-only one a value |                                                              | level: 9       |                                                              |
      | gives a component's alias of such an alias a value     |                                                              | chained: 9     |                                                              |
      | gives a component's alias of an object another         |                                                              | whole: Text {} |                                                              |
      | gives an object's read-only property a value in a state | states: State { PropertyChanges { panel.energy: 9 } }       |                |                                                              |
      | gives an object's read-only property a value in a Binding | Binding { panel.energy: 9 }                               |                |                                                              |
      | gives a component's read-only property a value in a Binding |                                                         |                | Binding { used.energy: 9 }                                   |

  Scenario Outline: A Behavior on <what> is set
    Given the file "Panel.qml":
      """qml
      import QtQuick
      Text {
        id: panel
        property bool playing
        property real energy: panel.playing ? 1 : 0.18
        property real contentWidth: 3
        required property real asked
        readonly property real pixelSize: 5
        property alias open: inner.size
        property alias chained: holder.open
        Item { id: inner; property real size: 10 }
        Item { id: holder; property alias open: inner.size }
        <set>
      }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      Item { Panel { objectName: "panel"; asked: 7 } }
      """
    When "Main.qml" is loaded
    Then the property "<property>" of "panel" is <value>

    Examples:
      | what                                              | set                                                             | property     | value |
      | a property that may be written                    | Behavior on energy { NumberAnimation { duration: 100 } }        | energy       | 0.18  |
      | a property that hides a read-only one of its type | Behavior on contentWidth { NumberAnimation { duration: 100 } }  | contentWidth | 3     |
      | a required property                               | Behavior on asked { NumberAnimation { duration: 100 } }         | asked        | 7     |
      | an alias of a property that may be written        | Behavior on open { NumberAnimation { duration: 100 } }          | open         | 10    |
      | an alias of such an alias                         | Behavior on chained { NumberAnimation { duration: 100 } }       | chained      | 10    |
      | the font's size beside a read-only pixelSize      | font { Behavior on pixelSize { NumberAnimation { duration: 100 } } } | pixelSize | 5     |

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

  Scenario Outline: A <view>'s <when> transition that names read-only properties moves the rest and leaves them
    Given the QML:
      """qml
      import QtQuick
      Item {
        <view> {
          width: 100; height: 100
          <when>: Transition { NumberAnimation { properties: "shut,size,plain"; from: 0; to: 1; duration: 50 } }
          <items> {
            objectName: "held"; width: 10; height: 10
            readonly property real shut: 5; property real plain: 5
            readonly property alias size: inner.size
            Item { id: inner; property real size: 10 }
          }
        }
      }
      """
    When 300 milliseconds pass
    Then the log has 1 warnings matching "NumberAnimation: Cannot animate read-only property .shut."
    And the log has 1 warnings matching "NumberAnimation: Cannot animate read-only property .size."
    And the property "plain" of "held" is 1
    And the property "shut" of "held" is 5
    And the property "size" of "held" is 10

    Examples:
      | view     | when     | items                                                   |
      | Column   | populate | Item                                                    |
      | Row      | populate | Item                                                    |
      | Flow     | populate | Item                                                    |
      | ListView | populate | model: 1; delegate: Item                                |
      | GridView | populate | cellWidth: 20; cellHeight: 20; model: 1; delegate: Item |

  Scenario Outline: A ListView's add transition <that> leaves a read-only property and <says>
    Given the QML:
      """qml
      import QtQuick
      Item {
        ListModel { id: rows; objectName: "rows"; function more() { append({ n: 1 }) } }
        ListView {
          width: 100; height: 100; model: rows
          add: Transition { NumberAnimation { properties: "shut,plain"; from: 0; <to> duration: 50 } }
          delegate: Item {
            objectName: "held"; width: 10; height: 10
            readonly property real shut: 5; property real plain: 5
          }
        }
      }
      """
    When the method "more" of "rows" is called
    And 300 milliseconds pass
    Then the log has <n> warnings matching "Cannot animate read-only property .shut."
    And the property "shut" of "held" is 5
    And the property "plain" of "held" is <plain>

    Examples:
      | that       | says         | to     | n | plain |
      | with a to  | warns of it  | to: 1; | 1 | 1     |
      | with no to | says nothing |        | 0 | 5     |

  Scenario Outline: A state's transition with a <animation> on a read-only property leaves it with <n> warnings
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        Text { id: label; objectName: "label" }
        states: State { name: "on"; PropertyChanges { label.x: 9 } }
        transitions: Transition {
          <animation> { target: label; property: "implicitWidth"; <end> }
        }
      }
      """
    When the property "state" of "root" is set to "on"
    And 500 milliseconds pass
    Then the log has <n> warnings matching "<animation>: Cannot animate read-only property .implicitWidth."
    And the property "implicitWidth" of "label" is 0
    And the property "x" of "label" is 9

    Examples:
      | animation       | end      | n |
      | NumberAnimation | to: 40   | 1 |
      | NumberAnimation | from: 40 | 0 |
      | PropertyAction  | value: 7 | 1 |
      | PropertyAction  |          | 0 |
