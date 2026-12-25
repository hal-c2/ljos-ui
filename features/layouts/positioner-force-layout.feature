# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-column.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-row.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-grid.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-flow.html#forceLayout-method
#   https://github.com/hal-c2/ljos-ui/issues/1648
#   https://github.com/hal-c2/ljos-ui/issues/1822
# Verified on Qt 6.11.2 (qml6); what a second forceLayout() does (1648, 1822) on Qt 6.12.1, whose
# docs do not say that it does nothing until something it reads has changed.

@qt-parity
Feature: A positioner lays its children out at once when told to
  Row, Column, Grid and Flow place their children before the next frame.
  `forceLayout()` places them now, so the script that called it reads the
  new places and size on its next line.

  Scenario: A column laid out from its own completion has its size
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property real completedHeight: -1
        Column {
          id: column
          Repeater {
            model: 3
            Rectangle { width: 50; height: 20 }
          }
          Component.onCompleted: {
            column.forceLayout()
            root.completedHeight = column.height
          }
        }
      }
      """
    Then the property "completedHeight" of "root" is 60

  Scenario: A row told to lay out reads its new size and places at once
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
        function grow() {
          first.width = 40
          first.height = 40
          positioner.forceLayout()
          seen = positioner.width + "x" + positioner.height + " " + positioner.children[1].x + "," + positioner.children[1].y
        }
        Row {
          id: positioner
          Rectangle { id: first; width: 10; height: 10 }
          Rectangle { width: 10; height: 10 }
        }
      }
      """
    When the method "grow" of "root" is called
    Then the property "seen" of "root" is "50x40 40,0"

  Scenario: A grid told to lay out reads its new size and places at once
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
        function grow() {
          first.width = 40
          first.height = 40
          positioner.forceLayout()
          seen = positioner.width + "x" + positioner.height + " " + positioner.children[1].x + "," + positioner.children[1].y
        }
        Grid {
          id: positioner
          columns: 2
          Rectangle { id: first; width: 10; height: 10 }
          Rectangle { width: 10; height: 10 }
        }
      }
      """
    When the method "grow" of "root" is called
    Then the property "seen" of "root" is "50x40 40,0"

  Scenario: A flow told to lay out reads its new places at once
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
        function grow() {
          first.width = 40
          first.height = 40
          positioner.forceLayout()
          seen = positioner.width + "x" + positioner.height + " " + positioner.children[1].x + "," + positioner.children[1].y
        }
        Flow {
          id: positioner
          width: 100
          Rectangle { id: first; width: 10; height: 10 }
          Rectangle { width: 10; height: 10 }
        }
      }
      """
    When the method "grow" of "root" is called
    Then the property "seen" of "root" is "100x40 40,0"

  # Measured on Qt 6.12.1; the docs say only that forceLayout() responds to changes in the children.
  Scenario Outline: A <kind> told to lay out with nothing changed since it was completed leaves a moved child
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
        Component.onCompleted: {
          second.<axis> = 99
          positioner.forceLayout()
          seen = positioner.width + "x" + positioner.height + " " + second.x + "," + second.y
        }
        <kind> {
          id: positioner<size>
          Rectangle { width: 10; height: 10 }
          Rectangle { id: second; width: 10; height: 10 }
        }
      }
      """
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | kind   | size                    | axis | seen       |
      | Row    |                         | x    | 20x10 99,0 |
      | Column |                         | y    | 10x20 0,99 |
      | Grid   |                         | x    | 20x10 99,0 |
      | Flow   | ; width: 40; height: 40 | x    | 40x40 99,0 |

  # A Flow follows its own size, and the pass of its completion gave it one.
  Scenario: A Flow with no size of its own is laid out again after the pass that gave it one
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
        Component.onCompleted: {
          second.x = 99
          flow.forceLayout()
          seen = second.x + " "
          second.x = 99
          flow.forceLayout()
          seen += second.x
        }
        Flow {
          id: flow
          Rectangle { width: 10; height: 10 }
          Rectangle { id: second; width: 10; height: 10 }
        }
      }
      """
    Then the property "seen" of "root" is "10 99"

  Scenario Outline: A <kind> in a shown window told to lay out with nothing changed leaves a moved child
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
        function move() {
          second.<axis> = 99
          positioner.forceLayout()
          positioner.forceLayout()
          seen = second.x + "," + second.y
        }
        <kind> {
          id: positioner
          Rectangle { width: 10; height: 10 }
          Rectangle { id: second; width: 10; height: 10 }
        }
      }
      """
    When 100 milliseconds pass
    And the method "move" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | kind   | axis | seen |
      | Row    | x    | 99,0 |
      | Column | y    | 0,99 |
      | Grid   | x    | 99,0 |
      | Flow   | x    | 99,0 |

  # What it places its children by is not compared: Qt lays out again after any change of it.
  Scenario Outline: A <kind> told to lay out after its <what> puts a moved child back
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
        function move() {
          second.x = 99
          <change>
          positioner.forceLayout()
          seen = second.x + ""
        }
        <kind> {
          id: positioner
          width: 200
          Rectangle { id: first; width: 10; height: 10 }
          Rectangle { id: second; width: 10; height: 10 }
        }
      }
      """
    When 100 milliseconds pass
    And the method "move" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | kind | what                             | change                                                  | seen |
      | Row  | spacing changed there and back   | positioner.spacing = 5; positioner.spacing = 0          | 10   |
      | Grid | spacing changed there and back   | positioner.spacing = 5; positioner.spacing = 0          | 10   |
      | Flow | spacing changed there and back   | positioner.spacing = 5; positioner.spacing = 0          | 10   |
      | Row  | child was resized there and back | first.width = 20; first.width = 10                      | 10   |
      | Grid | child was resized there and back | first.width = 20; first.width = 10                      | 10   |
      | Flow | child was resized there and back | first.width = 20; first.width = 10                      | 10   |
      | Row  | child was hidden and shown       | first.visible = false; first.visible = true             | 10   |
      | Row  | child left and came back         | first.parent = root; first.parent = positioner          | 0    |
      | Row  | padding changed                  | positioner.leftPadding = 4                              | 14   |
      | Grid | columns changed                  | positioner.columns = 3                                  | 10   |

  Scenario Outline: A <kind> told to lay out before its first frame, after its <what>, puts a moved child back
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
        Component.onCompleted: {
          positioner.forceLayout()
          second.<axis> = 99
          positioner.forceLayout()
          seen = second.<axis> + " "
          <change>
          positioner.forceLayout()
          seen += second.<axis> + " "
          second.<axis> = 99
          positioner.forceLayout()
          seen += second.<axis>
        }
        <kind> {
          id: positioner<size>
          Rectangle { id: first; width: 10; height: 10 }
          Rectangle { id: second; width: 10; height: 10 }
        }
      }
      """
    Then the property "seen" of "root" is "99 <seen> 99"

    Examples:
      | kind   | size                    | axis | what                             | change                                                | seen |
      | Row    |                         | x    | spacing changed there and back   | positioner.spacing = 5; positioner.spacing = 0        | 10   |
      | Column |                         | y    | spacing changed there and back   | positioner.spacing = 5; positioner.spacing = 0        | 10   |
      | Grid   |                         | x    | spacing changed there and back   | positioner.spacing = 5; positioner.spacing = 0        | 10   |
      | Flow   | ; width: 40; height: 40 | x    | spacing changed there and back   | positioner.spacing = 5; positioner.spacing = 0        | 10   |
      | Row    |                         | x    | padding changed there and back   | positioner.padding = 5; positioner.padding = 0        | 10   |
      | Row    |                         | x    | child was resized there and back | first.width = 20; first.width = 10                    | 10   |
      | Column |                         | y    | child was hidden and shown       | first.visible = false; first.visible = true           | 10   |
      | Flow   | ; width: 40; height: 40 | x    | child was hidden and shown       | first.visible = false; first.visible = true           | 10   |
      | Row    |                         | x    | child left and came back         | first.parent = root; first.parent = positioner        | 0    |
      | Grid   |                         | x    | columns changed there and back   | positioner.columns = 1; positioner.columns = -1       | 10   |
      | Flow   | ; width: 40; height: 40 | x    | width changed there and back     | positioner.width = 20; positioner.width = 40          | 10   |
      | Row    |                         | x    | spacing was written as it was    | positioner.spacing = 0                                | 99   |
      | Row    |                         | x    | child changed its opacity        | first.opacity = 0; first.opacity = 1                  | 99   |

  # The frame after a pass a script asked for is no pass of its own.
  Scenario Outline: A <kind> told to lay out before its first frame keeps in it what a script moved since
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
        function look() { seen = second.x + "" }
        Component.onCompleted: {
          positioner.forceLayout()
          second.x = 99
          <change>
        }
        <kind> {
          id: positioner
          width: 200
          Rectangle { id: first; width: 10; height: 10 }
          Rectangle { id: second; width: 10; height: 10 }
        }
      }
      """
    When 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | kind | change                                         | seen |
      | Row  |                                                | 99   |
      | Grid |                                                | 99   |
      | Row  | positioner.spacing = 5; positioner.spacing = 0 | 10   |
      | Grid | positioner.spacing = 5; positioner.spacing = 0 | 10   |

  Scenario Outline: A <kind> told to lay out leaves alone what a script moves after that, later on too
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
        function move() {
          positioner.spacing = 3
          positioner.forceLayout()
          seen = second.x + " "
          second.x = 99
          positioner.forceLayout()
        }
        function look() { seen += second.x }
        <kind> {
          id: positioner
          width: 200
          Rectangle { width: 10; height: 10 }
          Rectangle { id: second; width: 10; height: 10 }
        }
      }
      """
    When 100 milliseconds pass
    And the method "move" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "13 99"

    Examples:
      | kind |
      | Row  |
      | Grid |
      | Flow |

  Scenario: A row whose child changes another as it is laid out lays that one out too
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
        function lay() {
          first.width = 20
          row.forceLayout()
          row.forceLayout()
          seen = second.x + " " + third.x
        }
        Row {
          id: row
          Rectangle { id: first; width: 10; height: 10 }
          Rectangle { id: second; width: 10; height: 10; onXChanged: if (x === 20) first.width = 30 }
          Rectangle { id: third; width: 10; height: 10 }
        }
      }
      """
    When 100 milliseconds pass
    And the method "lay" of "root" is called
    Then the property "seen" of "root" is "30 40"

  Scenario Outline: A <kind> told to lay out again and again warns once of a child's anchors
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
        function force() {
          for (let i = 0; i < 3; ++i) positioner.forceLayout()
          seen = "forced"
        }
        Component.onCompleted: force()
        <kind> {
          id: positioner
          width: 200; height: 200
          Rectangle { width: 10; height: 10 }
          Rectangle { width: 10; height: 10; anchors.left: positioner.left }
        }
      }
      """
    When 100 milliseconds pass
    And the method "force" of "root" is called
    Then the property "seen" of "root" is "forced"
    And the log has 1 warning matching "<kind> will not function"

    Examples:
      | kind |
      | Row  |
      | Grid |
      | Flow |
