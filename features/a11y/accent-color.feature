# Sources:
#   https://developer.apple.com/documentation/appkit/nscolor/controlaccentcolor
#   https://developer.apple.com/documentation/appkit/nscolor/systemcolorsdidchangenotification
#   https://developer.apple.com/design/human-interface-guidelines/color
#   https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html
#   https://doc.qt.io/qt-6/qml-color.html
#   docs/ARCHITECTURE.md (section 14, SystemPrefs)
# Qt.styleHints has no accent colour in Qt: accentColor is ours, and the
# oracle cannot change what its platform prefers, so these scenarios run on
# Ljós only.

@ljos-only @a11y
Feature: The system's accent colour reaches the application
  The user picks an accent colour for their controls in the system's
  settings: macOS's Appearance settings, or a Linux desktop that says one
  through the settings portal. Qt.styleHints.accentColor is that colour,
  as the system draws it in the colour scheme the application shows, and
  an invalid colour while the system names none. A binding follows it when
  the user picks another.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property color accent: Qt.styleHints.accentColor
        property bool said: Qt.styleHints.accentColor.valid
        function ask(scheme) { Qt.styleHints.colorScheme = scheme }
      }
      """

  Rule: The accent is the system's while it names one

    Scenario: A system that names no accent gives an invalid colour
      Then the property "said" of "root" is false

    Scenario: A system's accent is there when the application starts
      Given the system setting "accent color" is "#af52de"
      Then the property "accent" of "root" is "#af52de"
      And the property "said" of "root" is true

    Scenario: A binding follows the accent the user picks
      When the system setting "accent color" changes to "#af52de"
      And the system setting "accent color" changes to "#ff9500"
      Then the property "accent" of "root" is "#ff9500"

    Scenario: An accent the system no longer names is invalid again
      When the system setting "accent color" changes to "#af52de"
      And the system setting "accent color" changes to "none"
      Then the property "said" of "root" is false

  Rule: The accent is drawn for the colour scheme the application shows

    Scenario Outline: The accent of the scheme in effect is read
      Given the system setting "color scheme" is "<scheme>"
      When the system setting "accent color" changes to "#007aff/#0a84ff"
      Then the property "accent" of "root" is "<accent>"

      Examples:
        | scheme | accent  |
        | light  | #007aff |
        | dark   | #0a84ff |

    Scenario: A scheme the application asks for gives that scheme's accent
      When the system setting "accent color" changes to "#007aff/#0a84ff"
      And the method "ask" of "root" is called with 2
      Then the property "accent" of "root" is "#0a84ff"

  Rule: A Linux desktop says its accent through the settings portal

    Scenario: The portal's accent colour is read
      When the desktop setting "org.freedesktop.appearance" "accent-color" changes to (0.6, 0.2, 0.8)
      Then the property "accent" of "root" is "#9933cc"

    Scenario: An accent outside the colour range is no accent
      When the desktop setting "org.freedesktop.appearance" "accent-color" changes to (0.6, 0.2, 0.8)
      And the desktop setting "org.freedesktop.appearance" "accent-color" changes to (-1.0, -1.0, -1.0)
      Then the property "said" of "root" is false
