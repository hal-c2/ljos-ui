# Sources:
#   https://doc.qt.io/qt-6/qtquickcontrols-macos.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-abstractbutton.html
# Qt ships the macOS style only on macOS, so there is no Qt on this
# platform to hold these scenarios to; Ljós has the style everywhere.

@ljos-only
Feature: A button of the macOS style
  `import QtQuick.Controls.macOS` gives the controls of Qt's macOS
  style. A flat, icon-only button is the shape of a toolbar item: no
  plate of its own, its text its tooltip and accessible name. A name
  in `icon.name` asks for a system symbol: a window on macOS shows the
  SF Symbol, as Qt's cocoa platform does, and here, with no icon theme,
  a name shows nothing and the source is shown, as in every style. A
  control the macOS style does not support (a switch) is Fusion's, as
  Qt's docs say. A highlighted or checked button is filled with the
  accent, the window's default button of Apple's guidelines, and darker
  while held.

  Rule: A toolbar button

    Background:
      Given a 16 by 16 image file "red.png" filled with "#ff0000"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Item {
          width: 300; height: 200
          Button {
            objectName: "toolbar"
            text: "Sidebar"
            Accessible.name: text
            ToolTip.delay: 500
            ToolTip.text: text
            ToolTip.visible: hovered || visualFocus
            display: AbstractButton.IconOnly
            flat: true
            icon.name: "sidebar.left"
            icon.source: "red.png"
            icon.width: 20
            icon.height: 20
            // The plate's children: its shadow, then its focus ring.
            readonly property var ring: background.children[1]
            readonly property bool ringShown: ring.visible
            readonly property real ringWidth: ring.border.width
          }
          Button { objectName: "plain"; y: 60 }
          Switch { objectName: "box"; y: 120; text: "On" }
        }
        """

    Scenario Outline: The button keeps what it was given
      Then the property "<property>" of "toolbar" is <value>

      Examples:
        | property   | value |
        | flat       | true  |
        | display    | 0     |
        | icon.width | 20    |
        | icon.height | 20   |

    Scenario: The icon alone is the content
      Then the property "implicitContentWidth" of "toolbar" is 16
      And the property "implicitContentHeight" of "toolbar" is 16

    Scenario: A flat button shows no plate
      Then the property "background.visible" of "toolbar" is false

    Scenario Outline: The button's text is its tooltip and accessible name
      Then the property "<property>" of "toolbar" is "Sidebar"

      Examples:
        | property         |
        | Accessible.name  |
        | ToolTip.text     |

    @api-QtQuick.Controls.Control.visualFocus
    # The ring is drawn wholly outside the button, 3 points wide as the
    # HIG's is, and the plate's own edge is left alone
    # (styles/macos.feature): a flat button's has no stroke.
    Scenario: Tab shows a flat button's focus ring without a plate
      When the user presses "Tab"
      Then the property "visualFocus" of "toolbar" is true
      And the property "background.visible" of "toolbar" is true
      And the property "background.border.width" of "toolbar" is 0
      And the property "background.color" of "toolbar" is "#00000000"
      And the property "ringShown" of "toolbar" is true
      And the property "ringWidth" of "toolbar" is 3

    Scenario Outline: A button without text has the size of its background
      Then the property "<property>" of "plain" is <value>

      Examples:
        | property                 | value |
        | implicitBackgroundWidth  | 64    |
        | implicitBackgroundHeight | 21    |
        | implicitWidth            | 64    |
        | implicitHeight           | 21    |
        | background.radius        | 6     |
        | background.visible       | true  |

    Scenario: A control the style does not support still resolves
      Then the property "text" of "box" is "On"
      And the log has no warnings

  Rule: A push button

    Scenario Outline: A button with text is as high as one without
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Button { objectName: "labelled"; text: "OK" }
        """
      Then the property "<property>" of "labelled" is <value>

      Examples:
        | property       | value |
        | implicitHeight | 21    |
        | leftPadding    | 12    |

    Scenario Outline: A button held down changes colour
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Item {
          width: 200; height: 100
          Button { objectName: "held"; width: 100; height: 40; <state> }
        }
        """
      When the user presses the pointer at 20, 20
      Then the property "down" of "held" is true
      And the property "background.color" of "held" is "<colour>"

      # #2a7aac is Qt.darker of the palette's accent, #308cc6, by 1.15.
      Examples:
        | state                         | colour  |
        | text: "OK"                    | #bdbdbd |
        | highlighted: true             | #2a7aac |
        | checked: true                 | #2a7aac |
        | flat: true; highlighted: true | #2a7aac |

  Rule: The style by name

    Scenario: The variable names the macOS style
      Given the application starts with "QT_QUICK_CONTROLS_STYLE" set to "macOS"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Button { objectName: "named" }
        """
      When 100 milliseconds pass
      Then the property "background.radius" of "named" is 6
