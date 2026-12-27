# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#delegate-prop
#   https://doc.qt.io/qt-6/qml-qt-labs-qmlmodels-delegatechooser.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A cell of a TableView whose delegate cannot be made is as large as one without a size
  A delegate may fail, as one with a required property that nothing gives
  does, and a DelegateChooser may have no choice for a cell. The cell keeps
  its place: it counts as 50 wide and tall, as one whose delegate has no
  implicit size, so its row and column are in sight and the cells beside it
  and after it are shown. (Issue 1971.)

  Background:
    Given the file "Cells.qml":
      """qml
      import QtQuick
      import Qt.labs.qmlmodels
      Item {
        id: root; objectName: "root"; width: 400; height: 400
        property string out: ""; property alias view: view
        property Component cell: Item { implicitWidth: 100; implicitHeight: 20 }
        property Component failing: Item { implicitWidth: 100; implicitHeight: 20; required property int nope }
        TableModel {
          id: letters
          TableModelColumn { display: "a" } TableModelColumn { display: "a" } TableModelColumn { display: "a" }
          rows: Array.from({ length: 20 }, () => ({ a: 0 }))
        }
        TableView { id: view; width: 400; height: 60; model: letters }
        function place(c, r) { const o = view.itemAtCell(Qt.point(c, r)); return o ? [o.x, o.y, o.width, o.height].join(",") : "none" }
        function sight() { return [view.topRow, view.bottomRow, view.leftColumn, view.rightColumn].join(" ") + " of " + view.contentWidth + "x" + view.contentHeight }
        function seen() { out = sight() }
        function change() { view.delegate = cell }
      }
      """

  Scenario Outline: A chooser with no choice for <what>
    Given the QML:
      """qml
      import QtQuick
      import Qt.labs.qmlmodels
      Cells {
        id: top
        TableModel {
          id: kinds
          TableModelColumn { display: "a" } TableModelColumn { display: "b" } TableModelColumn { display: "c" }
          rows: Array.from({ length: 20 }, (_, r) => ({ a: kind(r, 0), b: kind(r, 1), c: kind(r, 2) }))
        }
        function kind(r, c) { return <none> ? "none" : "cell" }
        view.model: kinds
        view.delegate: DelegateChooser {
          role: "display"
          DelegateChoice { roleValue: "cell"; Item { implicitWidth: 100; implicitHeight: 20 } }
        }
        function look() { out = sight() + ": " + place(<cell>) }
      }
      """
    When 50 milliseconds pass
    And the method "look" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | what            | none               | cell | out                                 |
      | row 0           | r === 0            | 1, 1 | 0 1 0 2 of 300x700: 100,50,100,20   |
      | row 1           | r === 1            | 1, 0 | 0 1 0 2 of 300x700: 100,0,100,20    |
      | column 0        | c === 0            | 1, 0 | 0 1 0 2 of 250x1000: 50,0,100,50    |
      | column 1        | c === 1            | 2, 1 | 0 1 0 2 of 250x1000: 150,50,100,50  |
      | the first cell  | r === 0 && c === 0 | 1, 0 | 0 1 0 2 of 300x700: 100,0,100,50    |

  Scenario Outline: Every cell fails, <what>
    Given the QML:
      """qml
      import QtQuick
      Cells { view.delegate: failing; <view> }
      """
    When 50 milliseconds pass
    And the method "seen" of "root" is called
    Then the property "out" of "root" is "<out>"
    When the method "change" of "root" is called
    And 50 milliseconds pass
    And the method "seen" of "root" is called
    Then the property "out" of "root" is "<then>"

    Examples:
      | what                       | view                                                                    | out                 | then                |
      | and has no size            | view.rowSpacing: 0                                                      | 0 1 0 2 of 150x1000 | 0 2 0 2 of 300x400  |
      | and the providers have one | view.rowHeightProvider: r => 30; view.columnWidthProvider: c => 90      | 0 1 0 2 of 270x600  | 0 1 0 2 of 270x600  |
