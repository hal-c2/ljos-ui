# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-rectangle.html#border-prop
#   https://doc.qt.io/qt-6/qml-qtquick-shapes-shapepath.html#dashPattern-prop
# Qt's Rectangle has no dashed border: `border.dash` and
# `border.dashOffset` are Ljós's own, so what they paint is pinned on Ljós.
# The pattern counts in border widths, as a ShapePath's `dashPattern` does.
#
# The box below is 120 by 40 with a 4 pixel border, so the line through
# the middle of the border starts 2 pixels in, at 22, 22, and runs right
# along the top first: 116 + 36 + 116 + 36 = 304 pixels around, which a
# [2, 2] pattern (8 on, 8 off) goes into 19 times, so its dashes are not
# stretched. Along the top a pixel at x is (x + 0.5 - 22) into the pattern.

@ljos-only
Feature: A dashed Rectangle border
  A Rectangle's border is drawn in dashes when `border.dash` lists their
  lengths: on, off, on, off, each in border widths. An empty list, the
  default, draws it solid. `border.dashOffset` says how far into the
  pattern, in border widths, the line starts. The dashes follow the
  rounded corners and are stretched a little so that a whole number of
  them goes around.

  Scenario Outline: Defaults
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        objectName: "box"
        property int dashes: border.dash.length
      }
      """
    Then the property "<property>" of "box" is <value>

    Examples:
      | property         | value |
      | dashes           | 0     |
      | border.dashOffset | 0    |

  Scenario: The pattern reads back as it was written
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        objectName: "box"
        border.dash: [3, 1.5]
        property real dash: border.dash[0]
        property real gap: border.dash[1]
      }
      """
    Then the property "dash" of "box" is 3
    And the property "gap" of "box" is 1.5

  Scenario: A border with no pattern is solid
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 200; height: 100
        color: "#000000"
        Rectangle {
          x: 20; y: 20; width: 120; height: 40
          color: "transparent"
          border.width: 4; border.color: "#ff0000"
        }
      }
      """
    Then the pixel at 25, 21 of the window is "#ff0000"
    And the pixel at 33, 21 of the window is "#ff0000"

  Scenario: The border is drawn in dashes and gaps
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 200; height: 100
        color: "#000000"
        Rectangle {
          x: 20; y: 20; width: 120; height: 40
          color: "transparent"
          border.width: 4; border.color: "#ff0000"
          border.dash: [2, 2]
        }
      }
      """
    Then the pixel at 25, 21 of the window is "#ff0000"
    And the pixel at 33, 21 of the window is "#000000"
    And the pixel at 41, 21 of the window is "#ff0000"
    And the pixel at 139, 30 of the window is "#000000"
    And the pixel at 139, 36 of the window is "#ff0000"
    And the pixel at 80, 40 of the window is "#000000"

  Scenario: The fill shows between the dashes
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 200; height: 100
        color: "#000000"
        Rectangle {
          x: 20; y: 20; width: 120; height: 40
          color: "#0000ff"
          border.width: 4; border.color: "#ff0000"
          border.dash: [2, 2]
        }
      }
      """
    Then the pixel at 25, 21 of the window is "#ff0000"
    And the pixel at 33, 21 of the window is "#0000ff"

  Scenario: The offset moves the dashes along the border
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 200; height: 100
        color: "#000000"
        Rectangle {
          x: 20; y: 20; width: 120; height: 40
          color: "transparent"
          border.width: 4; border.color: "#ff0000"
          border.dash: [2, 2]
          border.dashOffset: 1
        }
      }
      """
    Then the pixel at 25, 21 of the window is "#ff0000"
    And the pixel at 35, 21 of the window is "#ff0000"
    And the pixel at 43, 21 of the window is "#000000"

  Scenario: Changing the pattern repaints the border
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 200; height: 100
        color: "#000000"
        Rectangle {
          objectName: "box"
          x: 20; y: 20; width: 120; height: 40
          color: "transparent"
          border.width: 4; border.color: "#ff0000"
        }
      }
      """
    When the property "border.dash" of "box" is set to [2, 2]
    Then the pixel at 33, 21 of the window is "#000000"
    When the property "border.dash" of "box" is set to []
    Then the pixel at 33, 21 of the window is "#ff0000"

  # A border of no width paints nothing, and the pattern and the offset it
  # is given meanwhile are for the width it gets later.
  Scenario: A border given its width after its pattern follows the offset
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 200; height: 100
        color: "#000000"
        Rectangle {
          objectName: "box"
          x: 20; y: 20; width: 120; height: 40
          color: "transparent"
          border.width: 0; border.color: "#ff0000"
          border.dash: [2, 2]
        }
      }
      """
    Then the pixel at 25, 21 of the window is "#000000"
    When the property "border.width" of "box" is set to 4
    Then the pixel at 25, 21 of the window is "#ff0000"
    And the pixel at 33, 21 of the window is "#000000"
    When the property "border.dashOffset" of "box" is set to 2
    Then the pixel at 25, 21 of the window is "#000000"
    And the pixel at 33, 21 of the window is "#ff0000"

  Scenario: The dashes go around rounded corners
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 200; height: 100
        color: "#000000"
        Rectangle {
          x: 20; y: 20; width: 120; height: 40
          color: "transparent"
          radius: 12
          border.width: 4; border.color: "#ff0000"
          border.dash: [1, 1]
        }
      }
      """
    Then the pixel at 21, 21 of the window is "#000000"
    And the pixel at 80, 40 of the window is "#000000"
    And the pixel at 33, 21 of the window is not "#000000"

  Scenario: A border too wide to leave a line to dash is drawn solid
    # A 40 pixel border on a box 40 high leaves no line through its middle,
    # so there is nothing to dash: it fills the box, as a solid one does.
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 200; height: 100
        color: "#000000"
        Rectangle {
          x: 20; y: 20; width: 120; height: 40
          color: "transparent"
          border.width: 40; border.color: "#ff0000"
          border.dash: [2, 2]
        }
      }
      """
    Then the pixel at 25, 21 of the window is "#ff0000"
    And the pixel at 33, 21 of the window is "#ff0000"
    And the pixel at 80, 40 of the window is "#ff0000"
    And the pixel at 139, 59 of the window is "#ff0000"

  Scenario: A dashed corner rounded less than half the border keeps its round
    # A radius of 6 on a border 16 wide leaves the line through the border's
    # middle a square corner, which a dash goes through: the dash fills it,
    # and the corner's outside is as round as a solid border's.
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 200; height: 100
        color: "#000000"
        Rectangle {
          x: 20; y: 20; width: 120; height: 60
          color: "transparent"
          radius: 6
          border.width: 16; border.color: "#ff0000"
          border.dash: [8, 1]
        }
      }
      """
    # The first dash starts at the top left corner and runs on past the top
    # right one.
    Then the pixel at 139, 20 of the window is "#000000"
    And the pixel at 136, 23 of the window is "#ff0000"
    And the pixel at 132, 21 of the window is "#ff0000"
    And the pixel at 138, 30 of the window is "#ff0000"
