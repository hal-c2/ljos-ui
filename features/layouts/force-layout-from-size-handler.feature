# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-row.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-column.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-grid.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-flow.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#implicitWidth-prop
#   docs/DIALECT.md (Ljós's own API: Ljos.Layout's Row, Column and Grid)
# Verified on Qt 6.12.1 (qml6, offscreen).
# Issue #1695: a handler of a positioner's own implicit size that lays it out again runs in the
# middle of the pass that gave the size, which must not put the older places back.

Feature: A positioner laid out again from the handler of its own size keeps the newer places
  A handler of a positioner's implicit size may change the spacing or a
  child, and call `forceLayout()`. It reads the new places on its next
  line, and they stay once the layout that gave the size is over.

  Rule: A positioner of Qt's API

    @qt-parity
    Scenario Outline: A <kind> given a new spacing by the handler of its implicit <size>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string seen
          property string places: [a, b, c].map(i => i.x + "," + i.y).join(" ") + " " + box.implicitWidth + "x" + box.implicitHeight
          function grow() { b.implicitWidth = 20; b.implicitHeight = 20; box.go = true; box.forceLayout() }
          <kind> {
            id: box
            <props>
            property bool go
            <handler>: if (go) {
              go = false
              spacing = 7
              forceLayout()
              root.seen = root.places
            }
            Item { id: a; implicitWidth: 10; implicitHeight: 10 }
            Item { id: b; implicitWidth: 10; implicitHeight: 10 }
            Item { id: c; implicitWidth: 10; implicitHeight: 10 }
          }
        }
        """
      When the method "grow" of "root" is called
      Then the property "seen" of "root" is "<places>"
      And the property "places" of "root" is "<places>"

      Examples:
        | kind   | size   | props      | handler                 | places              |
        | Row    | width  | padding: 0 | onImplicitWidthChanged  | 0,0 17,0 44,0 54x20 |
        | Row    | height | padding: 0 | onImplicitHeightChanged | 0,0 17,0 44,0 54x20 |
        | Column | width  | padding: 0 | onImplicitWidthChanged  | 0,0 0,17 0,44 20x54 |
        | Column | height | padding: 0 | onImplicitHeightChanged | 0,0 0,17 0,44 20x54 |
        | Grid   | width  | columns: 2 | onImplicitWidthChanged  | 0,0 17,0 0,27 37x37 |
        | Grid   | height | columns: 2 | onImplicitHeightChanged | 0,0 17,0 0,27 37x37 |
        | Flow   | width  | padding: 0 | onImplicitWidthChanged  | 0,0 17,0 44,0 54x20 |
        | Flow   | height | padding: 0 | onImplicitHeightChanged | 0,0 17,0 44,0 54x20 |

    @qt-parity
    Scenario Outline: A <kind> whose child is widened by the handler of its implicit <size>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string seen
          property string places: [a, b, c].map(i => i.x + "," + i.y).join(" ") + " " + box.implicitWidth + "x" + box.implicitHeight
          function grow() { b.implicitWidth = 20; b.implicitHeight = 20; box.go = true; box.forceLayout() }
          <kind> {
            id: box
            <props>
            property bool go
            <handler>: if (go) {
              go = false
              b.width = 40
              forceLayout()
              root.seen = root.places
            }
            Item { id: a; implicitWidth: 10; implicitHeight: 10 }
            Item { id: b; implicitWidth: 10; implicitHeight: 10 }
            Item { id: c; implicitWidth: 10; implicitHeight: 10 }
          }
        }
        """
      When the method "grow" of "root" is called
      Then the property "seen" of "root" is "<places>"
      And the property "places" of "root" is "<places>"

      Examples:
        | kind   | size   | props      | handler                 | places              |
        | Row    | width  | padding: 0 | onImplicitWidthChanged  | 0,0 10,0 50,0 60x20 |
        | Row    | height | padding: 0 | onImplicitHeightChanged | 0,0 10,0 50,0 60x20 |
        | Column | width  | padding: 0 | onImplicitWidthChanged  | 0,0 0,10 0,30 40x40 |
        | Column | height | padding: 0 | onImplicitHeightChanged | 0,0 0,10 0,30 40x40 |
        | Grid   | width  | columns: 2 | onImplicitWidthChanged  | 0,0 10,0 0,20 50x30 |
        | Grid   | height | columns: 2 | onImplicitHeightChanged | 0,0 10,0 0,20 50x30 |
        | Flow   | width  | padding: 0 | onImplicitWidthChanged  | 0,0 10,0 50,0 60x20 |
        | Flow   | height | padding: 0 | onImplicitHeightChanged | 0,0 10,0 50,0 60x20 |

  Rule: A box of Ljós's API

    @ljos-only
    Scenario Outline: A Ljós <kind> given a new spacing by the handler of its implicit <size>
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Item {
          id: root
          objectName: "root"
          property string seen
          property string places: [a, b, c].map((i: Item) => `${i.x},${i.y}`).join(" ") + ` ${box.implicitWidth}x${box.implicitHeight}`
          function grow() { b.implicitWidth = 20; b.implicitHeight = 20; box.go = true; box.forceLayout() }
          <kind> {
            id: box
            <props>
            property bool go
            <handler>: if (go) {
              go = false
              spacing = 7
              forceLayout()
              root.seen = root.places
            }
            Item { id: a; implicitWidth: 10; implicitHeight: 10 }
            Item { id: b; implicitWidth: 10; implicitHeight: 10 }
            Item { id: c; implicitWidth: 10; implicitHeight: 10 }
          }
        }
        """
      When the method "grow" of "root" is called
      Then the property "seen" of "root" is "<places>"
      And the property "places" of "root" is "<places>"

      Examples:
        | kind   | size   | props      | handler                 | places              |
        | Row    | width  | padding: 0 | onImplicitWidthChanged  | 0,0 17,0 44,0 54x20 |
        | Row    | height | padding: 0 | onImplicitHeightChanged | 0,0 17,0 44,0 54x20 |
        | Column | width  | padding: 0 | onImplicitWidthChanged  | 0,0 0,17 0,44 20x54 |
        | Column | height | padding: 0 | onImplicitHeightChanged | 0,0 0,17 0,44 20x54 |
        | Grid   | width  | columns: 2 | onImplicitWidthChanged  | 0,0 17,0 0,27 37x37 |
        | Grid   | height | columns: 2 | onImplicitHeightChanged | 0,0 17,0 0,27 37x37 |
        | Flow   | width  | padding: 0 | onImplicitWidthChanged  | 0,0 17,0 44,0 54x20 |
        | Flow   | height | padding: 0 | onImplicitHeightChanged | 0,0 17,0 44,0 54x20 |

    @ljos-only
    Scenario Outline: A Ljós <kind> whose child is widened by the handler of its implicit <size>
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Item {
          id: root
          objectName: "root"
          property string seen
          property string places: [a, b, c].map((i: Item) => `${i.x},${i.y}`).join(" ") + ` ${box.implicitWidth}x${box.implicitHeight}`
          function grow() { b.implicitWidth = 20; b.implicitHeight = 20; box.go = true; box.forceLayout() }
          <kind> {
            id: box
            <props>
            property bool go
            <handler>: if (go) {
              go = false
              b.implicitWidth = 40
              forceLayout()
              root.seen = root.places
            }
            Item { id: a; implicitWidth: 10; implicitHeight: 10 }
            Item { id: b; implicitWidth: 10; implicitHeight: 10 }
            Item { id: c; implicitWidth: 10; implicitHeight: 10 }
          }
        }
        """
      When the method "grow" of "root" is called
      Then the property "seen" of "root" is "<places>"
      And the property "places" of "root" is "<places>"

      Examples:
        | kind   | size   | props      | handler                 | places              |
        | Row    | width  | padding: 0 | onImplicitWidthChanged  | 0,0 10,0 50,0 60x20 |
        | Row    | height | padding: 0 | onImplicitHeightChanged | 0,0 10,0 50,0 60x20 |
        | Column | width  | padding: 0 | onImplicitWidthChanged  | 0,0 0,10 0,30 40x40 |
        | Column | height | padding: 0 | onImplicitHeightChanged | 0,0 0,10 0,30 40x40 |
        | Grid   | width  | columns: 2 | onImplicitWidthChanged  | 0,0 10,0 0,20 50x30 |
        | Grid   | height | columns: 2 | onImplicitHeightChanged | 0,0 10,0 0,20 50x30 |
        | Flow   | width  | padding: 0 | onImplicitWidthChanged  | 0,0 10,0 50,0 60x20 |
        | Flow   | height | padding: 0 | onImplicitHeightChanged | 0,0 10,0 50,0 60x20 |
