# Sources:
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
#   https://doc.qt.io/qt-6/qml-point.html
#   https://doc.qt.io/qt-6/qtqml-documents-structure.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: The ways to write what a variable of a value type is given
  A variable keeps the place its value was read from (`value-types-in-variables.feature`) however
  that is written: in parentheses, through a cast to the value's own type, over several lines.

  Scenario Outline: A variable given <value> writes the property
    Given the QML:
      """qml
      pragma ValueTypeBehavior: Addressable
      import QtQuick
      Item {
        id: root; objectName: "root"
        property point spot: Qt.point(1, 2)
        property string out
        function run() {
          let first = root.spot
          const p = <value>
          p.x = 5
          out = [p.x, p.y, spot.x, spot.y].join()
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "out" of "root" is "5,2,5,2"

    Examples: in parentheses
      | value              |
      | (root.spot)        |
      | ((root.spot))      |
      | ((root).spot)      |
      | (root["spot"])     |
      | (spot)             |
      | (first)            |

    Examples: through a cast
      | value                           |
      | root.spot as point              |
      | (root.spot as point)            |
      | (root.spot) as point            |
      | ((spot) as point)               |
      | ((root.spot as point) as point) |
      | (first as point)                |

  Scenario: What throws after a value written over more than one line says its own line
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property point spot: Qt.point(1, 2)
        property string out
        function run() {
          const p = (
            root
              .spot
          )
          p.x = 5
          try { missing() } catch (e) { out = [spot.x, e.lineNumber].join() }
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "out" of "root" is "5,12"

  Scenario: So does what throws after a member written over more than one line
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property point spot: Qt.point(1, 2)
        property string out
        function run() {
          root
            .spot
            .x = 5
          root[
            "spot"
          ].y = 6
          try { missing() } catch (e) { out = [spot.x, spot.y, e.lineNumber].join() }
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "out" of "root" is "5,6,13"
