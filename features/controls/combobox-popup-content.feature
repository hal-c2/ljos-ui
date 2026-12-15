# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html (delegateModel, popup)
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#contentItem-prop
# Verified on Qt 6.12.1 (qml6, offscreen). CI's oracle is Qt 6.11.2: the scenarios
# assert where the rows are in units of a row, and that the popup has room for
# every row, not the popup's height in pixels, which a style's padding sets.
# Ljós's rows for a content item that is no view: ljos_controls's combobox.rs.

Feature: A combo box whose popup gets another content item
  A combo box makes the delegates of its rows when its popup first opens.
  A content item given to the popup after that shows the rows as the first
  one did, at the next opening and every one after it.

  Each delegate puts itself in the root's list of rows when it is made, and
  `look` reads where the rows are from there: a popup's `contentData` does
  not reach a content item given to it later on every runtime. `place2` is
  how many rows down the third row sits, and `fits` says the popup has room
  for every row.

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
        property string home0: ""; property string home1: ""; property string home2: ""; property real place2: -1; property bool fits
        function look() {
          const home = (i) => rows[i] ? rows[i].home : "none"
          const r = rows[2]; home0 = home(0); home1 = home(1); home2 = home(2)
          place2 = r ? r.y / r.height : -1; fits = !!r && c.popup.availableHeight >= r.y + r.height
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
    Then the property "fits" of "root" is true
    And the property "home1" of "root" is "list"
    And the property "place2" of "root" is 2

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
      And the property "place2" of "root" is 2
      And the property "fits" of "root" is true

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
      And the property "fits" of "root" is true
