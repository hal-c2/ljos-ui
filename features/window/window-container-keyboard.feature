# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-windowcontainer.html
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: The keyboard of a window in a WindowContainer
  A window in a container takes the keyboard when it is shown, by itself or
  by its container, as any window does. Being hidden moves no keyboard, and
  what its container then makes of it is a turn later.

  Rule: In a container that is shown

    Background:
      Given the QML:
        """qml
        import QtQuick
        Window {
          id: root; objectName: "root"; visible: true; width: 400; height: 300
          property int closings: 0
          property bool closed: true
          function closeInner() { closed = inner.close() }
          function backToField() { field.forceActiveFocus(); requestActivate() }
          Item { id: field; objectName: "field"; focus: true }
          Window {
            id: inner; objectName: "inner"; width: 100; height: 100
            onClosing: root.closings++
            Item { id: own; objectName: "own"; focus: true }
          }
          WindowContainer { objectName: "box"; window: inner; width: 100; height: 100 }
        }
        """
      When 100 milliseconds pass

    @api-QtQuick.WindowContainer.window @api-QtQuick.Item.activeFocus
    Scenario: It has the keyboard from the start
      Then the property "activeFocus" of "own" is true
      And the property "activeFocus" of "field" is false

    @api-QtQuick.Window.visible @api-QtQuick.Window.visibility
    Scenario Outline: Hidden by its <property> it is shown again and has the keyboard
      When the method "backToField" of "root" is called
      And 100 milliseconds pass
      Then the property "activeFocus" of "field" is true
      When the property "<property>" of "inner" is set to <hidden>
      And 100 milliseconds pass
      Then the property "visible" of "inner" is true
      And the property "activeFocus" of "own" is true
      And the property "activeFocus" of "field" is false

      Examples:
        | property   | hidden |
        | visible    | false  |
        | visibility | 0      |

    @api-QtQuick.Window.hide-method
    Scenario: Hidden with hide() it is shown again and has the keyboard
      When the method "backToField" of "root" is called
      And 100 milliseconds pass
      Then the property "activeFocus" of "field" is true
      When the method "hide" of "inner" is called
      And 100 milliseconds pass
      Then the property "visible" of "inner" is true
      And the property "activeFocus" of "own" is true
      And the property "activeFocus" of "field" is false

    @api-QtQuick.Window.hide-method
    Scenario: Hidden while it has the keyboard it keeps it
      When the method "hide" of "inner" is called
      And 100 milliseconds pass
      Then the property "activeFocus" of "own" is true

    @api-QtQuick.Window.show-method
    Scenario: Shown while it is shown it leaves the keyboard alone
      When the method "backToField" of "root" is called
      And 100 milliseconds pass
      And the method "show" of "inner" is called
      And 100 milliseconds pass
      Then the property "activeFocus" of "field" is true

    @api-QtQuick.Window.close-method @api-QtQuick.Window.closing
    Scenario: Told to close it does nothing
      When the method "backToField" of "root" is called
      And 100 milliseconds pass
      And the method "closeInner" of "root" is called
      And 100 milliseconds pass
      Then the property "closed" of "root" is false
      And the property "closings" of "root" is 0
      And the property "visible" of "inner" is true
      And the property "activeFocus" of "field" is true

    @api-QtQuick.WindowContainer.window
    Scenario: The container is hidden and shown again
      When the method "backToField" of "root" is called
      And 100 milliseconds pass
      And the property "visible" of "box" is set to false
      And 100 milliseconds pass
      Then the property "activeFocus" of "field" is true
      When the property "visible" of "box" is set to true
      And 100 milliseconds pass
      Then the property "activeFocus" of "own" is true

  Rule: In a container that is hidden

    Background:
      Given the QML:
        """qml
        import QtQuick
        Window {
          visible: true; width: 400; height: 300
          Item { objectName: "field"; focus: true }
          Window {
            id: inner; objectName: "inner"; width: 100; height: 100
            Item { objectName: "own"; focus: true }
          }
          WindowContainer {
            objectName: "box"; visible: false; window: inner; width: 100; height: 100
          }
        }
        """
      When 100 milliseconds pass

    @api-QtQuick.Window.visible @api-QtQuick.Window.visibility
    Scenario Outline: Shown by its <property> it is hidden again and has the keyboard
      Then the property "activeFocus" of "field" is true
      When the property "<property>" of "inner" is set to <shown>
      And 100 milliseconds pass
      Then the property "visible" of "inner" is false
      And the property "activeFocus" of "own" is true
      And the property "activeFocus" of "field" is false

      Examples:
        | property   | shown |
        | visible    | true  |
        | visibility | 2     |

    @api-QtQuick.Window.show-method
    Scenario Outline: Shown with <method>() it is hidden again and has the keyboard
      When the method "<method>" of "inner" is called
      And 100 milliseconds pass
      Then the property "visible" of "inner" is false
      And the property "activeFocus" of "own" is true
      And the property "activeFocus" of "field" is false

      Examples:
        | method     |
        | show       |
        | showNormal |

    @api-QtQuick.WindowContainer.window
    Scenario: The container is shown
      When the property "visible" of "box" is set to true
      And 100 milliseconds pass
      Then the property "activeFocus" of "own" is true
      And the property "activeFocus" of "field" is false
