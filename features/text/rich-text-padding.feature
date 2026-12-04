# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-text.html#padding-prop
#   https://doc.qt.io/qt-6/qml-qtquick-text.html#textFormat-prop
#   https://doc.qt.io/qt-6/qml-qtquick-text.html#linkAt-method
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: The padding of rich text and Markdown
  A Text's padding holds for every format: rich text and Markdown are laid
  out in the room inside the padding and drawn from its top left corner,
  as plain text is, and what lies under a point is found there too. The
  text is Liberation Sans, where at 36 pixels a no-break space is ten
  pixels wide and a line 41 high.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        id: root; objectName: "root"; width: 300; height: 300; color: "white"
        property string found: "nothing yet"
        function probe(x, y) { found = md.linkAt(x, y) }
        Text {
          padding: 20
          textFormat: Text.RichText; font.family: "Liberation Sans"; font.pixelSize: 36
          text: "<span style='background-color:#00ff00'>&nbsp;&nbsp;</span>"
        }
        Text {
          y: 100; width: 200; padding: 20; horizontalAlignment: Text.AlignRight
          textFormat: Text.RichText; font.family: "Liberation Sans"; font.pixelSize: 36
          text: "<span style='background-color:#0000ff'>&nbsp;&nbsp;</span>"
        }
        Text {
          id: md; y: 200; padding: 20
          textFormat: Text.MarkdownText; font.family: "Liberation Sans"; font.pixelSize: 36
          text: "[abc](four)"
        }
      }
      """
    When 100 milliseconds pass

  Scenario Outline: The pixel at <x>, <y> is <colour>, <where>
    Then the pixel at <x>, <y> of the window is "<colour>"

    Examples:
      | x   | y   | colour  | where                                       |
      | 10  | 10  | #ffffff | in the padding above and left of the words  |
      | 30  | 40  | #00ff00 | behind the words, inside the padding        |
      | 45  | 40  | #ffffff | past the words                              |
      | 170 | 140 | #0000ff | behind right-aligned words                  |
      | 190 | 140 | #ffffff | in the padding right of right-aligned words |
      | 170 | 110 | #ffffff | in the padding above right-aligned words    |

  Scenario: A link in Markdown is found inside the padding
    When the method "probe" of "root" is called with 25, 30
    Then the property "found" of "root" is "four"

  Scenario: Nothing is found in the padding of Markdown
    When the method "probe" of "root" is called with 5, 5
    Then the property "found" of "root" is ""
