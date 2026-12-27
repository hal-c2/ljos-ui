# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#model-prop
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#currentIndex-prop
#   https://doc.qt.io/qt-6/qml-qtquick-gridview.html#currentIndex-prop
#   https://doc.qt.io/qt-6/qml-qtquick-pathview.html#currentIndex-prop
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html#model-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: The first row is current when a view gets another model
  The rows of another model are other rows, so the number of the row that was current says
  nothing about them. The first one is current as soon as `model` is assigned, or none where
  there are no rows, and no other number is told on the way. A model that is equal to the one
  before is the same rows, and its current row stays.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"; width: 200; height: 100
        property string told; property string seen; property int wanted: 1; property int late: -1
        ListModel { id: rows; ListElement { n: 0 } ListElement { n: 1 } ListElement { n: 2 } }
        ListView { id: list; objectName: "list"; width: 99; height: 99; model: 40; currentIndex: 2; delegate: cell
          onCurrentIndexChanged: root.told += `${currentIndex} of ${count};`
          onModelChanged: { root.told += "model;"; if (root.late >= 0) currentIndex = root.late } }
        GridView { id: grid; objectName: "grid"; width: 99; height: 99; model: 40; currentIndex: 2; delegate: cell
          cellWidth: 33; cellHeight: 33; onCurrentIndexChanged: root.told += `${currentIndex} of ${count};`
          onModelChanged: { root.told += "model;"; if (root.late >= 0) currentIndex = root.late } }
        Component { id: cell; Item { width: 30; height: 30; property int row: index } }
        function view(name) { return name === "list" ? list : grid }
        function look(v) { seen = `${v.currentIndex} of ${v.count}, item ${v.currentItem?.row ?? "none"}` }
        function give(name, model) { const v = view(name); told = ""; v.model = model; look(v) }
        function giveRows(name) { give(name, rows) }
        function modelThenIndex(name) { const v = view(name); v.model = 4; v.currentIndex = 3; look(v) }
        function indexThenModel(name) { const v = view(name); v.currentIndex = 3; v.model = 5; look(v) }
        function bind(name) { view(name).currentIndex = Qt.binding(() => root.wanted) }
      }
      """

  Scenario Outline: A <view> given <model> has its first row current at once
    When the method "give" of "root" is called with "<view>", <model>
    Then the property "seen" of "root" is "<seen>"
    And the property "told" of "root" is "<told>"
    When 50 milliseconds pass
    Then the property "told" of "root" is "<told>"

    Examples:
      | view | model           | seen               | told           |
      | list | 4               | 0 of 4, item 0     | 0 of 4;model;  |
      | grid | 4               | 0 of 4, item 0     | 0 of 4;model;  |
      | list | ["a", "b"]      | 0 of 2, item 0     | 0 of 2;model;  |
      | grid | ["a", "b"]      | 0 of 2, item 0     | 0 of 2;model;  |
      | list | 0               | -1 of 0, item none | -1 of 0;model; |
      | grid | 0               | -1 of 0, item none | -1 of 0;model; |
      | list | []              | -1 of 0, item none | -1 of 0;model; |
      | grid | []              | -1 of 0, item none | -1 of 0;model; |
      | list | null            | -1 of 0, item none | -1 of 0;model; |
      | grid | null            | -1 of 0, item none | -1 of 0;model; |
      | list | 40              | 2 of 40, item 2    |                |
      | grid | 40              | 2 of 40, item 2    |                |

  Scenario Outline: A <view> given a ListModel has its first row current at once
    When the method "giveRows" of "root" is called with "<view>"
    Then the property "seen" of "root" is "0 of 3, item 0"
    And the property "told" of "root" is "0 of 3;model;"

    Examples:
      | view |
      | list |
      | grid |

  Scenario Outline: A <view> without rows has the first one current as soon as it is given some
    When the method "give" of "root" is called with "<view>", []
    And the method "give" of "root" is called with "<view>", 3
    Then the property "seen" of "root" is "0 of 3, item 0"
    And the property "told" of "root" is "0 of 3;model;"

    Examples:
      | view |
      | list |
      | grid |

  Scenario Outline: A <view> given an equal array keeps its current row
    When the method "give" of "root" is called with "<view>", ["a", "b", "c"]
    And the property "currentIndex" of "<view>" is set to 2
    And the method "give" of "root" is called with "<view>", ["a", "b", "c"]
    Then the property "seen" of "root" is "2 of 3, item 2"

    Examples:
      | view |
      | list |
      | grid |

  Scenario Outline: A <view> has the row its onModelChanged chooses
    When the property "late" of "root" is set to <row>
    And the method "give" of "root" is called with "<view>", 4
    Then the property "seen" of "root" is "<row> of 4, item <row>"
    When 50 milliseconds pass
    Then the property "told" of "root" is "0 of 4;model;<row> of 4;"

    Examples:
      | view | row |
      | list | 1   |
      | grid | 1   |
      | list | 2   |
      | grid | 2   |

  Scenario Outline: An index a script gives a <view> after its model stays, and one before does not
    When the method "modelThenIndex" of "root" is called with "<view>"
    Then the property "seen" of "root" is "3 of 4, item 3"
    When the method "indexThenModel" of "root" is called with "<view>"
    Then the property "seen" of "root" is "0 of 5, item 0"

    Examples:
      | view |
      | list |
      | grid |

  Scenario Outline: The bound index of a <view> is the first row's, and its binding stays
    When the method "bind" of "root" is called with "<view>"
    And the method "give" of "root" is called with "<view>", 4
    Then the property "seen" of "root" is "0 of 4, item 0"
    When the property "wanted" of "root" is set to 3
    Then the property "currentIndex" of "<view>" is 3

    Examples:
      | view |
      | list |
      | grid |

  Scenario Outline: A scrolled <view> is at its beginning with another model
    When the property "contentY" of "<view>" is set to 50
    And the method "give" of "root" is called with "<view>", 30
    And 50 milliseconds pass
    Then the property "contentY" of "<view>" is 0
    And the property "currentIndex" of "<view>" is 0

    Examples:
      | view |
      | list |
      | grid |
