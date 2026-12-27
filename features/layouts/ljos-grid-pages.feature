# Sources:
#   docs/DIALECT.md §4.6 (Ljós's one arrangement), §4.14 (what lowers mechanically)
#   https://doc.qt.io/qt-6/qml-qtquick-layouts-gridlayout.html
#   https://doc.qt.io/qt-6/qml-qtquick-layouts-stacklayout.html
# Verified on Qt 6.11.2 (qml6, offscreen).
# Qt's `GridLayout` lowers to Ljós's `Grid`, with what Qt does by default written out: a spacing
# of 5 between columns and rows, and a child centred in its row. `StackLayout` lowers to `Pages`,
# which is the same native under the name of Ljós's API.

Feature: GridLayout lowers to Grid, and StackLayout to Pages
  A Qt file that lays its children out with a `GridLayout` runs, once
  migrated, as a `Grid` of Ljós's API that places and sizes them the same;
  one that shows one child at a time with a `StackLayout` runs as `Pages`.
  Where the pass cannot tell that the two agree, it keeps the file and says
  why.

  Rule: A Grid sizes its children as Qt's GridLayout does where their rules agree

    @qt-parity
    Scenario Outline: A GridLayout of two columns that fills
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        GridLayout {
          objectName: "grid"
          columns: 2
          width: 200; height: 100
          Rectangle { objectName: "a"; implicitWidth: 30; implicitHeight: 10; Layout.fillWidth: true }
          Rectangle { objectName: "b"; implicitWidth: 50; implicitHeight: 20 }
          Rectangle { objectName: "c"; implicitWidth: 30; implicitHeight: 10; Layout.fillHeight: true }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "<item>" is <x>
      And the property "y" of "<item>" is <y>
      And the property "width" of "<item>" is <width>
      And the property "height" of "<item>" is <height>
      And the property "implicitWidth" of "grid" is 85
      And the property "implicitHeight" of "grid" is 35

      Examples:
        | item | x   | y  | width | height |
        | a    | 0   | 5  | 145   | 10     |
        | b    | 150 | 0  | 50    | 20     |
        | c    | 0   | 25 | 30    | 75     |

    @ljos-only
    Scenario Outline: The same children in a Ljós Grid, as the pass writes it
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Grid { columnSpacing: 5; rowSpacing: 5;
          objectName: "grid"
          columns: 2
          width: 200; height: 100
          Rectangle { Layout.alignment: Align.VCenter; objectName: "a"; implicitWidth: 30; implicitHeight: 10; Layout.fillWidth: true }
          Rectangle { Layout.alignment: Align.VCenter; objectName: "b"; implicitWidth: 50; implicitHeight: 20 }
          Rectangle { Layout.alignment: Align.VCenter; objectName: "c"; implicitWidth: 30; implicitHeight: 10; Layout.fillHeight: true }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "<item>" is <x>
      And the property "y" of "<item>" is <y>
      And the property "width" of "<item>" is <width>
      And the property "height" of "<item>" is <height>
      And the property "implicitWidth" of "grid" is 85
      And the property "implicitHeight" of "grid" is 35

      Examples:
        | item | x   | y  | width | height |
        | a    | 0   | 5  | 145   | 10     |
        | b    | 150 | 0  | 50    | 20     |
        | c    | 0   | 25 | 30    | 75     |

    # Two children that fill share what is left by the sizes they ask for (qml6: 73 and 122).
    @qt-parity
    Scenario Outline: Two children of a GridLayout fill a row between them
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        GridLayout {
          columns: 2
          width: 200
          Rectangle { objectName: "a"; implicitWidth: 30; implicitHeight: 10; Layout.fillWidth: true }
          Rectangle { objectName: "b"; implicitWidth: 50; implicitHeight: 20; Layout.fillWidth: true }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "<item>" is <x>
      And the property "width" of "<item>" is <width>

      Examples:
        | item | x  | width |
        | a    | 0  | 73    |
        | b    | 78 | 122   |

    @ljos-only
    Scenario Outline: Two children of a Ljós Grid fill a row between them
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Grid { columnSpacing: 5; rowSpacing: 5;
          columns: 2
          width: 200
          Rectangle { Layout.alignment: Align.VCenter; objectName: "a"; implicitWidth: 30; implicitHeight: 10; Layout.fillWidth: true }
          Rectangle { Layout.alignment: Align.VCenter; objectName: "b"; implicitWidth: 50; implicitHeight: 20; Layout.fillWidth: true }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "<item>" is <x>
      And the property "width" of "<item>" is <width>

      Examples:
        | item | x  | width |
        | a    | 0  | 73    |
        | b    | 78 | 122   |

    # A top-to-bottom GridLayout reads `rows`, the count along its flow: a and b share the
    # first column, c starts the second.
    @qt-parity
    Scenario Outline: A top-to-bottom GridLayout of two rows that fills
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        GridLayout {
          objectName: "grid"
          flow: GridLayout.TopToBottom
          rows: 2
          width: 200; height: 100
          Rectangle { objectName: "a"; implicitWidth: 30; implicitHeight: 10; Layout.fillWidth: true }
          Rectangle { objectName: "b"; implicitWidth: 50; implicitHeight: 20 }
          Rectangle { objectName: "c"; implicitWidth: 30; implicitHeight: 10; Layout.fillHeight: true }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "<item>" is <x>
      And the property "y" of "<item>" is <y>
      And the property "width" of "<item>" is <width>
      And the property "height" of "<item>" is <height>
      And the property "implicitWidth" of "grid" is 85
      And the property "implicitHeight" of "grid" is 35

      Examples:
        | item | x   | y  | width | height |
        | a    | 0   | 33 | 165   | 10     |
        | b    | 0   | 80 | 50    | 20     |
        | c    | 170 | 0  | 30    | 75     |

    @ljos-only
    Scenario Outline: The same children in a top-to-bottom Ljós Grid, as the pass writes it
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Grid { columnSpacing: 5; rowSpacing: 5;
          objectName: "grid"
          flow: Grid.TopToBottom
          rows: 2
          width: 200; height: 100
          Rectangle { Layout.alignment: Align.VCenter; objectName: "a"; implicitWidth: 30; implicitHeight: 10; Layout.fillWidth: true }
          Rectangle { Layout.alignment: Align.VCenter; objectName: "b"; implicitWidth: 50; implicitHeight: 20 }
          Rectangle { Layout.alignment: Align.VCenter; objectName: "c"; implicitWidth: 30; implicitHeight: 10; Layout.fillHeight: true }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "<item>" is <x>
      And the property "y" of "<item>" is <y>
      And the property "width" of "<item>" is <width>
      And the property "height" of "<item>" is <height>
      And the property "implicitWidth" of "grid" is 85
      And the property "implicitHeight" of "grid" is 35

      Examples:
        | item | x   | y  | width | height |
        | a    | 0   | 33 | 165   | 10     |
        | b    | 0   | 80 | 50    | 20     |
        | c    | 170 | 0  | 30    | 75     |

    # The count across a top-to-bottom flow is ignored: `columns: 2` still puts three children
    # in one column. The pass keeps such a file (DIALECT.md §4.14), so this has no Ljós Grid twin.
    @qt-parity
    Scenario Outline: A top-to-bottom GridLayout ignores its columns
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        GridLayout {
          flow: GridLayout.TopToBottom
          columns: 2
          Rectangle { objectName: "a"; implicitWidth: 30; implicitHeight: 10 }
          Rectangle { objectName: "b"; implicitWidth: 30; implicitHeight: 10 }
          Rectangle { objectName: "c"; implicitWidth: 30; implicitHeight: 10 }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "<item>" is <x>
      And the property "y" of "<item>" is <y>

      Examples:
        | item | x | y  |
        | a    | 0 | 0  |
        | b    | 0 | 15 |
        | c    | 0 | 30 |

    # qml6: with no child to fill them, a GridLayout larger than its children widens every column
    # and row by the size it asks for, 30:40:30 across, and centres a child in its row.
    @qt-parity
    Scenario Outline: A GridLayout larger than its children spreads the room over its cells
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        GridLayout {
          objectName: "grid"
          width: 300; height: 120
          columns: 3
          rowSpacing: 2; columnSpacing: 5
          Rectangle { objectName: "a"; width: 40; height: 10; Layout.row: 1; Layout.column: 1 }
          Rectangle { objectName: "b"; width: 20; height: 20 }
          Rectangle { objectName: "c"; width: 30; height: 12 }
          Rectangle { objectName: "d"; width: 10; height: 8; Layout.column: 2 }
          Rectangle { objectName: "e"; width: 20; height: 30; Layout.rowSpan: 2 }
          Rectangle { objectName: "f"; width: 30; height: 6 }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "<item>" is <x>
      And the property "y" of "<item>" is <y>
      And the property "width" of "<item>" is <width>
      And the property "height" of "<item>" is <height>
      And the property "implicitWidth" of "grid" is 110
      And the property "implicitHeight" of "grid" is 62

      Examples:
        | item | x   | y  | width | height |
        | a    | 92  | 37 | 40    | 10     |
        | b    | 213 | 32 | 20    | 20     |
        | c    | 0   | 69 | 30    | 12     |
        | d    | 213 | 8  | 10    | 8      |
        | e    | 92  | 76 | 20    | 30     |
        | f    | 213 | 72 | 30    | 6      |

    @ljos-only
    Scenario Outline: A Ljós Grid told to spread shares the room as Qt's GridLayout does
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Grid { spread: true;
          objectName: "grid"
          width: 300; height: 120
          columns: 3
          rowSpacing: 2; columnSpacing: 5
          Rectangle { Layout.alignment: Align.VCenter; objectName: "a"; width: 40; height: 10; Layout.row: 1; Layout.column: 1 }
          Rectangle { Layout.alignment: Align.VCenter; objectName: "b"; width: 20; height: 20 }
          Rectangle { Layout.alignment: Align.VCenter; objectName: "c"; width: 30; height: 12 }
          Rectangle { Layout.alignment: Align.VCenter; objectName: "d"; width: 10; height: 8; Layout.column: 2 }
          Rectangle { Layout.alignment: Align.VCenter; objectName: "e"; width: 20; height: 30; Layout.rowSpan: 2 }
          Rectangle { Layout.alignment: Align.VCenter; objectName: "f"; width: 30; height: 6 }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "<item>" is <x>
      And the property "y" of "<item>" is <y>
      And the property "width" of "<item>" is <width>
      And the property "height" of "<item>" is <height>
      And the property "implicitWidth" of "grid" is 110
      And the property "implicitHeight" of "grid" is 62

      Examples:
        | item | x   | y  | width | height |
        | a    | 92  | 37 | 40    | 10     |
        | b    | 213 | 32 | 20    | 20     |
        | c    | 0   | 69 | 30    | 12     |
        | d    | 213 | 8  | 10    | 8      |
        | e    | 92  | 76 | 20    | 30     |
        | f    | 213 | 72 | 30    | 6      |

    # Without `spread`, a Grid keeps its children at its start, as a positioner does.
    @ljos-only
    Scenario: A Ljós Grid not told to spread leaves the room at the end
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Grid {
          width: 300; height: 120
          columns: 2
          Rectangle { objectName: "a"; implicitWidth: 30; implicitHeight: 10; Layout.preferredWidth: 30 }
          Rectangle { objectName: "b"; implicitWidth: 40; implicitHeight: 10; Layout.preferredWidth: 40 }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "b" is 30
      And the property "width" of "a" is 30

  Rule: Pages shows one child at a time, as StackLayout does

    # qml6: the hidden child keeps its implicit size; the shown one fills the layout.
    @qt-parity
    Scenario Outline: A StackLayout shows the child at its current index, at its size
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        StackLayout {
          objectName: "pages"
          width: 100; height: 50
          currentIndex: 1
          Rectangle { objectName: "a"; implicitWidth: 30; implicitHeight: 10 }
          Rectangle { objectName: "b"; implicitWidth: 40; implicitHeight: 20 }
        }
        """
      When 100 milliseconds pass
      Then the property "visible" of "<item>" is <visible>
      And the property "width" of "<item>" is <width>
      And the property "height" of "<item>" is <height>
      And the property "count" of "pages" is 2

      Examples:
        | item | visible | width | height |
        | a    | false   | 30    | 10     |
        | b    | true    | 100   | 50     |

    @ljos-only
    Scenario Outline: Pages shows the child at its current index, at its size
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Pages {
          objectName: "pages"
          width: 100; height: 50
          currentIndex: 1
          Rectangle { objectName: "a"; implicitWidth: 30; implicitHeight: 10 }
          Rectangle { objectName: "b"; implicitWidth: 40; implicitHeight: 20 }
        }
        """
      When 100 milliseconds pass
      Then the property "visible" of "<item>" is <visible>
      And the property "width" of "<item>" is <width>
      And the property "height" of "<item>" is <height>
      And the property "count" of "pages" is 2

      Examples:
        | item | visible | width | height |
        | a    | false   | 30    | 10     |
        | b    | true    | 100   | 50     |

  Rule: GridLayout and StackLayout are lowered where Ljós's types agree with them

    @ljos-only @headless
    Scenario: A file with a GridLayout and a StackLayout would be lowered, and draws the same
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          width: 200; height: 120; color: "white"
          GridLayout {
            x: 10; y: 10; columns: 2
            Rectangle { implicitWidth: 40; implicitHeight: 20; color: "#c03030" }
            Rectangle { implicitWidth: 30; implicitHeight: 30; color: "#30c030" }
            Rectangle { implicitWidth: 20; implicitHeight: 20; color: "#3030c0" }
          }
          StackLayout {
            x: 110; y: 10; width: 80; height: 60; currentIndex: 1
            Rectangle { color: "#c0c030" }
            Rectangle { color: "#30c0c0" }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        would lower ./Main.qml (14 edits)
        would rename ./Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

    @ljos-only @headless
    Scenario: A migrated GridLayout has Qt's spacing and centring written out
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          GridLayout {
            columns: 2
            Rectangle { implicitWidth: 10; implicitHeight: 10 }
            Rectangle { implicitWidth: 10; implicitHeight: 20; Layout.alignment: Qt.AlignRight }
          }
        }
        """
      When the author runs "ljos migrate . --write"
      Then the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Item {
          Grid {
            columnSpacing: 5
            rowSpacing: 5
            columns: 2
            Rectangle { Layout.alignment: Align.VCenter; implicitWidth: 10; implicitHeight: 10 }
            Rectangle { implicitWidth: 10; implicitHeight: 20; Layout.alignment: Align.Right | Align.VCenter }
          }
        }
        """

    @ljos-only @headless
    Scenario: A migrated StackLayout is Pages
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        StackLayout {
          currentIndex: 1
          Item { }
          Item { }
        }
        """
      When the author runs "ljos migrate . --write"
      Then the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Pages {
          currentIndex: 1
          Item { }
          Item { }
        }
        """

    # qml6: a GridLayout of `rows: 2` and the default left-to-right flow puts three children in
    # one row; Ljós's Grid would make two columns of them.
    @ljos-only @headless
    Scenario: A GridLayout whose rows its flow ignores is kept
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        GridLayout {
          rows: 2
          Rectangle { implicitWidth: 30; implicitHeight: 10 }
          Rectangle { implicitWidth: 30; implicitHeight: 10 }
          Rectangle { implicitWidth: 30; implicitHeight: 10 }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:4:3: `rows` of a `GridLayout` is ignored along a left-to-right flow, and Ljós's `Grid` would not ignore it
        1 files, 0 lowered, 1 kept
        """

    # Ljós's Grid places a child by its Layout.row, Layout.column and spans as Qt's GridLayout does,
    # so a child put in a cell of its own is lowered as it is written.
    @ljos-only @headless
    Scenario: A GridLayout whose children are put in cells of their own is lowered
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          width: 200; height: 120; color: "white"
          GridLayout {
            x: 10; y: 10
            columns: 3
            Rectangle { implicitWidth: 30; implicitHeight: 20; color: "#c03030"; Layout.row: 1; Layout.column: 2 }
            Rectangle { implicitWidth: 30; implicitHeight: 20; color: "#30a050"; Layout.row: 0; Layout.column: 0; Layout.columnSpan: 2; Layout.fillWidth: true }
            Rectangle { implicitWidth: 20; implicitHeight: 30; color: "#3030c0"; Layout.row: 2; Layout.column: 1; Layout.rowSpan: 1 }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "1 files, 1 lowered, 0 kept"
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

    # Room past the maximum of every child that fills is spread as room no child fills is.
    @ljos-only @headless
    Scenario: A GridLayout whose fillers all have a maximum is lowered to a Grid that spreads the rest
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          width: 300; height: 200; color: "white"
          GridLayout {
            width: 260; height: 170
            columns: 2
            Rectangle { implicitWidth: 20; implicitHeight: 12; color: "#c03030"; Layout.fillWidth: true; Layout.maximumWidth: 45; Layout.fillHeight: true; Layout.maximumHeight: 45 }
            Rectangle { implicitWidth: 20; implicitHeight: 12; color: "#30a050"; Layout.fillWidth: true; Layout.maximumWidth: 60 }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "1 files, 1 lowered, 0 kept"
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

    # A GridLayout at the root of its file is sized by whatever uses it; Qt's spreads room no child
    # fills, which Ljós's Grid does once told to `spread`, so the file is lowered with it written.
    @ljos-only @headless
    Scenario: A GridLayout with room no child fills is lowered to a Grid that spreads it
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          width: 300; height: 120; color: "white"
          GridLayout {
            anchors.fill: parent
            columns: 3
            rowSpacing: 2; columnSpacing: 5
            Rectangle { width: 40; height: 10; color: "#c03030"; Layout.row: 1; Layout.column: 1 }
            Rectangle { width: 20; height: 20; color: "#30a050" }
            Rectangle { width: 30; height: 12; color: "#3030c0" }
            Rectangle { width: 10; height: 8; color: "#c0c030"; Layout.column: 2 }
            Rectangle { width: 20; height: 30; color: "#30c0c0"; Layout.rowSpan: 2 }
            Rectangle { width: 30; height: 6; color: "#c030c0" }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "1 files, 1 lowered, 0 kept"
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels
      When the author runs "ljos migrate . --write"
      Then the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Rectangle {
          width: 300; height: 120; fill: "white"
          Grid {
            spread: true
            anchors.fill: parent
            columns: 3
            rowSpacing: 2; columnSpacing: 5
            Rectangle { Layout.alignment: Align.VCenter; width: 40; height: 10; fill: "#c03030"; Layout.row: 1; Layout.column: 1 }
            Rectangle { Layout.alignment: Align.VCenter; width: 20; height: 20; fill: "#30a050" }
            Rectangle { Layout.alignment: Align.VCenter; width: 30; height: 12; fill: "#3030c0" }
            Rectangle { Layout.alignment: Align.VCenter; width: 10; height: 8; fill: "#c0c030"; Layout.column: 2 }
            Rectangle { Layout.alignment: Align.VCenter; width: 20; height: 30; fill: "#30c0c0"; Layout.rowSpan: 2 }
            Rectangle { Layout.alignment: Align.VCenter; width: 30; height: 6; fill: "#c030c0" }
          }
        }
        """

    # Ljós's Row, Column and Grid have a `spread` of their own: the file's would redeclare it, and
    # `spread: true` on a lowered Grid would bind the file's, so the room would not be shared.
    @ljos-only @headless
    Scenario Outline: A <qt> that declares its own spread keeps the file
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          width: 300; height: 120
          <qt> {
            property bool spread
            Rectangle { width: 40; height: 10 }
            Rectangle { width: 20; height: 20 }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:6:5: the layout declares a `spread` of its own, and Ljós's `<ljos>` would read it as its `spread`
        1 files, 0 lowered, 1 kept
        """
      When the author runs "ljos migrate . --write"
      Then the file "Main.qml" is:
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          width: 300; height: 120
          <qt> {
            property bool spread
            Rectangle { width: 40; height: 10 }
            Rectangle { width: 20; height: 20 }
          }
        }
        """

      Examples:
        | qt           | ljos   |
        | GridLayout   | Grid   |
        | RowLayout    | Row    |
        | ColumnLayout | Column |
        | Grid         | Grid   |
        | Row          | Row    |
        | Column       | Column |

    @ljos-only @headless
    Scenario: What a StackLayout attaches to its pages is read as Pages'
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        StackLayout {
          currentIndex: 1
          Item { id: first }
          Item {
            StackLayout.onIsCurrentItemChanged: console.log("current", StackLayout.isCurrentItem)
            Component.onCompleted: {
              console.log(StackLayout.index, StackLayout.isCurrentItem, first.StackLayout.isCurrentItem)
              parent.currentIndex = 0
              Qt.quit()
            }
          }
        }
        """
      When the author runs "ljos migrate --write ."
      And the author runs "ljos run Main.ljos --headless"
      Then the file "Main.ljos" mentions "Pages.onIsCurrentItemChanged"
      And the file "Main.ljos" mentions "first.Pages.isCurrentItem"
      And the command exits with status 0
      And the command's output mentions "1 true false"
      And the command's output mentions "current false"
