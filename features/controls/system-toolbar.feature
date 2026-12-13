# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/1287
#   https://developer.apple.com/documentation/appkit/nstoolbar
#   https://developer.apple.com/documentation/appkit/nstoolbaritemgroup
#   https://developer.apple.com/design/human-interface-guidelines/toolbars
#   https://doc.qt.io/qt-6/qml-qtquick-controls-toolbar.html
#
# @ljos-only: Qt has no way to show a ToolBar as the system's toolbar,
# and the oracle has no toolbar of the system's.

@ljos-only
Feature: A tool bar shown as the system's toolbar
  A ToolBar whose SystemToolBar.enabled is true is shown in its window's
  title bar as the system's own toolbar, where the system has one (macOS
  has). Its buttons are the system's items, in their order: a row of
  buttons inside the bar is a group the system keeps together, an item
  whose SystemToolBar.space says so is room that grows or room of a
  fixed width, as a ToolSeparator is, and SystemToolBar.prominent makes
  a button the bar's main action. What the system shows follows each
  button: its text, its icon, whether it can be chosen and whether it is
  checked. Choosing an item clicks its button. The bar itself takes no
  room in the window. Where the system has no toolbar of its own the bar
  is in the window as any other.

  Background:
    Given the file "Bar.qml":
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      import QtQuick.Layouts
      import Ljos
      ApplicationWindow {
        objectName: "window"
        width: 400; height: 200; visible: true
        property string last: ""
        property bool canSend: false
        function allowSend() { canSend = true }
        function italic() { italicButton.checked = true }
        header: ToolBar {
          objectName: "bar"
          SystemToolBar.enabled: true
          RowLayout {
            ToolButton {
              text: "Open"
              icon.name: "folder"
              onClicked: window.last = "open"
            }
            Row {
              ToolButton { text: "Bold"; checkable: true; checked: true }
              ToolButton { id: italicButton; text: "Italic"; checkable: true }
            }
            Item { SystemToolBar.space: SystemToolBar.FlexibleSpace }
            ToolSeparator {}
            ToolButton {
              text: "Send"
              enabled: window.canSend
              SystemToolBar.prominent: true
              onClicked: window.last = "send"
            }
          }
        }
      }
      """

  Rule: Where the system has toolbars of its own

    Background:
      Given the system shows toolbars of its own

    @api-Ljos.SystemToolBar.enabled
    Scenario: The buttons are the system's items, grouped and spaced
      When "Bar.qml" is loaded
      Then the system's toolbar is:
        """
        Open {folder}
        [✓ Bold | Italic]
        <->
        < >
        Send ! (disabled)
        """
      And the property "height" of "bar" is 0

    Scenario: Choosing an item clicks its button
      When "Bar.qml" is loaded
      And the user chooses "Open" in the system's toolbar
      Then the property "last" of "window" is "open"

    Scenario: An item that cannot be chosen does nothing
      When "Bar.qml" is loaded
      And the user chooses "Send" in the system's toolbar
      Then the property "last" of "window" is ""

    Scenario: What the system shows follows the buttons
      When "Bar.qml" is loaded
      And the method "allowSend" of "window" is called
      And the method "italic" of "window" is called
      Then the system's toolbar is:
        """
        Open {folder}
        [✓ Bold | ✓ Italic]
        <->
        < >
        Send !
        """
      When the user chooses "Send" in the system's toolbar
      Then the property "last" of "window" is "send"

    @api-Ljos.SystemToolBar.style
    Scenario: The bar says how the system lays it out and keeps it
      Given the file "Settings.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import Ljos
        ApplicationWindow {
          width: 400; height: 200; visible: true
          header: ToolBar {
            SystemToolBar.enabled: true
            SystemToolBar.style: SystemToolBar.Preference
            SystemToolBar.customizable: true
            SystemToolBar.autosaveName: "Settings"
            ToolButton { text: "General"; checkable: true; checked: true }
          }
        }
        """
      When "Settings.qml" is loaded
      Then the system's toolbar is:
        """
        (preference, customizable, kept as "Settings")
        ✓ General
        """

  Rule: Where the system has none

    Scenario: The bar is in its window
      When "Bar.qml" is loaded
      Then the system shows no toolbar
      And the property "height" of "bar" is at least 1
