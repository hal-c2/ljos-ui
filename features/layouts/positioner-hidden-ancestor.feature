# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#visible-prop
#   https://doc.qt.io/qt-6/qml-qtquick-row.html
#   https://doc.qt.io/qt-6/qtquick-positioning-layouts.html
#   https://doc.qt.io/qt-6/qtquicklayouts-overview.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: Positioners and layouts under a hidden ancestor
  A child that says `visible: false` takes no room in a positioner or a
  layout, whether or not an ancestor is hidden: they go by the child's own
  `visible`, not by what it reads under the hidden ancestor. So a Row out
  of sight, in a hidden panel or a closed popup, measures what it would
  shown, and an app that measures content to decide what fits gets the
  same answer for what is not on screen.

  Rule: A positioner that was never shown leaves out its hidden children

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          Item { id: panel; objectName: "panel"; visible: false; property bool flag: false
            Row { objectName: "row"
              Rectangle { width: 20; height: 10 }
              Rectangle { width: 10; height: 30; visible: false }
              Rectangle { objectName: "rowLast"; width: 5; height: 10 }
            }
            Column { objectName: "column"
              Rectangle { width: 10; height: 20 }
              Rectangle { width: 30; height: 10; visible: false }
              Rectangle { width: 10; height: 5 }
            }
            Grid { objectName: "grid"; columns: 2
              Rectangle { width: 20; height: 10 }
              Rectangle { width: 40; height: 40; visible: false }
              Rectangle { width: 5; height: 10 }
            }
            Flow { objectName: "flow"; width: 100
              Rectangle { width: 20; height: 10 }
              Rectangle { width: 10; height: 30; visible: panel.flag }
              Rectangle { width: 5; height: 10 }
            }
          }
        }
        """
      When 100 milliseconds pass

    Scenario: A Row measures without the child that says it is hidden
      Then the property "implicitWidth" of "row" is 25
      And the property "implicitHeight" of "row" is 10
      And the property "x" of "rowLast" is 20

    Scenario: A Column measures without the child that says it is hidden
      Then the property "implicitWidth" of "column" is 10
      And the property "implicitHeight" of "column" is 25

    Scenario: A Grid gives the hidden child no cell
      Then the property "implicitWidth" of "grid" is 25
      And the property "implicitHeight" of "grid" is 10

    Scenario: A Flow leaves out a child whose binding hides it
      Then the property "implicitHeight" of "flow" is 10

    Scenario: Shown, the positioners measure the same
      When the property "visible" of "panel" is set to true
      When 100 milliseconds pass
      Then the property "implicitWidth" of "row" is 25
      And the property "implicitHeight" of "column" is 25
      And the property "implicitWidth" of "grid" is 25
      And the property "implicitHeight" of "flow" is 10

  Rule: A layout that was never shown leaves out its hidden children

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          Item { visible: false
            RowLayout { objectName: "rowLayout"; spacing: 0
              Rectangle { implicitWidth: 20; implicitHeight: 10 }
              Rectangle { implicitWidth: 10; implicitHeight: 30; visible: false }
              Rectangle { implicitWidth: 5; implicitHeight: 10 }
            }
            ColumnLayout { objectName: "columnLayout"; spacing: 0
              Rectangle { implicitWidth: 10; implicitHeight: 20 }
              Rectangle { implicitWidth: 30; implicitHeight: 10; visible: false }
              Rectangle { implicitWidth: 10; implicitHeight: 5 }
            }
            GridLayout { objectName: "gridLayout"; columns: 2; columnSpacing: 0; rowSpacing: 0
              Rectangle { implicitWidth: 20; implicitHeight: 10 }
              Rectangle { implicitWidth: 40; implicitHeight: 40; visible: false }
              Rectangle { implicitWidth: 5; implicitHeight: 10 }
            }
          }
        }
        """
      When 100 milliseconds pass

    Scenario: A RowLayout measures without the child that says it is hidden
      Then the property "implicitWidth" of "rowLayout" is 25
      And the property "implicitHeight" of "rowLayout" is 10

    Scenario: A ColumnLayout measures without the child that says it is hidden
      Then the property "implicitWidth" of "columnLayout" is 10
      And the property "implicitHeight" of "columnLayout" is 25

    Scenario: A GridLayout gives the hidden child no cell
      Then the property "implicitWidth" of "gridLayout" is 25
      And the property "implicitHeight" of "gridLayout" is 10

  Rule: A child hidden while its positioner is out of sight is left out once shown

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          Item { objectName: "box"
            Row { objectName: "row"
              Rectangle { objectName: "rowKid"; width: 20; height: 10 }
              Rectangle { width: 5; height: 10 }
            }
            Column { objectName: "column"
              Rectangle { objectName: "columnKid"; width: 10; height: 20 }
              Rectangle { width: 10; height: 5 }
            }
            RowLayout { objectName: "rowLayout"; spacing: 0
              Rectangle { objectName: "layoutKid"; implicitWidth: 20; implicitHeight: 10 }
              Rectangle { implicitWidth: 5; implicitHeight: 10 }
            }
          }
        }
        """
      When 100 milliseconds pass
      And the property "visible" of "box" is set to false
      And 100 milliseconds pass

    Scenario: Hidden under a hidden ancestor, a child takes no room once the ancestor is shown
      When the property "visible" of "rowKid" is set to false
      And the property "visible" of "columnKid" is set to false
      And the property "visible" of "layoutKid" is set to false
      And the property "visible" of "box" is set to true
      And 100 milliseconds pass
      Then the property "implicitWidth" of "row" is 5
      And the property "implicitHeight" of "column" is 5
      And the property "implicitWidth" of "rowLayout" is 5
