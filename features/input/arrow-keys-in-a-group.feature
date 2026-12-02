# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#nextItemInFocusChain-method
#   https://doc.qt.io/qt-6/qml-qtquick-keys.html
#   https://www.w3.org/WAI/ARIA/apg/practices/keyboard-interface/
#   docs/DIALECT.md (section 4.10)
# `Keys.onHomePressed` and `Keys.onEndPressed` are Ljós's: Qt's attached Keys has a handler of
# its own for neither, so these scenarios run on Ljós only.

@ljos-only
Feature: The arrow keys move the keyboard through a group of controls
  A group of controls is one stop of the Tab order in WAI-ARIA's patterns,
  and the arrow keys move among its controls: nextItemInFocusChain gives
  the Item the keyboard goes to next, typed, so a handler calls
  forceActiveFocus on it. Home and End have handlers of their own, and the
  KeyEvent a key handler gets is typed, so it compares its key with Key.Home.

  Rule: The handlers check with no type written for what they are given

    @headless
    Scenario: The group checks with no type written for what the keys give
      Given the file "Choices.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        import Ljos.Controls
        Column {
          property string keys: ""
          component Choice: Button {
            Keys.onDownPressed: nextItemInFocusChain(true).forceActiveFocus()
            Keys.onUpPressed: nextItemInFocusChain(false).forceActiveFocus()
          }
          Keys.onHomePressed: (event) => { keys += event.key === Key.Home ? "home." : "?"; first.forceActiveFocus() }
          Keys.onEndPressed: (event) => { keys += event.key === Key.End ? "end." : "?"; last.forceActiveFocus() }
          Choice { id: first; text: "First"; focus: true }
          Choice { text: "Second" }
          Choice { id: last; text: "Last" }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    @headless
    Scenario: What nextItemInFocusChain gives is QtQuick's Item, whatever the file calls Item
      Given the file "Shadow.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Layout
        import Ljos.Controls
        Column {
          component Item: Object { property int onlyHere: 1 }
          Button {
            text: "First"
            Keys.onDownPressed: nextItemInFocusChain(true).forceActiveFocus()
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

  Rule: The keys move the keyboard

    Background:
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        import Ljos.Controls
        Column {
          objectName: "choices"
          property string keys: ""
          component Choice: Button {
            Keys.onDownPressed: nextItemInFocusChain(true).forceActiveFocus()
            Keys.onUpPressed: nextItemInFocusChain(false).forceActiveFocus()
          }
          Keys.onHomePressed: (event) => { keys += event.key === Key.Home ? "home." : "?"; first.forceActiveFocus() }
          Keys.onEndPressed: (event) => { keys += event.key === Key.End ? "end." : "?"; last.forceActiveFocus() }
          Choice { id: first; objectName: "first"; text: "First"; focus: true }
          Choice { objectName: "second"; text: "Second" }
          Choice { id: last; objectName: "last"; text: "Last" }
        }
        """

    Scenario: Down moves the keyboard to the next control
      When the user presses "Down"
      Then the property "activeFocus" of "second" is true
      And the property "activeFocus" of "first" is false

    Scenario: Down twice moves it to the last
      When the user presses "Down"
      And the user presses "Down"
      Then the property "activeFocus" of "last" is true

    Scenario: Up moves it back
      When the user presses "Down"
      And the user presses "Up"
      Then the property "activeFocus" of "first" is true

    Scenario: End moves it to the last control, and its handler is told the key
      When the user presses "End"
      Then the property "activeFocus" of "last" is true
      And the property "keys" of "choices" is "end."

    Scenario: Home moves it to the first control, and its handler is told the key
      When the user presses "End"
      And the user presses "Home"
      Then the property "activeFocus" of "first" is true
      And the property "keys" of "choices" is "end.home."
