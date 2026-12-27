# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#currentIndex-prop
#   https://doc.qt.io/qt-6/qml-qtquick-gridview.html#currentIndex-prop
#   https://doc.qt.io/qt-6/qml-qtquick-pathview.html#currentIndex-prop
#   https://doc.qt.io/qt-6/qml-qtqml-models-listmodel.html#clear-method
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: What a view's current row is while its model is empty and once it has rows again
  A list or a grid has no current row while its model has no rows, and the first one when
  there are rows again, whoever chose the row before. A model that is replaced says so at
  once, and the rows of a ListModel once they are laid out. A path says 0 all the while.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"; width: 200; height: 100
        property string seen; property string told
        ListModel { id: rows; ListElement { n: 0 } ListElement { n: 1 } ListElement { n: 2 } }
        ListView { id: list; objectName: "list"; width: 99; height: 99; model: 3; currentIndex: 1; delegate: cell
          onCurrentIndexChanged: root.tell(list) }
        GridView { id: grid; objectName: "grid"; width: 99; height: 99; model: 3; currentIndex: 1; delegate: cell
          onCurrentIndexChanged: root.tell(grid) }
        PathView { id: path; objectName: "path"; width: 99; height: 99; model: 3; currentIndex: 1; delegate: cell
          path: Path { startY: 50; PathLine { x: 99; y: 50 } } onCurrentIndexChanged: root.tell(path) }
        Component { id: cell; Item { width: 30; height: 20 } }
        property Item watched
        function tell(view) { if (view === watched) told += view.currentIndex + ";" }
        function watch(name) { watched = { list, grid, path }[name]; seen = told = "" }
        function give(model) { watched.model = model; seen += watched.currentIndex + ";" }
        function giveRows() { watched.model = rows; watched.currentIndex = 1; seen = told = "" }
        function clear() { rows.clear(); seen += watched.currentIndex + ";" }
        function append() { rows.append({ n: 3 }); rows.append({ n: 4 }); seen += watched.currentIndex + ";" }
        function look() { seen += watched.currentIndex + ";" }
        function swap(none, model) { give(none); give(model) }
      }
      """
    When 50 milliseconds pass

  Scenario Outline: A <view> given <none> and then <model> in one turn
    When the method "watch" of "root" is called with "<view>"
    And the method "swap" of "root" is called with <none>, <model>
    Then the property "seen" of "root" is "<seen>"
    And the property "told" of "root" is "<told>"
    When 50 milliseconds pass
    Then the property "currentIndex" of "<view>" is 0
    And the property "told" of "root" is "<told>"

    Examples:
      | view | none | model      | seen  | told  |
      | list | 0    | 2          | -1;0; | -1;0; |
      | grid | 0    | 2          | -1;0; | -1;0; |
      | path | 0    | 2          | 0;0;  | 0;    |
      | list | []   | ["x", "y"] | -1;0; | -1;0; |
      | grid | []   | ["x", "y"] | -1;0; | -1;0; |
      | path | []   | ["x", "y"] | 0;0;  | 0;    |
      | list | null | 3          | -1;0; | -1;0; |
      | grid | null | 3          | -1;0; | -1;0; |

  Scenario Outline: A <view> laid out with <none> before it is given <model>
    When the method "watch" of "root" is called with "<view>"
    And the method "give" of "root" is called with <none>
    And 50 milliseconds pass
    And the method "look" of "root" is called
    And the method "give" of "root" is called with <model>
    And 50 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "<seen>"
    And the property "told" of "root" is "<told>"

    Examples:
      | view | none | model      | seen        | told  |
      | list | 0    | 2          | -1;-1;0;0;  | -1;0; |
      | grid | 0    | 2          | -1;-1;0;0;  | -1;0; |
      | path | 0    | 2          | 0;0;0;0;    | 0;    |
      | list | []   | ["x", "y"] | -1;-1;0;0;  | -1;0; |
      | grid | []   | ["x", "y"] | -1;-1;0;0;  | -1;0; |
      | path | []   | ["x", "y"] | 0;0;0;0;    | 0;    |

  Scenario Outline: The rows a <view> shows are cleared, laid out and others are put in
    When the method "watch" of "root" is called with "<view>"
    And the method "giveRows" of "root" is called
    And 50 milliseconds pass
    And the method "clear" of "root" is called
    Then the property "seen" of "root" is "<cleared>"
    When 50 milliseconds pass
    And the method "look" of "root" is called
    And the method "append" of "root" is called
    And 50 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "<seen>"
    And the property "told" of "root" is "<told>"

    Examples:
      | view | cleared | seen       | told  |
      | list | 1;      | 1;-1;-1;0; | -1;0; |
      | grid | 1;      | 1;-1;-1;0; | -1;0; |
      | path | 0;      | 0;0;0;0;   | 0;    |
