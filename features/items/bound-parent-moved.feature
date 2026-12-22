# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#parent-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#children-prop
#   https://doc.qt.io/qt-6/qtqml-syntax-propertybinding.html
#   https://github.com/hal-c2/ljos-ui/issues/1628
# The Qt docs do not say what a bound `parent` does when the item is moved through another item's
# `children`. Measured on Qt 6.12.1: `parent` reads the item it was moved to, and the binding stays.

@qt-parity
Feature: An item with a bound parent can be moved by another item's children
  Pushing an item to another item's `children` moves it there. That is
  not a write to its `parent`: `parent` reads the item it is now in, and
  a binding on it stays and moves the item again with the next parent it
  gives. Only a write to `parent` ends the binding.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property Item wanted: first
        property string seen: ""
        function note() { seen += it.parent.objectName + " " }
        function want(parent) { wanted = parent; note() }
        function push() { third.children.push(it); note(); want(second) }
        function refuse() { want(inside); push() }
        function write() { it.parent = third; note(); want(second) }
        Item { id: first; objectName: "first" }
        Item { id: second; objectName: "second" }
        Item { id: third; objectName: "third" }
        Item {
          id: it
          parent: root.wanted
          Item { id: inside; objectName: "inside" }
        }
      }
      """

  Scenario: The item is pushed to another item's children, then the binding gives a new parent
    When the method "push" of "root" is called
    Then the property "seen" of "root" is "third second "

  Scenario: The same after the binding gave a parent inside the item, which is refused
    When the method "refuse" of "root" is called
    Then the property "seen" of "root" is "first third second "

  Scenario: A parent written by a script ends the binding
    When the method "write" of "root" is called
    Then the property "seen" of "root" is "third third "
