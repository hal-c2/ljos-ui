# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-container.html#contentModel-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-container.html#currentIndex-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menu.html#contentModel-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQuick.Controls.Container.contentModel @api-QtQuick.Controls.Menu.contentModel
Feature: The index a view of a container's items is given
  The model of a container's items is there from the start, so a view that shows it keeps the
  index it is declared or bound with, also while the items are still to come.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Templates as T
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"; width: 400; height: 100
        property string seen
        T.TabBar { id: empty; currentIndex: 2; contentItem: ListView { model: empty.contentModel; currentIndex: empty.currentIndex } }
        T.Container { id: declared; currentIndex: 2; contentItem: ListView { model: declared.contentModel; currentIndex: 1 } Item {} Item {} }
        T.Container { id: nested; Item {} Item {}
          contentItem: Item { ListView { id: inside; model: nested.contentModel; currentIndex: 1; width: 40; height: 40 } } }
        T.Container { id: bare; property var early: contentModel }
        ListView { id: outside; model: bare.contentModel; currentIndex: 2 }
        T.Menu { id: menu; contentItem: ListView { model: menu.contentModel; currentIndex: 1 } T.MenuItem {} T.MenuItem {} }
        SwipeView { id: pages; currentIndex: 1; Item {} Item {} Item {} }
        TabBar { id: repeated; currentIndex: 2; Repeater { model: 3; TabButton {} } }
        Component { id: button; T.TabButton {} }
        function add() { for (let i = 0; i < 3; i++) empty.addItem(button.createObject(empty)); look("empty") }
        function look(name) {
          const container = { empty, declared, nested, bare, menu, pages, repeated }[name]
          const view = { nested: inside, bare: outside }[name] ?? container.contentItem
          seen = `${container.currentIndex} ${view.currentIndex} ${container.count}`
        }
      }
      """

  Scenario Outline: The view of <what> keeps its index
    When the method "look" of "root" is called with "<name>"
    Then the property "seen" of "root" is "<seen>"
    When 100 milliseconds pass
    And the method "look" of "root" is called with "<name>"
    Then the property "seen" of "root" is "<seen>"
    And the log has no warnings

    Examples:
      | what                                         | name     | seen   |
      | a tab bar without tabs, bound to the bar's   | empty    | 2 2 0  |
      | a container, given another than the container | declared | 2 1 2  |
      | a container, inside its content item         | nested   | 0 1 2  |
      | a container, beside it                       | bare     | -1 2 0 |
      | a menu                                       | menu     | -1 1 2 |
      | a swipe view                                 | pages    | 1 1 3  |
      | a tab bar its repeater fills                 | repeated | 2 2 3  |

  Scenario: The current index of a tab bar counts for the tabs added later
    When 100 milliseconds pass
    And the method "add" of "root" is called
    Then the property "seen" of "root" is "2 2 3"
    When 50 milliseconds pass
    And the method "look" of "root" is called with "empty"
    Then the property "seen" of "root" is "2 2 3"
    And the log has no warnings
