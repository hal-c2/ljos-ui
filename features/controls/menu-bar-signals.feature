# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menubar.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-container.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQuick.Controls.MenuBar.menus @api-QtQuick.Controls.Container.contentChildren
Feature: What a menu bar tells when its menus change
  A menu that comes or goes brings its item with it. The bar tells of the
  number of items, then of the list of them, and whoever is told finds the
  number, the items and the menus changed.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"; width: 400; height: 400
        property string log: ""; property bool on: false
        property int followed: bar.menus.length + bar.contentData.length
        function said(what) {
          if (on) log += (log ? " " : "") + what + " " + [bar.count, bar.contentChildren.length, bar.menus.length]
        }
        function add() { on = true; bar.addMenu(extra) }
        function insert() { on = true; bar.insertMenu(0, extra) }
        function again() { on = true; bar.insertMenu(0, bar.menuAt(0)) }
        function take() { on = true; bar.takeMenu(0) }
        function drop() { on = true; bar.removeItem(bar.itemAt(1)) }
        Menu { id: extra; title: "Extra" }
        MenuBar {
          id: bar
          Menu { title: "File" }
          Menu { title: "Edit" }
          onCountChanged: root.said("count")
          onContentChildrenChanged: root.said("children")
        }
      }
      """
    When 100 milliseconds pass

  Scenario Outline: <what>
    When the method "<method>" of "root" is called
    Then the property "log" of "root" is "<log>"
    And the property "followed" of "root" is <both>

    Examples:
      | what                                    | method | log                         | both |
      | A menu is added after the others        | add    | count 3,3,3 children 3,3,3  | 6    |
      | A menu is put in before the others      | insert | count 3,3,3 children 3,3,3  | 6    |
      | A menu that the bar has already         | again  |                             | 4    |
      | A menu is taken out                     | take   | count 1,1,1 children 1,1,1  | 2    |
      | An item is removed and its menu with it | drop   | count 1,1,1 children 1,1,1  | 2    |
