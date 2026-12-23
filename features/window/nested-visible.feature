# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
#   https://doc.qt.io/qt-6/qml-qtquick-window.html#transientParent-prop
#   https://doc.qt.io/qt-6/qml-qtquick-window.html#visibility-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A window that belongs to a hidden window
  A window declared in another belongs to it, and is not on the screen
  before that one is. Told to be visible meanwhile, it reads hidden, and
  is shown a moment after the window it belongs to. From then on it goes
  by its own say: hiding the other window again leaves it as it is.

  Rule: It waits for the window it belongs to

    Background:
      Given the QML:
        """qml
        import QtQuick
        Window {
          id: root; objectName: "root"
          visible: true; width: 200; height: 100
          property string log
          function letGo() { inner.transientParent = null }
          Window {
            objectName: "outer"; width: 100; height: 80
            Window {
              id: inner; objectName: "inner"
              visible: true; width: 60; height: 40
              onVisibleChanged: root.log += "visible:" + visible + " "
              onVisibilityChanged: root.log += "visibility:" + visibility + " "
              Window { objectName: "deep"; visible: true; width: 30; height: 20 }
            }
          }
        }
        """

    @api-QtQuick.Window.visible @api-QtQuick.Window.visibility
    Scenario: A window declared visible in a hidden window is hidden
      When 50 milliseconds pass
      Then the property "visible" of "inner" is false
      And the property "visibility" of "inner" is 0
      And the property "visible" of "deep" is false
      And the property "log" of "root" is ""

    @api-QtQuick.Window.visible @api-QtQuick.Window.visibility
    Scenario: It is shown once the window it belongs to is
      When the method "show" of "outer" is called
      And 50 milliseconds pass
      Then the property "visible" of "inner" is true
      And the property "visibility" of "inner" is 2
      And the property "visible" of "deep" is true
      And the property "log" of "root" is "visible:true visibility:2 "

    @api-QtQuick.Window.visible
    Scenario: It stays shown when the window it belongs to is hidden again
      When the method "show" of "outer" is called
      And 50 milliseconds pass
      And the method "hide" of "outer" is called
      And 50 milliseconds pass
      Then the property "visible" of "inner" is true
      And the property "log" of "root" is "visible:true visibility:2 "

    @api-QtQuick.Window.show-method
    Scenario: show() shows it at once
      When the method "show" of "inner" is called
      Then the property "visible" of "inner" is true
      And the property "visibility" of "inner" is 2

    @api-QtQuick.Window.visible
    Scenario: Told not to be visible, it is not shown with the window it belongs to
      When the property "visible" of "inner" is set to false
      And the method "show" of "outer" is called
      And 50 milliseconds pass
      Then the property "visible" of "inner" is false
      And the property "log" of "root" is ""

    @api-QtQuick.Window.visible
    Scenario: Told to be visible while the window it belongs to is hidden, it waits
      When the property "visible" of "inner" is set to false
      And the property "visible" of "inner" is set to true
      Then the property "visible" of "inner" is false
      When the method "show" of "outer" is called
      And 50 milliseconds pass
      Then the property "visible" of "inner" is true

    @api-QtQuick.Window.visibility
    Scenario: Told a visibility while the window it belongs to is hidden, it waits
      When the property "visibility" of "inner" is set to 4
      Then the property "visible" of "inner" is false
      And the property "visibility" of "inner" is 0
      When the method "show" of "outer" is called
      And 50 milliseconds pass
      Then the property "visibility" of "inner" is 4

    @api-QtQuick.Window.hide-method
    Scenario: hide() is for a window that is shown, and does not end the wait
      When the method "hide" of "inner" is called
      And the method "show" of "outer" is called
      And 50 milliseconds pass
      Then the property "visible" of "inner" is true

    @api-QtQuick.Window.transientParent @api-QtQuick.Window.visible
    Scenario: A window that belongs to no other any more is shown at once
      When the method "letGo" of "root" is called
      Then the property "visible" of "inner" is true

    @api-QtQuick.Window.visibility @api-QtQuick.Window.visible
    Scenario: Told a visibility and then not to be visible, it is still shown so
      When the property "visibility" of "inner" is set to 4
      And the property "visible" of "inner" is set to false
      And the method "show" of "outer" is called
      And 50 milliseconds pass
      Then the property "visible" of "inner" is true
      And the property "visibility" of "inner" is 4

    @api-QtQuick.Window.visibility @api-QtQuick.Window.visible
    Scenario: Told the hidden visibility, it is not shown, whatever its visible says
      When the property "visibility" of "inner" is set to 0
      And the property "visible" of "inner" is set to true
      And the method "show" of "outer" is called
      And 50 milliseconds pass
      Then the property "visible" of "inner" is false

    @api-QtQuick.Window.visibility @api-QtQuick.Window.visible
    Scenario: Told the automatic visibility, it goes by its visible again
      When the property "visibility" of "inner" is set to 4
      And the property "visibility" of "inner" is set to 1
      Then the property "visible" of "inner" is false
      When the method "show" of "outer" is called
      And 50 milliseconds pass
      Then the property "visibility" of "inner" is 2

    @api-QtQuick.Window.visibility @api-QtQuick.Window.visible
    Scenario: The automatic visibility does not show one that was not told to be visible
      When the property "visible" of "inner" is set to false
      And the property "visibility" of "inner" is set to 1
      Then the property "visible" of "inner" is false
      When the method "show" of "outer" is called
      And 50 milliseconds pass
      Then the property "visible" of "inner" is false

  Rule: Closing it does not end the wait

    Background:
      Given the QML:
        """qml
        import QtQuick
        Window {
          id: root; objectName: "root"
          visible: true; width: 200; height: 100
          property int asked: 0
          Window {
            objectName: "outer"; width: 100; height: 80
            Window { objectName: "inner"; width: 60; height: 40; onClosing: root.asked++ }
          }
        }
        """

    @api-QtQuick.Window.close-method @api-QtQuick.Window.closing-signal
    Scenario: A window that was never shown is not asked
      When the property "visible" of "inner" is set to true
      And the method "close" of "inner" is called
      Then the property "asked" of "root" is 0
      When the method "show" of "outer" is called
      And 50 milliseconds pass
      Then the property "visible" of "inner" is true

    @api-QtQuick.Window.close-method @api-QtQuick.Window.closing-signal
    Scenario: A window that was shown before is asked, and waits on
      When the method "show" of "inner" is called
      And the method "hide" of "inner" is called
      And the property "visible" of "inner" is set to true
      And the method "close" of "inner" is called
      Then the property "asked" of "root" is 1
      And the property "visible" of "inner" is false
      When the method "show" of "outer" is called
      And 50 milliseconds pass
      Then the property "visible" of "inner" is true

  Rule: Whatever makes it visible, and whichever window it belongs to

    @api-QtQuick.Window.visibility
    Scenario: A window declared maximized waits, and is shown maximized
      Given the QML:
        """qml
        import QtQuick
        Window {
          visible: true; width: 200; height: 100
          Window {
            objectName: "outer"; width: 100; height: 80
            Window { objectName: "inner"; visibility: Window.Maximized }
          }
        }
        """
      When 50 milliseconds pass
      Then the property "visible" of "inner" is false
      And the property "visibility" of "inner" is 0
      When the method "show" of "outer" is called
      And 50 milliseconds pass
      Then the property "visible" of "inner" is true
      And the property "visibility" of "inner" is 4

    @api-QtQuick.Window.visible
    Scenario: A window in an item of a hidden window waits too
      Given the QML:
        """qml
        import QtQuick
        Window {
          visible: true; width: 200; height: 100
          Window {
            objectName: "outer"; width: 100; height: 80
            Item { Item { Window { objectName: "inner"; visible: true } } }
          }
        }
        """
      When 50 milliseconds pass
      Then the property "visible" of "inner" is false
      When the method "show" of "outer" is called
      And 50 milliseconds pass
      Then the property "visible" of "inner" is true

    @api-QtQuick.Window.transientParent @api-QtQuick.Window.visible
    Scenario: A window waits for the window it was given to belong to
      Given the QML:
        """qml
        import QtQuick
        Window {
          visible: true; width: 200; height: 100
          Window { id: other; objectName: "other"; width: 100; height: 80 }
          Window { objectName: "tool"; transientParent: other; visible: true }
        }
        """
      When 50 milliseconds pass
      Then the property "visible" of "tool" is false
      When the method "show" of "other" is called
      And 50 milliseconds pass
      Then the property "visible" of "tool" is true

    # Qt does not say which of the two is shown first.
    @api-QtQuick.Window.transientParent @api-QtQuick.Window.visible
    Scenario: A window given to another hidden window as it is about to be shown waits for that one
      Given the QML:
        """qml
        import QtQuick
        Window {
          id: root; objectName: "root"
          visible: true; width: 200; height: 100
          readonly property int shown: one.visible + two.visible
          property bool moved
          function move(other) { if (!moved) { moved = true; other.transientParent = late } }
          Window { id: first; objectName: "first"; width: 100; height: 80 }
          Window { id: late; objectName: "late"; width: 100; height: 80 }
          Window { id: one; transientParent: first; visible: true; onVisibleChanged: root.move(two) }
          Window { id: two; transientParent: first; visible: true; onVisibleChanged: root.move(one) }
        }
        """
      When the method "show" of "first" is called
      And 50 milliseconds pass
      Then the property "shown" of "root" is 1
      When the method "show" of "late" is called
      And 50 milliseconds pass
      Then the property "shown" of "root" is 2

    @api-QtQuick.Window.transientParent @api-QtQuick.Window.visible
    Scenario: A window stays hidden when the one it waits for is destroyed, until it is told again
      Given the QML:
        """qml
        import QtQuick
        Window {
          objectName: "root"; visible: true; width: 200; height: 100
          property var gone
          function wait() { gone = made.createObject(null); tool.transientParent = gone; tool.visible = true }
          function end() { gone.destroy() }
          Component { id: made; Window { width: 100; height: 80 } }
          Window { id: tool; objectName: "tool"; width: 60; height: 40 }
        }
        """
      When the method "wait" of "root" is called
      And the method "end" of "root" is called
      And 50 milliseconds pass
      Then the property "visible" of "tool" is false
      When the property "visible" of "tool" is set to true
      Then the property "visible" of "tool" is true

    @api-QtQuick.Window.visible
    Scenario: A binding that turns true while the window it belongs to is hidden is heard later
      Given the QML:
        """qml
        import QtQuick
        Window {
          objectName: "root"; visible: true; width: 200; height: 100
          property bool wanted
          Window {
            objectName: "outer"; width: 100; height: 80
            Window { objectName: "inner"; visible: root.wanted }
          }
          id: root
        }
        """
      When the property "wanted" of "root" is set to true
      And 50 milliseconds pass
      Then the property "visible" of "inner" is false
      When the method "show" of "outer" is called
      And 50 milliseconds pass
      Then the property "visible" of "inner" is true
      When the property "wanted" of "root" is set to false
      Then the property "visible" of "inner" is false

    @api-QtQuick.Window.transientParent @api-QtQuick.Window.visible
    Scenario: A window declared to belong to no other does not wait
      Given the QML:
        """qml
        import QtQuick
        Window {
          visible: true; width: 200; height: 100
          Window {
            objectName: "outer"; width: 100; height: 80
            Window { objectName: "free"; transientParent: null; visible: true }
          }
        }
        """
      Then the property "visible" of "free" is true
      And the property "visible" of "outer" is false

  Rule: In a window that is shown

    @api-QtQuick.Window.visible
    Scenario: A window declared visible is shown a moment after the window it is in
      Given the QML:
        """qml
        import QtQuick
        Window {
          visible: true; width: 200; height: 100
          Window {
            objectName: "inner"; visible: true
            property bool atStart
            Component.onCompleted: atStart = visible
          }
        }
        """
      When 50 milliseconds pass
      Then the property "atStart" of "inner" is false
      And the property "visible" of "inner" is true

    @api-QtQuick.Window.visible
    Scenario: A window made while the window it belongs to is shown is shown at once
      Given the QML:
        """qml
        import QtQuick
        Window {
          objectName: "root"; visible: true; width: 200; height: 100
          property bool atStart
          function make() { made.createObject(root) }
          id: root
          Component {
            id: made
            Window { visible: true; Component.onCompleted: root.atStart = visible }
          }
        }
        """
      When 50 milliseconds pass
      And the method "make" of "root" is called
      Then the property "atStart" of "root" is true
