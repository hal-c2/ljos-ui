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
          property bool contrast: MacOSTheme.glassContrast
          property bool borders: MacOSTheme.glassBorders
        }
        """
      Then the property "contrast" of "probe" is <contrast>
      And the property "borders" of "probe" is <borders>

      Examples:
        | setting                      | given  | contrast | borders |
        | contrast                     | "high" | true     | false   |
        | show borders                 | true   | false    | true    |
        | differentiate without color  | true   | false    | true    |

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
      # glass, times the tint's 0.95: 0.1425 of the blue over the glass.
      # Small light glass has no fill and bends white to 0.97, 247
      # (docs/research/liquid-glass.md §5), so the wash is (212, 229,
      # 248). The filled one is prominent glass, the blue itself, opaque,
      # as Apple's prominent button reads (1, 117, 242).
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
      Then the pixel at 70, 30 of the window is within 4 of "#d4e5f8"
      And the pixel at 220, 30 of the window is within 4 of "#007aff"

    Scenario: A macOS glass push button is the accent only when it is the default
      # An unfilled plate is the glass alone: small light glass has no
      # fill and bends white to 0.97, 247 (docs/research/liquid-glass.md
      # §5). The default (highlighted) button is prominent glass, the
      # accent itself, opaque, as Apple's reads (1, 117, 242).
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
      Then the pixel at 70, 30 of the window is within 4 of "#f7f7f7"
      And the pixel at 220, 30 of the window is within 4 of "#007aff"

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

    Scenario Outline: The frost and the clarity follow the glass's shorter side
      # Apple's glass mixes the backdrop as it is with a frosted copy:
      # stripes read sharp under Clear glass up to 44 points, partly at
      # 100 and frosted from 150 on, where the frost is sigma 6.4 (7.2
      # given, as Ljós's blur measures 0.88 of what it is given). Tinted
      # glass is all frost, 1.8 times as much. A 168 x 44 bar measures
      # as a 64 x 24 pill does.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Item {
          objectName: "probe"
          property real blur: LiquidGlass.blurFor(<width>, <height>, false, 0)
          property real tintedBlur: LiquidGlass.blurFor(<width>, <height>, false, 1)
          property real clarity: LiquidGlass.clarityFor(<width>, <height>, false, 0)
          property real tintedClarity: LiquidGlass.clarityFor(<width>, <height>, false, 1)
        }
        """
      Then the property "blur" of "probe" is within 0.01 of <blur>
      And the property "tintedBlur" of "probe" is within 0.01 of <tinted>
      And the property "clarity" of "probe" is within 0.001 of <clarity>
      And the property "tintedClarity" of "probe" is 0

      Examples:
        | width | height | blur | tinted | clarity |
        | 64    | 24     | 4.5  | 4.5    | 1       |
        | 400   | 44     | 4.5  | 4.5    | 1       |
        | 72    | 72     | 4.5  | 4.5    | 0.625   |
        | 140   | 100    | 4.5  | 4.86   | 0.25    |
        | 125   | 125    | 4.95 | 8.91   | 0.125   |
        | 200   | 150    | 7.2  | 12.96  | 0       |
        | 1000  | 1000   | 16   | 16     | 0       |

    Scenario Outline: Each number of the look follows its own curve from Clear to Tinted
      # Fitted to Apple's five stops of the slider on macOS 27 (§10.14):
      # each number's share of the way at t 0.25, 0.5 and 0.75, straight
      # between. Light glass gains Tinted's saturation slowly, most of it
      # in the last quarter; dark glass keeps Clear's small fill until three
      # quarters and has Tinted's large slope by half. The contrast fill
      # and the clarity share one curve. The small fill and saturation
      # are a 64 x 24 pill's: small light glass grows less vivid toward
      # Tinted, 1.452 to 1.3, where a 200 x 150 panel's goes to 1.871 (Mac
      # round 10's hue sweep). The slope is a 200 x 150 panel's, the blur
      # 200 x 150's and the clarity 72 x 72's (0.625 at Clear), its curve
      # fitted on 24 and 44 tall glass over the stripes (Mac round 10).
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Item {
          objectName: "probe"
          property var look: LiquidGlass.materialFor(64, 24, <dark>, <tint>)
          property real fill: look.fill
          property real saturation: look.saturation
          property real contrast: look.contrast
          property real slope: LiquidGlass.materialFor(200, 150, <dark>, <tint>).toneSlope
          property real knee: LiquidGlass.materialFor(200, 150, <dark>, <tint>).toneKnee
          property real blur: LiquidGlass.blurFor(200, 150, <dark>, <tint>)
          property real clarity: LiquidGlass.clarityFor(72, 72, <dark>, <tint>)
          property real spill: LiquidGlass.spillFor(<dark>, <tint>)
          property real tail: LiquidGlass.blurTailFor(<dark>, <tint>)
        }
        """
      Then the property "fill" of "probe" is within 0.001 of <fill>
      And the property "saturation" of "probe" is within 0.001 of <saturation>
      And the property "contrast" of "probe" is within 0.001 of <contrast>
      And the property "slope" of "probe" is within 0.001 of <slope>
      And the property "knee" of "probe" is within 0.001 of <knee>
      And the property "blur" of "probe" is within 0.01 of <blur>
      And the property "clarity" of "probe" is within 0.001 of <clarity>
      And the property "spill" of "probe" is within 0.001 of <spill>
      And the property "tail" of "probe" is within 0.001 of <tail>

      Examples:
        | dark  | tint | fill   | saturation | contrast | slope  | knee   | blur   | clarity | spill  | tail |
        | false | 0    | 0      | 1.452      | 0.388    | 0.534  | 0.547  | 7.2    | 0.625   | 0.462  | 0.25 |
        | false | 0.25 | 0.1058 | 1.4398     | 0.2483   | 0.5067 | 0.5608 | 8.64   | 0.4     | 0.51   | 0.1  |
        | false | 0.5  | 0.202  | 1.4277     | 0.1436   | 0.4832 | 0.5728 | 10.08  | 0.2313  | 0.51   | 0.1  |
        | false | 0.75 | 0.3463 | 1.3912     | 0.0698   | 0.4621 | 0.5836 | 11.52  | 0.1125  | 0.51   | 0.1  |
        | false | 1    | 0.481  | 1.3        | 0        | 0.41   | 0.61   | 12.96  | 0       | 0.51   | 0.1  |
        | true  | 0    | 0.142  | 1.405      | 0.182    | 0.34   | 0.581  | 7.2    | 0.625   | 0.2625 | 0.25 |
        | true  | 0.25 | 0.1548 | 1.41       | 0.1238   | 0.2361 | 0.581  | 7.776  | 0.425   | 0.2625 | 0.25 |
        | true  | 0.5  | 0.1676 | 1.415      | 0.0764   | 0.151  | 0.581  | 9.619  | 0.2625  | 0.2625 | 0.25 |
        | true  | 0.75 | 0.4061 | 1.42       | 0.0364   | 0.151  | 0.581  | 11.808 | 0.125   | 0.2625 | 0.25 |
        | true  | 1    | 0.568  | 1.425      | 0        | 0.151  | 0.581  | 12.96  | 0       | 0.85   | 0.1  |

    Scenario Outline: A glass takes the look the style gives it
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Glass { objectName: "glass"; width: 100; height: 40; glassLook: <look> }
        """
      Then the property "glassTint" of "glass" is <tint>

      Examples:
        | look                   | tint |
        | LiquidGlass.clearLook  | 0    |
        | LiquidGlass.tintedLook | 1    |

    Scenario Outline: The lens and the light spilled in follow the shorter side
      # Apple's capsule ends magnify: a stripe under a 44-point one moves
      # 12 points at 0.75 in and 1.4 at 6.75, under a 24-point one 3.25 at
      # 1.75; a band of 0.25 of the side up to 12, bending by -1.23 of it,
      # fits both and the container's capsule ends at 2x (Mac round 9).
      # The light beyond the edge spills in over Clear glass as far as the
      # glass is large (heftFor): none at a shorter side of 44, 0.168 of
      # the side over light glass and 0.8 over dark at 150 (Mac round 10);
      # Tinted spills over 0.2465 of the side in light and 0.425 of it in
      # dark, whatever its size.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Item {
          objectName: "probe"
          property real edge: LiquidGlass.edgeFor(<width>, <height>)
          property real lensing: LiquidGlass.lensingFor(<width>, <height>)
          property real spillLight: LiquidGlass.spillWidthFor(<width>, <height>, false, 0)
          property real spillDark: LiquidGlass.spillWidthFor(<width>, <height>, true, 0)
          property real tintedLight: LiquidGlass.spillWidthFor(<width>, <height>, false, 1)
          property real tintedDark: LiquidGlass.spillWidthFor(<width>, <height>, true, 1)
        }
        """
      Then the property "edge" of "probe" is within 0.01 of <edge>
      And the property "lensing" of "probe" is within 0.01 of <lensing>
      And the property "spillLight" of "probe" is within 0.01 of <light>
      And the property "spillDark" of "probe" is within 0.01 of <dark>
      And the property "tintedLight" of "probe" is within 0.01 of <tintedLight>
      And the property "tintedDark" of "probe" is within 0.01 of <tinted>

      Examples:
        | width | height | edge  | lensing | light | dark  | tintedLight | tinted |
        | 64    | 24     | 6     | -7.38   | 0     | 0     | 5.92        | 10.2   |
        | 168   | 44     | 11    | -13.53  | 0     | 0     | 10.85       | 18.7   |
        | 72    | 72     | 12    | -14.76  | 3.19  | 15.21 | 17.75       | 30.6   |
        | 200   | 150    | 12    | -14.76  | 25.2  | 120   | 36.98       | 63.75  |

    Scenario Outline: Light glass's rim spike is dimmer and reaches further than dark's
      # Apple's left edge at 2x, levels over the body on the three
      # outermost device pixels: light 96, 60, 39, dark 83, 39, 23. Less
      # the spill, light's spike is 57 levels on the first pixel and 22 on
      # the second, dark's 62 and 17: light takes 0.25 of the colour
      # beyond over 0.69 of a point, dark 0.28 over 0.64.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Rectangle {
          objectName: "probe"
          width: 300; height: 200
          property real spike: glass.rimSpikeAmount
          property real spikeWidth: glass.rimSpikeWidthAmount
          Glass {
            id: glass; width: 200; height: 150; size: LiquidGlass.large
            schemeDark: <dark>; adaptsToContent: false
          }
        }
        """
      When 100 milliseconds pass
      Then the property "spike" of "probe" is within 0.001 of <spike>
      And the property "spikeWidth" of "probe" is within 0.001 of <width>

      Examples:
        | dark  | spike | width |
        | false | 0.25  | 0.69  |
        | true  | 0.28  | 0.64  |

    Scenario Outline: The clear variant shows the backdrop as it is
      # Apple's .clear reads 34 and 253 over the stripes under Clear,
      # sharp, and 154 under Tinted, frosted.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Glass {
          objectName: "glass"; width: 200; height: 150; size: LiquidGlass.large
          clear: true; glassLook: <look>
        }
        """
      Then the property "blurRadius" of "glass" is within 0.01 of 4.5
      And the property "clarityAmount" of "glass" is <clarity>
      And the property "fillAlpha" of "glass" is 0

      Examples:
        | look                   | clarity |
        | LiquidGlass.clearLook  | 1       |
        | LiquidGlass.tintedLook | 0       |

    Scenario Outline: Clear glass is one material in both appearances
      # Apple's .clear reads the same over the same stripes in light and
      # dark. Over #808080: lifted by 0.125 and scaled by 0.953 past it
      # (its stripe edges at 2x read 32 + 0.953 of what is beneath, Mac
      # round 9), 0.125 + 0.953 × 0.502, no fill, 154 levels either way.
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
      Then the pixel at 100, 100 of the window is within 2 of "#9a9a9a"

      Examples:
        | dark  |
        | false |
        | true  |

    Scenario Outline: Small Clear glass shows the stripes beneath, Tinted frosts them
      # Apple's small glass over 4-point stripes reads 153 and 249 under
      # Clear, 214 under Tinted. Clear: clarity 1, the stripe brightened
      # by 0.35 and bent by the light curve (black 0.35, white 0.972),
      # then the contrast fill, white at 0.388, over the busy stripes:
      # 154 and 251. Tinted: the frost's 0.5, saturated, brightened and
      # bent to 0.706, under white at 0.481: 216.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Rectangle {
          width: 200; height: 200; color: "#000000"
          Repeater {
            model: 25
            Rectangle { x: index * 8; width: 4; height: 200; color: "#ffffff" }
          }
          Glass {
            x: 40; y: 80; width: 100; height: 40
            size: LiquidGlass.small; adaptsToContent: false; glassLook: <look>
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 94, 100 of the window is within 3 of "<black>"
      And the pixel at 90, 100 of the window is within 3 of "<white>"

      Examples:
        | look                   | black   | white   |
        | LiquidGlass.clearLook  | #9a9a9a | #fbfbfb |
        | LiquidGlass.tintedLook | #d8d8d8 | #d8d8d8 |

    Scenario: Small Clear glass softens the stripes' edges at 1x as Apple's 2x picture does
      # Apple's 2x picture moves the device pixel beside each edge a
      # quarter of the way across; read at 1x, a pixel covers that one and
      # one that stays, so it moves an eighth. Mac round 5: Ljós moved it
      # a sixteenth (245 and 156), so the stripes' mean read 201 against
      # Apple's 198 to 201. An eighth through the light curve and the
      # contrast fill (the fill weighed by 0.75 of the stripes' busyness):
      # 238 beside the edge on the white side, 159 on the black.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Rectangle {
          width: 200; height: 200; color: "#000000"
          Repeater {
            model: 25
            Rectangle { x: index * 8; width: 4; height: 200; color: "#ffffff" }
          }
          Glass {
            x: 40; y: 80; width: 100; height: 40
            size: LiquidGlass.small; adaptsToContent: false; glassLook: LiquidGlass.clearLook
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 91, 100 of the window is within 3 of "#eeeeee"
      And the pixel at 92, 100 of the window is within 3 of "#9f9f9f"

    Scenario: A tinted glass is its colour
      # Apple's .tint(.blue) reads (0, 120, 229) over white in light mode,
      # the tint nearly opaque. White under the light curve is 0.972, and
      # #0a84ff at 0.95 over it: (22, 138, 255).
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

    Scenario Outline: A prominent glass is its colour, opaque
      # Apple's prominent glass button on macOS 27 is the accent with
      # nothing of what lies beneath: (1, 117, 242) light and (27, 138,
      # 253) dark, over a black and white backdrop alike.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Rectangle {
          width: 300; height: 200; color: "<beneath>"
          Glass {
            x: 50; y: 50; width: 200; height: 100; size: LiquidGlass.medium
            prominent: true; tint: "#0a84ff"; schemeDark: <dark>; adaptsToContent: false
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 150, 100 of the window is within 3 of "#0a84ff"

      Examples:
        | beneath | dark  |
        | #ffffff | false |
        | #000000 | false |
        | #000000 | true  |

    Scenario Outline: Dark glass holds its highlights down
      # Apple's small dark Clear glass reads about 0.61 x + 47 over a grey
      # ramp: lifted in the shadows, compressed past a knee. Brightness
      # 0.131, the knee at 0.581 (0.05 wide) with slope 0.429, under
      # #1c1c1c at 0.142.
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
        | #808080 | #888888 |
        | #bebebe | #9f9f9f |

    Scenario Outline: Large glass bends its highlights further than small
      # Apple's large glass over the colour bars (macOS 27, round 4) reads
      # 0.53 x + 119 light and 0.27 x + 86 dark under Clear, 0.20 x + 196
      # and 0.06 x + 69 under Tinted, the dark Clear #6666cc bar's blue 212.
      # Large glass takes its own tone slope at each end (toneSlopeLarge)
      # and a fill fitted with it. Over a flat colour: saturate, brighten,
      # bend the luma by the slope, then the fill. Light Tinted also moves
      # its knee up to 0.61 (toneKneeLarge): round 5 read its body over
      # black 184 and its #cccc66 bar (241,246,178), where slope 0.462 and
      # fill 0.609 alone gave 190 and (241,240,188). The blue bar's blue
      # goes past white before the fill and is kept to it (212, where a
      # clamp before the fill read 199 in Mac round 6).
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Rectangle {
          objectName: "probe"
          width: 300; height: 250; color: "<beneath>"
          property real slope: glass.toneSlopeAmount
          property real fill: glass.fillAlpha
          property real knee: glass.toneKneeAmount
          Glass {
            id: glass; x: 50; y: 50; width: 200; height: 150; radius: 28
            size: LiquidGlass.large; schemeDark: <dark>; glassLook: <look>
            adaptsToContent: false
          }
        }
        """
      When 100 milliseconds pass
      Then the property "slope" of "probe" is within 0.001 of <slope>
      And the property "fill" of "probe" is within 0.001 of <fill>
      And the property "knee" of "probe" is within 0.001 of <knee>
      And the pixel at 150, 125 of the window is within 4 of "<glass>"

      Examples:
        | beneath | dark  | look                   | slope | fill  | knee  | glass   |
        | #6666cc | false | LiquidGlass.clearLook  | 0.534 | 0.089 | 0.547 | #a7a7ff |
        | #6666cc | false | LiquidGlass.tintedLook | 0.41  | 0.572 | 0.61  | #d5d5ff |
        | #000000 | false | LiquidGlass.tintedLook | 0.41  | 0.572 | 0.61  | #b8b8b8 |
        | #cccc66 | false | LiquidGlass.tintedLook | 0.41  | 0.572 | 0.61  | #f1f1b5 |
        | #6666cc | true  | LiquidGlass.clearLook  | 0.34  | 0.25  | 0.581 | #6868d4 |
        | #808080 | true  | LiquidGlass.tintedLook | 0.151 | 0.603 | 0.581 | #4c4c4c |

    Scenario Outline: Large light Clear glass sets its knee a little higher
      # Apple's light Clear glass reads 187.1 over the stripes (200 x 150)
      # and 188 as a sheet panel (160 x 180), where a knee at 0.539 read
      # 186.3 and 186.2 (Mac round 10, #1146). Large light Clear glass
      # takes its knee to 0.547: what is past the knee is lifted by 0.008 x
      # (1 - 0.534), and what is below it, a black, stays (the edge scene's
      # black beside its white band read 0.63 both ways). Toward Tinted it
      # returns along the slope's curve to 0.61; a 140 x 100 glass takes
      # 0.528 of the way to large, and a control's glass none of it.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Item {
          objectName: "probe"
          property real knee: LiquidGlass.materialFor(<width>, <height>, <dark>, <tint>).toneKnee
        }
        """
      Then the property "knee" of "probe" is within 0.001 of <knee>

      Examples:
        | width | height | dark  | tint | knee  |
        | 200   | 150    | false | 0    | 0.547 |
        | 160   | 180    | false | 0    | 0.547 |
        | 140   | 100    | false | 0    | 0.543 |
        | 168   | 44     | false | 0    | 0.539 |
        | 200   | 150    | false | 1    | 0.61  |
        | 200   | 150    | true  | 0    | 0.581 |

    Scenario Outline: The material follows the glass's shorter side
      # Small material up to a shorter side of 44 (a 168 x 44 bar measures
      # as a 64 x 24 pill), large from 150, a line between: Apple's
      # 140 x 100 glass reads between the two, so it takes 56 / 106 =
      # 0.528 of the way. Light Clear fill 0.089 x 0.528; dark Clear fill
      # 0.142 to 0.25 and slope 0.429 to 0.34; light Tinted fill 0.481
      # to 0.572, slope 0.534 to 0.41 and knee 0.539 to 0.61; light Clear's
      # knee 0.539 to 0.547.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Item {
          objectName: "probe"
          property var look: LiquidGlass.materialFor(<width>, <height>, <dark>, <tint>)
          property real fill: look.fill
          property real slope: look.toneSlope
          property real knee: look.toneKnee
        }
        """
      Then the property "fill" of "probe" is within 0.001 of <fill>
      And the property "slope" of "probe" is within 0.001 of <slope>
      And the property "knee" of "probe" is within 0.001 of <knee>

      Examples:
        | width | height | dark  | tint | fill  | slope | knee  |
        | 168   | 44     | false | 0    | 0     | 0.534 | 0.539 |
        | 140   | 100    | false | 0    | 0.047 | 0.534 | 0.543 |
        | 140   | 100    | true  | 0    | 0.199 | 0.382 | 0.581 |
        | 140   | 100    | false | 1    | 0.529 | 0.469 | 0.577 |
        | 400   | 300    | true  | 0    | 0.25  | 0.34  | 0.581 |

    Scenario Outline: Larger light Clear glass keeps a bright colour's chroma
      # Apple's light Clear glass lifts a bright colour without taking its
      # chroma down with its lightness (#1146, the hue sweep's 72-point
      # squares). From a shorter side of 44 to 72 light Clear glass takes
      # the tone curve's scale to half its power on the chroma (toneChroma
      # 1 to 0.5) and saturates less to make up for it (1.452 to 1.32); a
      # 58 x 58 glass is halfway. Toward Tinted both return along the
      # saturation's curve, 0.16 of the way at half (0.58, and 1.32 to
      # 1.871 for 1.408). Dark glass keeps the whole curve.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Item {
          objectName: "probe"
          property var look: LiquidGlass.materialFor(<width>, <height>, <dark>, <tint>)
          property real saturation: look.saturation
          property real toneChroma: look.toneChroma
        }
        """
      Then the property "saturation" of "probe" is within 0.001 of <saturation>
      And the property "toneChroma" of "probe" is within 0.001 of <toneChroma>

      Examples:
        | width | height | dark  | tint | saturation | toneChroma |
        | 64    | 24     | false | 0    | 1.452      | 1          |
        | 58    | 58     | false | 0    | 1.386      | 0.75       |
        | 72    | 72     | false | 0    | 1.32       | 0.5        |
        | 200   | 150    | false | 0    | 1.32       | 0.5        |
        | 200   | 150    | false | 0.5  | 1.4082     | 0.58       |
        | 200   | 150    | false | 1    | 1.871      | 1          |
        | 200   | 150    | true  | 0    | 1.405      | 1          |

    Scenario Outline: A glass hands its tone curve's chroma to the effect
      # The `.clear` variant and Increase Contrast keep the whole curve,
      # as they keep the backdrop's own saturation.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Rectangle {
          objectName: "probe"
          width: 300; height: 200
          property real toneChroma: glass.toneChromaAmount
          Glass {
            id: glass; width: 200; height: 150; size: LiquidGlass.large
            schemeDark: <dark>; adaptsToContent: false
            glassLook: LiquidGlass.clearLook; clear: <clear>
          }
        }
        """
      When 100 milliseconds pass
      Then the property "toneChroma" of "probe" is within 0.001 of <toneChroma>

      Examples:
        | dark  | clear | toneChroma |
        | false | false | 0.5        |
        | true  | false | 1          |
        | false | true  | 1          |

    Scenario Outline: A tint takes the contrast fill's place
      # Apple's light .tint(.blue) reads (0, 120, 228); white laid under the
      # blue over a busy backdrop paled Ljós's to (33, 134, 233). The
      # contrast fill (0.388 of white on a 40-tall glass) goes as far as
      # the tint is opaque: all of it under an opaque tint, 0.15 of it
      # under a style's 15 % wash.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Rectangle {
          objectName: "probe"
          width: 200; height: 200
          property real contrast: glass.contrastFillAmount.a
          Glass { id: glass; width: 100; height: 40; adaptsToContent: false; tint: "<tint>" }
        }
        """
      Then the property "contrast" of "probe" is within 0.001 of <contrast>

      Examples:
        | tint      | contrast |
        | #00000000 | 0.388    |
        | #260a84ff | 0.330    |
        | #0a84ff   | 0        |

    Scenario Outline: The clear variant casts no shadow
      # Apple's .clear reads nothing beside it in either appearance.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Rectangle {
          objectName: "probe"
          width: 200; height: 200
          property real shadowAlpha: glass.shadowColorAmount.a
          Glass {
            id: glass; width: 140; height: 100; size: LiquidGlass.medium
            clear: <clear>; schemeDark: <dark>; adaptsToContent: false
          }
        }
        """
      Then the property "shadowAlpha" of "probe" is within 0.001 of <alpha>

      Examples:
        | clear | dark  | alpha |
        | false | false | 0.14  |
        | true  | false | 0     |
        | true  | true  | 0     |

    Scenario Outline: The clear variant folds the picture at its rim
      # Apple's 140 by 100 .clear shows what lies 42 points in at 1 point
      # in, 26 at 4.7, 18 at 10 and again at 17.5, and is as it is from
      # 21: the picture turns back on itself 13 points in (round 6 #2). A
      # bend of -47.2 (1 - d/34.8)^5.4 fits it within 0.7 of a point: a
      # band of 0.348 of the shorter side, a bend of 1.357 of it; a
      # profile that ends the bend from 0.6 of the band in puts every
      # stripe crossing at 2x within 0.16 of a point of Apple's (round 9).
      # Its darks read 32 at the outline as in the middle: no light spills
      # in. The regular material keeps its band of 12, its fall-off of 2
      # and its own profile.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Glass {
          objectName: "glass"; width: 140; height: 100; size: LiquidGlass.medium
          clear: <clear>; schemeDark: <dark>; adaptsToContent: false
        }
        """
      Then the property "edgeAmount" of "glass" is within 0.01 of <edge>
      And the property "lensingAmount" of "glass" is within 0.01 of <lensing>
      And the property "lensFalloffAmount" of "glass" is within 0.001 of <falloff>
      And the property "spillAmount" of "glass" is within 0.001 of <spill>
      And the property "lensProfileAmount" of "glass" is <profile>

      Examples:
        | clear | dark  | edge | lensing | falloff | spill | profile                        |
        | true  | false | 34.8 | -47.22  | 5.4     | 0     | [1, 1, 1, -0.05, 0.1, 1]       |
        | true  | true  | 34.8 | -47.22  | 5.4     | 0     | [1, 1, 1, -0.05, 0.1, 1]       |
        | false | false | 12   | -14.76  | 2       | 0.462 | [1.45, 1, 0.925, 0.85, 0.85, 1] |

    Scenario Outline: Dark glass casts a darker, wider shadow
      # Apple's shadow is 1.1 times as blurred in dark mode over the same
      # content, and 1.55 times as dark under a panel; it follows the
      # glass's appearance, not what lies beneath it. Under a glass
      # button (the small tier) it is a faint band cast 9 down, blur 3.25
      # at 0.008, and 1.1 times as dark (Mac round 9's heights scene:
      # light offset 9, blur 3.25, 0.010; dark 9, 4, 0.011; 0.008 is 2/255,
      # as 0.010 in a colour's 8 bits rounds to a level more than Apple's).
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Rectangle {
          objectName: "probe"
          width: 200; height: 200; color: "<beneath>"
          property real shadowBlur: glass.shadowBlurAmount
          property real shadowAlpha: glass.shadowColorAmount.a
          Glass {
            id: glass; x: 50; y: 80; width: 100; height: 40
            size: LiquidGlass.<size>; schemeDark: <dark>; adaptsToContent: false
          }
        }
        """
      When 100 milliseconds pass
      Then the property "shadowBlur" of "probe" is within 0.001 of <blur>
      And the property "shadowAlpha" of "probe" is within 0.0005 of <alpha>

      Examples:
        | size  | beneath | dark  | blur  | alpha  |
        | small | #ffffff | false | 3.25  | 0.008  |
        | small | #000000 | false | 3.25  | 0.008  |
        | small | #ffffff | true  | 3.575 | 0.0088 |
        | large | #ffffff | false | 30    | 0.10   |
        | large | #ffffff | true  | 33    | 0.155  |

    Scenario Outline: Glass's shadow falls below it, and less of it beside
      # Beside Apple's regular and tinted glass the 1–8 pt band darkens
      # 2.0 levels in light and 2.8 in dark, where an even shadow of the
      # same blur and alpha darkens 5.25 and 8.5 (Mac round 5). The
      # shadow keeps 0.38 and 0.33 of itself beside the glass, the
      # square of that above it, and all of it below
      # (docs/research/liquid-glass.md §10.8).
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.LiquidGlass
        Rectangle {
          objectName: "probe"
          width: 200; height: 200; color: "#ffffff"
          property real shadowSides: glass.shadowSidesAmount
          Glass {
            id: glass; x: 30; y: 50; width: 140; height: 100
            size: LiquidGlass.medium; schemeDark: <dark>; adaptsToContent: false
          }
        }
        """
      When 100 milliseconds pass
      Then the property "shadowSides" of "probe" is within 0.001 of <sides>

      Examples:
        | dark  | sides |
        | false | 0.38  |
        | true  | 0.33  |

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
