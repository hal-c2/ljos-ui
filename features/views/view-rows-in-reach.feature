# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html (currentIndex, itemAtIndex, itemAt, indexAt, forceLayout)
#   https://doc.qt.io/qt-6/qml-qtquick-gridview.html (currentIndex, itemAtIndex, itemAt, indexAt, forceLayout)
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQuick.ListView @api-QtQuick.GridView
Feature: What a view answers for a row
  A view answers for the rows it has laid out. Its current row has a delegate wherever the view is, as `currentItem`.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 200
        property string found
        component Row: Item { width: 30; height: 20 }
        ListView { id: list; objectName: "list"; width: 90; height: 100; cacheBuffer: 0; model: 60; delegate: Row {} }
        GridView {
          id: grid; objectName: "grid"; x: 100; width: 30; height: 100; cacheBuffer: 0
          cellWidth: 30; cellHeight: 20; model: 60; delegate: Row {}
        }
        function look(name, row) {
          const view = name === "list" ? list : grid, y = row * 20 + 5
          found = [view.itemAtIndex(row) !== null, view.itemAt(5, y) !== null, view.indexAt(5, y), view.currentItem !== null].join(" ")
        }
        function heights(name) {
          const view = name === "list" ? list : grid
          view.itemAtIndex(0).height = 50
          found = [0, 1, 2, 3].map(row => view.itemAtIndex(row).y).join(" ")
          view.forceLayout()
          found += " then " + [0, 1, 2, 3].map(row => view.itemAtIndex(row).y).join(" ")
        }
      }
      """
    When 50 milliseconds pass

  Scenario Outline: The current row of a <view> <where>
    When the property "currentIndex" of "<view>" is set to <current>
    And 500 milliseconds pass
    And the property "contentY" of "<view>" is set to <place>
    And 50 milliseconds pass
    And the method "look" of "root" is called with "<view>", <current>
    Then the property "found" of "root" is "<found>"

    Examples:
      | view | where                | current | place | found            |
      | list | in view              | 2       | 20    | true true 2 true |
      | grid | in view              | 2       | 20    | true true 2 true |
      | list | the view went past   | 0       | 300   | false false -1 true |
      | grid | the view went past   | 0       | 300   | false false -1 true |
      | list | the view is far from | 40      | 0     | false false -1 true |
      | grid | the view is far from | 40      | 0     | false false -1 true |

  Scenario Outline: A <view> that comes back to its current row answers for it again
    When the property "contentY" of "<view>" is set to 300
    And 50 milliseconds pass
    And the property "contentY" of "<view>" is set to 0
    And 50 milliseconds pass
    And the method "look" of "root" is called with "<view>", 0
    Then the property "found" of "root" is "true true 0 true"

    Examples:
      | view |
      | list |
      | grid |

  Scenario Outline: A <view> with no height has its current row
    When the property "height" of "<view>" is set to 0
    And 50 milliseconds pass
    And the method "look" of "root" is called with "<view>", 0
    Then the property "found" of "root" is "true true 0 true"

    Examples:
      | view |
      | list |
      | grid |

  # -1 says that no row is current, and a model that comes later says nothing
  # against it. Qt makes row 0 current then.
  @qt-diverges
  Scenario Outline: A <view> without a current row has none with another model either
    When the property "currentIndex" of "<view>" is set to -1
    And the property "model" of "<view>" is set to 7
    And 50 milliseconds pass
    Then the property "currentIndex" of "<view>" is -1
    And the property "currentItem" of "<view>" is null

    Examples:
      | view |
      | list |
      | grid |

  # Qt has the old places until the next frame or forceLayout().
  @qt-diverges
  Scenario: The rows after one that grows are in their new places at once
    When the method "heights" of "root" is called with "list"
    Then the property "found" of "root" is "0 50 70 90 then 0 50 70 90"

  Scenario: A cell that grows does not move the others
    When the method "heights" of "root" is called with "grid"
    Then the property "found" of "root" is "0 20 40 60 then 0 20 40 60"
