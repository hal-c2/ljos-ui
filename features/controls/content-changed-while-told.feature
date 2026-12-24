# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-container.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-pane.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-page.html
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: What a control holds is changed by a handler that is told of a change
  A control keeps lists in step: a container its items and the rows of its
  view, a pane its children and its data. A handler that is told of one of
  them may change the control again, and the lists still agree after it.

  @api-QtQuick.Controls.Container.moveItem @api-QtQuick.Controls.Container.contentModel
  Scenario Outline: An item is put in while a view is told that one moved from <from> to <to>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"; width: 100; height: 100
        property bool armed: false; property string items: ""; property string rows: ""; property string places: ""
        function move(from, to) {
          armed = true; box.moveItem(from, to); items = rows = places = ""
          for (let i = 0; i < box.count; i++) {
            items += box.itemAt(i).objectName
            rows += box.contentModel.get(i).objectName
            places += box.itemAt(i).ObjectModel.index
          }
        }
        component Cell: Item { width: 5; height: 5 }
        Component { id: more; Cell { objectName: "x" } }
        Container {
          id: box; anchors.fill: parent
          contentItem: ListView {
            model: box.contentModel; currentIndex: box.currentIndex
            onCurrentIndexChanged: if (root.armed) { root.armed = false; box.insertItem(0, more.createObject(null)) }
          }
          Cell { objectName: "a" } Cell { objectName: "b" } Cell { objectName: "c" } Cell { objectName: "d" }
        }
      }
      """
    When the method "move" of "root" is called with <from>, <to>
    Then the property "items" of "root" is "<items>"
    And the property "rows" of "root" is "<items>"
    And the property "places" of "root" is "01234"

    Examples:
      | from | to | items |
      | 0    | 3  | xbcda |
      | 3    | 0  | xdabc |

  @api-QtQuick.Controls.Pane.contentChildren @api-QtQuick.Controls.Pane.contentData
  Scenario Outline: The children and the data of a <name> are both changed when the children are told
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"
        property string log: ""; property Item host: null; property bool armed: false
        function names(list) { let all = ""; for (let i = 0; i < list.length; i++) all += list[i].objectName; return all }
        function lists() { return names(host.contentChildren) + "/" + names(host.contentData) }
        function replace(name) {
          host = { pane, frame, page }[name]; host.contentItem = none
          armed = true; log = ""
          host.contentItem = other
          log += " then " + lists()
        }
        function told() {
          log += (log ? " " : "") + lists()
          if (armed) { armed = false; late.parent = host.contentItem }
        }
        Item { id: none } Item { id: other; Item { objectName: "a" } } Item { id: late; objectName: "b" }
        Connections { target: root.host; function onContentChildrenChanged() { root.told() } }
        Pane { id: pane } Frame { id: frame } Page { id: page }
      }
      """
    When the method "replace" of "root" is called with "<name>"
    Then the property "log" of "root" is "a/a ab/ab then ab/ab"

    Examples:
      | name  |
      | pane  |
      | frame |
      | page  |
