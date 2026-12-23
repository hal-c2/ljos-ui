# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#visible-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#opacity-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#clip-prop
#   https://doc.qt.io/qt-6/qml-qtquick-windowcontainer.html
#   docs/ARCHITECTURE.md (a window with no screen to show it on)

# Qt gives every Window a window of its own, so its oracle never draws
# one inside another.
@ljos-only
Feature: A window with no screen is drawn as a window of its own
  With no screen to show it on (a test, an application run off-screen),
  a Window is drawn in the window of the item it was declared in, over
  that window's content, where the item would put it. It is drawn as the
  window of its own it is: what the item it sits in shows does not reach
  it. Hidden, see-through or clipping, the item leaves the window drawn
  as it is, and what the window paints there is drawn too. A window shown
  in a WindowContainer is part of the container's window instead, and
  goes as the container goes. A window that is not shown is not drawn,
  unless it is itself what the scene was given to show.

  Rule: The item a window is declared in does not reach it

    Background:
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          width: 120; height: 40; color: "#00ff00"
          Item {
            id: holder; objectName: "holder"
            Window {
              visible: true; width: 20; height: 10
              Rectangle { id: src; objectName: "src"; width: 20; height: 10; color: "#ff0000" }
            }
          }
          Rectangle { x: 40; width: 20; height: 10; color: "#0000ff" }
        }
        """

    @api-QtQuick.Item.visible @api-QtQuick.Item.opacity @api-QtQuick.Item.clip
    Scenario Outline: A window is drawn whole while the item it is in has <property> <value>
      When the property "<property>" of "holder" is set to <value>
      And 50 milliseconds pass
      Then the pixel at 5, 5 of the window is "#ff0000"
      And the pixel at 45, 5 of the window is "#0000ff"

      Examples:
        | property | value |
        | visible  | false |
        | opacity  | 0     |
        | opacity  | 0.25  |
        | clip     | true  |

    @api-QtQuick.Rectangle.color
    Scenario: What the window paints while the item it is in is hidden is drawn
      When the property "visible" of "holder" is set to false
      And 50 milliseconds pass
      And the property "color" of "src" is set to "#ffff00"
      And 50 milliseconds pass
      Then the pixel at 5, 5 of the window is "#ffff00"

    @api-QtQuick.Window.visible
    Scenario: A window is drawn over what is declared after the item it is in
      When the property "x" of "holder" is set to 40
      And 50 milliseconds pass
      Then the pixel at 45, 5 of the window is "#ff0000"

  Rule: A window in a container goes as the container goes

    @api-QtQuick.WindowContainer.window @api-QtQuick.Item.visible
    Scenario: A window shown in a hidden container is not drawn
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          width: 120; height: 40; color: "#00ff00"
          Window { id: shown; Rectangle { width: 30; height: 25; color: "#ff0000" } }
          WindowContainer { objectName: "box"; window: shown; width: 30; height: 25 }
        }
        """
      When the property "visible" of "box" is set to false
      And 50 milliseconds pass
      Then the pixel at 5, 5 of the window is "#00ff00"

    @api-QtQuick.WindowContainer.window @api-QtQuick.Item.visible
    Scenario: A window goes with the container it was declared in once that takes it
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          objectName: "root"
          width: 120; height: 40; color: "#00ff00"
          function take() { box.window = shown }
          WindowContainer {
            id: box; objectName: "box"; width: 30; height: 25
            Window {
              id: shown; visible: true; width: 30; height: 25
              Rectangle { width: 30; height: 25; color: "#ff0000" }
            }
          }
        }
        """
      When 50 milliseconds pass
      And the method "take" of "root" is called
      And 50 milliseconds pass
      Then the pixel at 5, 5 of the window is "#ff0000"
      When the property "visible" of "box" is set to false
      And 50 milliseconds pass
      Then the pixel at 5, 5 of the window is "#00ff00"

    @api-QtQuick.WindowContainer.window @api-QtQuick.Item.visible
    Scenario: A window its container gave back is drawn on its own again
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          objectName: "root"
          width: 120; height: 40; color: "#00ff00"
          function give() { box.window = null }
          Window { id: shown; Rectangle { width: 30; height: 25; color: "#ff0000" } }
          WindowContainer { id: box; objectName: "box"; window: shown; width: 30; height: 25 }
        }
        """
      When 50 milliseconds pass
      And the method "give" of "root" is called
      And the property "visible" of "box" is set to false
      And 50 milliseconds pass
      Then the pixel at 5, 5 of the window is "#ff0000"

  Rule: Only the scene's own root is drawn without being shown

    Background:
      Given the file "Tool.qml":
        """qml
        import QtQuick
        Window {
          objectName: "win"; width: 20; height: 10
          Rectangle { width: 20; height: 10; color: "#ff0000" }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Rectangle {
          width: 120; height: 40; color: "#00ff00"
          Item { Tool { } }
        }
        """
      When 50 milliseconds pass

    @api-QtQuick.Window.visible
    Scenario: A hidden window declared in an item is not drawn
      Then the pixel at 5, 5 of the window is "#00ff00"

    @api-QtQuick.Window.show-method
    Scenario: A window declared in an item is drawn once it is shown
      When the method "show" of "win" is called
      And 50 milliseconds pass
      Then the pixel at 5, 5 of the window is "#ff0000"

    @api-QtQuick.Window.hide-method
    Scenario: A window declared in an item is not drawn any more once it is hidden
      When the method "show" of "win" is called
      And 50 milliseconds pass
      And the method "hide" of "win" is called
      And 50 milliseconds pass
      Then the pixel at 5, 5 of the window is "#00ff00"

    @api-QtQuick.Window.visible
    Scenario Outline: A hidden window made or held by <what> is not drawn
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        import Ljos.Blocks
        Rectangle {
          width: 120; height: 40; color: "#00ff00"
          <item>
        }
        """
      When 50 milliseconds pass
      Then the pixel at 5, 5 of the window is "#00ff00"

      Examples:
        | what                      | item                                                                          |
        | a Loader's component      | Loader { sourceComponent: Tool { } }                                          |
        | a Loader's file           | Loader { source: "Tool.qml" }                                                 |
        | a ShellLoader             | ShellLoader { source: "Tool.qml" }                                            |
        | a StackView               | StackView { width: 40; height: 30; initialItem: Tool { } }                    |
        | a StackView's file        | StackView { width: 40; height: 30; initialItem: "Tool.qml" }                  |
        | a StackView's pushed file | StackView { width: 40; height: 30; Component.onCompleted: push("Tool.qml") } |
        | a StackLayout             | StackLayout { Tool { } }                                                      |

    @api-QtQuick.Window.visible
    Scenario: A Window that is the scene's root is drawn, and a hidden window in it is not
      Given the QML:
        """qml
        import QtQuick
        Window {
          width: 120; height: 40; color: "#00ff00"
          Item {
            Window {
              width: 20; height: 10
              Rectangle { width: 20; height: 10; color: "#ff0000" }
            }
          }
        }
        """
      When 50 milliseconds pass
      Then the pixel at 5, 5 of the window is "#00ff00"

    @api-QtQuick.Window.visible @api-QtQuick.Item.activeFocus
    Scenario: A hidden window declared in an item does not take the keys
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          width: 120; height: 40
          Item { objectName: "field"; focus: true }
          Item { Window { width: 20; height: 10 } }
        }
        """
      When 50 milliseconds pass
      Then the property "activeFocus" of "field" is true

  Rule: A window that was shown goes once it is hidden

    @api-QtQuick.Window.visible
    Scenario Outline: A window visible from the start in <where> is not drawn once its visible is false
      Given the QML:
        """qml
        import QtQuick
        <root> {
          width: 120; height: 40; color: "#00ff00"; visible: true
          <declared>
        }
        """
      When 50 milliseconds pass
      And the property "visible" of "win" is set to false
      And 50 milliseconds pass
      Then the pixel at 5, 5 of the window is "#00ff00"

      Examples:
        | where                         | root      | declared                                                                                      |
        | the root item                 | Rectangle | Window { objectName: "win"; visible: true; width: 20; height: 10; color: "#ff0000" }          |
        | an item in it                 | Rectangle | Item { Window { objectName: "win"; visible: true; width: 20; height: 10; color: "#ff0000" } } |
        | an item of the scene's window | Window    | Item { Window { objectName: "win"; visible: true; width: 20; height: 10; color: "#ff0000" } } |

    @api-QtQuick.Window.visible
    Scenario: A window that was hidden is drawn again once its visible is true
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          width: 120; height: 40; color: "#00ff00"
          Window { objectName: "win"; visible: true; width: 20; height: 10; color: "#ff0000" }
        }
        """
      When 50 milliseconds pass
      And the property "visible" of "win" is set to false
      And 50 milliseconds pass
      And the property "visible" of "win" is set to true
      And 50 milliseconds pass
      Then the pixel at 5, 5 of the window is "#ff0000"
