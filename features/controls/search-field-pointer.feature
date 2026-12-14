# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html
#
# What the pointer does to a search field: its buttons, its suggestions and
# the field. The oracle cannot press the pointer without letting it go nor
# reach into a popup, so these run on Ljós only; every value here was read
# off Qt 6.12.1 with Qt Test (mousePress, mouseRelease, mouseMove).

@ljos-only
Feature: SearchField and the pointer
  The search button and the clear button do what they do as soon as they
  are pressed. A click on a suggestion picks it. The pointer over a
  suggestion does not highlight it.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string log: ""
        SearchField {
          id: s; objectName: "s"
          x: 20; y: 20
          focus: true
          suggestionModel: ["Apple", "Apricot", "Banana"]
          delegate: ItemDelegate {
            objectName: "d" + index; width: 200; height: 40; text: modelData
            highlighted: s.highlightedIndex === index
          }
          onTextEdited: root.log += "edit;"
          onSearchTriggered: root.log += "search;"
          onAccepted: root.log += "acc;"
          onActivated: (i) => root.log += "act" + i + ";"
          onSearchButtonPressed: root.log += "sbp;"
          onClearButtonPressed: root.log += "cbp;"
        }
      }
      """

  Rule: The buttons act when they are pressed

    @api-QtQuick.Controls.SearchField.clearButtonPressed
    @api-QtQuick.Controls.SearchField.clearIndicator
    Scenario: A press on the clear button empties the field without searching
      When the user types "a"
      And the user presses "Return"
      And the user presses the pointer at 203, 40
      Then the property "text" of "s" is ""
      And the property "currentIndex" of "s" is -1
      And the property "popup.visible" of "s" is false
      And the property "clearIndicator.pressed" of "s" is true
      And the property "log" of "root" is "edit;search;act0;acc;search;cbp;"

    # Qt 6.12 takes the keyboard from the field on this press; the field
    # keeps it here, so the next key types on.
    @qt-diverges
    Scenario: The field keeps the keyboard after a press on the clear button
      When the user types "a"
      And the user touches 203, 40
      And the user types "b"
      Then the property "text" of "s" is "b"

    Scenario: The clear button is let go with the pointer
      When the user types "a"
      And the user presses the pointer at 203, 40
      And the user releases the pointer at 203, 40
      Then the property "clearIndicator.pressed" of "s" is false

    @api-QtQuick.Controls.SearchField.searchButtonPressed
    @api-QtQuick.Controls.SearchField.searchIndicator
    Scenario: A press on the search button closes the suggestions and says so
      When the user types "a"
      And the user presses the pointer at 37, 40
      Then the property "popup.visible" of "s" is false
      And the property "searchIndicator.pressed" of "s" is true
      And the property "text" of "s" is "a"
      And the property "log" of "root" is "edit;search;sbp;"

  Rule: A click on a suggestion picks it

    @api-QtQuick.Controls.SearchField.activated
    Scenario: A clicked suggestion is the current one and its text the field's
      When the user types "a"
      And the user touches 100, 120
      Then the property "text" of "s" is "Apricot"
      And the property "currentIndex" of "s" is 1
      And the property "popup.visible" of "s" is false
      And the property "log" of "root" is "edit;search;act1;"

    Scenario: The pointer over a suggestion leaves the highlight where it is
      When the user types "a"
      And the user moves the pointer to 100, 160
      Then the property "highlightedIndex" of "s" is 0

  Rule: A click on the field shows its suggestions again

    Scenario: A click on a field with text opens the suggestions
      When the user types "a"
      And the user presses "Escape"
      And the user touches 100, 40
      Then the property "popup.visible" of "s" is true
      And the property "highlightedIndex" of "s" is 0
