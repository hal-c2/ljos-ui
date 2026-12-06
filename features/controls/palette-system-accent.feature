# Sources:
#   https://doc.qt.io/qt-6/qpalette.html#ColorRole-enum
#   https://doc.qt.io/qt-6/qml-qtquick-controls-control.html#palette-prop
#   https://developer.apple.com/documentation/appkit/nscolor/controlaccentcolor
#   https://developer.apple.com/design/human-interface-guidelines/color
#   https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html
#   features/a11y/accent-color.feature
# Qt takes `palette.accent` from its platform, and the oracle cannot be
# given a system's accent, so these scenarios run on Ljós only. #1024: on
# a Mac, Qt.styleHints.accentColor said #007aff while palette.accent
# stayed #308cc6.

@ljos-only @api-QtQuick.Controls.Control.palette
Feature: The palette's accent is the system's
  The accent colour role is the one the user picked in the system's
  settings, as Qt.styleHints.accentColor reads it, wherever the
  application set none: on every control, window and popup, in the
  colour scheme shown, and again each time the user picks another. While
  the system names none it is the style's. A control that is not enabled
  keeps the style's paler accent, and an accent the application set on a
  palette stays over the system's. Only the accent follows: the
  highlight is a role of the style's, and a system that has a highlight
  colour of its own (macOS) sets it apart from the accent.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      ApplicationWindow {
        objectName: "root"
        width: 300; height: 300; visible: true
        function ask(scheme) { Qt.styleHints.colorScheme = scheme }
        Button { objectName: "free"; text: "B" }
        Button { objectName: "off"; y: 40; text: "B"; enabled: false }
        Label { objectName: "words"; y: 80; text: "L" }
        Popup { objectName: "over" }
        Item { objectName: "plain"; y: 260 }
        Pane {
          objectName: "outer"
          y: 120
          palette.accent: "#123456"
          Button { objectName: "inside"; text: "B" }
        }
        Button {
          objectName: "own"
          x: 150
          text: "B"
          palette.accent: "#654321"
          function forget() { palette.accent = undefined }
        }
      }
      """

  Rule: The palette's accent is the system's while it names one

    Scenario: A system that names no accent leaves the style's
      Then the property "palette.accent" of "free" is "#308cc6"
      And the property "palette.accent" of "root" is "#308cc6"

    Scenario Outline: The system's accent is there when the application starts
      Given the system setting "accent color" is "#af52de"
      Then the property "palette.accent" of "<object>" is "#af52de"

      Examples:
        | object |
        | free   |
        | words  |
        | root   |
        | over   |

    Scenario: The palette follows the accent the user picks
      When the system setting "accent color" changes to "#af52de"
      And the system setting "accent color" changes to "#ff9500"
      Then the property "palette.accent" of "free" is "#ff9500"
      And the property "palette.active.accent" of "free" is "#ff9500"
      And the property "palette.accent" of "root" is "#ff9500"

    Scenario: An accent the system no longer names is the style's again
      When the system setting "accent color" changes to "#af52de"
      And the system setting "accent color" changes to "none"
      Then the property "palette.accent" of "free" is "#308cc6"
      And the property "palette.accent" of "root" is "#308cc6"

    Scenario: A control that is not enabled keeps the style's paler accent
      When the system setting "accent color" changes to "#af52de"
      Then the property "palette.accent" of "off" is "#919191"
      And the property "palette.disabled.accent" of "free" is "#919191"

    Scenario: A plain item keeps the style's accent
      When the system setting "accent color" changes to "#af52de"
      Then the property "palette.accent" of "plain" is "#308cc6"

    Scenario: The highlight stays the style's
      When the system setting "accent color" changes to "#af52de"
      Then the property "palette.highlight" of "free" is "#0066ff"

    Scenario: The portal's accent reaches the palette
      When the desktop setting "org.freedesktop.appearance" "accent-color" changes to (0.6, 0.2, 0.8)
      Then the property "palette.accent" of "free" is "#9933cc"

  Rule: The accent is drawn for the colour scheme the application shows

    Scenario Outline: The accent of the scheme in effect is the palette's
      Given the system setting "color scheme" is "<scheme>"
      When the system setting "accent color" changes to "#007aff/#0a84ff"
      Then the property "palette.accent" of "free" is "<accent>"

      Examples:
        | scheme | accent  |
        | light  | #007aff |
        | dark   | #0a84ff |

    Scenario: A scheme the application asks for gives that scheme's accent
      When the system setting "accent color" changes to "#007aff/#0a84ff"
      And the method "ask" of "root" is called with 2
      Then the property "palette.accent" of "free" is "#0a84ff"

  Rule: An accent the application set stays over the system's

    Scenario: An accent set on a control, or above it, stays
      When the system setting "accent color" changes to "#af52de"
      Then the property "palette.accent" of "own" is "#654321"
      And the property "palette.accent" of "outer" is "#123456"
      And the property "palette.accent" of "inside" is "#123456"

    Scenario: An accent set while the application runs stays when the user picks another
      When the system setting "accent color" changes to "#af52de"
      And the property "palette.accent" of "free" is set to "#abcdef"
      And the system setting "accent color" changes to "#ff9500"
      Then the property "palette.accent" of "free" is "#abcdef"

    Scenario: An accent taken back is the system's again
      When the system setting "accent color" changes to "#af52de"
      And the method "forget" of "own" is called
      Then the property "palette.accent" of "own" is "#af52de"
      When the system setting "accent color" changes to "#ff9500"
      Then the property "palette.accent" of "own" is "#ff9500"
