# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html (delegateModel, popup)
#   https://doc.qt.io/qt-6/qml-qtquick-repeater.html
# Verified on Qt 6.12.1 (qml6, offscreen). The scenarios count children, not
# pixels, which a style's padding sets.

Feature: A Repeater over a combo box's delegateModel in its popup
  The rows of a combo box's delegateModel are one object each, which is in
  one place at a time. A column that repeats them, declared as the popup's
  content, shows every row once. Given to the popup after its first
  opening, it shows none: its own list made them, and they stay there.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"
        width: 400; height: 400
        ComboBox { id: c; model: 3 }
        ComboBox {
          id: d; model: 3
          popup.contentItem: Column { Repeater { model: d.delegateModel } }
        }
        Component { id: column; Column { Repeater { model: c.delegateModel } } }
        property int count: -1
        property bool empty
        function give() { c.popup.contentItem = column.createObject() }
        function openC() { c.popup.open() }
        function closeC() { c.popup.close() }
        function openD() { d.popup.open() }
        function look(box) { count = box.popup.contentItem.children.length; empty = box.popup.height === 0 }
        function lookC() { look(c) }
        function lookD() { look(d) }
      }
      """

  @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
  Scenario: A column declared as the popup's content has every row once
    When the method "openD" of "root" is called
    And 100 milliseconds pass
    And the method "lookD" of "root" is called
    Then the property "count" of "root" is 4

  # Ljós gives each view delegates of its own, so the column makes the
  # rows again: a row in one place at a time waits on #1423.
  @backlog @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
  Scenario: A column given after the first opening has no rows
    When the method "openC" of "root" is called
    And 100 milliseconds pass
    And the method "closeC" of "root" is called
    And 400 milliseconds pass
    And the method "give" of "root" is called
    And the method "openC" of "root" is called
    And 100 milliseconds pass
    And the method "lookC" of "root" is called
    Then the property "count" of "root" is 1
    And the property "empty" of "root" is true

  # Qt's list makes the rows while the popup is still closed, so a column
  # given then has none; Ljós makes them at the first opening, where the
  # column is, and makes each once.
  @qt-diverges
  Scenario: A column given before the first opening has every row once
    When the method "give" of "root" is called
    And the method "openC" of "root" is called
    And 100 milliseconds pass
    And the method "lookC" of "root" is called
    Then the property "count" of "root" is 4
