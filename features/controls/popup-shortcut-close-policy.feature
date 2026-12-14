# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-shortcut.html#context-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#closePolicy-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#modal-prop
# Verified on Qt 6.12.1 (qmltestrunner, offscreen), #1363: only a popup
# that is modal or closes on Escape keeps the window's shortcuts, and a
# shortcut that a Window (not an item in it) holds in a property is kept
# by none. One an item holds in a property is kept like one declared in it.

@qt-parity
Feature: Only a popup that is modal or closes on Escape keeps the window's shortcuts
  A popup the user leaves with Escape, or one that is modal, takes the
  window's keys while it is shown: the window's own shortcuts wait. A
  popup that is neither, one that closes only on a press outside, say, or
  never closes by itself, leaves the window its shortcuts. When several
  are shown, the topmost one that keeps them decides, and what is above
  it waits too. A shortcut a window holds in one of its properties is not
  in the window's content, so no popup keeps it.

  Rule: The topmost popup that is modal or closes on Escape keeps the shortcuts
    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          width: 400; height: 400
          property string log: ""
          Shortcut { sequence: "Ctrl+P"; onActivated: root.log += "P" }
          property Shortcut held: Shortcut { sequence: "Ctrl+H"; onActivated: root.log += "H" }
          Popup { objectName: "modal"; modal: true; width: 100; height: 100 }
          Popup { objectName: "escape"; width: 100; height: 100 }
          Popup { objectName: "stuck"; modal: true; closePolicy: Popup.NoAutoClose; width: 100; height: 100 }
          Popup {
            objectName: "outside"; closePolicy: Popup.CloseOnPressOutside; width: 100; height: 100
            Shortcut { sequence: "Ctrl+O"; onActivated: root.log += "O" }
          }
          Popup { objectName: "outsideParent"; closePolicy: Popup.CloseOnPressOutsideParent; width: 100; height: 100 }
          Popup { objectName: "releaseOutside"; closePolicy: Popup.CloseOnReleaseOutside; width: 100; height: 100 }
          Popup { objectName: "never"; closePolicy: Popup.NoAutoClose; width: 100; height: 100 }
        }
        """

    Scenario Outline: Under a shown popup that <closes>, the window's shortcuts <act>
      When the method "open" of "<popup>" is called
      And the user presses "Ctrl+P"
      And the user presses "Ctrl+H"
      Then the property "log" of "root" is "<log>"

      Examples:
        | popup          | closes                        | act      | log |
        | escape         | closes on Escape              | wait     |     |
        | outside        | closes on a press outside     | act      | PH  |
        | outsideParent  | closes on a press beside it   | act      | PH  |
        | releaseOutside | closes on a release outside   | act      | PH  |
        | never          | never closes by itself        | act      | PH  |

      # The oracle's qml6 times out driving keys under a modal popup;
      # these rows were read from Qt 6.12.1 with qmltestrunner instead.
      @ljos-only
      Examples:
        | popup | closes                    | act  | log |
        | modal | is modal                  | wait |     |
        | stuck | is modal and never closes | wait |     |

    Scenario: A popup that leaves the shortcuts, shown above one that keeps them, waits too
      When the method "open" of "escape" is called
      And the method "open" of "outside" is called
      And the user presses "Ctrl+P"
      And the user presses "Ctrl+O"
      Then the property "log" of "root" is ""

    Scenario: A popup that keeps the shortcuts, shown above one that leaves them, keeps them
      When the method "open" of "outside" is called
      And the method "open" of "escape" is called
      And the user presses "Ctrl+P"
      And the user presses "Ctrl+O"
      Then the property "log" of "root" is ""

  # The oracle's qml6 times out driving keys into a Window it is given as
  # the root; these were read from Qt 6.12.1 with qmltestrunner instead.
  @ljos-only
  Rule: No popup keeps a shortcut a Window holds in a property
    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Window {
          id: win
          objectName: "win"
          width: 400; height: 400; visible: true
          property string log: ""
          Shortcut { sequence: "Ctrl+P"; onActivated: win.log += "P" }
          property Shortcut held: Shortcut { sequence: "Ctrl+H"; onActivated: win.log += "H" }
          property var loose: Shortcut { sequence: "Ctrl+V"; onActivated: win.log += "V" }
          property list<QtObject> many: [
            Shortcut { sequence: "Ctrl+L"; onActivated: win.log += "L" }
          ]
          Item {
            property Shortcut inner: Shortcut { sequence: "Ctrl+G"; onActivated: win.log += "G" }
          }
          Popup { objectName: "modal"; modal: true; width: 100; height: 100 }
          Popup { objectName: "escape"; width: 100; height: 100 }
        }
        """

    Scenario Outline: Under a shown <popup> popup, only the shortcuts the window holds in properties act
      When the method "open" of "<popup>" is called
      And the user presses "Ctrl+P"
      And the user presses "Ctrl+H"
      And the user presses "Ctrl+V"
      And the user presses "Ctrl+L"
      And the user presses "Ctrl+G"
      Then the property "log" of "win" is "HVL"

      Examples:
        | popup  |
        | modal  |
        | escape |

  # The oracle's qml6 times out driving keys into a Window it is given as
  # the root; these were read from Qt 6.12.1 with qmltestrunner instead.
  @ljos-only
  Rule: No popup keeps a shortcut an ApplicationWindow holds in a property
    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        ApplicationWindow {
          id: win
          objectName: "win"
          width: 400; height: 400; visible: true
          property string log: ""
          Shortcut { sequence: "Ctrl+P"; onActivated: win.log += "P" }
          property Shortcut held: Shortcut { sequence: "Ctrl+H"; onActivated: win.log += "H" }
          property var loose: Shortcut { sequence: "Ctrl+V"; onActivated: win.log += "V" }
          property list<QtObject> many: [
            Shortcut { sequence: "Ctrl+L"; onActivated: win.log += "L" }
          ]
          Item {
            property Shortcut inner: Shortcut { sequence: "Ctrl+G"; onActivated: win.log += "G" }
          }
          Popup { objectName: "modal"; modal: true; width: 100; height: 100 }
          Popup { objectName: "escape"; width: 100; height: 100 }
        }
        """

    Scenario Outline: Under a shown <popup> popup, only the shortcuts the application window holds in properties act
      When the method "open" of "<popup>" is called
      And the user presses "Ctrl+P"
      And the user presses "Ctrl+H"
      And the user presses "Ctrl+V"
      And the user presses "Ctrl+L"
      And the user presses "Ctrl+G"
      Then the property "log" of "win" is "HVL"

      Examples:
        | popup  |
        | modal  |
        | escape |

  # The oracle's qml6 times out driving keys into a Window it is given as
  # the root; these were read from Qt 6.12.1 with qmltestrunner instead.
  @ljos-only
  Rule: With no popup shown, every shortcut of the window acts
    Scenario: A shortcut declared in a window and one held in its property both act
      Given the QML:
        """qml
        import QtQuick
        Window {
          id: win
          objectName: "win"
          width: 400; height: 400; visible: true
          property string log: ""
          Shortcut { sequence: "Ctrl+P"; onActivated: win.log += "P" }
          property Shortcut held: Shortcut { sequence: "Ctrl+H"; onActivated: win.log += "H" }
        }
        """
      When the user presses "Ctrl+P"
      And the user presses "Ctrl+H"
      Then the property "log" of "win" is "PH"
