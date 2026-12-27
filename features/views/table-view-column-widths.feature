# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#columnWidthProvider-prop
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#syncView-prop
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: What a TableView asks its columnWidthProvider
  The columnWidthProvider is asked for the columns that come into sight,
  not for every one of the model's, before a column has cells and again
  when it has, so it may go by implicitColumnWidth. What it said is kept
  until forceLayout: it is asked again then, when it is another function,
  when a column is given an explicit width, and when rows or columns come,
  go or move. A view synced across has the widths it said, also for the
  columns the table itself does not show; without a provider, and while
  the table has no rows, it goes by its own cells.

  Background:
    Given the file "Wide.qml":
      """qml
      import QtQuick; import Qt.labs.qmlmodels
      Item {
        id: root; objectName: "root"; width: 700; height: 200; property string out: ""
        property var asked: []; property int wide: 50; property alias tv: tv; property alias tm: tm
        property var gives: c => wide; property var row: ({ a: 0, b: 0, c: 0, d: 0, e: 0, f: 0, g: 0, h: 0 })
        component Columns: TableModel {
          TableModelColumn { display: "a" } TableModelColumn { display: "b" } TableModelColumn { display: "c" } TableModelColumn { display: "d" }
          TableModelColumn { display: "e" } TableModelColumn { display: "f" } TableModelColumn { display: "g" } TableModelColumn { display: "h" }
        }
        TableView {
          id: tv; width: 100; height: 100
          columnWidthProvider: c => { root.asked.push(c); return root.gives(c) }
          delegate: Item { required property int column; implicitWidth: 30 + column * 5; implicitHeight: 20 }
          model: Columns { id: tm; rows: Array(8).fill(root.row) }
        }
        // Whether columns first to last were asked for, and none more than one after them.
        function saw(first, last) { const a = asked; asked = []; for (let c = first; c <= last; c++) { if (!a.includes(c)) return "not " + c } return a.every(c => c <= last + 1) }
        function widths(v) { return [0, 1, 2, 3].map(c => { const i = v.itemAtCell(Qt.point(c, 0)); return i ? i.x + "+" + i.width : "-" }).join(" ") }
      }
      """

  Scenario: It is asked for the columns that come into sight, once
    Given the QML:
      """qml
      import QtQuick
      Wide {
        function start() { out = saw(0, 1) }
        function on() { tv.contentX = 60 } function further() { out = saw(3, 3) }
        function within() { tv.contentX = 70; tv.contentY = 30 } function nothing() { out = asked.length }
      }
      """
    When 50 milliseconds pass
    And the method "start" of "root" is called
    Then the property "out" of "root" is "true"
    When the method "on" of "root" is called
    And 50 milliseconds pass
    And the method "further" of "root" is called
    Then the property "out" of "root" is "true"
    When the method "within" of "root" is called
    And 50 milliseconds pass
    And the method "nothing" of "root" is called
    Then the property "out" of "root" is "0"

  Scenario: A width it gives now shows with the next forceLayout
    Given the QML:
      """qml
      import QtQuick
      Wide {
        function other() { wide = 80; tv.contentX = 10 }
        function force() { tv.contentX = 0; tv.forceLayout() }
        function go() { out = [0, 1].map(c => tv.columnWidth(c)).join(" ") }
      }
      """
    When 50 milliseconds pass
    And the method "other" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "50 50"
    When the method "force" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "80 80"

  Scenario Outline: It is <asked> when <what>
    Given the QML:
      """qml
      import QtQuick
      Wide {
        function change() { asked = []; <change> }
        function go() { out = asked.length === 0 ? "not asked" : saw(0, 1) === true ? "asked again" : "asked otherwise: " + asked }
      }
      """
    When 50 milliseconds pass
    And the method "change" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "<asked>"

    Examples:
      | asked       | what                               | change                                                       |
      | asked again | the view is laid out by force      | tv.forceLayout()                                             |
      | asked again | a column is given a width          | tv.setColumnWidth(5, 90)                                     |
      | asked again | the explicit widths are taken away | tv.setColumnWidth(5, 90); asked = []; tv.clearColumnWidths() |
      | asked again | a row comes at the end             | tm.appendRow(row)                                            |
      | asked again | a row goes                         | tm.removeRow(0)                                              |
      | asked again | a row moves                        | tm.moveRow(0, 1, 1)                                          |
      | asked again | a column moves                     | tv.moveColumn(0, 1)                                          |
      | not asked   | what a cell shows changes          | tm.setData(tm.index(0, 0), "display", 7)                     |

  Scenario: Another function is asked anew
    Given the QML:
      """qml
      import QtQuick
      Wide {
        function other() { tv.columnWidthProvider = c => 70 } function none() { tv.columnWidthProvider = undefined }
        function go() { out = [0, 1].map(c => tv.columnWidth(c)).join(" ") }
      }
      """
    When 50 milliseconds pass
    And the method "other" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "70 70"
    When the method "none" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "30 35"

  Scenario Outline: It may go by the <what> width
    Given the QML:
      """qml
      import QtQuick
      Wide { gives: c => tv.<what>ColumnWidth(c); function set() { tv.setColumnWidth(1, 60) } function go() { out = widths(tv) } }
      """
    When 50 milliseconds pass
    And the method "set" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | what     | out                |
      | implicit | 0+30 30+35 65+40 - |
      | explicit | 0+30 30+60 90+40 - |

  Scenario Outline: A header of a table <which> is laid out by <what>
    Given the QML:
      """qml
      import QtQuick
      Wide {
        TableView {
          id: header; y: 100; width: <wide>; height: 20; syncView: tv; syncDirection: Qt.Horizontal
          delegate: Item { implicitWidth: 33; implicitHeight: 20 }
          model: Wide.Columns { rows: [row] }
        }
        <given>
        function go() { out = header.leftColumn + " " + header.rightColumn + " " + widths(header) }
      }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | which                       | what          | wide | given                                                                     | out                         |
      | without rows                | the provider  | 100  | Component.onCompleted: tm.clear()                                         | 0 1 0+50 50+50 - -          |
      | without rows and a provider | its own cells | 60   | Component.onCompleted: { tm.clear(); tv.columnWidthProvider = undefined } | 0 1 0+33 33+33 - -          |
      | narrower than it            | the provider  | 200  | gives: c => 20 + c * 20                                                   | 0 3 0+20 20+40 60+60 120+80 |

  # Qt keeps the guess of its first look until forceLayout.
  @ljos-only
  Scenario: The contentWidth is guessed by the columns known, better as the view moves
    Given the QML:
      """qml
      import QtQuick
      Wide { gives: c => c < 2 ? 50 : 100; function end() { tv.contentX = 600 } function go() { out = tv.contentWidth } }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "400"
    When the method "end" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "700"
