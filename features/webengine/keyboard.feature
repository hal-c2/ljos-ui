# Sources:
#   https://doc.qt.io/qt-6/qml-qtwebengine-webengineview.html
#   https://doc.qt.io/qt-6/qkeyevent.html
#   https://doc.qt.io/qt-6/qkeysequence.html#StandardKey-enum
#   https://w3c.github.io/uievents/#events-keyboardevents

@chromium
Feature: Typing into a web page
  A WebEngineView with the keyboard hands the keys it is given to the
  page's focused field: what they type, and what they edit with. The
  editing keys reach the page before the application's shortcuts, and
  the page pastes what the system's clipboard holds.

  Background:
    Given the text file "field.html":
      """
      <!doctype html>
      <html><head><title>Field</title></head>
      <body style="margin:0"><input id="f" autofocus style="width:180px">
      <script>
        let pressed = "";
        addEventListener("keydown", e => { if (e.ctrlKey) pressed += "Ctrl+" + e.key + " "; });
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 100
        property int shortcuts: 0
        // The application's own shortcuts for the keys a page edits with.
        Shortcut { sequences: [StandardKey.Paste, StandardKey.SelectAll, StandardKey.Copy]; onActivated: root.shortcuts++ }
        Shortcut { sequence: "Ctrl+Alt+Q"; onActivated: root.shortcuts++ }
        WebEngineView {
          id: view; objectName: "view"
          anchors.fill: parent; focus: true
          property string value: "?"
          url: Qt.resolvedUrl("field.html")
          function read() { runJavaScript("document.getElementById('f').value", r => value = r) }
          property string pressed: "?"
          function readPressed() { runJavaScript("pressed.trim()", r => pressed = r) }
        }
      }
      """

  Scenario: Letters type into the field
    When 2 seconds pass
    And the user types "abc"
    And 300 milliseconds pass
    And the method "read" of "view" is called
    And 300 milliseconds pass
    Then the property "value" of "view" is "abc"

  Scenario: Backspace deletes the character before the cursor
    When 2 seconds pass
    And the user types "abc"
    And the user presses "Backspace"
    And 300 milliseconds pass
    And the method "read" of "view" is called
    And 300 milliseconds pass
    Then the property "value" of "view" is "ab"

  Scenario: Select all then typing replaces the field's text
    When 2 seconds pass
    And the user types "abc"
    And the user presses "Ctrl+A"
    And the user types "x"
    And 300 milliseconds pass
    And the method "read" of "view" is called
    And 300 milliseconds pass
    Then the property "value" of "view" is "x"
    And the property "shortcuts" of "root" is 0

  Scenario: Paste puts the system's clipboard into the field
    Given "pasted" was copied in another application
    When 2 seconds pass
    And the user types "a"
    And the user presses "Ctrl+V"
    And 300 milliseconds pass
    And the method "read" of "view" is called
    And 300 milliseconds pass
    Then the property "value" of "view" is "apasted"
    And the property "shortcuts" of "root" is 0

  Scenario: The page hears the paste key before it pastes
    Given "pasted" was copied in another application
    When 2 seconds pass
    And the user presses "Ctrl+V"
    And 300 milliseconds pass
    And the method "readPressed" of "view" is called
    And 300 milliseconds pass
    Then the property "pressed" of "view" is "Ctrl+v"

  Scenario: A character the layout composes without modifiers types
    When 2 seconds pass
    And the user types "a@b"
    And 300 milliseconds pass
    And the method "read" of "view" is called
    And 300 milliseconds pass
    Then the property "value" of "view" is "a@b"

  @ljos-only
  Scenario: A character composed with AltGr reported as Ctrl and Alt types
    When 2 seconds pass
    And the user types "a"
    And the user presses "Ctrl+Alt+Q", which types "@"
    And 300 milliseconds pass
    And the method "read" of "view" is called
    And 300 milliseconds pass
    Then the property "value" of "view" is "a@"
    And the property "shortcuts" of "root" is 0
