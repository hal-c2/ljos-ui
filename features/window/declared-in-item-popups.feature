# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-overlay.html
#   docs/ARCHITECTURE.md (a window with no screen to show it on)

# Qt gives every Window a window of its own, so its oracle never draws one
# inside another nor presses on two at once. What each window keeps to
# itself (a press beside a popup, the shade of a modal one) was read off
# Qt 6.12.1 by pressing in each of its windows.
@ljos-only
Feature: The popups of a window with no screen are over that window
  With no screen to show it on, a Window is drawn where the item it was
  declared in is, over the content of that item's window. Its popups are
  part of it: they are over its content and under a window drawn over it,
  and what they keep the pointer from is in their own window.

  Rule: A popup is over the content of its window

    Scenario Outline: A <type> is drawn over its window and takes the press
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 400
          component Red: Rectangle { color: "#ff0000" }
          Item {
            x: 40; y: 40
            Window {
              width: 200; height: 160; visible: true
              Rectangle {
                objectName: "content"
                property int presses: 0
                anchors.fill: parent; color: "#00ff00"
                MouseArea { anchors.fill: parent; onPressed: parent.presses++ }
              }
              <declared>
            }
          }
        }
        """
      When the method "open" of "p" is called
      And 1000 milliseconds pass
      Then the pixel at 72, 72 of the window is "#ff0000"
      When the user presses the pointer at 72, 72
      And the user releases the pointer at 72, 72
      Then the property "presses" of "content" is 0

      Examples:
        | type     | declared                                                                                                       |
        | Popup    | Popup { objectName: "p"; x: 20; y: 20; width: 80; height: 60; background: Red {} }                              |
        | Dialog   | Dialog { objectName: "p"; x: 20; y: 20; width: 80; height: 60; background: Red {} }                             |
        | Menu     | Menu { objectName: "p"; x: 20; y: 20; width: 80; height: 60; background: Red {} }                               |
        | Drawer   | Drawer { objectName: "p"; width: 80; height: 60; background: Red {} }                                          |
        | ToolTip  | ToolTip { objectName: "p"; x: 20; y: 20; width: 80; height: 60; background: Red {} }                            |
        | ComboBox | ComboBox { popup: Popup { objectName: "p"; x: 20; y: 20; width: 80; height: 60; background: Red {} } }          |

  Rule: Each window keeps its popups to itself

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          id: root; objectName: "root"
          property string pressed
          width: 400; height: 400; color: "#ffffff"
          component Shaded: Popup { width: 100; height: 100; Overlay.modal: Rectangle { color: "#0000ff" } }
          MouseArea { anchors.fill: parent; onPressed: root.pressed += "r" }
          Shaded { objectName: "rootPopup"; x: 0; y: 300 }
          Item {
            x: 40; y: 40
            Window {
              width: 200; height: 160; visible: true; color: "#00ff00"
              MouseArea { anchors.fill: parent; onPressed: root.pressed += "l" }
              Shaded { objectName: "lowPopup"; x: 100; y: 60; background: Rectangle { color: "#ff0000" } }
            }
          }
          Item {
            x: 160; y: 120
            Window {
              width: 200; height: 160; visible: true; color: "#ffff00"
              MouseArea { anchors.fill: parent; onPressed: root.pressed += "h" }
            }
          }
        }
        """

    Scenario: A popup of the lower window is under the upper window
      When the method "open" of "lowPopup" is called
      And 500 milliseconds pass
      Then the pixel at 150, 110 of the window is "#ff0000"
      And the pixel at 180, 140 of the window is "#ffff00"
      When the user presses the pointer at 180, 140
      And the user releases the pointer at 180, 140
      Then the property "pressed" of "root" is "h"

    @api-QtQuick.Controls.Overlay.modal
    Scenario: The shade of a modal popup is over its own window only
      When the property "modal" of "lowPopup" is set to true
      And the method "open" of "lowPopup" is called
      And 500 milliseconds pass
      Then the pixel at 50, 50 of the window is "#0000ff"
      And the pixel at 20, 20 of the window is "#ffffff"
      And the pixel at 300, 200 of the window is "#ffff00"

    @api-QtQuick.Controls.Popup.modal
    Scenario Outline: A press in another window neither closes a modal popup nor is kept from what it is on
      When the property "modal" of "<popup>" is set to true
      And the method "open" of "<popup>" is called
      And 500 milliseconds pass
      And the user presses the pointer at <at>
      And the user releases the pointer at <at>
      And 500 milliseconds pass
      Then the property "pressed" of "root" is "<reaches>"
      And the property "visible" of "<popup>" is true

      Examples:
        | popup     | at       | reaches |
        | lowPopup  | 20, 20   | r       |
        | lowPopup  | 300, 200 | h       |
        | rootPopup | 50, 50   | l       |

    @api-QtQuick.Controls.Popup.closePolicy
    Scenario: A press beside a modal popup in its window closes it and goes nowhere
      When the property "modal" of "lowPopup" is set to true
      And the method "open" of "lowPopup" is called
      And 500 milliseconds pass
      And the user presses the pointer at 50, 50
      And the user releases the pointer at 50, 50
      And 500 milliseconds pass
      Then the property "visible" of "lowPopup" is false
      And the property "pressed" of "root" is ""

  Rule: A popup goes with its window

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Window {
          visible: true; width: 400; height: 400; color: "#ffffff"
          Item {
            objectName: "holder"; x: 40; y: 40
            Window {
              objectName: "low"; width: 200; height: 160; visible: true
              Item { objectName: "inLow"; focus: true }
              MouseArea { anchors.fill: parent; onPressed: here.popup() }
              Dialog {
                objectName: "ask"; title: "Ask"
                x: 20; y: 20; width: 80; height: 60; focus: true
                header: Item {}
                background: Rectangle { color: "#ff0000" }
                Item { objectName: "inAsk"; focus: true }
              }
            }
          }
          Menu { id: here; objectName: "here"; MenuItem { text: "Cut" } }
        }
        """

    @api-QtQuick.Item.x
    Scenario: An open popup moves with its window
      When the method "open" of "ask" is called
      And 500 milliseconds pass
      And the property "x" of "holder" is set to 200
      And 50 milliseconds pass
      Then the pixel at 270, 72 of the window is "#ff0000"
      And the pixel at 72, 72 of the window is "#ffffff"
      And the property "x" of "ask" is 20

    @api-QtQuick.Window.visible
    Scenario: An open popup of a hidden window is not shown
      When the method "open" of "ask" is called
      And 500 milliseconds pass
      And the property "visible" of "low" is set to false
      And 50 milliseconds pass
      Then the pixel at 72, 72 of the window is "#ffffff"

    @api-QtQuick.Controls.Popup.focus
    Scenario: A popup that took the keyboard gives it back
      When the method "open" of "ask" is called
      And 500 milliseconds pass
      Then the property "activeFocus" of "inAsk" is true
      When the method "close" of "ask" is called
      And 500 milliseconds pass
      Then the property "activeFocus" of "inAsk" is false
      And the property "activeFocus" of "inLow" is true

    @api-QtQuick.Controls.Menu.popup
    Scenario: A menu of another window opens where the pointer was pressed
      When the user presses the pointer at 100, 110
      And 500 milliseconds pass
      Then the property "x" of "here" is 100
      And the property "y" of "here" is 110

    @a11y
    Scenario: An open dialog is read while its window is shown
      Given an assistive technology is listening
      When the method "open" of "ask" is called
      And 500 milliseconds pass
      Then the accessibility tree has a "dialog" named "Ask"
      When the property "visible" of "low" is set to false
      And 50 milliseconds pass
      Then the accessibility tree has no "dialog" named "Ask"
      When the property "visible" of "low" is set to true
      And 50 milliseconds pass
      Then the accessibility tree has a "dialog" named "Ask"

  Rule: What a popup kept the pointer from is free once its window is gone

    @api-QtQuick.Loader.active
    Scenario: A window destroyed with a modal popup open takes the popup with it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          id: root; objectName: "root"
          property int presses
          width: 400; height: 400; color: "#ffffff"
          MouseArea { anchors.fill: parent; onPressed: root.presses++ }
          Loader {
            objectName: "loader"; x: 40; y: 40
            sourceComponent: Window {
              width: 200; height: 160; visible: true; color: "#00ff00"
              Popup {
                x: 20; y: 20; width: 80; height: 60; modal: true; visible: true
                background: Rectangle { color: "#ff0000" }
              }
            }
          }
        }
        """
      When 500 milliseconds pass
      Then the pixel at 72, 72 of the window is "#ff0000"
      When the property "active" of "loader" is set to false
      And 50 milliseconds pass
      Then the pixel at 72, 72 of the window is "#ffffff"
      When the user presses the pointer at 72, 72
      And the user releases the pointer at 72, 72
      Then the property "presses" of "root" is 1
      When the property "active" of "loader" is set to true
      And 500 milliseconds pass
      Then the pixel at 72, 72 of the window is "#ff0000"
      And the log has no warnings
