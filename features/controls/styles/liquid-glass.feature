# Sources:
#   docs/research/liquid-glass.md
#   https://developer.apple.com/design/human-interface-guidelines/materials
#   https://developer.apple.com/design/human-interface-guidelines/toolbars
#   https://developer.apple.com/design/human-interface-guidelines/tab-bars
#   https://developer.apple.com/design/human-interface-guidelines/accessibility
#   https://developer.apple.com/documentation/swiftui/view/glasseffect(_:in:)
#   https://developer.apple.com/documentation/swiftui/glasseffectcontainer
#   https://developer.apple.com/videos/play/wwdc2025/219/
#   https://developer.apple.com/videos/play/wwdc2025/284/
#   https://developer.apple.com/videos/play/wwdc2025/323/
#   docs/DIALECT.md §4.16
# Qt has no Liquid Glass and ships the macOS and iOS styles only on Apple's
# platforms, so there is no Qt to hold these scenarios to. They hold Ljós
# to Apple's description of the material: what is glass (the controls and
# the navigation layer over the content), what never is (the content, and
# glass laid on glass), and the settings that turn it off or add to it.

@backlog @ljos-only
Feature: Liquid Glass in the macOS and iOS styles
  On macOS 26 and iOS 26 the controls and the bars, menus and popovers
  over an app's content are Liquid Glass: they blur and bend what lies
  under them, brighten where they are pressed, and flow together when
  they come close. The macOS and iOS styles draw it while the system has
  it and the user has not asked for less transparency, and keep their
  flat look otherwise. An app may turn it on or off with
  `MacOSTheme.glass` or `IOSTheme.glass`. The user's Clear or Tinted
  look, higher contrast and Show Borders change the glass, not whether
  it is there.

  Rule: The glass follows the system

    Scenario Outline: The styles draw glass while the system has it
      Given the system setting "liquid glass" is <system>
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.<style>
        Item {
          objectName: "probe"
          property bool glass: <theme>.glass
        }
        """
      Then the property "glass" of "probe" is <glass>

      Examples:
        | style | theme      | system | glass |
        | macOS | MacOSTheme | true   | true  |
        | macOS | MacOSTheme | false  | false |
        | iOS   | IOSTheme   | true   | true  |
        | iOS   | IOSTheme   | false  | false |

    Scenario Outline: Less transparency keeps the flat look
      Given the system setting "liquid glass" is true
      And the system setting "reduced transparency" is true
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.<style>
        Item {
          objectName: "probe"
          property bool glass: <theme>.glass
        }
        """
      Then the property "glass" of "probe" is false

      Examples:
        | style | theme      |
        | macOS | MacOSTheme |
        | iOS   | IOSTheme   |

    Scenario: An app turns the glass off
      Given the system setting "liquid glass" is true
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Item {
          objectName: "probe"
          Component.onCompleted: MacOSTheme.glass = false
          property bool glass: MacOSTheme.glass
        }
        """
      When 100 milliseconds pass
      Then the property "glass" of "probe" is false

    Scenario: An app turns the glass on
      Given the system setting "liquid glass" is false
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.iOS
        Item {
          objectName: "probe"
          Component.onCompleted: IOSTheme.glass = true
          property bool glass: IOSTheme.glass
        }
        """
      When 100 milliseconds pass
      Then the property "glass" of "probe" is true

  Rule: The user's settings change the glass

    Scenario Outline: Clear or Tinted is the user's
      Given the system setting "liquid glass" is true
      And the system setting "glass look" is "<look>"
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.iOS
        Item {
          objectName: "probe"
          property int look: IOSTheme.glassLook
        }
        """
      Then the property "look" of "probe" is <value>

      Examples:
        | look   | value |
        | clear  | 0     |
        | tinted | 1     |

    Scenario Outline: Higher contrast and Show Borders draw a border
      Given the system setting "liquid glass" is true
      And the system setting "<setting>" is <given>
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Item {
          objectName: "probe"
          property bool border: MacOSTheme.glassContrast || MacOSTheme.glassBorders
        }
        """
      Then the property "border" of "probe" is true

      Examples:
        | setting                      | given  |
        | contrast                     | "high" |
        | show borders                 | true   |
        | differentiate without color  | true   |

  Rule: Controls are glass, content is not

    Background:
      Given the system setting "liquid glass" is true

    Scenario: A button with a plate is glass, a plain one stays bare
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.iOS
        Column {
          Button { objectName: "save"; text: "Save"; primary: true }
          Button { objectName: "share"; text: "Share" }
          Button { objectName: "plain"; text: "Plain"; subtle: true }
        }
        """
      Then the property "background.glassy" of "save" is true
      And the property "background.glassy" of "share" is true
      And the property "background.glassy" of "plain" is false

    Scenario: A slider's thumb is glass only while it is held
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.iOS
        Slider { objectName: "slider"; width: 200 }
        """
      Then the property "handle.glassy" of "slider" is false
      When the user presses the pointer at 18, 22
      Then the property "handle.glassy" of "slider" is true
      When the user releases the pointer at 18, 22
      Then the property "handle.glassy" of "slider" is false

    Scenario: A popup is glass
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.iOS
        Item {
          width: 320; height: 480
          Popup { objectName: "popup"; visible: true; width: 200; height: 100 }
        }
        """
      When 100 milliseconds pass
      Then the property "background.glassy" of "popup" is true

  Rule: Bars float in glass

    Scenario: A toolbar draws no plate of its own
      Given the system setting "liquid glass" is true
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.iOS
        ToolBar {
          objectName: "bar"
          width: 320
          Row {
            ToolButton { iconName: "share" }
            ToolButton { iconName: "trash" }
          }
        }
        """
      Then the property "background.color" of "bar" is "#00000000"

    Scenario: A toolbar's items join where they are close
      Given the system setting "liquid glass" is true
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.iOS
        ToolBar {
          objectName: "bar"
          width: 320
          Row {
            ToolButton { iconName: "share" }
            ToolButton { iconName: "trash" }
          }
        }
        """
      Then the property "contentItem.spacing" of "bar" is 12

    Scenario Outline: The tab bar is a capsule of glass
      Given the system setting "liquid glass" is <system>
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.iOS
        TabBar {
          width: 320
          TabButton { text: "Home" }
          TabButton { text: "Search" }
        }
        """
      Then the property "visible" of "glass" is <glass>
      And the property "visible" of "track" is <flat>

      Examples:
        | system | glass | flat  |
        | true   | true  | false |
        | false  | false | true  |
