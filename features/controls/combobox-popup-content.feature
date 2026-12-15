# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html (delegateModel, popup)
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#contentItem-prop
#   crates/ljos_controls/src/combobox.rs (the rows of a content item that is no view)
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: A combo box whose popup gets another content item
  A combo box makes the delegates of its rows when its popup first opens.
  A content item given to the popup after that shows the rows as the first
  one did, at the next opening and every one after it.

  Each delegate puts itself in the root's list of rows when it is made, and
  `look` reads where the rows are from there: a popup's `contentData` does
  not reach a content item given to it later on every runtime.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"
        width: 400; height: 400
        ComboBox {
          id: c; objectName: "c"
          width: 100; height: 30
          model: ["One", "Two", "Three"]
          delegate: ItemDelegate {
            width: 100; height: 30; text: modelData
            property string home: parent ? parent.objectName || (parent.parent ? parent.parent.objectName : "") : ""
            Component.onCompleted: root.rows[index] = this
          }
        }
        Component { id: list; ListView { objectName: "list"; implicitHeight: contentHeight; model: c.delegateModel } }
        Component { id: column; Column { objectName: "column" } }
        function give(content) { const old = c.popup.contentItem; c.popup.contentItem = content.createObject(); old.destroy() }
        function giveList() { give(list) }
        function giveColumn() { give(column) }
        function show() { c.popup.open() }
        function hide() { c.popup.close() }
        property var rows: []
        property string home0: ""; property string home1: ""; property string home2: ""; property real y2: -1
        function look() {
          const home = (i) => rows[i] ? rows[i].home : "none"
          home0 = home(0); home1 = home(1); home2 = home(2); y2 = rows[2] ? rows[2].y : -1
        }
      }
      """

  @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
  Scenario: A list given after the first opening shows every row
    When the method "show" of "root" is called
    And 100 milliseconds pass
    And the method "hide" of "root" is called
    And the method "giveList" of "root" is called
    And the method "show" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "popup.height" of "c" is 90
    And the property "home1" of "root" is "list"
    And the property "y2" of "root" is 60

  # Qt 6.11 and 6.12 make no rows under a content item that is no view; Ljós
  # makes one for every row there, as it does for such an item that the
  # popup had from the start.
  Rule: A content item that is no view

    @qt-diverges
    Scenario: A column given after the first opening gets a delegate for every row
      When the method "show" of "root" is called
      And 100 milliseconds pass
      And the method "hide" of "root" is called
      And the method "giveColumn" of "root" is called
      And the method "show" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "home0" of "root" is "column"
      And the property "y2" of "root" is 60
      And the property "popup.height" of "c" is 90

    @qt-diverges
    Scenario: A column given before the first opening has no rows until then
      When the method "giveColumn" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "home0" of "root" is "none"

    @qt-diverges
    Scenario: A column given before the first opening gets its rows at the opening
      When the method "giveColumn" of "root" is called
      And the method "show" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "home2" of "root" is "column"

    @qt-diverges
    Scenario: A list given after a column shows the rows in the list
      When the method "giveColumn" of "root" is called
      And the method "show" of "root" is called
      And 100 milliseconds pass
      And the method "hide" of "root" is called
      And the method "giveList" of "root" is called
      And the method "show" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "home1" of "root" is "list"
      And the property "popup.height" of "c" is 90
