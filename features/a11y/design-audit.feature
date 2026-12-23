# Sources:
#   docs/design/README.md (the design rules and how each is checked)
#   https://www.w3.org/TR/WCAG22/#contrast-minimum
#   https://www.w3.org/TR/WCAG22/#reflow
#   https://doc.qt.io/qt-6/qml-qtquick-controls-button.html
# The design audit is a Ljós extension: Qt has nothing to compare it with.

@ljos-only @a11y
Feature: The design audit looks at what the window shows
  The design audit lays out and draws the window as the user sees it and
  reports what breaks a design rule: a control the window cuts off, text
  too faint to read on what is behind it. Each finding names the rule and
  the accessibility node it is about. It can look at the window with the
  text larger and the window smaller, and afterwards the window is as it
  was.

  Scenario: A window that breaks no rule
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Rectangle {
        width: 400; height: 300
        color: "white"
        Button { x: 20; y: 20; text: "Save" }
      }
      """
    Then the design audit finds nothing

  Scenario: A button the window cuts off
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Rectangle {
        width: 400; height: 300
        color: "white"
        Button { x: 360; y: 20; text: "Save" }
      }
      """
    Then the design audit reports "layout-offscreen" on the "button" named "Save"

  Scenario: Text too faint to read on its background
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 400; height: 300
        color: "white"
        Text { x: 20; y: 20; text: "Saved a minute ago"; color: "#c8c8c8" }
      }
      """
    Then the design audit reports "color-text-contrast" on the "label" named "Saved a minute ago"

  Rule: A finding inside a component says which use of it is meant
    # What a component's file declares is at one line however often the
    # component is used, so the line alone leaves an application to guess
    # which of its fields is meant (hal-c2/ljos-ui#1683).

    Scenario: The one of two uses that is wrong
      Given the file "Field.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Column {
          property string label
          Text { text: parent.label }
          TextField { Accessible.name: parent.label }
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Rectangle {
          width: 400; height: 300
          color: "white"
          Column {
            x: 20; y: 20
            spacing: 12
            Field { label: "Street" }
            Field {}
          }
        }
        """
      When "Main.qml" is loaded
      Then the design audit reports "a11y-unnamed-interactive" at line 6 of "Field.qml", used at line 9 of "Main.qml"
      And the design audit does not report "a11y-unnamed-interactive" used at line 8 of "Main.qml"

    Scenario: A component inside another names both lines that lead to it
      Given the file "Field.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Column {
          TextField {}
        }
        """
      And the file "Address.qml":
        """qml
        import QtQuick
        Column {
          spacing: 12
          Field {}
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Rectangle {
          width: 400; height: 300
          color: "white"
          Address { x: 20; y: 20 }
        }
        """
      When "Main.qml" is loaded
      Then the design audit reports "a11y-unnamed-interactive" at line 4 of "Field.qml", used at line 4 of "Address.qml"
      And the design audit reports "a11y-unnamed-interactive" at line 4 of "Field.qml", used at line 5 of "Main.qml"

    Scenario: A component declared in the page's own file
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 400; height: 300
          color: "white"
          component Field: Column {
            property string label
            TextField { Accessible.name: parent.label }
          }
          Field { x: 20; y: 20; label: "Street" }
          Field { x: 20; y: 80 }
        }
        """
      When "Main.qml" is loaded
      Then the design audit reports "a11y-unnamed-interactive" at line 8 of "Main.qml", used at line 11 of "Main.qml"
      And the design audit does not report "a11y-unnamed-interactive" used at line 10 of "Main.qml"

    Scenario: A component that a Loader loads is used at the Loader
      Given the file "Field.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Column {
          TextField {}
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Rectangle {
          width: 400; height: 300
          color: "white"
          Loader { x: 20; y: 20; source: "Field.qml" }
        }
        """
      When "Main.qml" is loaded
      Then the design audit reports "a11y-unnamed-interactive" at line 4 of "Field.qml", used at line 5 of "Main.qml"

    Scenario: Two directories with a file of one name
      Given the file "admin/Field.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Column {
          TextField { Accessible.name: "Street" }
        }
        """
      And the file "pages/Field.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Column {
          TextField {}
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "admin" as Admin
        import "pages" as Pages
        Rectangle {
          width: 400; height: 300
          color: "white"
          Admin.Field { x: 20; y: 20 }
          Pages.Field { x: 20; y: 120 }
        }
        """
      When "Main.qml" is loaded
      Then the design audit reports "a11y-unnamed-interactive" at line 4 of "pages/Field.qml", used at line 8 of "Main.qml"
      And the design audit does not report "a11y-unnamed-interactive" used at line 7 of "Main.qml"

  Rule: Larger text in a smaller window

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 560; height: 420
          color: "white"
          Row {
            objectName: "row"
            spacing: 8
            Button { text: "Open the file" }
            Button { text: "Save the file" }
            Button { text: "Print the file" }
            Button { text: "Close the file" }
          }
        }
        """

    Scenario: A row that fits until the text is larger
      When the design audit runs at font scale 2 and window size 560x420
      Then the design audit reports "layout-offscreen" on the "button" named "Close the file"

    Scenario: The window is as it was after the audit
      When the design audit runs at font scale 2 and window size 560x420
      Then the property "width" of "row" is at most 560
