# Sources:
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
#   https://doc.qt.io/qt-6/qtqml-javascript-expressions.html
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A variable given a property of a value type reads the property again
  `const f = label.font` names the place, not a copy of what was there: the variable shows what
  the property has when it is read. A `property var`, an element of a list and a value inside
  another value give a copy.

  # https://github.com/hal-c2/ljos-ui/issues/2054
  Scenario Outline: A variable of <what> shows what the property has now
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"
        property point spot: Qt.point(1, 2)
        property color tint: "#102030"
        property alias place: root.spot
        property alias letters: label.font
        property string is
        Text { id: label; font.pixelSize: 10 }
        Button { id: button; icon.width: 11; icon.color: "#102030" }
        Rectangle { id: card; border.color: "#102030" }
        function change() {
          const held = <place>
          <write>
          is = "" + <read>
        }
      }
      """
    When the method "change" of "root" is called
    Then the property "is" of "root" is "<is>"

    Examples:
      | what                    | place             | write                         | read                               | is            |
      | a font                  | label.font        | label.font.pixelSize = 30     | held.pixelSize                     | 30            |
      | a font behind an alias  | letters           | label.font.pixelSize = 30     | held.pixelSize                     | 30            |
      | a point                 | spot              | spot = Qt.point(8, 9)         | held.x                             | 8             |
      | a point                 | spot              | spot = Qt.point(8, 9)         | held                               | QPointF(8, 9) |
      | a point                 | spot              | spot = Qt.point(8, 9)         | (held === spot)                    | true          |
      | a point                 | spot              | spot = Qt.point(8, 9)         | JSON.parse(JSON.stringify(held)).y | 9             |
      | a point behind an alias | place             | spot = Qt.point(8, 9)         | held.x                             | 8             |
      | a point by its name     | root["spot"]      | spot = Qt.point(8, 9)         | held.x                             | 8             |
      | a colour                | tint              | tint = "#405060"              | held                               | #405060       |
      | a group's colour        | card.border.color | card.border.color = "#405060" | held                               | #405060       |
      | a group                 | button.icon       | button.icon.width = 30        | held.width                         | 30            |
      | a group                 | button.icon       | button.icon.color = "#405060" | held.color                         | #405060       |

  Scenario Outline: A variable of <what> keeps the value it was given
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"
        property var any: Qt.point(1, 2)
        property var several: [Qt.point(1, 2)]
        property string is
        Button { id: button; icon.color: "#102030" }
        function change() {
          const held = <place>
          <write>
          is = "" + held
        }
      }
      """
    When the method "change" of "root" is called
    Then the property "is" of "root" is "<is>"

    Examples:
      | what                   | place             | write                         | is            |
      | a var property         | any               | any = Qt.point(8, 9)          | QPointF(1, 2) |
      | an element of an array | several[0]        | several[0] = Qt.point(8, 9)   | QPointF(1, 2) |
      | a value in a value     | button.icon.color | button.icon.color = "#405060" | #102030       |

  # The variable and a `var` have one value between them until the `var` is
  # given another.
  Scenario Outline: A member written through a variable of <what> <writes>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property point spot: Qt.point(1, 2)
        property var any: Qt.point(1, 2)
        property var bag: ({ p: Qt.point(1, 2) })
        property string is
        function change() {
          const held = <place>
          <place> = Qt.point(8, 9)
          held.x = 5
          is = held + " " + <place>
        }
      }
      """
    When the method "change" of "root" is called
    Then the property "is" of "root" is "<is>"

    Examples:
      | what                  | place | writes                                    | is                          |
      | a point               | spot  | writes the property                       | QPointF(5, 9) QPointF(5, 9) |
      | a var property        | any   | leaves what the property was given since  | QPointF(5, 2) QPointF(8, 9) |
      | a member of an object | bag.p | leaves what the member was given since    | QPointF(5, 2) QPointF(8, 9) |

  Scenario: A constant given another one, a loop and a function that runs later
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property point spot: Qt.point(1, 2)
        property var later
        property string is
        function change() {
          const first = spot
          const second = first
          later = () => first.x
          let seen = [first.x]
          for (let i = 0; i < 2; i++) { seen.push(second.x); spot.x = second.x + 1 }
          spot = Qt.point(8, 9)
          is = seen.join() + " " + second.x + " " + later()
        }
        function look() { spot = Qt.point(20, 9); is = "" + later() }
      }
      """
    When the method "change" of "root" is called
    Then the property "is" of "root" is "1,1,2 8 8"
    When the method "look" of "root" is called
    Then the property "is" of "root" is "20"

  Scenario: A var property and a variable of a list's element keep what they were given
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property var kept
        property list<point> spots: [Qt.point(1, 2)]
        property string is
        Text { id: label; font.pixelSize: 10 }
        function change() {
          kept = label.font
          const spot = spots[0]
          label.font.pixelSize = 30
          spots[0] = Qt.point(8, 9)
          is = kept.pixelSize + " " + spot
        }
      }
      """
    When the method "change" of "root" is called
    Then the property "is" of "root" is "10 QPointF(1, 2)"

  Scenario: A member written through a variable of a list's element
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property list<point> spots: [Qt.point(1, 2)]
        property list<var> mixed: [Qt.point(1, 2)]
        property var copy
        property var array: [Qt.point(1, 2)]
        property string is
        function change(list) {
          const held = list[0]
          held.x = 5
          is += held.x + ":" + list[0].x + " "
        }
        function all() {
          copy = spots
          change(spots); change(mixed); change(copy); change(array)
          spots[0].x = 7
          is += spots[0].x
        }
      }
      """
    When the method "all" of "root" is called
    Then the property "is" of "root" is "5:1 5:1 5:1 5:5 7"

  Scenario: A variable of an object and one of nothing are as they were
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property Item card: one
        property Item none
        property string is
        Item { id: one; width: 10 }
        Item { id: two; width: 20 }
        function change() {
          const held = card
          card = two
          is = "" + held.width
          try { const spot = none.spot; card = one; is += spot.x } catch (e) { is += " " + e.message }
        }
      }
      """
    When the method "change" of "root" is called
    Then the property "is" of "root" is "10 Cannot read property 'spot' of null"
