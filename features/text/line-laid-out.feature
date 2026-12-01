# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-text.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-text.html#lineLaidOut-signal
# Verified on Qt 6.12.0 (qml6, offscreen).
#
# Measured on qml6, Liberation Sans 14 px, a Text 100 wide that wraps
# "one two three four five six seven" into three lines:
#
#   handler                    lineCount  implicitHeight  contentHeight  baselineOffset
#   none                       3          48              48             12.67
#   reads only                 3          48              47.625         12.67
#   line 2's height = 40       3          72              71.625         12.67
#   line 0's height = 40       3          72              47.625         36.67
#   line 2's y = 100           3          48              115.625        12.67
#   line 0's y = 50            3          48              49.625         62.67
#
# Each line arrives as `number`, `x`, `y`, `width`, `height`,
# `implicitWidth` and `isLast`: x 0, y the height of the lines above, width
# the item's (8388607 for a text that does not wrap), height the line's
# (16). A line's height is room the lines below make way for; its y moves
# it alone. A line moved by a larger height sits at the bottom of its
# room. The content height is from the highest line's top to the lowest
# line's bottom, by each line's own height (15.625 there, which Ljós
# rounds up to a whole pixel as it does for every line); so differences are
# asked for below, not that half pixel. The content width is the widest
# line of a wrapped text with its x (a text that does not wrap keeps its
# width: `x = 20` on "one two three four five" leaves 138.34). A width
# given to a line of a wrapped text is the width it is broken at: "one
# two" at 50, and the rest at 100 again. A text with `maximumLineCount: 2`
# reports two lines (neither as last: more text follows them).
#
# `forceLayout()` lays the text out at once: a script that changes the
# text and its width and calls it reads the new lineCount.

@qt-parity @api-QtQuick.Text.lineLaidOut @api-QtQuick.Text.forceLayout
Feature: A handler lays out each line of a text
  A Text tells a handler of each line it lays out. The handler may move
  the line, give it more room, or a width it is broken at, which flows a
  text around something beside it. A script may ask a text to be laid out
  at once.

  Background:
    Given the file "Lines.qml":
      """qml
      import QtQuick
      Text {
        width: 100; wrapMode: Text.Wrap
        text: "one two three four five six seven"
        font.family: "Liberation Sans"; font.pixelSize: 14
        property var lines: ({})
        property real last: 0
        property string seen
        function look() { seen = JSON.stringify(lines) }
      }
      """

  Rule: Each line a text lays out is told to a handler, which may move it

    Scenario: Each line is told where it is and how large
      Given the QML:
        """qml
        import QtQuick
        Lines {
          objectName: "told"
          onLineLaidOut: line => {
            lines[line.number] = [line.x, line.y, line.width, line.height, line.isLast]
          }
        }
        """
      When 50 milliseconds pass
      And the method "look" of "told" is called
      Then the property "seen" of "told" is "{\"0\":[0,0,100,16,false],\"1\":[0,16,100,16,false],\"2\":[0,32,100,16,true]}"
      And the property "lineCount" of "told" is 3
      And the property "implicitHeight" of "told" is 48

    Scenario: A line of a text that does not wrap may be as wide as it likes
      Given the QML:
        """qml
        import QtQuick
        Text {
          objectName: "single"; text: "one two three four five"
          font.family: "Liberation Sans"; font.pixelSize: 14
          property string seen
          onLineLaidOut: line => { line.x = 20; seen = JSON.stringify([line.width]) }
        }
        """
      When 50 milliseconds pass
      Then the property "seen" of "single" is "[8388607]"

    Scenario: A taller line makes the lines below make way
      Given the QML:
        """qml
        import QtQuick
        Item {
          Lines {
            objectName: "tall"
            onLineLaidOut: line => { if (line.number === 2) line.height = 40 }
          }
          Lines {
            objectName: "tallFirst"
            onLineLaidOut: line => { if (line.number === 0) line.height = 40 }
          }
        }
        """
      When 50 milliseconds pass
      Then the property "implicitHeight" of "tall" is 72
      And the property "height" of "tall" is 72
      And the property "implicitHeight" of "tallFirst" is 72

    Scenario: A taller line sits at the bottom of its room
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property real lower
          Lines { id: plain }
          Lines {
            id: tallFirst
            onLineLaidOut: line => { if (line.number === 0) line.height = 40 }
          }
          function check() { lower = tallFirst.baselineOffset - plain.baselineOffset }
        }
        """
      When 50 milliseconds pass
      And the method "check" of "root" is called
      Then the property "lower" of "root" is 24

    Scenario: A line moved down moves alone
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property real taller
          Lines { id: told; onLineLaidOut: line => { lines[line.number] = line.y } }
          Lines {
            id: low; objectName: "low"
            onLineLaidOut: line => { if (line.number === 2) line.y = 100 }
          }
          function check() { taller = low.contentHeight - told.contentHeight }
        }
        """
      When 50 milliseconds pass
      And the method "check" of "root" is called
      Then the property "taller" of "root" is 68
      And the property "implicitHeight" of "low" is 48

    Scenario: A line moved aside widens the content
      Given the QML:
        """qml
        import QtQuick
        Lines {
          objectName: "aside"
          property bool wider
          onLineLaidOut: line => {
            if (line.number === 2) { line.x = 150; last = line.implicitWidth }
          }
          function check() { wider = Math.abs(contentWidth - (150 + last)) < 0.01 }
        }
        """
      When 50 milliseconds pass
      And the method "check" of "aside" is called
      Then the property "wider" of "aside" is true

    Scenario: A line given a width is broken at it
      Given the QML:
        """qml
        import QtQuick
        Lines {
          objectName: "narrow"
          onLineLaidOut: line => {
            if (line.number === 0) line.width = 50
            lines[line.number] = [line.width]
          }
        }
        """
      When 50 milliseconds pass
      And the method "look" of "narrow" is called
      Then the property "seen" of "narrow" is "{\"0\":[50],\"1\":[100],\"2\":[100]}"
      And the property "lineCount" of "narrow" is 3

    Scenario: Only the lines a text keeps are told
      Given the QML:
        """qml
        import QtQuick
        Lines {
          objectName: "two"; maximumLineCount: 2
          onLineLaidOut: line => { lines[line.number] = [line.number] }
        }
        """
      When 50 milliseconds pass
      And the method "look" of "two" is called
      Then the property "seen" of "two" is "{\"0\":[0],\"1\":[1]}"
      And the property "lineCount" of "two" is 2

    Scenario: A script lays a text out at once
      Given the QML:
        """qml
        import QtQuick
        Text {
          objectName: "later"; text: "aaa"
          font.family: "Liberation Sans"; font.pixelSize: 14
          property int count: 0
          function relay() {
            text = "one two three four five six seven"; width = 100; wrapMode = Text.Wrap
            forceLayout()
            count = lineCount
          }
        }
        """
      When 50 milliseconds pass
      And the method "relay" of "later" is called
      Then the property "count" of "later" is 3

  Rule: A handler is told of lines however it was connected, and moves what is drawn

    Scenario: A handler connected by a script is told too
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int laid: 0
          Text {
            id: t; width: 100; wrapMode: Text.Wrap
            text: "one two three four five six seven"
            font.family: "Liberation Sans"; font.pixelSize: 14
            Component.onCompleted: {
              t.lineLaidOut.connect(line => { root.laid = Math.max(root.laid, line.number + 1) })
              t.text = "one two three four five six seven eight nine"
            }
          }
        }
        """
      When 50 milliseconds pass
      Then the property "laid" of "root" is 4

    Scenario: A moved line is drawn where it was moved to
      Given the font file "LjosSymbolsTest-Regular.ttf"
      And the QML:
        """qml
        import QtQuick
        Rectangle {
          width: 200; height: 200; color: "white"
          FontLoader { source: "LjosSymbolsTest-Regular.ttf" }
          Text {
            text: ""; color: "black"
            font.family: "Ljos Symbols Test"; font.pixelSize: 50
            onLineLaidOut: line => { line.x = 100; line.y = 100 }
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 15, 25 of the window is "#ffffff"
      And the pixel at 115, 125 of the window is "#000000"

  Rule: A handler that says no size, or asks for the text again, is told what Qt tells it

    Scenario: An empty text has one line, which is told
      Given the QML:
        """qml
        import QtQuick
        Text {
          objectName: "empty"; text: ""
          font.family: "Liberation Sans"; font.pixelSize: 14
          property string seen
          onLineLaidOut: line => {
            seen = JSON.stringify([line.number, line.x, line.y, line.width, line.height, line.isLast])
          }
        }
        """
      When 50 milliseconds pass
      Then the property "seen" of "empty" is "[0,0,0,8388607,16,true]"
      And the property "lineCount" of "empty" is 1
      And the property "implicitHeight" of "empty" is 16

    Scenario Outline: A line given no width holds as little as it can
      Given the QML:
        """qml
        import QtQuick
        Lines {
          objectName: "none"; wrapMode: <mode>
          onLineLaidOut: line => { if (line.number === 0) line.width = <width> }
        }
        """
      When 50 milliseconds pass
      Then the property "lineCount" of "none" is <lines>

      Examples:
        | mode          | width | lines |
        | Text.Wrap     | 0     | 4     |
        | Text.Wrap     | -5    | 4     |
        | Text.WordWrap | 0     | 3     |

    Scenario: A line given a height of 0 keeps its own height, and less than 0 gives room back
      Given the QML:
        """qml
        import QtQuick
        Item {
          Lines {
            objectName: "own"; lineHeight: 2
            onLineLaidOut: line => { if (line.number === 0) line.height = 0 }
          }
          Lines {
            objectName: "less"
            onLineLaidOut: line => { if (line.number === 1) line.height = -10 }
          }
        }
        """
      When 50 milliseconds pass
      Then the property "implicitHeight" of "own" is 80
      And the property "implicitHeight" of "less" is 22

    # Qt draws a text's own lines at the top of the room lineHeight makes,
    # and a line a handler was told of where it was told it is: at the
    # bottom (y 16 of a room 32 high, measured on qml6).
    Scenario: A line told of in a room lineHeight makes is drawn where it was told it is
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property real moved
          Lines { id: plain; lineHeight: 2 }
          Lines { id: told; lineHeight: 2; onLineLaidOut: line => { last = line.y } }
          function check() { moved = told.baselineOffset - plain.baselineOffset }
        }
        """
      When 50 milliseconds pass
      And the method "check" of "root" is called
      Then the property "moved" of "root" is 16

    # Qt crashes: a handler that calls forceLayout() on its own text recurses
    # until the stack runs out (qml6 6.12). Ljós lays the text out once.
    @qt-diverges
    Scenario: A handler that lays its own text out again is not told again from inside itself
      Given the QML:
        """qml
        import QtQuick
        Lines {
          objectName: "again"
          property int told: 0
          onLineLaidOut: line => { told++; forceLayout() }
        }
        """
      When 50 milliseconds pass
      Then the property "lineCount" of "again" is 3
      And the property "told" of "again" is at most 6

    # Qt keeps a size that is not a number and spoils the text's sizes (an
    # implicitHeight of NaN on qml6 6.12). Ljós keeps the line as it was.
    @qt-diverges
    Scenario: A line given a size that is not a number keeps its own
      Given the QML:
        """qml
        import QtQuick
        Lines {
          objectName: "nan"
          onLineLaidOut: line => { if (line.number === 1) { line.height = NaN; line.x = Infinity } }
        }
        """
      When 50 milliseconds pass
      Then the property "implicitHeight" of "nan" is 48
