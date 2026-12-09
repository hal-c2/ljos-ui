# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#data-prop
#   https://doc.qt.io/qt-6/qml-list.html
# Verified on Qt 6.12.0 (qml6, offscreen).

@qt-parity
Feature: A list bound to an item's data
  Binding a list of items to `data` gives the item each of them, as
  declaring them in it would: each becomes its child, in the list's
  order. A container that takes its children through a typed default
  list can so lay them out in an inner Row. A list a script gives `data`
  empties it first.

  Background:
    Given the file "Holder.qml":
      """qml
      import QtQuick
      Item {
        id: root
        default property list<Item> things
        property alias row: row
        Row { id: row; data: root.things }
      }
      """

  @api-QtQuick.Item.data
  Scenario: Each item of the bound list is a child of the row, in order
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: top; objectName: "top"
        property string seen: ""
        Holder {
          id: h
          Rectangle { objectName: "red"; width: 40; height: 40 }
          Rectangle { objectName: "blue"; width: 40; height: 40 }
        }
        function look() {
          var s = []
          for (var i = 0; i < h.row.children.length; i++) s.push(h.row.children[i].objectName)
          seen = s.join(",") + " " + (h.things[1].parent === h.row) + " " + h.things[1].x
        }
      }
      """
    When the method "look" of "top" is called
    Then the property "seen" of "top" is "red,blue true 40"

  @api-QtQuick.Item.data
  Scenario: A list a script gives data takes the place of the item's own
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: top; objectName: "top"
        property string seen: ""
        Item { id: a; Item { objectName: "x" } }
        Item { id: j; Item { id: old; objectName: "old" } }
        function give() {
          var x = a.children[0]
          j.data = [x]
          seen = j.children.length + " " + j.children[0].objectName + " " + a.children.length
            + " " + (x.parent === j) + " " + (old.parent === null)
        }
      }
      """
    When the method "give" of "top" is called
    Then the property "seen" of "top" is "1 x 0 true true"

  @api-QtQuick.Item.data
  Scenario: A number a script gives data empties it, with no error
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: top; objectName: "top"
        property string seen: ""
        Item { id: j; Item { id: old; objectName: "old" } }
        function give() {
          var threw = false
          try { j.data = 5 } catch (e) { threw = true }
          seen = threw + " " + j.children.length + " " + (old.parent === j)
        }
      }
      """
    When the method "give" of "top" is called
    Then the property "seen" of "top" is "false 0 false"

  @api-QtQml.XmlListModel.XmlListModel.roles
  Scenario: A list a script gives a read-only list stops its binding
    Given the QML:
      """qml
      import QtQuick
      import QtQml.XmlListModel
      Item {
        id: top; objectName: "top"
        property string seen: ""
        property bool flip: false
        XmlListModelRole { id: a; name: "a"; elementName: "a" }
        XmlListModelRole { id: b; name: "b"; elementName: "b" }
        XmlListModelRole { id: c; name: "c"; elementName: "c" }
        XmlListModel { id: m; roles: top.flip ? [a] : [b] }
        function give() {
          var threw = false
          try { m.roles = [c] } catch (e) { threw = true }
          flip = true
          seen = threw + " " + m.roles.length + " " + m.roles[0].name
        }
      }
      """
    When the method "give" of "top" is called
    Then the property "seen" of "top" is "false 1 c"
