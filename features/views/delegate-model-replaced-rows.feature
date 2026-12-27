# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html#model-prop
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#currentIndex-prop
#   https://doc.qt.io/qt-6/qml-qtquick-pathview.html#currentIndex-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQml.Models.DelegateModel.model
Feature: What a view's current row is after its DelegateModel was given another model
  The first of the new rows is current. A list and a grid tell it, and how many rows there
  are, once and when the rows are laid out; a path tells it at once.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        id: root; objectName: "root"; width: 200; height: 100
        property string told; property string seen
        Component { id: cell; Item { width: 20; height: 20 } }
        DelegateModel { id: a; model: 4; delegate: cell }
        DelegateModel { id: b; model: 4; delegate: cell }
        DelegateModel { id: c; model: 4; delegate: cell }
        ListView { id: list; objectName: "list"; width: 99; height: 99; model: a
          onCurrentIndexChanged: root.told += currentIndex + ";"; onCountChanged: root.told += count + " rows;" }
        GridView { id: grid; objectName: "grid"; width: 99; height: 99; model: b; cellWidth: 33; cellHeight: 33
          onCurrentIndexChanged: root.told += currentIndex + ";"; onCountChanged: root.told += count + " rows;" }
        PathView { id: path; objectName: "path"; width: 99; height: 99; model: c
          path: Path { startX: 0; startY: 50; PathLine { x: 99; y: 50 } } }
        function give(name, model) {
          const v = { list, grid, path }[name]; told = ""; v.model.model = model; seen = v.currentIndex + " of " + v.count
        }
      }
      """

  Scenario Outline: A <view> over a DelegateModel given <model>
    When 50 milliseconds pass
    And the property "currentIndex" of "<view>" is set to 2
    And the method "give" of "root" is called with "<view>", <model>
    Then the property "seen" of "root" is "<at once>"
    When 50 milliseconds pass
    Then the property "currentIndex" of "<view>" is <index>
    And the property "told" of "root" is "<told>"

    Examples:
      | view | model           | at once | index | told       |
      | list | 6               | 2 of 6  | 0     | 0;6 rows;  |
      | grid | 6               | 2 of 6  | 0     | 0;6 rows;  |
      | list | ["x", "y"]      | 2 of 2  | 0     | 0;2 rows;  |
      | grid | ["x", "y"]      | 2 of 2  | 0     | 0;2 rows;  |
      | list | [1, 2, 3, 4]    | 2 of 4  | 0     | 0;         |
      | list | []              | 2 of 0  | -1    | -1;0 rows; |
      | grid | []              | 2 of 0  | -1    | -1;0 rows; |
      | path | 6               | 0 of 6  | 0     |            |
      | path | ["x", "y"]      | 0 of 2  | 0     |            |
      | path | []              | 0 of 0  | 0     |            |
