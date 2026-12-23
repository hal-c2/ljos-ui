# Sources:
#   docs/DIALECT.md (Ljós's own API, the compat pass, the checker's rules)
#   https://doc.qt.io/qt-6/qml-qtquick-layouts-rowlayout.html
#   https://doc.qt.io/qt-6/qml-qtquick-layouts-layout.html
#   https://doc.qt.io/qt-6/qml-qtquick-row.html
# Verified on Qt 6.11.2 (qml6, offscreen).
# `Ljos.Layout`'s `Row`, `Column` and `Box` are Ljós's own: one arrangement in the place of Qt's
# positioners and layouts. Where its rule and RowLayout's agree the RowLayout as written is the
# oracle, and the Ljós file is held to its numbers. The turning box is calqlatr's shape (a display
# that fills over a pad that keeps its size, corpus/qtdoc/examples/demos/calqlatr/Main.qml), written
# here as a case of its own.

Feature: Ljós's one arrangement: Row, Column and Box
  A Row of Ljós's API lays its children out side by side, a Column one
  under another, and a Box either way, as its `direction` says. A child
  asks for its size with the `Layout` it is given: its preferred size if
  it has one, else the width or height its file gives it, else its
  implicit size; and it fills, and is held to a minimum and a maximum, as
  in Qt's layouts. A box of children that only have sizes places them as
  a positioner would, and costs what a positioner costs.

  Rule: A Row agrees with RowLayout where their rules agree

    @qt-parity
    Scenario Outline: A RowLayout of fixed children and one that fills
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        RowLayout {
          objectName: "row"
          width: 400
          Rectangle { objectName: "a"; implicitWidth: 40; implicitHeight: 30 }
          Rectangle { objectName: "b"; Layout.fillWidth: true; implicitHeight: 30 }
          Rectangle { objectName: "c"; implicitWidth: 60; implicitHeight: 30 }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "<item>" is <x>
      And the property "width" of "<item>" is <width>
      And the property "height" of "row" is 30

      Examples:
        | item | x   | width |
        | a    | 0   | 40    |
        | b    | 45  | 290   |
        | c    | 340 | 60    |

    @ljos-only
    Scenario Outline: The same children in a Ljós Row
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          objectName: "row"
          width: 400
          spacing: 5
          Rectangle { objectName: "a"; implicitWidth: 40; implicitHeight: 30 }
          Rectangle { objectName: "b"; Layout.fillWidth: true; implicitHeight: 30 }
          Rectangle { objectName: "c"; implicitWidth: 60; implicitHeight: 30 }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "<item>" is <x>
      And the property "width" of "<item>" is <width>
      And the property "height" of "row" is 30

      Examples:
        | item | x   | width |
        | a    | 0   | 40    |
        | b    | 45  | 290   |
        | c    | 340 | 60    |

    # Measured with qml6: the cells of a RowLayout 40 high whose highest child is 46 are 46 high,
    # and a child that fills one is too, past the layout's edge. A ColumnLayout's are as wide.
    @qt-parity
    Scenario Outline: A child fills a cell as large as a layout smaller than its children has it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        <layout> {
          width: <across>; height: <along>
          Rectangle { implicitWidth: <width>; implicitHeight: <height> }
          Rectangle { objectName: "filler"; Layout.fillWidth: true; Layout.fillHeight: true }
        }
        """
      When 100 milliseconds pass
      Then the property "width" of "filler" is <filled>
      And the property "height" of "filler" is <filled high>

      Examples:
        | layout       | across | along | width | height | filled | filled high |
        | RowLayout    | 70     | 40    | 20    | 46     | 45     | 46          |
        | ColumnLayout | 40     | 70    | 46    | 20     | 46     | 45          |

    # What a nested layout needs for its children and their gap counts as a child's size does.
    @qt-parity
    Scenario Outline: A child fills a <layout> as large as the <inner> beside it needs
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        <layout> {
          width: <across>; height: <along>
          <inner> {
            <columns>
            Rectangle { implicitWidth: 20; implicitHeight: 20 }
            Rectangle { implicitWidth: 20; implicitHeight: 20 }
          }
          Rectangle { objectName: "filler"; Layout.fillWidth: true; Layout.fillHeight: true }
        }
        """
      When 100 milliseconds pass
      Then the property "width" of "filler" is <filled>
      And the property "height" of "filler" is <filled high>

      Examples:
        | layout       | across | along | inner        | columns    | filled | filled high |
        | RowLayout    | 100    | 40    | ColumnLayout |            | 75     | 45          |
        | RowLayout    | 100    | 40    | GridLayout   | columns: 1 | 75     | 45          |
        | ColumnLayout | 40     | 100   | RowLayout    |            | 45     | 75          |

    # One that fills counts with its least size, which is none, whether it stops at a maximum or not.
    @qt-parity
    Scenario Outline: A child fills a <layout> as large as a nested <inner> with a bounded filler needs
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        <layout> {
          width: <across>; height: <along>
          <inner> {
            <columns>
            Rectangle { implicitWidth: <width>; implicitHeight: <height> }
            Rectangle { implicitWidth: 20; implicitHeight: 20; <fill>: true; <maximum>: 30 }
            Rectangle { implicitWidth: 20; implicitHeight: 20; <fill>: true }
          }
          Rectangle { objectName: "filler"; Layout.fillWidth: true; Layout.fillHeight: true }
        }
        """
      When 100 milliseconds pass
      Then the property "width" of "filler" is <filled>
      And the property "height" of "filler" is <filled high>

      Examples:
        | layout       | across | along | inner        | columns    | width | height | fill              | maximum              | filled | filled high |
        | RowLayout    | 100    | 40    | ColumnLayout |            | 20    | 42     | Layout.fillHeight | Layout.maximumHeight | 75     | 52          |
        | RowLayout    | 100    | 40    | GridLayout   | columns: 1 | 20    | 42     | Layout.fillHeight | Layout.maximumHeight | 75     | 52          |
        | ColumnLayout | 40     | 100   | RowLayout    |            | 42    | 20     | Layout.fillWidth  | Layout.maximumWidth  | 52     | 75          |

    @ljos-only
    Scenario Outline: The same children in a Ljós <box> smaller than they are
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        <box> {
          width: <across>; height: <along>
          spacing: 5
          Rectangle { implicitWidth: <width>; implicitHeight: <height> }
          Rectangle { objectName: "filler"; Layout.fillWidth: true; Layout.fillHeight: true }
        }
        """
      When 100 milliseconds pass
      Then the property "width" of "filler" is <filled>
      And the property "height" of "filler" is <filled high>

      Examples:
        | box    | across | along | width | height | filled | filled high |
        | Row    | 70     | 40    | 20    | 46     | 45     | 46          |
        | Column | 40     | 70    | 46    | 20     | 46     | 45          |

    # Qt's RowLayout shares room out in whole pixels: three children that fill 100 are 33, 34
    # and 33 wide (qml6). Ljós's Row does too, so a filled bar's edges fall on pixels.
    @qt-parity
    Scenario Outline: Room shared out is shared in whole pixels
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        RowLayout {
          width: 100
          spacing: 0
          Rectangle { objectName: "a"; Layout.fillWidth: true; implicitHeight: 10 }
          Rectangle { objectName: "b"; Layout.fillWidth: true; implicitHeight: 10 }
          Rectangle { objectName: "c"; Layout.fillWidth: true; implicitHeight: 10 }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "<item>" is <x>
      And the property "width" of "<item>" is <width>

      Examples:
        | item | x  | width |
        | a    | 0  | 33    |
        | b    | 33 | 34    |
        | c    | 67 | 33    |

    @ljos-only
    Scenario Outline: The same room shared out by a Ljós Row
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          width: 100
          Rectangle { objectName: "a"; Layout.fillWidth: true; implicitHeight: 10 }
          Rectangle { objectName: "b"; Layout.fillWidth: true; implicitHeight: 10 }
          Rectangle { objectName: "c"; Layout.fillWidth: true; implicitHeight: 10 }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "<item>" is <x>
      And the property "width" of "<item>" is <width>

      Examples:
        | item | x  | width |
        | a    | 0  | 33    |
        | b    | 33 | 34    |
        | c    | 67 | 33    |

  Rule: What a child's file says is what it asks for

    # Qt's RowLayout gives a child with an implicit width that width, whatever width its file
    # gives it (an Item of implicit width 80 and width 50 is 80 wide in it, qml6); its Row keeps
    # the 50. Ljós has one rule: the width the file gives is the request.
    @ljos-only @qt-diverges
    Scenario: An explicit width is the request
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          objectName: "row"
          width: 400
          Item { objectName: "a"; implicitWidth: 80; width: 50; height: 20 }
          Item { objectName: "b"; implicitWidth: 30; implicitHeight: 20 }
          Rectangle { objectName: "c"; Layout.fillWidth: true; implicitHeight: 20 }
        }
        """
      When 100 milliseconds pass
      Then the property "width" of "a" is 50
      And the property "x" of "b" is 50
      And the property "width" of "b" is 30
      And the property "x" of "c" is 80
      And the property "width" of "c" is 320

    @ljos-only
    Scenario: A box of children that only have sizes packs them at the start, as a Row positioner does
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          objectName: "row"
          width: 400
          height: 50
          spacing: 4
          padding: 3
          Item { objectName: "a"; width: 20.5; height: 10 }
          Item { objectName: "skipped"; width: 0; height: 10 }
          Item { objectName: "b"; width: 30; height: 40 }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "a" is 3
      And the property "y" of "a" is 3
      And the property "x" of "b" is 27.5
      And the property "y" of "b" is 3
      And the property "implicitWidth" of "row" is 60.5
      And the property "implicitHeight" of "row" is 46

    @ljos-only
    Scenario: A child given a Layout, hidden and shown again, asks for its own size, not the one the box gave it
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          objectName: "row"
          width: 300
          spacing: 0
          Rectangle { objectName: "filler"; Layout.fillWidth: true; implicitWidth: 50; height: 10 }
          Rectangle { objectName: "fixed"; width: 20; height: 10 }
        }
        """
      When 100 milliseconds pass
      Then the property "width" of "filler" is 280
      And the property "implicitWidth" of "row" is 70
      When the property "visible" of "filler" is set to false
      And 100 milliseconds pass
      Then the property "implicitWidth" of "row" is 20
      When the property "visible" of "filler" is set to true
      And 100 milliseconds pass
      Then the property "width" of "filler" is 280
      And the property "implicitWidth" of "row" is 70

    # A child that says nothing through its `Layout` about a size keeps the size its binding gives
    # it, as a child of Qt's Row or Column positioner does: a positioner places its children and
    # leaves their sizes alone. Here the message follows the buttons beside it. Shown with a longer
    # button, the outer box is measured from inside the message's own box before the buttons'
    # box has grown; the box read the message's old size, and written back, that size stayed over
    # the one its binding gave it once the buttons grew (#1619).
    @ljos-only
    Scenario Outline: A child sized from a box beside it keeps its size when that box grows as it shows
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Item {
          id: root; objectName: "root"
          property real grown: 0
          Item {
            visible: root.grown > 0
            <box> {
              id: outer; <along>: 300; spacing: 10
              <box> {
                objectName: "message"
                <along>: outer.<along> - (actions.visible ? actions.<along> + 10 : 0)
                Rectangle { <along>: parent.<along>; <across>: 10 }
              }
              <box> {
                id: actions; objectName: "actions"; Layout.alignment: <align>
                Item { implicit<Along>: 40 + root.grown; implicit<Across>: 10; Layout.fill<Along>: false }
              }
            }
          }
        }
        """
      When 100 milliseconds pass
      And the property "grown" of "root" is set to 20.5
      And 100 milliseconds pass
      Then the property "<along>" of "actions" is 61
      And the property "<along>" of "message" is 229
      And the property "<at>" of "actions" is 239

      Examples:
        | box    | along  | across | Along  | Across | align      | at |
        | Row    | width  | height | Width  | Height | Align.Top  | x  |
        | Column | height | width  | Height | Width  | Align.Left | y  |

  Rule: A box that is a layout takes a size from its child's content in whole pixels

    # Qt's RowLayout rounds a child's implicit size up: an Item of implicit size 20.5 x 10.25 is
    # 21 x 11 in one, and the next child is at 21 (qml6). Its Row, a positioner, places it at
    # 20.5. Ljós's box is a layout when any of its children has a `Layout`, and rounds the same
    # way, so no seam falls between two pixels.
    @qt-parity
    Scenario: A RowLayout rounds a child's implicit size up
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        RowLayout {
          objectName: "row"
          spacing: 0
          Item { objectName: "a"; implicitWidth: 20.5; implicitHeight: 10.25 }
          Item { objectName: "b"; implicitWidth: 10; implicitHeight: 10 }
        }
        """
      When 100 milliseconds pass
      Then the property "width" of "a" is 21
      And the property "height" of "a" is 11
      And the property "x" of "b" is 21
      And the property "implicitWidth" of "row" is 31
      And the property "implicitHeight" of "row" is 11

    @ljos-only
    Scenario: A Ljós Row whose children have a Layout rounds a child's implicit size up
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          objectName: "row"
          Item { objectName: "a"; implicitWidth: 20.5; implicitHeight: 10.25; Layout.alignment: Align.Top }
          Item { objectName: "b"; implicitWidth: 10; implicitHeight: 10; Layout.alignment: Align.Top }
        }
        """
      When 100 milliseconds pass
      Then the property "width" of "a" is 21
      And the property "height" of "a" is 11
      And the property "x" of "b" is 21
      And the property "implicitWidth" of "row" is 31
      And the property "implicitHeight" of "row" is 11

    @ljos-only
    Scenario: A Text in a Ljós Column whose children have a Layout is a whole number of pixels wide
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Column {
          objectName: "column"
          property bool whole: label.width === Math.ceil(label.implicitWidth) && label.width % 1 === 0
          Text { id: label; text: "Hello wor"; Layout.alignment: Align.Left }
          Rectangle { implicitWidth: 10; implicitHeight: 10; Layout.alignment: Align.Left }
        }
        """
      When 100 milliseconds pass
      Then the property "whole" of "column" is true

    @ljos-only
    Scenario: A child whose content changes is given its new size, rounded up
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          objectName: "row"
          Item { objectName: "a"; implicitWidth: 20.5; implicitHeight: 10; Layout.alignment: Align.Top }
          Item { objectName: "b"; implicitWidth: 10; implicitHeight: 10; Layout.alignment: Align.Top }
        }
        """
      When 100 milliseconds pass
      And the property "implicitWidth" of "a" is set to 30.25
      And 100 milliseconds pass
      Then the property "width" of "a" is 31
      And the property "x" of "b" is 31
      And the property "implicitWidth" of "row" is 41

    # A child with no Layout of its own, in a box where a sibling has one, is sized by the box.
    # Given 0 when its content is empty, it is left out, and back once its content grows.
    @ljos-only
    Scenario: A child the box gave no width comes back when its content grows
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          objectName: "row"
          Item { objectName: "a"; implicitWidth: 20.5; implicitHeight: 10 }
          Item { objectName: "b"; implicitWidth: 10; implicitHeight: 10; Layout.alignment: Align.Top }
        }
        """
      When 100 milliseconds pass
      And the property "implicitWidth" of "a" is set to 0
      And 100 milliseconds pass
      Then the property "width" of "a" is 0
      And the property "x" of "b" is 0
      When the property "implicitWidth" of "a" is set to 30.25
      And 100 milliseconds pass
      Then the property "width" of "a" is 31
      And the property "x" of "b" is 31
      And the property "implicitWidth" of "row" is 41

    # What a box gave a child for following its implicit size goes with the child. Moved to
    # another box that is a layout, it still follows it; moved to an item that arranges
    # nothing, it keeps the size, and follows again in a box. Qt 6.11's RowLayout: 21, then 31
    # once the content is 30.25; in a plain Item 21 still, and 31 then 41 in a RowLayout
    # (qmltestrunner).
    @ljos-only
    Scenario: A child moved from one box to another still follows its content
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Item {
          id: root; objectName: "root"
          function across() { a.parent = second }
          function out() { c.parent = plain }
          function back() { c.parent = second }
          Row {
            Item { id: a; objectName: "a"; implicitWidth: 20.5; implicitHeight: 10 }
            Item { implicitWidth: 10; implicitHeight: 10; Layout.alignment: Align.Top }
          }
          Row {
            id: second
            Item { implicitWidth: 10; implicitHeight: 10; Layout.alignment: Align.Top }
          }
          Row {
            Item { id: c; objectName: "c"; implicitWidth: 20.5; implicitHeight: 10 }
            Item { implicitWidth: 10; implicitHeight: 10; Layout.alignment: Align.Top }
          }
          Item { id: plain }
        }
        """
      When 100 milliseconds pass
      And the method "across" of "root" is called
      And 100 milliseconds pass
      Then the property "width" of "a" is 21
      When the property "implicitWidth" of "a" is set to 30.25
      And 100 milliseconds pass
      Then the property "width" of "a" is 31
      When the method "out" of "root" is called
      And the property "implicitWidth" of "c" is set to 30.25
      And 100 milliseconds pass
      Then the property "width" of "c" is 21
      When the method "back" of "root" is called
      And 100 milliseconds pass
      Then the property "width" of "c" is 31
      When the property "implicitWidth" of "c" is set to 40.5
      And 100 milliseconds pass
      Then the property "width" of "c" is 41

    # A Row whose children have no `Layout` is a positioner: it arranges no size, so a child
    # a layout gave a size keeps it there, also when its content shrinks to nothing, and is
    # not left out. Qt 6.11's RowLayout then Row: 21 at content 0 and at 30.25, placed after
    # the other; 31 then 41 back in a RowLayout (qmltestrunner).
    @ljos-only
    Scenario: A child moved from a layout to a positioner keeps the size the layout gave it
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Item {
          id: root; objectName: "root"
          function across() { a.parent = line }
          function back() { a.parent = second }
          Row {
            Item { id: a; objectName: "a"; implicitWidth: 20.5; implicitHeight: 10 }
            Item { implicitWidth: 10; implicitHeight: 10; Layout.alignment: Align.Top }
          }
          Row {
            id: line; objectName: "line"
            Item { implicitWidth: 10; implicitHeight: 10 }
          }
          Row {
            id: second
            Item { implicitWidth: 10; implicitHeight: 10; Layout.alignment: Align.Top }
          }
        }
        """
      When 100 milliseconds pass
      And the method "across" of "root" is called
      And the property "implicitWidth" of "a" is set to 0
      And 100 milliseconds pass
      Then the property "width" of "a" is 21
      And the property "x" of "a" is 10
      And the property "width" of "line" is 31
      When the property "implicitWidth" of "a" is set to 30.25
      And 100 milliseconds pass
      Then the property "width" of "a" is 21
      When the method "back" of "root" is called
      And 100 milliseconds pass
      Then the property "width" of "a" is 31
      When the property "implicitWidth" of "a" is set to 40.5
      And 100 milliseconds pass
      Then the property "width" of "a" is 41

    # The author gives the width the box gave: the same number, but given, so it holds when
    # the content grows.
    @ljos-only
    Scenario: A child given the size the box gave it keeps that size when its content grows
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          objectName: "row"
          Item { objectName: "a"; implicitWidth: 20.5; implicitHeight: 10; Layout.alignment: Align.Top }
          Item { objectName: "b"; implicitWidth: 10; implicitHeight: 10; Layout.alignment: Align.Top }
        }
        """
      When 100 milliseconds pass
      And the property "width" of "a" is set to 21
      And the property "implicitWidth" of "a" is set to 30.25
      And 100 milliseconds pass
      Then the property "width" of "a" is 21
      And the property "x" of "b" is 21
      And the property "implicitWidth" of "row" is 31

    # Qt's RowLayout leaves an Item it was given a width of 20.5 at 20.5 but places the next one
    # at 21 (qml6). Ljós's box never rounds a size the author gives.
    @ljos-only @qt-diverges
    Scenario: A size the author gives is not rounded
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          objectName: "row"
          Item { objectName: "a"; width: 20.5; height: 10; Layout.alignment: Align.Top }
          Item { objectName: "b"; Layout.preferredWidth: 7.5; implicitHeight: 10 }
          Item { objectName: "c"; implicitWidth: 10; implicitHeight: 10; Layout.alignment: Align.Top }
        }
        """
      When 100 milliseconds pass
      Then the property "width" of "a" is 20.5
      And the property "x" of "b" is 20.5
      And the property "width" of "b" is 7.5
      And the property "x" of "c" is 28
      And the property "implicitWidth" of "row" is 38

    @ljos-only
    Scenario: A box whose children have no Layout places a size from their content as it is, as a positioner does
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          objectName: "row"
          Item { objectName: "a"; implicitWidth: 20.5; implicitHeight: 10.25 }
          Item { objectName: "b"; implicitWidth: 10; implicitHeight: 10 }
        }
        """
      When 100 milliseconds pass
      Then the property "width" of "a" is 20.5
      And the property "x" of "b" is 20.5
      And the property "implicitWidth" of "row" is 30.5
      And the property "implicitHeight" of "row" is 10.25

  Rule: A box in a box is as small as its children let it be

    # Measured with qml6: a RowLayout that fills a ColumnLayout 50 wide, whose two children fill and
    # take at least 60 and 30, reads a `Layout.minimumWidth` of 90 and is 90 wide. Ljós's boxes
    # agree.
    @ljos-only
    Scenario: A Row in a Column reads its children's minimum along it, and is held to it
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Column {
          objectName: "column"
          width: 50
          property real innerMinimum: inner.Layout.minimumWidth
          Row {
            id: inner
            objectName: "inner"
            spacing: 4
            padding: 2
            Layout.fillWidth: true
            Rectangle { Layout.minimumWidth: 60; Layout.fillWidth: true; implicitHeight: 10 }
            Rectangle { Layout.minimumWidth: 30; Layout.fillWidth: true; implicitHeight: 10 }
          }
        }
        """
      When 100 milliseconds pass
      Then the property "innerMinimum" of "column" is 98
      And the property "width" of "inner" is 98

    # Measured with qml6: a ColumnLayout that fills a RowLayout, of children at least 40 and 70
    # wide, reads a `Layout.minimumWidth` of 70, and the RowLayout's is 70 too.
    @ljos-only
    Scenario: A Column in a Row reads the largest of its children's minimum across it
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          objectName: "row"
          height: 50
          property real innerMinimum: inner.Layout.minimumWidth
          Column {
            id: inner
            objectName: "inner"
            Layout.fillHeight: true
            Rectangle { Layout.minimumWidth: 40; implicitHeight: 10; Layout.fillHeight: true }
            Rectangle { Layout.minimumWidth: 70; implicitHeight: 10 }
          }
        }
        """
      When 100 milliseconds pass
      Then the property "innerMinimum" of "row" is 70
      And the property "width" of "inner" is 70
      And the property "implicitWidth" of "row" is 70

    # The inner box is complete before the outer one is, which then measures the child before it.
    # Measured with qml6: a RowLayout and a ColumnLayout do the same.
    @ljos-only
    Scenario Outline: A <box> gives a child that fills its size beside a <inner>
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        <box> {
          Rectangle { objectName: "first"; implicitWidth: 46; implicitHeight: 46; <fill>: true }
          <inner> { Rectangle { implicitWidth: 90; implicitHeight: 70 } }
        }
        """
      When 100 milliseconds pass
      Then the property "width" of "first" is 46
      And the property "height" of "first" is 46

      Examples:
        | box    | inner  | fill              |
        | Row    | Column | Layout.fillWidth  |
        | Column | Row    | Layout.fillHeight |

    @ljos-only
    Scenario: Boxes that fill one another are as high as the child in the last
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          objectName: "row"
          Column {
            Layout.fillHeight: true
            Row {
              Layout.fillHeight: true
              Rectangle { objectName: "inner"; width: 10; height: 46; Layout.fillHeight: true }
            }
          }
        }
        """
      When 100 milliseconds pass
      Then the property "height" of "row" is 46
      And the property "height" of "inner" is 46

    # A box none of whose children has a `Layout` only places them, so it is as wide as the layout
    # makes it. A child that takes its width from the box gives it none back.
    @ljos-only
    Scenario: A Ljós Column in a ColumnLayout is as wide as the layout makes it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        import Ljos.Layout as L
        ColumnLayout {
          width: 200
          L.Column {
            objectName: "column"
            Layout.fillWidth: true
            Rectangle { width: parent.width; height: 60 }
          }
        }
        """
      When 100 milliseconds pass
      Then the property "width" of "column" is 200
      And the property "height" of "column" is 60

  Rule: A Box turns

    @ljos-only
    Scenario: Flipping the direction lays the same children out the other way
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Box {
          objectName: "box"
          property bool wide: false
          width: 200
          height: 300
          direction: wide ? Box.Row : Box.Column
          Rectangle { objectName: "display"; Layout.fillWidth: true; Layout.fillHeight: true }
          Rectangle { objectName: "pad"; implicitWidth: 80; implicitHeight: 120 }
        }
        """
      When 100 milliseconds pass
      Then the property "y" of "pad" is 180
      And the property "width" of "display" is 200
      And the property "height" of "display" is 180
      When the property "wide" of "box" is set to true
      And 100 milliseconds pass
      Then the property "x" of "pad" is 120
      And the property "y" of "pad" is 0
      And the property "width" of "display" is 120
      And the property "height" of "display" is 300

  Rule: A box's child is not anchored

    @ljos-only @headless
    Scenario: An anchor on a child of a Row is reported
      Given the file "Bar.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          Rectangle { anchors.left: parent.left; width: 10; height: 10 }
          Item { width: 10; height: 10; anchors { verticalCenter: parent.verticalCenter } }
          Item { Item { anchors.fill: parent } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Bar.ljos:4:23: error: `anchors.left` on a child of a `Row` is overridden by it; use `Layout.alignment` or move it out of the Row [layout-anchored]
        Bar.ljos:5:51: error: `anchors.verticalCenter` on a child of a `Row` is overridden by it; use `Layout.alignment` or move it out of the Row [layout-anchored]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

  Rule: Qt's layouts and positioners are lowered to it where they agree

    @ljos-only @headless
    Scenario: A file with a RowLayout and a Column would be lowered
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          width: 320; height: 120; color: "white"
          Column {
            x: 10; y: 10; spacing: 4
            Rectangle { width: 60; height: 20; color: "#c03030" }
            Rectangle { width: 40; height: 20; color: "#30c030" }
          }
          RowLayout {
            x: 80; y: 10; width: 230
            Rectangle { implicitWidth: 30; implicitHeight: 30; color: "#3030c0" }
            Rectangle { Layout.fillWidth: true; implicitHeight: 20; color: "#c0c030" }
            Rectangle { Layout.preferredWidth: 50; implicitHeight: 40; color: "#30c0c0" }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        would lower ./Main.qml (13 edits)
        would rename ./Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

    # A row makes the first choice that matches it, or none, so the Column reads every choice's
    # delegate as one its Repeater may make.
    @ljos-only @headless
    Scenario: A Column whose Repeater is given a DelegateChooser is lowered
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQml.Models
        Rectangle {
          width: 200; height: 120; color: "white"
          Column {
            x: 10; y: 10; spacing: 4
            ListModel { id: shapes; ListElement { kind: "a" } ListElement { kind: "b" } ListElement { kind: "a" } }
            DelegateChooser {
              id: chooser
              role: "kind"
              DelegateChoice { roleValue: "a"; Rectangle { width: 60; height: 20; color: "#c03030" } }
              DelegateChoice { Rectangle { width: 30; height: 30; color: "#3030c0" } }
            }
            Repeater { model: shapes; delegate: chooser }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        would lower ./Main.qml (5 edits)
        would rename ./Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

    @ljos-only @headless
    Scenario: A RowLayout whose child gives a Text a width is kept
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        RowLayout {
          Text { text: "Name"; width: 80 }
          Rectangle { Layout.fillWidth: true; implicitHeight: 20 }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:4:24: `width` of a `Text` in a `RowLayout` is not its size there, and would be in Ljós's `Row`; give it `Layout.preferredWidth`
        1 files, 0 lowered, 1 kept
        """

    @ljos-only @headless
    Scenario: A Row positioner whose child asks a layout to fill it is kept
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Row {
          width: 200
          Rectangle { width: 20; height: 20 }
          Rectangle { Layout.fillWidth: true; height: 20 }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:6:15: `Layout.fillWidth` is ignored by Qt's `Row` and would be honoured by Ljós's
        1 files, 0 lowered, 1 kept
        """

    # Qt's Row honours an anchor across it (top, bottom, verticalCenter, baseline) and overrides one
    # along it. Measured with qml6: a child 7 high in a Row 50 high, anchored at its vertical centre,
    # is at y 21; Ljós's Row places one with `Layout.alignment: Align.VCenter` at y 22, so the pass
    # cannot write the one for the other.
    @ljos-only @headless
    Scenario: A Row positioner whose child is anchored across it is kept, as Qt honours the anchor
      Given the file "Main.qml":
        """qml
        import QtQuick
        Row {
          height: 50
          Rectangle { width: 10; height: 10 }
          Text { text: "Home"; anchors.verticalCenter: parent.verticalCenter }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:5:24: `anchors.verticalCenter` places a child across Qt's `Row`, which honours it; Ljós's `Row` places it across with `Layout.alignment`
        1 files, 0 lowered, 1 kept
        """

    # A Text's implicit width is a fraction of a pixel. Qt's RowLayout and ColumnLayout round it up,
    # and so does a Ljós Row or Column that is a layout, so the lowered file places each child where
    # the written one did.
    @ljos-only @headless
    Scenario: A RowLayout and a ColumnLayout of Texts are lowered, and their Texts keep their places
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          width: 320; height: 120; color: "white"
          RowLayout {
            x: 10; y: 10; spacing: 3
            Text { text: "Name"; font.pixelSize: 13 }
            Text { text: "Surname"; font.pixelSize: 13 }
            Rectangle { implicitWidth: 7; implicitHeight: 7; color: "#c03030" }
          }
          ColumnLayout {
            x: 10; y: 40; spacing: 1
            Text { text: "Hello world"; font.pixelSize: 11 }
            Rectangle { implicitWidth: 7; implicitHeight: 7; color: "#30a050" }
            Text { text: "Small"; font.pixelSize: 9 }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        would lower ./Main.qml (16 edits)
        would rename ./Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

    # Measured with qml6: a RowLayout in a ColumnLayout 200 wide grows across it only where a child of
    # it fills with no maximum. The lowered Row is told to fill there, and the Column in a Row is told
    # to fill its height.
    @ljos-only @headless
    Scenario: A layout in a layout is lowered with a fill where it grows
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          width: 320; height: 160; color: "white"
          ColumnLayout {
            x: 10; y: 10; width: 200
            RowLayout {
              Rectangle { implicitWidth: 30; implicitHeight: 20; color: "#c03030" }
              Rectangle { Layout.fillWidth: true; implicitHeight: 20; color: "#30a050" }
            }
            RowLayout {
              Rectangle { implicitWidth: 30; implicitHeight: 20; color: "#3030c0" }
            }
          }
          RowLayout {
            x: 220; y: 10; height: 140
            ColumnLayout {
              Rectangle { implicitWidth: 20; Layout.fillHeight: true; color: "#c0c030" }
            }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        would lower ./Main.qml (23 edits)
        would rename ./Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

    # Measured with qml6: a GridLayout or ColumnLayout in a RowLayout 200 wide grows across it where a
    # child of it fills with no maximum, as a RowLayout there does. The lowered Grid and Column are
    # told to fill there.
    @ljos-only @headless
    Scenario: A GridLayout or ColumnLayout in a RowLayout is lowered with a fill where it grows
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          width: 320; height: 160; color: "white"
          RowLayout {
            x: 10; y: 10; width: 200
            Rectangle { implicitWidth: 30; implicitHeight: 20; color: "#c03030" }
            GridLayout {
              columns: 2
              Layout.fillWidth: true
              Rectangle { Layout.fillWidth: true; implicitHeight: 20; color: "#30a050" }
              Rectangle { implicitWidth: 20; implicitHeight: 20; color: "#3030c0" }
            }
          }
          RowLayout {
            x: 10; y: 60; width: 200
            Rectangle { implicitWidth: 30; implicitHeight: 20; color: "#c0c030" }
            ColumnLayout {
              Layout.fillWidth: true
              Rectangle { Layout.fillWidth: true; implicitHeight: 20; color: "#30a0a0" }
              Rectangle { implicitWidth: 20; implicitHeight: 20; color: "#a030a0" }
            }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "1 files, 1 lowered, 0 kept"
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

    # Measured with qml6: a layout rounds a size it is told up to a whole pixel for the cell, so the
    # pass writes a binding out as Math.ceil of it, and a fraction written as its whole number above.
    @ljos-only @headless
    Scenario: A Layout size that is a binding is lowered rounded up
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          id: root
          property real unit: 12
          width: 200; height: 120; color: "white"
          ColumnLayout {
            x: 10; y: 10
            Rectangle { Layout.preferredWidth: root.unit * 4; Layout.preferredHeight: root.unit; color: "#c03030" }
            Rectangle { Layout.preferredWidth: 40; Layout.minimumHeight: root.unit * 2; color: "#30a050" }
          }
        }
        """
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "1 files, 1 lowered, 0 kept"
      And the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Rectangle {
          id: root
          property real unit: 12
          width: 200; height: 120; fill: "white"
          Column {
            spacing: 5
            x: 10; y: 10
            Rectangle { Layout.preferredWidth: Math.ceil(root.unit * 4); Layout.preferredHeight: Math.ceil(root.unit); fill: "#c03030" }
            Rectangle { Layout.preferredWidth: 40; Layout.minimumHeight: Math.ceil(root.unit * 2); fill: "#30a050" }
          }
        }
        """

    # A maximum bounds the child that has it: a nested layout grows where any other child of it fills
    # with none (#1646). Its children are as large in Ljós's box, whichever layout is in whichever.
    @ljos-only @headless
    Scenario Outline: A bounded filler beside an unbounded one in a layout in a layout is lowered
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          width: 300; height: 200; color: "white"
          <outer> {
            width: 260; height: 170
            <inner> {
              <told>
              Rectangle { implicitWidth: 20; implicitHeight: 12; color: "#c03030"; <bounded> }
              Rectangle { implicitWidth: 20; implicitHeight: 12; color: "#30a050"; Layout.fillWidth: true; Layout.fillHeight: true }
              Rectangle { implicitWidth: 20; implicitHeight: 12; color: "#c0a030" }
            }
            Rectangle { implicitWidth: 20; implicitHeight: 12; color: "#3030c0"; Layout.fillWidth: true; Layout.fillHeight: true }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "1 files, 1 lowered, 0 kept"
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

      Examples:
        | outer        | inner        | told                   | bounded                                                                                                              |
        | ColumnLayout | RowLayout    | Layout.fillWidth: true | Layout.fillWidth: true; Layout.maximumWidth: 45                                                                      |
        | ColumnLayout | ColumnLayout |                        | Layout.fillHeight: true; Layout.maximumHeight: 45                                                                    |
        | ColumnLayout | GridLayout   |                        | Layout.fillWidth: true; Layout.minimumWidth: 15; Layout.maximumWidth: 45                                             |
        | RowLayout    | RowLayout    |                        | Layout.fillWidth: true; Layout.preferredWidth: 30; Layout.maximumWidth: 45                                           |
        | RowLayout    | ColumnLayout |                        | Layout.fillWidth: true; Layout.maximumWidth: 45; Layout.fillHeight: true; Layout.maximumHeight: 45                    |
        | RowLayout    | GridLayout   |                        | Layout.fillHeight: true; Layout.minimumHeight: 15; Layout.maximumHeight: 45                                          |
        | GridLayout   | RowLayout    |                        | Layout.fillWidth: true; Layout.maximumWidth: 45; Layout.fillHeight: true; Layout.maximumHeight: 45                    |
        | GridLayout   | ColumnLayout |                        | Layout.fillHeight: true; Layout.preferredHeight: 30; Layout.maximumHeight: 45                                        |
        | GridLayout   | GridLayout   |                        | Layout.fillWidth: true; Layout.maximumWidth: 45                                                                      |

    # Where every filler has a maximum, Qt's nested layout grows only as far as they do, and Ljós's box
    # told to fill would take the room past them.
    @ljos-only @headless
    Scenario: A layout in a layout whose fillers all have a maximum is kept
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        ColumnLayout {
          width: 200
          RowLayout {
            Rectangle { implicitWidth: 30; implicitHeight: 20; Layout.fillWidth: true; Layout.maximumWidth: 45 }
            Rectangle { implicitWidth: 30; implicitHeight: 20 }
          }
          Rectangle { Layout.fillWidth: true; Layout.fillHeight: true }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:5:3: a `RowLayout` in a `ColumnLayout` grows only where a child of it fills and is bounded by its children, and Ljós's `Column` reads what this one is given otherwise
        1 files, 0 lowered, 1 kept
        """

    # A column two children are in alone does not grow for a third that fills across both, so a nested
    # GridLayout stays as wide as it is where a Grid told to fill would take half the row.
    @ljos-only @headless
    Scenario: A GridLayout in a RowLayout whose only filler covers columns of others is kept
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          width: 260; height: 170
          RowLayout {
            anchors.fill: parent
            GridLayout {
              columns: 2
              Rectangle { implicitWidth: 20; implicitHeight: 12 }
              Rectangle { implicitWidth: 20; implicitHeight: 12 }
              Rectangle { implicitHeight: 12; Layout.fillWidth: true; Layout.columnSpan: 2 }
            }
            Rectangle { Layout.fillWidth: true; Layout.fillHeight: true }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:7:5: a `GridLayout` in a `RowLayout` grows only where a child of it fills and is bounded by its children, and Ljós's `Row` reads what this one is given otherwise
        1 files, 0 lowered, 1 kept
        """

    # Room past the maximum of the only child that fills is room no child fills: Qt's RowLayout widens
    # its cells with it, and Ljós's Row leaves it at the end.
    @ljos-only @headless
    Scenario: A sized RowLayout whose only filler has a maximum is kept
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          width: 260; height: 60
          RowLayout {
            anchors.fill: parent
            Rectangle { implicitHeight: 12; Layout.fillWidth: true; Layout.maximumWidth: 45 }
            Rectangle { implicitWidth: 20; implicitHeight: 12 }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:5:3: `RowLayout` spreads the room no child fills over its children, and Ljós's `Row` leaves it at the end; give a child `Layout.fillWidth: true` and no `Layout.maximumWidth`
        1 files, 0 lowered, 1 kept
        """

    # A maximum of Infinity is what a child has that is told none, however it is written: the child takes
    # all the room, and there is none to spread.
    @ljos-only @headless
    Scenario Outline: A sized RowLayout whose only filler has a maximum of Infinity is lowered
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          width: 260; height: 60; color: "white"
          RowLayout {
            anchors.fill: parent
            Rectangle { implicitHeight: 12; color: "#c03030"; Layout.fillWidth: true; Layout.maximumWidth: <infinite> }
            Rectangle { implicitWidth: 20; implicitHeight: 12; color: "#30a050" }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "1 files, 1 lowered, 0 kept"
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

      Examples:
        | infinite                     |
        | Infinity                     |
        | (Infinity)                   |
        | +Infinity                    |
        | (Number.POSITIVE_INFINITY)   |
        | Number["POSITIVE_INFINITY"]  |
        | 1e999                        |

    @ljos-only @headless
    Scenario Outline: A maximum of Infinity the root of a child's file binds is none
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          width: 260; height: 60; color: "white"
          RowLayout {
            anchors.fill: parent
            Filler { }
            Rectangle { implicitWidth: 20; implicitHeight: 12; color: "#30a050" }
          }
        }
        """
      And the file "Filler.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle { implicitHeight: 12; color: "#c03030"; Layout.fillWidth: true; Layout.maximumWidth: <infinite> }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "2 files, 2 lowered, 0 kept"
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

      Examples:
        | infinite                     |
        | Infinity                     |
        | (Number.POSITIVE_INFINITY)   |

    # Measured with qml6: told to fill, a RowLayout whose children neither fill nor grow stays as wide
    # as they are, where Ljós's Row told to fill would take the column's width.
    @ljos-only @headless
    Scenario: A layout in a layout told to fill where nothing in it grows is kept
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        ColumnLayout {
          width: 200
          RowLayout {
            Layout.fillWidth: true
            Rectangle { implicitWidth: 30; implicitHeight: 20 }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:5:3: a `RowLayout` in a `ColumnLayout` grows only where a child of it fills and is bounded by its children, and Ljós's `Column` reads what this one is given otherwise
        1 files, 0 lowered, 1 kept
        """

    # Measured with qml6: a file whose root is a RowLayout is, in a ColumnLayout, as large as its root's
    # Layout.preferredWidth and Layout.preferredHeight say where it does not fill, whatever its children
    # are; its root's own implicitWidth is not read. A file that says so is sized as Ljós's box reads
    # it (#1294).
    @ljos-only @headless
    Scenario: A file of the project whose root says its layout size is lowered in a layout
      Given the file "Strip.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        RowLayout {
          Layout.preferredWidth: 100; Layout.preferredHeight: 30
          Layout.fillWidth: false; Layout.fillHeight: false
          Rectangle { Layout.fillWidth: true; implicitWidth: 30; implicitHeight: 20; color: "#c03030" }
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          width: 240; height: 120; color: "white"
          ColumnLayout {
            x: 10; y: 10; width: 200
            Strip {}
            Rectangle { implicitWidth: 40; implicitHeight: 20; color: "#3030c0" }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        would lower ./Main.qml (6 edits)
        would rename ./Main.qml to Main.ljos; files outside . were not looked in
        would lower ./Strip.qml (6 edits)
        would rename ./Strip.qml to Strip.ljos; files outside . were not looked in
        2 files, 2 lowered, 0 kept
        """
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

    @ljos-only @headless
    Scenario: A file of the project whose root is a layout that does not say its size is kept, and told how to say it
      Given the file "Strip.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        RowLayout {
          Rectangle { Layout.fillWidth: true; implicitWidth: 30; implicitHeight: 20 }
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        ColumnLayout {
          width: 200
          Strip {}
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:5:3: `Strip` is a file of the project, whose size in a `ColumnLayout` the pass does not know; give its root `Layout.preferredWidth` and `Layout.preferredHeight`, with `Layout.fillWidth: false` and `Layout.fillHeight: false`
        kept ./Strip.qml:1:1: it is used by `Main.qml`, which is kept: `Strip` is a file of the project, whose size in a `ColumnLayout` the pass does not know; give its root `Layout.preferredWidth` and `Layout.preferredHeight`, with `Layout.fillWidth: false` and `Layout.fillHeight: false`
        2 files, 0 lowered, 2 kept
        """

    # No size a `Repeater` root says helps: what the pass does not read is what it makes.
    @ljos-only @headless
    Scenario: A file of the project whose root is a Repeater is kept, and not told to say its size
      Given the file "Cells.qml":
        """qml
        import QtQuick
        Repeater {
          model: 3
          Rectangle { implicitWidth: 30; implicitHeight: 20 }
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        ColumnLayout {
          width: 200
          Cells {}
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Cells.qml:1:1: it is used by `Main.qml`, which is kept: `Cells` is a file of the project whose root is a `Repeater`, and the pass does not read the items a `Repeater` root makes, in a `ColumnLayout` or anywhere
        kept ./Main.qml:5:3: `Cells` is a file of the project whose root is a `Repeater`, and the pass does not read the items a `Repeater` root makes, in a `ColumnLayout` or anywhere
        2 files, 0 lowered, 2 kept
        """

    # Whose `forceLayout()` a script calls is its receiver's (#1315): a ListView has one of its own,
    # and calling it says nothing of a Column beside the view.
    @ljos-only @headless
    Scenario: A view's forceLayout beside a column leaves the column to be lowered
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          width: 200; height: 200
          ListView { id: view; width: 100; height: 100; model: 3; delegate: Text { text: index } }
          Column { x: 100; Text { text: "a" } }
          Component.onCompleted: view.forceLayout()
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "would lower ./Main.qml"
      And the command's output mentions "1 files, 1 lowered, 0 kept"

    # A table's body is a Column whose rows a script changes, then asks to be placed at once
    # (`tableBody.forceLayout()`, the shape of a Markdown table): Ljós's `Column` has `forceLayout()` too,
    # so the file is lowered with the call as written (#1315).
    @ljos-only @headless
    Scenario: A column's own forceLayout is lowered with it
      Given the file "Table.qml":
        """qml
        import QtQuick
        Item {
          property var rows: ["a", "b"]
          Column {
            id: tableBody
            Repeater { model: rows; Text { text: modelData } }
          }
          onRowsChanged: tableBody.forceLayout()
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Table.qml"
      And the command's output mentions "1 files, 1 lowered, 0 kept"
      And the file "Table.ljos" mentions "import Ljos.Layout"
      And the file "Table.ljos" mentions "onRowsChanged: tableBody.forceLayout()"

    # Asked, a Row places its children again even where nothing it places them by has changed:
    # a script may have moved one since.
    @ljos-only
    Scenario: A Ljós Row told to lay out puts back a child a script moved
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Item {
          id: root
          objectName: "root"
          width: 200; height: 100
          property real seen: -1
          function move() {
            second.x = 99
            row.forceLayout()
            seen = second.x
          }
          Row {
            id: row
            Rectangle { width: 10; height: 10 }
            Rectangle { id: second; width: 10; height: 10 }
          }
        }
        """
      When 100 milliseconds pass
      And the method "move" of "root" is called
      Then the property "seen" of "root" is 10

    @ljos-only @headless
    Scenario: A row's own effectiveLayoutDirection keeps the file
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          Row { id: row; Text { text: "a" } }
          property int direction: row.effectiveLayoutDirection
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "kept ./Main.qml:4:31: it uses `effectiveLayoutDirection`, which only Qt's positioners have"

    # Measured with qml6: the blue child is 45x46 in the row and 46x45 in the column.
    @ljos-only @headless
    Scenario Outline: A <layout> smaller than its children is lowered and draws the same
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          width: 100; height: 100
          <layout> {
            width: <width>; height: <height>
            Rectangle { color: "red"; implicitWidth: <wide>; implicitHeight: <high> }
            Rectangle { color: "blue"; Layout.fillWidth: true; Layout.fillHeight: true }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "1 files, 1 lowered, 0 kept"
      When the author runs "ljos render . --entry Main --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --entry Main --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

      Examples:
        | layout       | width | height | wide | high |
        | RowLayout    | 70    | 40     | 20   | 46   |
        | ColumnLayout | 40    | 70     | 46   | 20   |

    # Measured with qml6: the blue child is 75x45 beside the column and the grid, and 45x75 under
    # the row.
    @ljos-only @headless
    Scenario Outline: A <layout> smaller than the <inner> in it is lowered and draws the same
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          width: 120; height: 120
          <layout> {
            width: <width>; height: <height>
            <inner> {
              <columns>
              Rectangle { color: "red"; implicitWidth: 20; implicitHeight: 20 }
              Rectangle { color: "green"; implicitWidth: 20; implicitHeight: 20 }
            }
            Rectangle { color: "blue"; Layout.fillWidth: true; Layout.fillHeight: true }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "1 files, 1 lowered, 0 kept"
      When the author runs "ljos render . --entry Main --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --entry Main --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

      Examples:
        | layout       | width | height | inner        | columns    |
        | RowLayout    | 100   | 40     | ColumnLayout |            |
        | RowLayout    | 100   | 40     | GridLayout   | columns: 1 |
        | ColumnLayout | 40    | 100    | RowLayout    |            |

    # A filler with a maximum beside one without lets the layout they are in grow (#1646), here to
    # less than its children need. Measured with qml6: the blue child is 75x52 beside the column and
    # the grid, and 52x75 under the row.
    @ljos-only @headless
    Scenario Outline: A <layout> smaller than a nested <inner> with a bounded filler is lowered and draws the same
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          width: 120; height: 120
          <layout> {
            width: <width>; height: <height>
            <inner> {
              <columns>
              Rectangle { color: "red"; implicitWidth: <wide>; implicitHeight: <high> }
              Rectangle { color: "green"; implicitWidth: 20; implicitHeight: 20; <fill>: true; <maximum>: 30 }
              Rectangle { color: "orange"; implicitWidth: 20; implicitHeight: 20; <fill>: true }
            }
            Rectangle { color: "blue"; Layout.fillWidth: true; Layout.fillHeight: true }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "1 files, 1 lowered, 0 kept"
      When the author runs "ljos render . --entry Main --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --entry Main --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

      Examples:
        | layout       | width | height | inner        | columns    | wide | high | fill              | maximum              |
        | RowLayout    | 100   | 40     | ColumnLayout |            | 20   | 42   | Layout.fillHeight | Layout.maximumHeight |
        | RowLayout    | 100   | 40     | GridLayout   | columns: 1 | 20   | 42   | Layout.fillHeight | Layout.maximumHeight |
        | ColumnLayout | 40    | 100    | RowLayout    |            | 42   | 20   | Layout.fillWidth  | Layout.maximumWidth  |

    # Qt's positioner in a layout may be made smaller than its children, where Ljós's box asks for
    # the room they need. Measured with qml6: the row is 40 wide, and the blue child too.
    @ljos-only @headless
    Scenario: A Row positioner that fills a narrower ColumnLayout is lowered to one that may be small
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          width: 100; height: 40
          ColumnLayout {
            width: 40
            Row { Layout.fillWidth: true; Rectangle { color: "red"; width: 60; height: 10 } }
            Rectangle { color: "blue"; Layout.fillWidth: true; implicitHeight: 10 }
          }
        }
        """
      When the author runs "ljos render . --entry Main --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --entry Main --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels
      When the author runs "ljos migrate --write ."
      Then the file "Main.ljos" mentions "Row { Layout.minimumWidth: 0; Layout.fillWidth: true;"

  Rule: What a file gives another's layout is lowered as that layout lays it out

    # Qt's RowLayout centres the child, which Ljós's Row does where it is told to.
    @ljos-only @headless
    Scenario Outline: A child given to the RowLayout of another file, <how>, is centred still
      Given the file "Field.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        <field>
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Item {
          width: 100; height: 60
          Field {
            Rectangle { color: "red"; width: 20; height: 50 }
            Rectangle { color: "blue"; width: 20; height: 10 }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "2 files, 2 lowered, 0 kept"
      When the author runs "ljos render . --entry Main --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --entry Main --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

      Examples:
        | how              | field                                                                    |
        | its root         | RowLayout { Item { Layout.fillWidth: true } }                            |
        | through an alias | Item { default property alias content: row.data; RowLayout { id: row } } |

    # The layout given the children grows in the one it is in where one of them fills, which its
    # file does not show. Measured with qml6: the red child is 200x60.
    @ljos-only @headless
    Scenario: A Column given to a layout in another file's layout draws what it did
      Given the file "Field.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          default property alias content: below.data
          ColumnLayout {
            width: parent.width
            ColumnLayout { id: below; Layout.fillWidth: true }
          }
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          width: 200; height: 100
          Field {
            width: parent.width
            Column {
              Layout.fillWidth: true
              Rectangle { width: parent.width; height: 60; color: "red" }
            }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "kept ./Field.qml:7:5: files that use this one give this `ColumnLayout` children, and in a `ColumnLayout` it grows only where one of them fills; if none should, give it `Layout.fillWidth: false`"
      And the command's output mentions "would lower ./Main.qml"
      When the author runs "ljos render . --entry Main --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --entry Main --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

    # Main stays Qt's for its worker, so its child of the row says no alignment.
    @ljos-only @headless
    Scenario: A layout that a kept file gives children to is kept with it
      Given the file "Field.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          default property alias content: row.data
          RowLayout { id: row }
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Item {
          WorkerScript { }
          Field {
            Rectangle { width: 20; height: 50 }
            Rectangle { width: 20; height: 10 }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "2 files, 0 lowered, 2 kept"
      And the command's output mentions "`Main.qml` is kept and gives its `RowLayout` children written for Qt's, which Ljós's `Row` would lay out otherwise"

    # Worker keeps Field Qt's, and Main is lowered still. Qt's layout centres the child itself and
    # leaves it its fraction in a cell rounded up (qml6: at 0, 15, 20.3 x 10), so Main says neither
    # an alignment nor a width of 21, as it would for Ljós's Row.
    @ljos-only @headless
    Scenario: What a lowered file gives a layout that another file keeps is written for Qt's
      Given the file "app/Field.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          default property alias content: row.data
          RowLayout { id: row; height: 40 }
        }
        """
      And the file "app/Worker.qml":
        """qml
        import QtQuick
        Item {
          WorkerScript { }
          Field { Rectangle { width: 20; height: 10 } }
        }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Field {
          width: 60; height: 40
          Rectangle { color: "red"; Layout.preferredWidth: 20.3; Layout.preferredHeight: 10 }
        }
        """
      When the author runs "ljos render app --out kept.png --settle 0 --compat keep"
      And the author runs "ljos migrate --write app"
      Then the command's output mentions "3 files, 1 lowered, 2 kept"
      And the file "app/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Field {
          width: 60; height: 40
          Rectangle { fill: "red"; Layout.preferredWidth: 20.3; Layout.preferredHeight: 10 }
        }
        """
      When the author runs "ljos render app --out migrated.png --settle 0 --compat keep"
      Then the pictures "kept.png" and "migrated.png" have the same pixels
