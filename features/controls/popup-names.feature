# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-accessible.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-tooltip.html
#   https://www.w3.org/WAI/ARIA/apg/patterns/alertdialog/
#   https://www.w3.org/WAI/ARIA/apg/patterns/tooltip/
#   https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/ (F6 for a modeless dialog)
#   https://www.w3.org/WAI/ARIA/apg/practices/keyboard-interface/
# Qt 6.11 leaves `Accessible.description` of a control with a tool tip empty
# (read on qml6), and has no AlertDialog role: the description of a control by
# its tool tip and the AlertDialog role are Ljós's own. The Qt oracle cannot
# see the accessibility tree through QML alone, so these run on Ljós only.

@ljos-only @a11y
Feature: What a popup's author says of it reaches an assistive technology
  A popup is named and described by what its author wrote on it, can be an
  alert dialog, or no dialog at all; a control is described by its tool tip;
  and a popup that does not take the keyboard can still be reached with it.

  Rule: A popup's own Accessible name and description are its node's

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 400
          Dialog {
            objectName: "named"
            title: "T"
            Accessible.name: "Named"
            Accessible.description: "Said"
          }
          Dialog { objectName: "titled"; title: "Only the title" }
          Popup {
            objectName: "pop"; width: 100; height: 100
            Accessible.name: "Filters"
          }
        }
        """
      And an assistive technology is listening

    @api-QtQuick.Accessible.name
    Scenario: A name written on a dialog wins over its title
      When the method "open" of "named" is called
      Then the accessibility tree has a "dialog" named "Named"
      And the accessibility tree has no "dialog" named "T"

    @api-QtQuick.Accessible.description
    Scenario: A description written on a dialog reaches its node
      When the method "open" of "named" is called
      Then the "dialog" named "Named" is described as "Said"

    Scenario: A dialog with no name of its own is still named by its title
      When the method "open" of "titled" is called
      Then the accessibility tree has a "dialog" named "Only the title"

    Scenario: A plain popup is named by its Accessible.name
      When the method "open" of "pop" is called
      Then the accessibility tree has a "dialog" named "Filters"

  Rule: A popup's own Accessible.role replaces the one of its kind

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import Ljos.Controls as L
        Item {
          width: 400; height: 400
          Dialog { objectName: "alert"; title: "Delete?"; Accessible.role: Accessible.AlertDialog }
          Popup {
            objectName: "pane"; width: 100; height: 100
            Accessible.role: Accessible.Pane; Accessible.name: "Results"
          }
          Popup {
            objectName: "bare"; width: 100; height: 100
            Accessible.role: Accessible.NoRole
            Text { text: "Inside"; Accessible.role: Accessible.StaticText }
          }
          TextField {
            y: 300; width: 200
            L.Popover {
              objectName: "choices"; width: 200; height: 80; Accessible.role: Accessible.NoRole
              ListView { anchors.fill: parent; Accessible.role: Accessible.List; Accessible.name: "Choices" }
            }
          }
        }
        """
      And an assistive technology is listening

    @api-QtQuick.Accessible.role
    Scenario: A dialog can be an alert dialog
      When the method "open" of "alert" is called
      Then the accessibility tree has an "alertdialog" named "Delete?"
      And the accessibility tree has no "dialog" named "Delete?"

    Scenario: A popup whose role is set is not a dialog
      When the method "open" of "pane" is called
      Then the accessibility tree has a "pane" named "Results"
      And the accessibility tree has no "dialog" named "Results"

    Scenario: A popup with no role has no node, and what is in it stays in the tree
      When the method "open" of "bare" is called
      Then the accessibility tree has no "dialog" named ""
      And the accessibility tree has a "label" named "Inside"

    Scenario: A popover holding only a field's list is no dialog
      When the method "open" of "choices" is called
      Then the accessibility tree has a "list" named "Choices"
      And the accessibility tree has no "dialog" named ""

  Rule: A control with no description of its own is described by its tool tip

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 400
          Button {
            text: "Save"
            ToolTip.visible: true
            ToolTip.text: "Save the file"
          }
          Button {
            y: 100; text: "Open"
            ToolTip.text: "Open a file"
            Accessible.description: "Its own"
          }
          Button { y: 200; text: "Plain" }
          Button {
            y: 300; text: "Find"
            ToolTip.text: "Find a file"
          }
        }
        """
      And an assistive technology is listening

    @api-QtQuick.Controls.ToolTip.text
    Scenario: A control is described by the text of its tool tip
      Then the "button" named "Save" is described as "Save the file"

    Scenario: A description of its own wins over the tool tip
      Then the "button" named "Open" is described as "Its own"

    Scenario: A control is described by its tool tip while the tip is not shown
      Then the "button" named "Find" is described as "Find a file"

    Scenario: A control with no tool tip has no description
      Then the "button" named "Plain" is described as ""

  Rule: F6 moves the keyboard between the window and its modeless popups

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 400
          Button { objectName: "first"; text: "First"; focus: true }
          Button { y: 50; text: "Second" }
          Popup {
            objectName: "toasts"
            x: 200; y: 300; width: 180; height: 80
            focus: false
            closePolicy: Popup.NoAutoClose
            visible: true
            Accessible.name: "Notifications"
            Column {
              Button { text: "Undo" }
              Button { text: "Dismiss" }
            }
          }
        }
        """
      And an assistive technology is listening

    Scenario: Tab stays in the window and does not enter a popup that did not take the keyboard
      When the user presses "Tab"
      And the user presses "Tab"
      Then the accessibility tree's focus is the "button" named "First"

    @api-QtQuick.Controls.Popup.focus
    Scenario: F6 takes the keyboard into the modeless popup
      When the user presses "F6"
      Then the accessibility tree's focus is the "button" named "Undo"

    Scenario: Tab goes on inside the popup F6 took the keyboard into
      When the user presses "F6"
      And the user presses "Tab"
      Then the accessibility tree's focus is the "button" named "Dismiss"

    Scenario: F6 again takes the keyboard back to where it was in the window
      When the user presses "Tab"
      And the user presses "F6"
      And the user presses "F6"
      Then the accessibility tree's focus is the "button" named "Second"

    Scenario: Shift+F6 goes the other way
      When the user presses "Shift+F6"
      Then the accessibility tree's focus is the "button" named "Undo"

  Rule: With a modal popup shown, F6 goes only between it and the popups above it

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 400
          Button { objectName: "first"; text: "First"; focus: true }
          Popup {
            objectName: "toasts"
            x: 200; y: 300; width: 180; height: 80
            focus: false
            closePolicy: Popup.NoAutoClose
            Accessible.name: "Notifications"
            Button { text: "Undo" }
          }
          Dialog {
            objectName: "ask"
            x: 50; y: 50; width: 200; height: 120
            modal: true
            focus: true
            closePolicy: Popup.NoAutoClose
            title: "Keep the changes?"
            Button { text: "Keep"; focus: true }
          }
        }
        """
      And an assistive technology is listening

    Scenario: F6 leaves neither the window nor a popup beneath the modal one to go to
      When the method "open" of "toasts" is called
      And the method "open" of "ask" is called
      Then the accessibility tree's focus is the "button" named "Keep"
      When the user presses "F6"
      Then the accessibility tree's focus is the "button" named "Keep"
      When the user presses "Shift+F6"
      Then the accessibility tree's focus is the "button" named "Keep"

    Scenario: F6 goes to a modeless popup shown above the modal one
      When the method "open" of "ask" is called
      And the method "open" of "toasts" is called
      And the user presses "F6"
      Then the accessibility tree's focus is the "button" named "Undo"
