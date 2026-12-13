# Sources:
#   https://developer.apple.com/design/human-interface-guidelines/buttons
#   https://developer.apple.com/design/human-interface-guidelines/toggles
#   https://developer.apple.com/design/human-interface-guidelines/sliders
#   https://developer.apple.com/design/human-interface-guidelines/segmented-controls
#   https://developer.apple.com/design/human-interface-guidelines/pop-up-buttons
#   https://developer.apple.com/design/human-interface-guidelines/toolbars
#   https://developer.apple.com/documentation/swiftui/primitivebuttonstyle/glass
#   https://developer.apple.com/documentation/swiftui/controlsize
#   docs/research/liquid-glass.md §5
#   hal-c2/ljos-ui PR #942: macOS 27's pictures of SwiftUI's glass controls
#   (branch shots/pr-942-mac, tools/liquid-glass-reference), at 2x and
#   halved to points here
# Qt has no Liquid Glass and ships the macOS style only on macOS, so there
# is no Qt to hold these scenarios to. They hold Ljós to what macOS 27
# draws for SwiftUI's `.buttonStyle(.glass)` at each `.controlSize`, its
# Toggle, Slider, segmented Picker, menu Picker and toolbar items, measured
# from the reference kit's pictures. A measured edge counts in the size.
# With glass off every size stays the flat one styles/macos.feature holds.

@ljos-only
Feature: The macOS controls' Liquid Glass measures
  While Liquid Glass is on, macOS 26 draws its controls larger than the
  flat Aqua ones: a button is 24 high at the regular size, as wide as a
  short label at its size and otherwise no wider than its text, the switch is a wider capsule with a
  capsule knob, the slider's knob is a capsule along a thicker track, the
  selected segment is filled with the accent, the segments share one
  width, and a pop-up button is a plain plate with up and down chevrons.
  Controls sit where they are put: no padding of their own moves what
  they draw, and only a glass button's edge reaches past its box, half a
  point, as Apple's does. With glass off the flat measures stay.

  Rule: A glass button is as high as its control size says

    Background:
      Given the system setting "liquid glass" is true

    Scenario Outline: A <size> glass button is <height> high
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        import QtQuick.Controls.macOS.impl
        Item {
          Component.onCompleted: MacOSTheme.controlSize = Aqua.<size>
          Button { objectName: "button"; text: "Aa" }
        }
        """
      # The padding is the box's: the text is half a point further from
      # the glass's edge, which is drawn that far outside the box.
      Then the property "implicitHeight" of "button" is <height>
      And the property "horizontalPadding" of "button" is <padding>

      Examples:
        | size       | height | padding |
        | mini       | 13     | 7.5     |
        | small      | 20     | 9.5     |
        | regular    | 24     | 11.5    |
        | large      | 28     | 13.5    |
        | extraLarge | 36     | 17.5    |

    Scenario Outline: A button set to <size> is <height> high beside a regular one
      # SwiftUI's `.controlSize` is set on one control, so a row can hold
      # every size, as the reference kit's heights scene does. A button
      # left unset keeps the theme's size.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Row {
          Button { objectName: "button"; text: "Aa"; controlSize: MacOSTheme.<size> }
          Button { objectName: "plain"; text: "Aa" }
        }
        """
      Then the property "implicitHeight" of "button" is <height>
      And the property "horizontalPadding" of "button" is <padding>
      And the property "font.pixelSize" of "button" is <font>
      And the property "implicitHeight" of "plain" is 24
      And the property "font.pixelSize" of "plain" is 13

      Examples:
        | size       | height | padding | font |
        | mini       | 13     | 7.5     | 9    |
        | small      | 20     | 9.5     | 11   |
        | regular    | 24     | 11.5    | 13   |
        | large      | 28     | 13.5    | 13   |
        | extraLarge | 36     | 17.5    | 13   |

    Scenario: A button set to large is a capsule while the theme stays regular
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Button { objectName: "button"; text: "Aa"; controlSize: MacOSTheme.large }
        """
      # Half its 28, and the glass's edge half a point past the box.
      Then the property "radius" of "bezelGlass" is 14.5

    Scenario: A glass button without a label has no minimum width beyond its height
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Button { objectName: "button" }
        """
      Then the property "implicitWidth" of "button" is 24

    Scenario Outline: A <size> glass button with a short label is <width> wide
      # Apple's "Aa" is 27.5, 34, 40, 44 and 52 wide, mini to extra large
      # (Mac round 7); Ljós set it 1.2 to 1.5 narrower, its "Aa" 26.3,
      # 32.5, 38.7, 42.7 and 50.7. Longer words come within half a point
      # of Apple's plates (Glass -0.5, Prominent +0.5, Back, Forward +0.5,
      # Share 0 at 2x), so a label narrower than "Aa" is widened to it and
      # the rest keep their width.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Row {
          Button { objectName: "button"; text: "Aa"; controlSize: MacOSTheme.<size> }
          Button { objectName: "letter"; text: "A"; controlSize: MacOSTheme.<size> }
        }
        """
      Then the property "implicitWidth" of "button" is <width>
      And the property "implicitWidth" of "letter" is <width>
      And the property "background.implicitWidth" of "button" is <height>

      Examples:
        | size       | height | width |
        | mini       | 13     | 27.5  |
        | small      | 20     | 34    |
        | regular    | 24     | 40    |
        | large      | 28     | 44    |
        | extraLarge | 36     | 52    |

    Scenario: The compat style's glass button with a short label is 40 wide
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Button { objectName: "button"; text: "A" }
        """
      Then the property "implicitWidth" of "button" is 40
      And the property "background.implicitWidth" of "button" is 24

    Scenario: The compat style's glass button is 24 high
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Button { objectName: "button"; text: "OK" }
        """
      Then the property "implicitHeight" of "button" is 24
      And the property "background.radius" of "button" is 6
      And the property "background.implicitWidth" of "button" is 24

    Scenario: The compat style's glass delay button is a glass button's height
      # Qt's macOS style borrows DelayButton from Fusion; Ljós draws it as
      # `Ljos.Controls.macOS` does, at the glass button's measures.
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        DelayButton { objectName: "button"; text: "Delay" }
        """
      Then the property "implicitHeight" of "button" is 24
      And the property "background.implicitHeight" of "button" is 24
      And the property "leftPadding" of "button" is 12
      And the log has no warnings

    Scenario: An app that turns glass off gets the flat measures
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Item {
          Component.onCompleted: MacOSTheme.glass = false
          Button { objectName: "button"; text: "OK" }
          Switch { objectName: "switch" }
        }
        """
      Then the property "implicitHeight" of "button" is 21
      And the property "indicator.implicitWidth" of "switch" is 38
      And the property "indicator.implicitHeight" of "switch" is 22

  Rule: A glass button draws its edge half a point outside its box

    # Apple's glass buttons on macOS 27 (PR #942's round 4, at 2x) are laid
    # out in their boxes, 24 high, and each draws a dark device pixel just
    # outside its box on every side: the toolbar's boxes are 8 apart, as
    # its HStack spaces them, and the glass between them 7. The text keeps
    # its measured 12 from that edge, so the box pads it half a point less.

    Background:
      Given the system setting "liquid glass" is true

    Scenario Outline: A glass <control> reaches half a point past its box
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        <control> { objectName: "control"; text: "Back" }
        """
      Then the property "glassOutset" of "control" is 0.5
      And the property "leftPadding" of "control" is 11.5
      And the property "rightPadding" of "control" is 11.5
      And the property "implicitHeight" of "control" is 24
      And the property "x" of "bezelGlass" is -0.5
      And the property "y" of "bezelGlass" is -0.5

      Examples:
        | control    |
        | Button     |
        | ToolButton |

    Scenario: A borderless glass button has no glass, so no edge past its box
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Button { objectName: "control"; text: "Back"; subtle: true }
        """
      Then the property "glassOutset" of "control" is 0
      And the property "horizontalPadding" of "control" is 12

    Scenario: A toolbar's icon item shares its toolbar's glass and keeps its box
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        ToolButton { objectName: "control"; iconName: "share" }
        """
      Then the property "glassOutset" of "control" is 0
      And the property "x" of "bezelGlass" is 0

    Scenario: The compat style's glass buttons reach half a point past their boxes
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Row {
          Button { objectName: "button"; text: "OK" }
          ToolButton { objectName: "item"; text: "Back" }
        }
        """
      Then the property "horizontalPadding" of "button" is 11.5
      And the property "horizontalPadding" of "item" is 11.5
      And the property "glassOutset" of "button" is 0.5
      And the property "glassOutset" of "item" is 0.5

  Rule: The flat measures stay while glass is off

    Background:
      Given the system setting "liquid glass" is false

    Scenario: A flat button keeps its height and its minimum width
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Button { objectName: "button" }
        """
      Then the property "implicitHeight" of "button" is 21
      And the property "implicitWidth" of "button" is 64

    Scenario: A flat switch's knob is round
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Switch { objectName: "switch" }
        """
      Then the property "width" of "switchKnob" is 19
      And the property "height" of "switchKnob" is 19

    Scenario: A flat slider's knob is round on a 4-point track
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Slider { objectName: "slider"; width: 220 }
        """
      Then the property "handle.implicitWidth" of "slider" is 20
      And the property "handle.implicitHeight" of "slider" is 20
      And the property "background.thickness" of "slider" is 4

    Scenario: A flat selected segment is a raised plate, not the accent
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        TabBar {
          objectName: "bar"
          currentIndex: 1
          TabButton { objectName: "first"; text: "One" }
          TabButton { objectName: "second"; text: "Two" }
        }
        """
      Then the property "background.accentFilled" of "second" is false
      And the property "implicitHeight" of "second" is 22
      And the property "background.border.width" of "bar" is 0.5

    Scenario: A flat pop-up button keeps its chevrons and width
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        ComboBox { objectName: "menu"; model: ["Menu", "One", "Two"] }
        """
      Then the property "plated" of "menu" is false
      And the property "implicitWidth" of "menu" is 120
      And the property "indicator.pullDown" of "menu" is false
      And the property "indicator.glass" of "menu" is false
      And the property "indicator.implicitWidth" of "menu" is 16
      And the property "name" of "popUpChevrons" is "chevrons-up-down"

  Rule: The switch is a wider capsule with a capsule knob

    Background:
      Given the system setting "liquid glass" is true

    Scenario: A glass switch is 54 by 24 and its knob 32 by 20
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Switch { objectName: "switch"; text: "Toggle" }
        """
      Then the property "indicator.implicitWidth" of "switch" is 54
      And the property "indicator.implicitHeight" of "switch" is 24
      And the property "width" of "switchKnob" is 32
      And the property "height" of "switchKnob" is 20
      And the property "y" of "switchKnob" is 2

    Scenario: The knob of a switch that is on is at the far end
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Switch { objectName: "switch"; checked: true }
        """
      When 300 milliseconds pass
      Then the property "x" of "switchKnob" is 20

    Scenario Outline: A <size> glass switch is <width> by <height>
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        import QtQuick.Controls.macOS.impl
        Item {
          Component.onCompleted: MacOSTheme.controlSize = Aqua.<size>
          Switch { objectName: "switch"; text: "Toggle" }
        }
        """
      Then the property "indicator.implicitWidth" of "switch" is <width>
      And the property "indicator.implicitHeight" of "switch" is <height>

      Examples:
        | size       | width | height |
        | mini       | 36    | 16     |
        | small      | 44    | 20     |
        | regular    | 54    | 24     |
        | large      | 64    | 28     |
        | extraLarge | 64    | 28     |

    Scenario: The label comes first and the switch after it
      # Apple's Toggle with a label: the text starts at the control's
      # start, the switch follows 8 points after it, and nothing pads the
      # pair, so a switch placed at y 90 draws from y 90.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Switch { objectName: "switch"; text: "Toggle"; width: 120 }
        """
      Then the property "indicator.x" of "switch" is 66
      And the property "indicator.y" of "switch" is 0
      And the property "contentItem.x" of "switch" is 0
      And the property "x" of "label" is 0
      And the property "width" of "label" is 58
      And the property "spacing" of "switch" is 8
      And the property "topPadding" of "switch" is 0
      And the property "leftPadding" of "switch" is 0
      And the property "implicitHeight" of "switch" is 24

    Scenario Outline: A labelled switch is rounded up to whole device pixels at <ratio>x
      # macOS 27 lays "Toggle" out 40.75 wide but draws its switch from
      # 30 + 41 + 8 = 79 (PR #942, round 6): the Toggle's width is rounded
      # up to the screen's device pixels, so the switch at its end starts
      # on one. A label 40.3 wide and the 62 of the switch and its spacing
      # stand for that here.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Switch {
          objectName: "switch"; text: "Toggle"
          pixelRatio: <ratio>
          contentItem: Item { implicitWidth: 102.3; implicitHeight: 16 }
        }
        """
      Then the property "implicitWidth" of "switch" is <width>
      And the property "indicator.x" of "switch" is <x>

      Examples:
        | ratio | width | x    |
        | 2     | 102.5 | 48.5 |
        | 1     | 103   | 49   |

    Scenario: Mirrored, the switch comes first and the label after it
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Switch {
          objectName: "switch"; text: "Toggle"; width: 120
          LayoutMirroring.enabled: true
        }
        """
      Then the property "indicator.x" of "switch" is 0
      And the property "x" of "label" is 62
      And the property "width" of "label" is 58

    Scenario: The compat style's switch delegate has the glass switch
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        SwitchDelegate { objectName: "row"; text: "Wi-Fi" }
        """
      Then the property "indicator.implicitWidth" of "row" is 54
      And the property "indicator.implicitHeight" of "row" is 24

    Scenario: The compat style's switch puts its label first and the switch after it
      # Qt's macOS style borrows Switch from Fusion; Ljós draws it as
      # `Ljos.Controls.macOS` does, with the same measures.
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Switch { objectName: "switch"; text: "Toggle"; width: 120 }
        """
      Then the property "indicator.implicitWidth" of "switch" is 54
      And the property "indicator.implicitHeight" of "switch" is 24
      And the property "indicator.x" of "switch" is 66
      And the property "indicator.y" of "switch" is 0
      And the property "spacing" of "switch" is 8
      And the property "implicitHeight" of "switch" is 24
      And the log has no warnings

    Scenario: The compat style's labelled switch is rounded up to whole device pixels
      # As `Ljos.Controls.macOS`' switch is: "Toggle" 40.75 wide is drawn
      # from 30 + 41 + 8 = 79 by macOS 27 (PR #942, round 6).
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Switch {
          objectName: "switch"; text: "Toggle"
          pixelRatio: 2
          contentItem: Item { implicitWidth: 102.3; implicitHeight: 16 }
        }
        """
      Then the property "implicitWidth" of "switch" is 102.5
      And the property "indicator.x" of "switch" is 48.5

  Rule: The slider's knob is a capsule on a thicker track

    Background:
      Given the system setting "liquid glass" is true

    Scenario: A glass slider's knob is 20 along and 16 across a 6-point track
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Slider { objectName: "slider"; width: 220; value: 0.4 }
        """
      Then the property "handle.implicitWidth" of "slider" is 20
      And the property "handle.implicitHeight" of "slider" is 16
      And the property "background.thickness" of "slider" is 6

    Scenario: A glass slider's track spans the control and its knob travels inside it
      # Apple's 220-point Slider at x 30: the groove runs from 30 to 250,
      # the knob's top is the control's top, and at 0.4 the knob's middle
      # is 0.4 of the way between the knob's half-widths at each end.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Slider { objectName: "slider"; width: 220; value: 0.4 }
        """
      Then the property "background.x" of "slider" is 0
      And the property "background.width" of "slider" is 220
      And the property "implicitHeight" of "slider" is 16
      And the property "handle.x" of "slider" is 80
      And the property "handle.y" of "slider" is 0

    Scenario: A vertical glass slider's knob is 16 across and 20 along
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Slider { objectName: "slider"; height: 220; orientation: Qt.Vertical }
        """
      Then the property "handle.implicitWidth" of "slider" is 16
      And the property "handle.implicitHeight" of "slider" is 20

    Scenario: The compat style's glass slider has the same knob and track
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Slider { objectName: "slider"; width: 220 }
        """
      Then the property "handle.implicitWidth" of "slider" is 20
      And the property "handle.implicitHeight" of "slider" is 16
      And the property "background.thickness" of "slider" is 6

    Scenario: The compat style's glass range slider has the glass slider's knobs and track
      # Qt's macOS style borrows RangeSlider from Fusion; Ljós draws it as
      # `Ljos.Controls.macOS` does.
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        RangeSlider { objectName: "slider"; width: 220; first.value: 0.25; second.value: 0.75 }
        """
      Then the property "first.handle.implicitWidth" of "slider" is 20
      And the property "first.handle.implicitHeight" of "slider" is 16
      And the property "second.handle.implicitHeight" of "slider" is 16
      And the property "background.thickness" of "slider" is 6
      And the property "implicitHeight" of "slider" is 24
      And the log has no warnings

  Rule: The selected segment is filled with the accent

    Background:
      Given the system setting "liquid glass" is true

    Scenario: The selected tab is the accent with its text on it
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        TabBar {
          objectName: "bar"
          width: 260
          currentIndex: 1
          TabButton { objectName: "first"; text: "One" }
          TabButton { objectName: "second"; text: "Two" }
          TabButton { objectName: "third"; text: "Three" }
        }
        """
      Then the property "background.accentFilled" of "second" is true
      And the property "ink" of "second" is "#ffffff"
      And the property "background.accentFilled" of "first" is false
      And the property "implicitHeight" of "second" is 24
      And the property "background.implicitHeight" of "bar" is 24
      And the property "background.border.width" of "bar" is 0

    Scenario: Every segment is as wide as the widest, and the control hugs them
      # Apple's segmented Picker gives each segment the widest one's width
      # and keeps to its segments' width in a wider frame, in the middle
      # of it: 178 points of segments in a 260-point frame start 41 in.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        TabBar {
          objectName: "bar"
          width: 260
          currentIndex: 1
          TabButton { objectName: "first"; text: "One"; implicitWidth: 40 }
          TabButton { objectName: "second"; text: "Two"; implicitWidth: 44 }
          TabButton { objectName: "third"; text: "Three"; implicitWidth: 60 }
        }
        """
      Then the property "width" of "first" is 60
      And the property "width" of "second" is 60
      And the property "width" of "third" is 60
      And the property "implicitWidth" of "bar" is 180
      And the property "background.x" of "bar" is 40
      And the property "background.width" of "bar" is 180
      And the property "contentItem.x" of "bar" is 40
      And the property "contentItem.width" of "bar" is 180

    Scenario: A segment is rounded up to a whole device pixel, and the strip starts on one
      # SwiftUI lays the scene's "Three" out 59.08 wide, its strip 177.23.
      # macOS 27 draws each segment 59.5 wide at 2x (round 5), but the
      # strip 177.5 at x 71.5–249 in a 260 frame at 30 (round 6, every edge
      # on a device pixel): each segment's width is rounded up to the
      # device pixels, and the strip is the segments as laid out, its width
      # rounded up and its start to the nearest device pixel, on a 2x
      # screen. The segments start where the rounded ones are centred.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        TabBar {
          objectName: "bar"
          width: 260
          pixelRatio: 2
          currentIndex: 1
          TabButton { objectName: "first"; text: "One"; implicitWidth: 40 }
          TabButton { objectName: "second"; text: "Two"; implicitWidth: 44 }
          TabButton { objectName: "third"; text: "Three"; implicitWidth: 59.08 }
        }
        """
      Then the property "width" of "first" is 59.5
      And the property "width" of "second" is 59.5
      And the property "width" of "third" is 59.5
      And the property "implicitWidth" of "bar" is 178.5
      And the property "background.x" of "bar" is 41.5
      And the property "background.width" of "bar" is 177.5
      And the property "contentItem.x" of "bar" is 41

    Scenario: On a 1x screen a segment is rounded up to a whole point
      # Half points would fall between a 1x screen's pixels.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        TabBar {
          objectName: "bar"
          width: 260
          pixelRatio: 1
          currentIndex: 1
          TabButton { objectName: "first"; text: "One"; implicitWidth: 40 }
          TabButton { objectName: "second"; text: "Two"; implicitWidth: 44 }
          TabButton { objectName: "third"; text: "Three"; implicitWidth: 59.08 }
        }
        """
      Then the property "width" of "third" is 60
      And the property "implicitWidth" of "bar" is 180
      And the property "background.x" of "bar" is 41
      And the property "background.width" of "bar" is 178
      And the property "contentItem.x" of "bar" is 40

    Scenario: A segment pads its text as a glass button does
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        TabBar {
          TabButton { objectName: "tab"; text: "Two" }
        }
        """
      Then the property "leftPadding" of "tab" is 12
      And the property "rightPadding" of "tab" is 12

    Scenario: The compat style's selected tab has the accent's text
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        TabButton { objectName: "tab"; text: "Two"; checked: true }
        """
      Then the property "implicitHeight" of "tab" is 24
      And the property "contentItem.color" of "tab" is "#ffffff"

    Scenario: The compat style's tab bar is the glass segmented control
      # Qt's macOS style borrows TabBar from Fusion; Ljós draws it as
      # `Ljos.Controls.macOS` does: its strip has no edge, the selected
      # segment is the accent, and the segments are rounded and the strip
      # placed as in round 6's pictures (see the 2x scenario above).
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        TabBar {
          objectName: "bar"
          width: 260
          pixelRatio: 2
          currentIndex: 1
          TabButton { objectName: "first"; text: "One"; implicitWidth: 40 }
          TabButton { objectName: "second"; text: "Two"; implicitWidth: 44 }
          TabButton { objectName: "third"; text: "Three"; implicitWidth: 59.08 }
        }
        """
      Then the property "background.accentFilled" of "second" is true
      And the property "background.accentFilled" of "first" is false
      And the property "background.implicitHeight" of "bar" is 24
      And the property "background.border.width" of "bar" is 0
      And the property "width" of "first" is 59.5
      And the property "width" of "third" is 59.5
      And the property "implicitWidth" of "bar" is 178.5
      And the property "background.x" of "bar" is 41.5
      And the property "background.width" of "bar" is 177.5
      And the property "contentItem.x" of "bar" is 41
      And the log has no warnings

  Rule: A pop-up button is a plain plate with up and down chevrons

    Background:
      Given the system setting "liquid glass" is true

    Scenario: A glass pop-up button is 24 high, holds its text and points up and down
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        ComboBox { objectName: "menu"; model: ["Menu", "One", "Two"] }
        """
      # Round 5 at 2x: Apple's text ink starts 13 in from the plate, a
      # point before Ljós's did with 13 of padding, and its chevrons are
      # 7 by 10.5 with a 1.5 stroke, as dark as the text, where Ljós's
      # were 5.5 by 8 and grey. The plate keeps its width: the point the
      # text moves to the start goes to the end.
      Then the property "plated" of "menu" is true
      And the property "implicitHeight" of "menu" is 24
      And the property "implicitWidth" of "menu" is at most 100
      And the property "leftPadding" of "menu" is 12
      And the property "rightPadding" of "menu" is 34
      And the property "indicator.pullDown" of "menu" is false
      And the property "indicator.filled" of "menu" is false
      And the property "indicator.glass" of "menu" is true
      And the property "indicator.implicitWidth" of "menu" is 16
      And the property "indicator.implicitHeight" of "menu" is 16
      And the property "visible" of "popUpPlate" is true
      And the property "name" of "popUpChevrons" is "chevrons-up-down-glass"
      And the property "size" of "popUpChevrons" is 16
      And the property "stroke" of "popUpChevrons" is 1.5

    Scenario: A held pop-up button darkens its plate to 16.5 %
      # Apple's pop-up button held down: the label's colour at 16.5 %
      # (42 of 255) over what is beneath, in light and dark alike.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Item {
          width: 200; height: 100
          ComboBox { objectName: "menu"; model: ["Menu", "One", "Two"] }
        }
        """
      When the user presses the pointer at 20, 12
      Then the property "down" of "popUpPlate" is true
      And the property "color" of "popUpPlate" is "#2a000000"

    Scenario: An editable combo box stays a field
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        ComboBox { objectName: "menu"; editable: true; model: ["One", "Two"] }
        """
      Then the property "plated" of "menu" is false
      And the property "indicator.filled" of "menu" is true

    Scenario: The compat style's pop-up button has the plate
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        ComboBox { objectName: "menu"; model: ["Menu", "One", "Two"] }
        """
      Then the property "plated" of "menu" is true
      And the property "implicitHeight" of "menu" is 24
      And the property "leftPadding" of "menu" is 12
      And the property "rightPadding" of "menu" is 34
      And the property "indicator.pullDown" of "menu" is false
      And the property "indicator.glass" of "menu" is true
      And the property "indicator.implicitWidth" of "menu" is 16
      And the property "name" of "popUpChevrons" is "chevrons-up-down-glass"

  Rule: A toolbar item with text has a glass button's padding

    Background:
      Given the system setting "liquid glass" is true

    Scenario Outline: A toolbar item's padding with <content>
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        ToolButton { objectName: "item"; <content> }
        """
      Then the property "leftPadding" of "item" is <padding>
      And the property "rightPadding" of "item" is <padding>

      Examples:
        | content           | padding |
        | text: "Back"      | 11.5    |
        | iconName: "share" | 8       |

  Rule: A glass toolbar loses its plate, not its room

    Background:
      Given the system setting "liquid glass" is true

    Scenario: A glass toolbar keeps its items off the window's edge
      # Only the plate and the separator go under glass: a window's toolbar
      # still keeps its first item 8 points from the edge and 4 from the top.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        ToolBar {
          objectName: "bar"
          Row {
            spacing: 8
            ToolButton { text: "Back" }
            ToolButton { text: "Share" }
          }
        }
        """
      Then the property "leftPadding" of "bar" is 8
      And the property "topPadding" of "bar" is 4
      And the property "contentItem.x" of "bar" is 8
      And the property "contentItem.y" of "bar" is 4
      And the property "implicitHeight" of "bar" is 38

    Scenario: A toolbar padded 0 draws its items from where it is put
      # The reference kit's row of glass buttons: Apple's placed at 30, 260
      # draws from 30, 260, and so does a bar that pads nothing.
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        ToolBar {
          objectName: "bar"
          padding: 0; leftPadding: 0; rightPadding: 0
          Row {
            spacing: 8
            ToolButton { text: "Back" }
            ToolButton { text: "Share" }
          }
        }
        """
      Then the property "contentItem.x" of "bar" is 0
      And the property "contentItem.y" of "bar" is 0

  Rule: A toolbar's icon items share one capsule, each with a plate of its own

    # macOS 26 draws a toolbar group's icon items on one smooth capsule and
    # shows the pointer and a press on the item under it (Apple's HIG,
    # "Toolbars"; docs/research/liquid-glass.md §6). Each item's glass is a
    # capsule, and the group draws the run as one shape around them.

    Background:
      Given the system setting "liquid glass" is true

    Scenario: An icon item's glass is a capsule
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        ToolButton { objectName: "control"; iconName: "share" }
        """
      Then the property "height" of "control" is 24
      And the property "radius" of "bezelGlass" is 12

    Scenario: An item with text keeps its rounded glass button
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        ToolButton { objectName: "control"; text: "Back" }
        """
      Then the property "radius" of "bezelGlass" is not 12

    Scenario: The pointer over an icon item shows its plate
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Item {
          width: 100; height: 100
          ToolButton { objectName: "control"; x: 20; y: 20; iconName: "share" }
        }
        """
      Then the property "visible" of "itemPlate" is false
      When the user moves the pointer to 34, 32
      Then the property "visible" of "itemPlate" is true
      And the property "height" of "itemPlate" is 19
      And the property "radius" of "itemPlate" is 9.5

    Scenario: Icon items 2 points apart are one glass across their gaps
      # The issue's row (hal-c2/ljos-ui#1314): three icon items in a row 2
      # apart. The gaps' tops are glass, not the window's red.
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        import QtQuick.Controls.macOS
        import Ljos.Controls.LiquidGlass
        Rectangle {
          width: 160; height: 120; color: "#ff0000"
          GlassGroup {
            objectName: "group"
            x: 20; y: 40; width: 88; height: 24
            RowLayout {
              spacing: 2
              ToolButton { icon.name: "go-previous"; display: AbstractButton.IconOnly }
              ToolButton { icon.name: "go-next"; display: AbstractButton.IconOnly }
              ToolButton { icon.name: "edit-find"; display: AbstractButton.IconOnly }
            }
          }
        }
        """
      When 100 milliseconds pass
      Then the property "union" of "group" is true
      And the pixel at 48, 41 of the window is not "#ff0000"
      And the pixel at 78, 41 of the window is not "#ff0000"
