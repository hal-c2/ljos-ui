# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-row.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-column.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-grid.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-flow.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-text.html#implicitWidth-prop
#   docs/DIALECT.md (Ljós's own API: Ljos.Layout's Row, Column and Grid)
# Verified on Qt 6.12.1 (qml6, offscreen).
# Issue #1628: a script that changes a child's implicit size and calls `forceLayout()` on the next
# line measured the old size, as the width that follows the implicit width had not been told yet.

Feature: forceLayout() measures a size changed just before it
  A script that changes what a child's size comes from, and asks its
  positioner to lay out on the next line, reads the new places: the
  positioner measures the child's size as the change left it. That holds
  for an implicit width written there, one that follows a binding or an
  item inside the child, and a Text's new content.

  Rule: A positioner measures what the script changed

    @qt-parity
    Scenario Outline: A <kind> told to lay out measures an implicit width written before
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 400; height: 400
          property string seen: ""
          property int go: 0
          function grow() {
            first.implicitWidth = 40
            box.forceLayout()
            seen = box.width + " " + second.x + "," + second.y
          }
          onGoChanged: grow()
          <kind> {
            id: box
            Item { id: first; implicitWidth: 30; implicitHeight: 10 }
            Item { id: second; width: 5; height: 5 }
          }
        }
        """
      When <how>
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | kind   | how                                        | seen     |
        | Row    | the method "grow" of "root" is called      | 45 40,0  |
        | Column | the method "grow" of "root" is called      | 40 0,10  |
        | Grid   | the method "grow" of "root" is called      | 45 40,0  |
        | Flow   | the method "grow" of "root" is called      | 45 40,0  |
        | Row    | the property "go" of "root" is set to 1    | 45 40,0  |
        | Column | the property "go" of "root" is set to 1    | 40 0,10  |
        | Grid   | the property "go" of "root" is set to 1    | 45 40,0  |
        | Flow   | the property "go" of "root" is set to 1    | 45 40,0  |

    @qt-parity
    Scenario Outline: A <kind> told to lay out measures a size that follows what changed
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 400; height: 400
          property string seen: ""
          property real wide: 30
          function grow() {
            <change>
            box.forceLayout()
            seen = box.width + " " + second.x + "," + second.y
          }
          <kind> {
            id: box
            Item {
              implicitWidth: inner.width + root.wide - 30; implicitHeight: 10
              Item { id: inner; width: 30 }
            }
            Item { id: second; width: 5; height: 5 }
          }
        }
        """
      When the method "grow" of "root" is called
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | kind   | change          | seen    |
        | Row    | root.wide = 40  | 45 40,0 |
        | Column | root.wide = 40  | 40 0,10 |
        | Row    | inner.width = 40 | 45 40,0 |
        | Grid   | inner.width = 40 | 45 40,0 |
        | Flow   | inner.width = 40 | 45 40,0 |

    @qt-parity
    Scenario Outline: A <kind> told to lay out measures a text's new content
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 400; height: 400
          property string seen: ""
          function grow() {
            label.text = "a much longer line"
            box.forceLayout()
            seen = (second.x === label.implicitWidth || second.y === label.implicitHeight)
              + " " + (box.width >= label.implicitWidth)
          }
          <kind> {
            id: box
            Text { id: label; text: "ab" }
            Item { id: second; width: 5; height: 5 }
          }
        }
        """
      When the method "grow" of "root" is called
      Then the property "seen" of "root" is "true true"

      Examples:
        | kind   |
        | Row    |
        | Column |
        | Grid   |
        | Flow   |

    # Qt 6.12.1: inside the handler of the very property a binding reads, the binding still gives
    # the value it had (the handler runs before what follows it is told), so the old size is laid out.
    @qt-parity
    Scenario Outline: A <kind> told to lay out from the handler of the binding's own input
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 400; height: 400
          property string seen: ""
          property real wide: 30
          onWideChanged: {
            box.forceLayout()
            seen = box.width + " " + second.x + "," + second.y
          }
          <kind> {
            id: box
            Item { implicitWidth: root.wide; implicitHeight: 10 }
            Item { id: second; width: 5; height: 5 }
          }
        }
        """
      When the property "wide" of "root" is set to 40
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | kind   | seen    |
        | Row    | 35 30,0 |
        | Column | 30 0,10 |

    # The layouts of QtQuick.Layouts lay out at the next polish and have no forceLayout() to call
    # (Qt 6.12.1: a call is a TypeError); a positioner or box that holds one lays it out first.
    @qt-parity
    Scenario: The layouts of QtQuick.Layouts have no forceLayout()
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          id: root
          objectName: "root"
          property string seen: [row, column, grid, stack].map(l => typeof l.forceLayout).join(" ")
          RowLayout { id: row }
          ColumnLayout { id: column }
          GridLayout { id: grid }
          StackLayout { id: stack }
        }
        """
      Then the property "seen" of "root" is "undefined undefined undefined undefined"

  Rule: A box of Ljós's API measures what the script changed, however deep

    # Qt 6.12.1 lays out only the positioner asked: one nested in it keeps the size it had (a Row in
    # the Row gives "35 30,0"). Ljós lays the nested boxes out first, deepest first, so the size
    # read is the size after the change is applied.
    @ljos-only
    Scenario Outline: A Ljós <kind> told to lay out measures a change <where>
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Item {
          id: root
          objectName: "root"
          width: 400; height: 400
          property string seen: ""
          function grow() {
            inner.implicitWidth = 40
            box.forceLayout()
            seen = `${box.width} ${second.x},${second.y}`
          }
          <kind> {
            id: box
            <first>
            Item { id: second; width: 5; height: 5 }
          }
        }
        """
      When the method "grow" of "root" is called
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | kind   | where            | first                                                                              | seen    |
        | Row    | in a child       | Item { id: inner; implicitWidth: 30; implicitHeight: 10 }                          | 45 40,0 |
        | Column | in a child       | Item { id: inner; implicitWidth: 30; implicitHeight: 10 }                          | 40 0,10 |
        | Row    | in a nested box  | Column { Item { id: inner; implicitWidth: 30; implicitHeight: 10 } }               | 45 40,0 |
        | Column | two boxes deep   | Column { Row { Item { id: inner; implicitWidth: 30; implicitHeight: 10 } } }       | 40 0,10 |

    # Qt 6.12.1 lays out only the positioner asked, so the Column in the Row keeps the size it had
    # and `seen` is "35 30,0". Ljós lays the Column out first.
    @qt-diverges
    Scenario: A Qt Row told to lay out lays out a positioner nested in it first
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 400; height: 400
          property string seen: ""
          function grow() {
            inner.implicitWidth = 40
            box.forceLayout()
            seen = box.width + " " + second.x + "," + second.y
          }
          Row {
            id: box
            Column { Item { id: inner; implicitWidth: 30; implicitHeight: 10 } }
            Item { id: second; width: 5; height: 5 }
          }
        }
        """
      When the method "grow" of "root" is called
      Then the property "seen" of "root" is "45 40,0"

    # Qt 6.12.1 lays out only the positioner asked, so the Column in the Row keeps the size it had
    # when it was completed. Ljós lays the Column out first.
    @qt-diverges
    Scenario: A Row told to lay out as it is completed lays out a positioner nested in it first
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          width: 400; height: 400
          property string seen: ""
          Component.onCompleted: {
            inner.implicitWidth = 40
            box.forceLayout()
            seen = box.width + " " + second.x + "," + second.y
          }
          Row {
            id: box
            Column { Item { id: inner; implicitWidth: 30; implicitHeight: 10 } }
            Item { id: second; width: 5; height: 5 }
          }
        }
        """
      Then the property "seen" of "root" is "45 40,0"

    # Qt 6.12.1 lays out only the positioner asked, so the inner Row keeps the size it had both
    # times. Ljós lays the inner Row out first, both times.
    @qt-diverges
    Scenario: A Row told to lay out twice measures an item added to a nested one before the first
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 400; height: 400
          property string seen: ""
          Component { id: extra; Item { implicitWidth: 10; implicitHeight: 10 } }
          function grow() {
            const added = extra.createObject(nested)
            box.forceLayout()
            seen = "" + second.x
            added.implicitWidth = 50
            box.forceLayout()
            seen += " " + second.x
          }
          Row {
            id: box
            Row { id: nested; Item { implicitWidth: 30; implicitHeight: 10 } }
            Item { id: second; width: 5; height: 5 }
          }
        }
        """
      When the method "grow" of "root" is called
      Then the property "seen" of "root" is "40 80"
