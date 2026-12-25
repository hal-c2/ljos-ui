# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-rectangle.html#border-prop
# Verified on Qt 6.12.1 (qml6: offscreen, and on OpenGL for the blended
# edge).
# https://github.com/hal-c2/ljos-ui/issues/1923
#
# Each picture is a black border in a green box that starts at 20, 20, so
# the border's pixels along the left edge are 20, 21, 22 at y 40.

@qt-parity
Feature: A Rectangle's border is a whole number of pixels wide
  `border.pixelAligned`, on by default, draws the border with its width
  rounded to a whole number of the display's pixels, and none under half a
  pixel. Off, a fraction of a pixel is drawn as one.

  Rule: It is a property of the border like the others

    Scenario: It is on until it is turned off, and says that it changed
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          objectName: "box"
          property int told: 0
          border.onPixelAlignedChanged: told += 1
        }
        """
      Then the property "border.pixelAligned" of "box" is true
      When the property "border.pixelAligned" of "box" is set to true
      Then the property "told" of "box" is 0
      When the property "border.pixelAligned" of "box" is set to false
      Then the property "border.pixelAligned" of "box" is false
      And the property "told" of "box" is 1

    Scenario: The width reads as it was given
      Given the QML:
        """qml
        import QtQuick
        Rectangle { objectName: "box"; border.width: 1.4 }
        """
      Then the property "border.width" of "box" is 1.4

  Rule: On, the width drawn is rounded

    Scenario Outline: A border <width> wide is drawn <drawn> wide
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          width: 200; height: 100
          color: "#00ff00"
          Rectangle {
            x: 20; y: 20; width: 60; height: 40
            color: "#00ff00"
            border.color: "#000000"
            border.width: <width>
          }
        }
        """
      Then the pixel at 20, 40 of the window is "<first>"
      And the pixel at 21, 40 of the window is "<second>"
      And the pixel at 22, 40 of the window is "<third>"
      And the pixel at 23, 40 of the window is "#00ff00"

      Examples:
        | width | drawn | first   | second  | third   |
        | 0.4   | 0     | #00ff00 | #00ff00 | #00ff00 |
        | 0.5   | 1     | #000000 | #00ff00 | #00ff00 |
        | 1     | 1     | #000000 | #00ff00 | #00ff00 |
        | 1.4   | 1     | #000000 | #00ff00 | #00ff00 |
        | 1.5   | 2     | #000000 | #000000 | #00ff00 |
        | 2.5   | 3     | #000000 | #000000 | #000000 |

  Rule: Off, a fraction of a pixel is drawn as one

    # Qt's software renderer, which the parity run draws with, has whole
    # pixels only. On OpenGL qml6 draws the second pixel of an antialiased
    # box #009900 at 1.4 and #001a00 at 1.9, and the only one of 0.3 as
    # #008900.
    @ljos-only
    Scenario Outline: The edge of a border <width> wide is blended
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          width: 200; height: 100
          color: "#00ff00"
          Rectangle {
            x: 20; y: 20; width: 60; height: 40
            color: "#00ff00"
            antialiasing: true
            border.color: "#000000"
            border.width: <width>
            border.pixelAligned: false
          }
        }
        """
      Then the pixel at <x>, 40 of the window is within 8 of "<edge>"
      And the pixel at 22, 40 of the window is "#00ff00"

      Examples:
        | width | x  | edge    |
        | 1.4   | 21 | #009900 |
        | 1.5   | 21 | #008000 |
        | 1.9   | 21 | #001a00 |

    @ljos-only
    Scenario: It is drawn again when it changes, bound or written
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          objectName: "root"
          width: 200; height: 100
          color: "#00ff00"
          property bool free: false
          Rectangle {
            x: 20; y: 20; width: 60; height: 40
            color: "#00ff00"
            antialiasing: true
            border.color: "#000000"
            border.width: 1.5
            border.pixelAligned: !free
          }
          Rectangle {
            objectName: "written"
            x: 100; y: 20; width: 60; height: 40
            color: "#00ff00"
            antialiasing: true
            border.color: "#000000"
            border.width: 1.5
          }
        }
        """
      Then the pixel at 21, 40 of the window is "#000000"
      And the pixel at 101, 40 of the window is "#000000"
      When the property "free" of "root" is set to true
      And the property "border.pixelAligned" of "written" is set to false
      Then the pixel at 21, 40 of the window is within 8 of "#008000"
      And the pixel at 101, 40 of the window is within 8 of "#008000"
      When the property "free" of "root" is set to false
      Then the pixel at 21, 40 of the window is "#000000"

  Rule: A border comes with what is given of it

    Scenario Outline: A box given <given> <has> a border
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          width: 200; height: 100
          color: "#00ff00"
          Rectangle {
            x: 20; y: 20; width: 60; height: 40
            color: "#00ff00"
            <line>
          }
        }
        """
      Then the pixel at 20, 40 of the window is "<first>"
      And the pixel at 21, 40 of the window is "#00ff00"

      Examples:
        | given                 | has    | line                       | first   |
        | nothing               | has no |                            | #00ff00 |
        | the default width     | has    | border.width: 1            | #000000 |
        | the default colour    | has    | border.color: "black"      | #000000 |
        | pixelAligned as it is | has no | border.pixelAligned: true  | #00ff00 |
        | pixelAligned off      | has    | border.pixelAligned: false | #000000 |

    Scenario Outline: A border given to a shown box, <what>, is drawn
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          objectName: "root"
          width: 200; height: 100
          color: "#00ff00"
          property string read: box.border.width + " " + box.border.color
          Rectangle {
            id: box
            x: 20; y: 20; width: 60; height: 40
            color: "#00ff00"
          }
          function put() { <script> }
        }
        """
      Then the pixel at 20, 40 of the window is "#00ff00"
      When the method "put" of "root" is called
      Then the pixel at 20, 40 of the window is "#000000"
      And the pixel at 21, 40 of the window is "<second>"

      Examples:
        | what                            | script                                                        | second  |
        | its default width               | box.border.width = 1                                          | #00ff00 |
        | a width                         | box.border.width = 2                                          | #000000 |
        | its default colour              | box.border.color = "black"                                    | #00ff00 |
        | pixelAligned off                | box.border.pixelAligned = false                               | #00ff00 |
        | pixelAligned off and on again   | box.border.pixelAligned = false; box.border.pixelAligned = true | #00ff00 |
