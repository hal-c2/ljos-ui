# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#activeFocus-prop
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: The keyboard of a window that is shown and hidden
  A window that is shown takes the keyboard, however it was told to be
  shown, and what has focus in it has active focus.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Window {
        id: root; objectName: "root"; visible: true; width: 400; height: 300
        property bool wanted: false
        property Window made: null
        readonly property bool madeHasKeys: made?.activeFocusItem?.mine === true && !field.activeFocus
        function makeShown() { made = later.createObject(holder, { visible: true }) }
        function makeHidden() { made = later.createObject(holder) }
        function showMade() { made.visible = true }
        function hideMade() { made.visible = false }
        Item { id: field; objectName: "field"; focus: true; function take() { root.requestActivate(); forceActiveFocus() } }
        Component {
          id: later
          Window { width: 100; height: 100; Item { property bool mine: true; focus: true } }
        }
        Item {
          id: holder
          Window {
            objectName: "other"; width: 200; height: 160
            Item { objectName: "own"; focus: true }
            Item { Window { objectName: "inner"; Item { objectName: "within"; focus: true } } }
          }
          Window { visible: root.wanted; width: 200; height: 160; Item { objectName: "bound"; focus: true } }
        }
      }
      """
    When 100 milliseconds pass

  Rule: However a window is shown, it takes the keyboard

    @qt-parity @api-QtQuick.Window.visible
    Scenario Outline: Its <property> is set to <value>
      Then the property "activeFocus" of "field" is true
      When the property "<property>" of "other" is set to <value>
      And 100 milliseconds pass
      Then the property "activeFocus" of "own" is true
      And the property "activeFocus" of "field" is false

      Examples:
        | property   | value |
        | visible    | true  |
        | visibility | 2     |
        | visibility | 4     |
        | visibility | 5     |

    @qt-parity @api-QtQuick.Window.show
    Scenario Outline: It is shown with <method>()
      When the method "<method>" of "other" is called
      And 100 milliseconds pass
      Then the property "activeFocus" of "own" is true
      And the property "activeFocus" of "field" is false

      Examples:
        | method         |
        | show           |
        | showNormal     |
        | showMaximized  |
        | showFullScreen |

    @qt-parity @api-QtQuick.Window.visible
    Scenario: The binding on its visible becomes true
      When the property "wanted" of "root" is set to true
      And 100 milliseconds pass
      Then the property "activeFocus" of "bound" is true
      And the property "activeFocus" of "field" is false

    @qt-parity @api-QtQml.Component.createObject
    Scenario: It is made visible
      When the method "makeShown" of "root" is called
      And 100 milliseconds pass
      Then the property "madeHasKeys" of "root" is true

    @qt-parity @api-QtQml.Component.createObject
    Scenario: It is made hidden and shown later
      When the method "makeHidden" of "root" is called
      And 100 milliseconds pass
      Then the property "activeFocus" of "field" is true
      When the method "showMade" of "root" is called
      And 100 milliseconds pass
      Then the property "madeHasKeys" of "root" is true

  # Which window is active once one is hidden is the window system's say,
  # and Qt's offscreen one leaves that to nobody.
  Rule: However a window that no host shows is hidden, it gives the keyboard back

    @ljos-only @api-QtQuick.Window.visible
    Scenario Outline: Shown and hidden by its <property>
      When the property "<property>" of "other" is set to <shown>
      And 100 milliseconds pass
      Then the property "activeFocus" of "own" is true
      When the property "<property>" of "other" is set to <hidden>
      And 100 milliseconds pass
      Then the property "activeFocus" of "own" is false
      And the property "activeFocus" of "field" is true
      When the property "<property>" of "other" is set to <shown>
      And 100 milliseconds pass
      Then the property "activeFocus" of "own" is true

      Examples:
        | property   | shown | hidden |
        | visible    | true  | false  |
        | visibility | 2     | 0      |

    @ljos-only @api-QtQuick.Window.hide
    Scenario Outline: Shown by its visible and hidden with <method>()
      When the property "visible" of "other" is set to true
      And 100 milliseconds pass
      And the method "<method>" of "other" is called
      And 100 milliseconds pass
      Then the property "activeFocus" of "own" is false
      And the property "activeFocus" of "field" is true

      Examples:
        | method |
        | hide   |
        | close  |

    @ljos-only @api-QtQml.Component.createObject
    Scenario: A window that was made visible
      When the method "makeShown" of "root" is called
      And 100 milliseconds pass
      And the method "hideMade" of "root" is called
      And 100 milliseconds pass
      Then the property "activeFocus" of "field" is true

    @ljos-only @api-QtQuick.Window.visible
    Scenario Outline: The one it was shown over is hidden first, by its <property>
      When the property "<property>" of "other" is set to <shown>
      And 100 milliseconds pass
      And the property "wanted" of "root" is set to true
      And 100 milliseconds pass
      And the property "<property>" of "other" is set to <hidden>
      And 100 milliseconds pass
      Then the property "activeFocus" of "bound" is true
      When the property "wanted" of "root" is set to false
      And 100 milliseconds pass
      Then the property "activeFocus" of "own" is false
      And the property "activeFocus" of "field" is true

      Examples:
        | property   | shown | hidden |
        | visible    | true  | false  |
        | visibility | 2     | 0      |

    @ljos-only @api-QtQuick.Window.hide
    Scenario Outline: The one it was shown over is hidden first, with <method>()
      When the method "show" of "other" is called
      And 100 milliseconds pass
      And the property "wanted" of "root" is set to true
      And 100 milliseconds pass
      And the method "<method>" of "other" is called
      And 100 milliseconds pass
      Then the property "activeFocus" of "bound" is true
      When the property "wanted" of "root" is set to false
      And 100 milliseconds pass
      Then the property "activeFocus" of "own" is false
      And the property "activeFocus" of "field" is true

      Examples:
        | method |
        | hide   |
        | close  |

    @ljos-only @api-QtQuick.Window.visible
    Scenario: The one it was shown over is hidden and shown again
      When the property "visible" of "other" is set to true
      And 100 milliseconds pass
      And the property "wanted" of "root" is set to true
      And 100 milliseconds pass
      And the property "visible" of "other" is set to false
      And 100 milliseconds pass
      And the property "visible" of "other" is set to true
      And 100 milliseconds pass
      Then the property "activeFocus" of "own" is true
      When the property "wanted" of "root" is set to false
      And 100 milliseconds pass
      Then the property "activeFocus" of "own" is true
      When the property "visible" of "other" is set to false
      And 100 milliseconds pass
      Then the property "activeFocus" of "bound" is false
      And the property "activeFocus" of "field" is true

    @ljos-only @api-QtQuick.Window.visible
    Scenario: A window inside the one it was shown over is hidden first
      When the property "visible" of "other" is set to true
      And 100 milliseconds pass
      And the property "visible" of "inner" is set to true
      And 100 milliseconds pass
      And the property "wanted" of "root" is set to true
      And 100 milliseconds pass
      And the property "visible" of "inner" is set to false
      And 100 milliseconds pass
      And the property "wanted" of "root" is set to false
      And 100 milliseconds pass
      Then the property "activeFocus" of "within" is false
      And the property "activeFocus" of "own" is true

  Rule: A window that does not have the keyboard is hidden and leaves it where it is

    @qt-parity @api-QtQuick.Window.visible
    Scenario: Another window has it
      When the property "visible" of "other" is set to true
      And 100 milliseconds pass
      And the property "visible" of "inner" is set to true
      And 100 milliseconds pass
      Then the property "activeFocus" of "within" is true
      When the property "wanted" of "root" is set to true
      And 100 milliseconds pass
      And the property "visible" of "inner" is set to false
      And 100 milliseconds pass
      Then the property "activeFocus" of "bound" is true
      And the property "activeFocus" of "own" is false

    @qt-parity @api-QtQuick.Window.visible
    Scenario: The window all of them are declared in has it
      When the property "visible" of "other" is set to true
      And 100 milliseconds pass
      And the property "visible" of "inner" is set to true
      And 100 milliseconds pass
      And the method "take" of "field" is called
      And 100 milliseconds pass
      Then the property "activeFocus" of "field" is true
      When the property "visible" of "inner" is set to false
      And 100 milliseconds pass
      Then the property "activeFocus" of "field" is true
      And the property "activeFocus" of "own" is false
