# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html#delegateModel-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html#delegateModel-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQuick.Controls.ComboBox.delegateModel @api-QtQuick.Controls.SearchField.delegateModel
Feature: delegateModel is told once for another model, and not for its rows
  The delegateModel of a ComboBox and of a SearchField changes with their
  model. Rows that come, go or change are its own news: a binding that reads
  delegateModel does not run again for them, so a DelegateModel over a
  control that is given that DelegateModel is no binding loop.

  Background:
    Given the file "Told.qml":
      """qml
      import QtQuick
      import QtQuick.Controls
      Item {
        id: root; objectName: "root"; width: 200; height: 400
        property string kind: "combo"; property int told
        property var box: kind === "combo" ? combo : search
        ListModel { id: list; ListElement { name: "a" } ListElement { name: "b" } }
        Component { id: other; ItemDelegate { text: "o" } }
        ComboBox { id: combo; textRole: "name"; model: list; onDelegateModelChanged: root.told++ }
        SearchField { id: search; textRole: "name"; suggestionModel: list; onDelegateModelChanged: root.told++ }
        function start() { told = 0 }
        function give(m) { if (kind === "combo") combo.model = m; else search.suggestionModel = m }
        function number() { give(5) }
        function array() { give(["x", "y"]) }
        function nothing() { give(null) }
        function same() { give(list) }
        function append() { list.append({ name: "c" }) }
        function rename() { list.setProperty(0, "name", "z") }
        function remove() { list.remove(0) }
        function clear() { list.clear() }
        function delegate() { box.delegate = other }
      }
      """

  Scenario Outline: The delegateModel of a <kind> is told <told> times of "<change>"
    Given the QML:
      """qml
      import QtQuick
      Told { kind: "<kind>" }
      """
    When 50 milliseconds pass
    And the method "start" of "root" is called
    And the method "<change>" of "root" is called
    And 50 milliseconds pass
    Then the property "told" of "root" is <told>
    And the log has no warnings

    Examples:
      | kind   | change   | told |
      | combo  | number   | 1    |
      | combo  | array    | 1    |
      | combo  | nothing  | 1    |
      | combo  | same     | 0    |
      | combo  | append   | 0    |
      | combo  | rename   | 0    |
      | combo  | remove   | 0    |
      | combo  | clear    | 0    |
      | combo  | delegate | 0    |
      | search | number   | 1    |
      | search | array    | 1    |
      | search | nothing  | 1    |
      | search | same     | 0    |
      | search | append   | 0    |
      | search | rename   | 0    |
      | search | remove   | 0    |
      | search | clear    | 0    |
      | search | delegate | 0    |
