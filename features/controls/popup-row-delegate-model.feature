# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQuick.Controls.ComboBox.delegateModel @api-QtQuick.Controls.SearchField.delegateModel @api-QtQml.Models.DelegateModel.itemsIndex @api-QtQml.Models.DelegateModel.inItems
Feature: DelegateModel's attached properties in the rows of a ComboBox and a SearchField
  The rows of such a popup are the items of the control's delegateModel, so a delegate finds
  its place there under DelegateModel, as in a DelegateModel an application makes.

  Scenario Outline: A row of a <control> knows its place in the delegateModel
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"; width: 200; height: 300; property string shown
        function look() {
          const l = c.popup.contentItem, all = []
          for (let i = 0; i < l.count; i++) all.push(l.itemAtIndex(i).s)
          shown = all.join(", ")
        }
        function open() { c.popup.open() }
        function removed() { lm.remove(0) }
        function inserted() { lm.insert(1, { a: "n" }) }
        function rowMoved() { lm.move(0, 2, 1) }
        ListModel { id: lm; ListElement { a: "x" } ListElement { a: "y" } ListElement { a: "z" } }
        <control> {
          id: c; <model>: lm; textRole: "a"
          delegate: ItemDelegate {
            text: a; property var at: DelegateModel
            property string s: [a, at.itemsIndex, at.inItems, at.groups, at.inPersistedItems, at.isUnresolved, at.model === c.delegateModel].join(" ")
          }
        }
      }
      """
    When the method "open" of "root" is called
    And 200 milliseconds pass
    And the method "<change>" of "root" is called
    And 200 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "<shown>"

    Examples:
      | control     | model           | change   | shown                                                                                                                                                  |
      | ComboBox    | model           | look     | x 0 true items false false true, y 1 true items false false true, z 2 true items false false true                                                      |
      | ComboBox    | model           | removed  | y 0 true items false false true, z 1 true items false false true                                                                                       |
      | ComboBox    | model           | inserted | x 0 true items false false true, n 1 true items false false true, y 2 true items false false true, z 3 true items false false true                     |
      | ComboBox    | model           | rowMoved | y 0 true items false false true, z 1 true items false false true, x 2 true items false false true                                                      |
      | SearchField | suggestionModel | look     | x 0 true items false false true, y 1 true items false false true, z 2 true items false false true                                                      |
      | SearchField | suggestionModel | removed  | y 0 true items false false true, z 1 true items false false true                                                                                       |
