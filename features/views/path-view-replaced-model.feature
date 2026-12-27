# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-pathview.html#currentIndex-prop
#   https://doc.qt.io/qt-6/qml-qtquick-pathview.html#model-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQuick.PathView.model
Feature: What a path's current row is when its model is another or loses every row
  The first row is current, and 0 is the number it has also while there are no rows.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"; width: 200; height: 100
        property string told; property string seen
        ListModel { id: rows; ListElement { n: 0 } ListElement { n: 1 } ListElement { n: 2 } ListElement { n: 3 } }
        PathView { id: path; objectName: "path"; width: 99; height: 99; model: rows
          path: Path { startX: 0; startY: 50; PathLine { x: 99; y: 50 } } delegate: Item { width: 20; height: 20 }
          onCurrentIndexChanged: root.told += currentIndex + ";" }
        function look() { seen = `${path.currentIndex} of ${path.count}, ${path.currentItem ? "an item" : "no item"}, ${path.offset}` }
        function give(model) { told = ""; path.model = model; look() }
        function clear() { told = ""; rows.clear(); look() }
        function refill() { told = ""; rows.clear(); rows.append({ n: 5 }); rows.append({ n: 6 }); look() }
      }
      """
    When 50 milliseconds pass
    And the property "currentIndex" of "path" is set to 2
    And 400 milliseconds pass

  Scenario Outline: The model becomes <model>
    When the method "give" of "root" is called with <model>
    Then the property "told" of "root" is "0;"
    And the property "currentIndex" of "path" is 0
    When 50 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | model      | seen               |
      | 6          | 0 of 6, an item, 0 |
      | ["x", "y"] | 0 of 2, an item, 0 |
      | []         | 0 of 0, no item, 0 |
      | null       | 0 of 0, no item, 0 |

  Scenario Outline: The rows are <change>
    When the method "<method>" of "root" is called
    Then the property "told" of "root" is "0;"
    And the property "currentIndex" of "path" is 0
    When 50 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | change                        | method | seen               |
      | cleared                       | clear  | 0 of 0, no item, 0 |
      | cleared and others are put in | refill | 0 of 2, an item, 0 |
