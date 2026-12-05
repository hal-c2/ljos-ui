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
#   tools/liquid-glass-reference, run on macOS 27 (PR #942's shots/pr-942-mac):
#   Apple's own glass measured beside Ljós's, docs/research/liquid-glass.md §10
# Qt has no Liquid Glass and ships the macOS and iOS styles only on Apple's
# platforms, so there is no Qt to hold these scenarios to. They hold Ljós
# to Apple's description of the material: what is glass (the controls and
# the navigation layer over the content), what never is (the content, and
# glass laid on glass), and the settings that turn it off or add to it.

@ljos-only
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

    Scenario: A glass button is filled with the accent only when it is the filled one
      # The default, tinted button is a 15 % wash of #007aff over the
      # glass, times the tint's 0.95: 0.1425 of the blue over white, (219,
      # 236, 255). The filled one is the blue at 0.8: (51, 149, 255).
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.iOS
        Rectangle {
          width: 300; height: 60; color: "#ffffff"
          Button { x: 10; y: 8; width: 120; height: 44 }
          Button { x: 160; y: 8; width: 120; height: 44; primary: true }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 70, 30 of the window is within 4 of "#dbecff"
      And the pixel at 220, 30 of the window is within 4 of "#3395ff"

    Scenario: A macOS glass push button is the accent only when it is the default
      # An unfilled plate is the material: white at 0.39 over white. The
      # default (highlighted) button is the accent at 0.8 over white,
      # (51, 149, 255) for #007aff.
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Rectangle {
          width: 300; height: 60; color: "#ffffff"
          Button { x: 10; y: 8; width: 120; height: 44; palette.accent: "#007aff" }
          Button {
            x: 160; y: 8; width: 120; height: 44; highlighted: true
            palette.accent: "#007aff"
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 70, 30 of the window is within 4 of "#ffffff"
      And the pixel at 220, 30 of the window is within 6 of "#3395ff"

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
      # The group's spacing is how far its glass reaches to merge: it
      # bridges what is nearer than half of it, so buttons closer than
      # 12 points join.
      Then the property "contentItem.spacing" of "bar" is 24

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

  Rule: The glass draws as Apple's measures

    # The numbers come from SwiftUI's glassEffect on macOS 27, read pixel
    # by pixel beside Ljós's by tools/liquid-glass-reference. Each colour
    # below is worked from crates/ljos_render/src/backdrop.rs with
    # LiquidGlass's numbers.

    Scenario Outline: The blur grows with the glass's shorter side
      # Apple's: sigma 1.7 up to 44 points, 2.7 at 100, 6.4 at 150 (7.2
      # given, as Ljós's blur measures 0.88 of what it is given), whatever
      # the tier; a 168 x 44 bar blurs as a 64 x 24 pill does.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Item {
          objectName: "probe"
          property real blur: LiquidGlass.blurFor(<width>, <height>)
        }
        """
      Then the property "blur" of "probe" is within 0.01 of <blur>

      Examples:
        | width | height | blur |
        | 64    | 24     | 1.7  |
        | 400   | 44     | 1.7  |
        | 72    | 72     | 2.2  |
        | 140   | 100    | 2.7  |
        | 200   | 150    | 7.2  |
        | 1000  | 1000   | 16   |

    Scenario Outline: The lens and the light spilled in follow the shorter side
      # Apple's capsule ends magnify: a stripe under a 44-point one moves
      # 12 points at 0.75 in and 1.4 at 6.75, under a 24-point one 3.25 at
      # 1.75; a band of 0.23 of the side up to 12, bending by -1.25 of it,
      # fits both. The light beyond the edge spills 0.29 of the side in
      # over light glass and 0.67 over dark, fitted on a 150-point glass.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Item {
          objectName: "probe"
          property real edge: LiquidGlass.edgeFor(<width>, <height>)
          property real lensing: LiquidGlass.lensingFor(<width>, <height>)
          property real spillLight: LiquidGlass.spillWidthFor(<width>, <height>, false)
          property real spillDark: LiquidGlass.spillWidthFor(<width>, <height>, true)
        }
        """
      Then the property "edge" of "probe" is within 0.01 of <edge>
      And the property "lensing" of "probe" is within 0.01 of <lensing>
      And the property "spillLight" of "probe" is within 0.01 of <light>
      And the property "spillDark" of "probe" is within 0.01 of <dark>

      Examples:
        | width | height | edge  | lensing | light | dark  |
        | 64    | 24     | 5.52  | -6.9    | 6.96  | 16.08 |
        | 168   | 44     | 10.12 | -12.65  | 12.76 | 29.48 |
        | 200   | 150    | 12    | -15     | 43.5  | 100.5 |

    Scenario: Clear glass blurs a third as much
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Glass { objectName: "glass"; width: 200; height: 150; size: LiquidGlass.large; clear: true }
        """
      Then the property "blurRadius" of "glass" is within 0.01 of 2.4

    Scenario Outline: Clear glass is one material in both appearances
      # Apple's .clear reads 146 over the same stripes in light and dark.
      # Over #808080: 0.502 + 0.04 brightness, under white at 0.39 × 0.3,
      # 152 levels either way.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Rectangle {
          width: 200; height: 200; color: "#808080"
          Glass {
            x: 50; y: 80; width: 100; height: 40
            size: LiquidGlass.small; clear: true
            schemeDark: <dark>; adaptsToContent: false
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 100 of the window is within 3 of "#989898"

      Examples:
        | dark  |
        | false |
        | true  |

    Scenario: A tinted glass is its colour
      # Apple's .tint(.blue) reads (0, 120, 229) over white in light mode,
      # the tint nearly opaque. #0a84ff at 0.95 over white: (22, 138, 255).
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Rectangle {
          width: 300; height: 200; color: "#ffffff"
          Glass { x: 50; y: 50; width: 200; height: 100; size: LiquidGlass.medium; tint: "#0a84ff" }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 150, 100 of the window is within 8 of "#168aff"

    Scenario Outline: Dark glass holds its highlights down
      # Apple's small dark glass reads 33, 122 and 137 over 0, 128 and 190:
      # lifted in the shadows, compressed past a knee. Brightness 0.14, the
      # knee at 0.58 with slope 0.3, under #1c1c1e at 0.24.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Rectangle {
          width: 200; height: 200; color: "<beneath>"
          Glass {
            x: 50; y: 80; width: 100; height: 40
            size: LiquidGlass.small; schemeDark: true; adaptsToContent: false
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 100 of the window is within 4 of "<glass>"

      Examples:
        | beneath | glass   |
        | #000000 | #212121 |
        | #808080 | #7a7a7a |
        | #bebebe | #898989 |

    Scenario: Only glass that adapts flips with what lies beneath it
      # iOS's small glass turns dark over dark content; Apple's macOS glass
      # keeps the window's appearance over a ramp from black to white, and
      # the macOS style's glass sets adaptsToContent false.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Rectangle {
          width: 200; height: 200; color: "#000000"
          Glass { objectName: "adapts"; x: 20; y: 20; width: 60; height: 30; size: LiquidGlass.small }
          Glass {
            objectName: "keeps"; x: 20; y: 100; width: 60; height: 30
            size: LiquidGlass.small; adaptsToContent: false
          }
        }
        """
      When 100 milliseconds pass
      Then the property "dark" of "adapts" is true
      And the property "dark" of "keeps" is false
