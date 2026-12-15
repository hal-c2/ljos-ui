# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: SearchField
  A search field is a field to type a search in. While there is text and a
  suggestion to show, a popup under it lists the suggestions of its model;
  the keys move through them and Return picks one. A search button and a
  clear button sit at its ends.

  Rule: What a search field is before it is given anything

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 400
          SearchField { objectName: "s" }
        }
        """

    @api-QtQuick.Controls.SearchField
    Scenario Outline: An empty search field starts with <property> <value>
      Then the property "<property>" of "s" is <value>

      Examples:
        | property         | value |
        | currentIndex     | -1    |
        | highlightedIndex | -1    |
        | suggestionCount  | 0     |
        | text             | ""    |
        | textRole         | ""    |
        | live             | true  |
        | width            | 200   |
        | height           | 40    |
        | focusPolicy      | 11    |
        | popup.visible    | false |

  Rule: Typing searches, and shows the suggestions

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"
          width: 400; height: 400
          property string log: ""
          SearchField {
            id: s; objectName: "s"
            focus: true
            suggestionModel: ["Apple", "Apricot", "Banana"]
            onTextEdited: root.log += "edit;"
            onSearchTriggered: root.log += "search;"
            onAccepted: root.log += "acc;"
            onActivated: (i) => root.log += "act" + i + ";"
            onHighlighted: (i) => root.log += "hl" + i + ";"
            onCurrentIndexChanged: root.log += "ci" + currentIndex + ";"
          }
        }
        """

    @api-QtQuick.Controls.SearchField.textEdited
    @api-QtQuick.Controls.SearchField.searchTriggered
    @api-QtQuick.Controls.SearchField.suggestionCount
    Scenario: Typing edits the text, searches and opens the suggestions on the first
      When the user types "ap"
      Then the property "text" of "s" is "ap"
      And the property "log" of "root" is "edit;search;edit;search;"
      And the property "popup.visible" of "s" is true
      And the property "highlightedIndex" of "s" is 0
      And the property "suggestionCount" of "s" is 3

    @api-QtQuick.Controls.SearchField.live
    Scenario: A field that is not live searches only on Return
      When the property "live" of "s" is set to false
      And the user types "a"
      And the user presses "Escape"
      And the user presses "Return"
      Then the property "log" of "root" is "edit;acc;search;"

    Scenario: Emptying the field closes the suggestions
      When the user types "a"
      And the user presses "Backspace"
      Then the property "text" of "s" is ""
      And the property "popup.visible" of "s" is false
      And the property "log" of "root" is "edit;search;edit;search;"

    @api-QtQuick.Controls.SearchField.highlightedIndex
    @api-QtQuick.Controls.SearchField.highlighted
    Scenario: Down and Up move through the open suggestions and stop at the ends
      When the user types "a"
      And the user presses "Down"
      And the user presses "Down"
      And the user presses "Down"
      And the user presses "Up"
      Then the property "highlightedIndex" of "s" is 1
      And the property "log" of "root" is "edit;search;hl1;hl2;hl1;"

    @api-QtQuick.Controls.SearchField.activated
    @api-QtQuick.Controls.SearchField.accepted
    @api-QtQuick.Controls.SearchField.currentIndex
    Scenario: Return picks the highlighted suggestion, then accepts and searches
      When the user types "a"
      And the user presses "Down"
      And the user presses "Return"
      Then the property "text" of "s" is "Apricot"
      And the property "currentIndex" of "s" is 1
      And the property "popup.visible" of "s" is false
      And the property "highlightedIndex" of "s" is -1
      And the property "log" of "root" is "edit;search;hl1;ci1;act1;acc;search;"

    Scenario: Typing after a pick forgets the picked suggestion
      When the user types "a"
      And the user presses "Return"
      And the user types "x"
      Then the property "currentIndex" of "s" is -1
      And the property "text" of "s" is "Applex"

    Scenario: Escape closes the suggestions and keeps the text
      When the user types "a"
      And the user presses "Escape"
      Then the property "popup.visible" of "s" is false
      And the property "text" of "s" is "a"

    Scenario: Escape on a field with its suggestions closed empties it
      When the user types "a"
      And the user presses "Escape"
      And the user presses "Escape"
      Then the property "text" of "s" is ""
      And the property "log" of "root" is "edit;search;"

    Scenario: Escape that empties the field after a pick keeps the picked suggestion current
      When the user types "a"
      And the user presses "Down"
      And the user presses "Return"
      And the user presses "Escape"
      Then the property "text" of "s" is ""
      And the property "currentIndex" of "s" is 1
      And the property "log" of "root" is "edit;search;hl1;ci1;act1;acc;search;"

    Scenario: Return with the suggestions closed accepts and searches
      When the user presses "Return"
      Then the property "log" of "root" is "acc;search;"

  Rule: A text the application gives shows its suggestions too

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"
          width: 400; height: 400
          property string log: ""
          SearchField {
            id: s; objectName: "s"
            suggestionModel: ListModel {
              ListElement { name: "Oslo" }
              ListElement { name: "Reykjavík" }
            }
            textRole: "name"
            onTextEdited: root.log += "edit;"
            onActivated: (i) => root.log += "act" + i + ";"
          }
        }
        """

    @api-QtQuick.Controls.SearchField.text
    Scenario: A text set by the application opens the suggestions without an edit
      When the property "text" of "s" is set to "o"
      Then the property "popup.visible" of "s" is true
      And the property "highlightedIndex" of "s" is 0
      And the property "log" of "root" is ""

    @api-QtQuick.Controls.SearchField.textRole
    @api-QtQuick.Controls.SearchField.suggestionModel
    Scenario: Return picks the text of the role textRole names
      When the method "forceActiveFocus" of "s" is called
      And the property "text" of "s" is set to "r"
      And the user presses "Down"
      And the user presses "Return"
      Then the property "text" of "s" is "Reykjavík"
      And the property "log" of "root" is "act1;"

  Rule: Tab and Shift+Tab pass through the field

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"
          width: 400; height: 400
          property string active:
            Window.activeFocusItem ? Window.activeFocusItem.objectName : ""
          Column {
            TextField { objectName: "before"; width: 200 }
            SearchField {
              id: s; objectName: "s"; width: 200
              Component.onCompleted: contentItem.objectName = "editor"
            }
            TextField { objectName: "after"; width: 200 }
          }
        }
        """

    Scenario: Tab goes into the field and out of it
      When the method "forceActiveFocus" of "before" is called
      And the user presses "Tab"
      Then the property "active" of "root" is "editor"
      When the user presses "Tab"
      Then the property "active" of "root" is "after"

    Scenario: Shift+Tab from the field goes to the control before it
      When the method "forceActiveFocus" of "after" is called
      And the user presses "Shift+Tab"
      Then the property "active" of "root" is "editor"
      When the user presses "Shift+Tab"
      Then the property "active" of "root" is "before"
