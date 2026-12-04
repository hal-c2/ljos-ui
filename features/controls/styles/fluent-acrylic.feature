# Sources:
#   https://learn.microsoft.com/en-us/windows/apps/design/style/acrylic
#   https://learn.microsoft.com/en-us/windows/apps/design/style/mica
#   https://learn.microsoft.com/en-us/windows/apps/design/controls/dialogs-and-flyouts
#   https://learn.microsoft.com/en-us/uwp/api/windows.ui.viewmanagement.uisettings
#   docs/research/liquid-glass.md (section 7, the Windows fallbacks)
#   features/items/backdrop-effect.feature
# Fluent's in-app Acrylic is a BackdropEffect: what lies beneath a popup is
# blurred (30 px) and tinted by the flyout colour at 85 % in the light
# theme (#fcfcfc), so black and white stripes under it read as their mean,
# #808080, and the tint lays 0.85 * 0xfc + 0.15 * 0x80 = 0xe9 over it.
# Mica draws the desktop's wallpaper, which an application cannot see, so
# the window stays the solid colour Mica settles on (#f3f3f3, light).

@ljos-only
Feature: Fluent's Acrylic
  The flyouts, menus and tooltips of Ljos.Controls.Fluent and of
  QtQuick.Controls.FluentWinUI3 are Acrylic: they blur what lies beneath
  them, as Windows 11's do. With "Transparency effects" off (reduced
  transparency) they are the solid colour they were before. The window
  and dialogs stay solid.

  Rule: What a flyout is drawn on

    Scenario: A popup blurs what lies beneath it
      Given the system setting "color scheme" is "light"
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.Fluent
        Rectangle {
          width: 200; height: 200; color: "#000000"
          Repeater {
            model: 25
            Rectangle { x: index * 8; width: 4; height: 200; color: "#ffffff" }
          }
          Popup {
            objectName: "popup"
            x: 50; y: 50; width: 100; height: 100
            visible: true
          }
        }
        """
      When 400 milliseconds pass
      Then the pixel at 100, 100 of the window is within 8 of "#e9e9e9"
      And the pixel at 101, 100 of the window is within 8 of "#e9e9e9"

    Scenario: An Acrylic popup casts its shadow
      # Depth 16: the light theme's shadow (#24000000, 14 %) 8 px down,
      # blurred 16 px. 4 px under the popup's bottom edge, inside the
      # offset shadow, about 60 % of it shows: 255 × (1 − 0.14 × 0.6) is
      # about #eaeaea. Without a shadow it would be the white beneath.
      Given the system setting "color scheme" is "light"
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.Fluent
        Rectangle {
          width: 200; height: 200; color: "#ffffff"
          Popup {
            x: 50; y: 50; width: 100; height: 100
            visible: true
          }
        }
        """
      When 400 milliseconds pass
      Then the pixel at 100, 154 of the window is within 12 of "#eaeaea"
      And the pixel at 100, 190 of the window is "#ffffff"

    Scenario: Under reduced transparency it is the solid colour
      Given the system setting "color scheme" is "light"
      And the system setting "reduced transparency" is true
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.Fluent
        Rectangle {
          width: 200; height: 200; color: "#000000"
          Repeater {
            model: 25
            Rectangle { x: index * 8; width: 4; height: 200; color: "#ffffff" }
          }
          Popup {
            x: 50; y: 50; width: 100; height: 100
            visible: true
          }
        }
        """
      When 400 milliseconds pass
      Then the pixel at 100, 100 of the window is "#fcfcfc"
      And the pixel at 101, 100 of the window is "#fcfcfc"

    Scenario: It turns solid while the application runs
      Given the system setting "color scheme" is "light"
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.Fluent
        Rectangle {
          width: 200; height: 200; color: "#000000"
          Repeater {
            model: 25
            Rectangle { x: index * 8; width: 4; height: 200; color: "#ffffff" }
          }
          Popup {
            x: 50; y: 50; width: 100; height: 100
            visible: true
          }
        }
        """
      When the system setting "reduced transparency" changes to true
      And 400 milliseconds pass
      Then the pixel at 100, 100 of the window is "#fcfcfc"

  Rule: What stays solid

    Scenario: A dialog is not Acrylic
      Given the system setting "color scheme" is "light"
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.Fluent
        Rectangle {
          width: 200; height: 200; color: "#000000"
          Repeater {
            model: 25
            Rectangle { x: index * 8; width: 4; height: 200; color: "#ffffff" }
          }
          Dialog {
            x: 50; y: 50; width: 100; height: 100
            visible: true
          }
        }
        """
      When 400 milliseconds pass
      Then the pixel at 100, 100 of the window is "#f3f3f3"

    Scenario: The window is the solid colour Mica settles on
      Given the system setting "color scheme" is "light"
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.Fluent
        ApplicationWindow {
          width: 200; height: 200; visible: true
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 100 of the window is "#f3f3f3"
