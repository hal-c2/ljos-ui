# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#currentIndex-prop
#   https://doc.qt.io/qt-6/qml-qtqml-models-listmodel.html#move-method
#   https://doc.qt.io/qt-6/qml-qtqml-models-listmodel.html#clear-method
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: What a view's current row is after a script changed the rows
  The current row stays current wherever the rows are moved to, and the first one is current
  where all of them are taken. Its number and the number of rows are told when the rows are
  laid out: what a script changes and changes back within a turn is not told at all. The number
  a script gives after it changed the rows is one of the rows as they are then.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"; width: 200; height: 100
        property string seen; property string toldAtOnce
        ListModel { id: rows; Component.onCompleted: root.fill(4, "a") }
        ListView { id: list; objectName: "list"; width: 99; height: 99; model: rows; delegate: cell; property string told
          onCurrentIndexChanged: told += currentIndex + ";"; onCountChanged: told += count + " rows;" }
        GridView { id: grid; objectName: "grid"; width: 99; height: 99; model: rows; delegate: cell; property string told
          cellWidth: 33; cellHeight: 33
          onCurrentIndexChanged: told += currentIndex + ";"; onCountChanged: told += count + " rows;" }
        Component { id: cell; Item { width: 30; height: 30; property string row: n } }
        function fill(count, name) { for (let i = 0; i < count; i++) rows.append({ n: name + i }) }
        function choose(row) { list.currentIndex = row; grid.currentIndex = row }
        function change(name, steps) {
          const v = name === "list" ? list : grid; v.told = ""
          for (const [method, ...args] of steps) { (["fill", "choose"].includes(method) ? root : rows)[method](...args) }
          seen = `${v.currentIndex} ${v.currentItem?.row ?? "none"}`; toldAtOnce = v.told
        }
      }
      """

  Scenario Outline: The current row of a <view> after <change>
    When the property "currentIndex" of "<view>" is set to 1
    And the method "change" of "root" is called with "<view>", <steps>
    Then the property "seen" of "root" is "<at once>"
    And the property "toldAtOnce" of "root" is ""
    When 50 milliseconds pass
    Then the property "currentIndex" of "<view>" is <index>
    And the property "told" of "<view>" is "<told>"

    Examples:
      | view | change                            | steps                                             | at once | index | told      |
      | list | it is moved on                    | [["move", 1, 3, 1]]                               | 1 a1    | 3     | 3;        |
      | grid | it is moved on                    | [["move", 1, 3, 1]]                               | 1 a1    | 3     | 3;        |
      | list | it is moved back                  | [["move", 1, 0, 1]]                               | 1 a1    | 0     | 0;        |
      | list | a row is moved over it            | [["move", 0, 3, 1]]                               | 1 a1    | 0     | 0;        |
      | list | it is moved there and back        | [["move", 1, 3, 1], ["move", 3, 1, 1]]            | 1 a1    | 1     |           |
      | grid | it is moved there and back        | [["move", 1, 3, 1], ["move", 3, 1, 1]]            | 1 a1    | 1     |           |
      | list | it is moved and another put first | [["move", 1, 3, 1], ["insert", 0, {"n": "z"}]]    | 1 a1    | 4     | 4;5 rows; |
      | list | the first is taken and put back   | [["remove", 0], ["insert", 0, {"n": "z"}]]        | 1 a1    | 1     |           |
      | grid | the first is taken and put back   | [["remove", 0], ["insert", 0, {"n": "z"}]]        | 1 a1    | 1     |           |
      | list | the first is taken and one added  | [["remove", 0], ["append", {"n": "z"}]]           | 1 a1    | 0     | 0;        |
      | grid | the first is taken and one added  | [["remove", 0], ["append", {"n": "z"}]]           | 1 a1    | 0     | 0;        |
      | list | one is put first, another taken   | [["insert", 0, {"n": "z"}], ["remove", 3]]        | 1 a1    | 2     | 2;        |

  Scenario Outline: The current row of a <view> chosen again after <change>
    When the property "currentIndex" of "<view>" is set to 1
    And the method "change" of "root" is called with "<view>", [<step>, ["choose", 1]]
    And 50 milliseconds pass
    Then the property "currentIndex" of "<view>" is 1
    And the property "currentItem.row" of "<view>" is "<row>"

    Examples:
      | view | change                 | step                      | row |
      | list | another is put first   | ["insert", 0, {"n": "z"}] | a0  |
      | grid | another is put first   | ["insert", 0, {"n": "z"}] | a0  |
      | list | the first is taken     | ["remove", 0]             | a2  |
      | grid | the first is taken     | ["remove", 0]             | a2  |
      | list | the first is moved on  | ["move", 0, 3, 1]         | a2  |
      | grid | the first is moved on  | ["move", 0, 3, 1]         | a2  |
      | list | it is moved to the end | ["move", 1, 3, 1]         | a2  |
      | grid | it is moved to the end | ["move", 1, 3, 1]         | a2  |

  Scenario Outline: The first row of a <view> is current after <change>
    When the property "currentIndex" of "<view>" is set to 1
    And the method "change" of "root" is called with "<view>", <steps>
    Then the property "toldAtOnce" of "root" is ""
    When 50 milliseconds pass
    Then the property "currentIndex" of "<view>" is <index>
    And the property "told" of "<view>" is "<told>"

    Examples:
      | view | change                 | steps                         | index | told       |
      | list | all make way for as many | [["clear"], ["fill", 4, "b"]] | 0     | 0;         |
      | grid | all make way for as many | [["clear"], ["fill", 4, "b"]] | 0     | 0;         |
      | list | all make way for more    | [["clear"], ["fill", 6, "b"]] | 0     | 0;6 rows;  |
      | grid | all make way for more    | [["clear"], ["fill", 6, "b"]] | 0     | 0;6 rows;  |

  Scenario Outline: No row of a <view> is current after all are taken, and the first of the next ones is
    When the property "currentIndex" of "<view>" is set to 1
    And the method "change" of "root" is called with "<view>", [["clear"]]
    Then the property "toldAtOnce" of "root" is ""
    When 50 milliseconds pass
    Then the property "told" of "<view>" is "-1;0 rows;"
    When the method "change" of "root" is called with "<view>", [["fill", 3, "b"]]
    And 50 milliseconds pass
    Then the property "currentIndex" of "<view>" is 0
    And the property "told" of "<view>" is "0;3 rows;"

    Examples:
      | view |
      | list |
      | grid |
