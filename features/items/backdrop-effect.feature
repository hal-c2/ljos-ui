# Sources:
#   https://developer.apple.com/design/human-interface-guidelines/materials
#   https://developer.apple.com/documentation/swiftui/view/glasseffect(_:in:)
#   https://developer.apple.com/documentation/swiftui/glasseffectcontainer
#   https://developer.apple.com/documentation/appkit/nsworkspace/accessibilitydisplayshouldreducetransparency
#   https://learn.microsoft.com/en-us/windows/apps/design/style/acrylic
#   docs/research/liquid-glass.md (the measures, and what is still unknown)
#   docs/ARCHITECTURE.md §7.1.1 (Backdrop materials)
# BackdropEffect is Ljós's own item: Qt has no item that draws what lies
# beneath it. It is the one primitive behind Apple's Liquid Glass, Fluent's
# Acrylic and an application's own frosted panels; a style decides the
# numbers, the item only draws them. Nothing here runs yet (@backlog).
# Expected colours are worked by hand in each comment from the formulas in
# crates/ljos_render/src/backdrop.rs (luma 0.299, 0.587, 0.114, as
# MultiEffect's saturation).

@backlog @ljos-only
Feature: BackdropEffect
  A BackdropEffect draws, inside its own rounded shape, a picture of what
  the items painted before it show there: blurred, its saturation and
  brightness changed, tinted, and bent at the rim as a lens would bend it,
  with a light rim on its edge. It tells the items on it whether what lies
  beneath is light or dark, so that their text stays legible. Several
  effects in a BackdropGroup flow together where they come close.

  Rule: Properties

    Scenario Outline: Defaults
      Given the QML:
        """qml
        import Ljos.Ui
        Item {
          width: 200; height: 200
          BackdropEffect { objectName: "glass"; width: 100; height: 100 }
        }
        """
      Then the property "<property>" of "glass" is <value>

      Examples:
        | property         | value       |
        | radius           | 0           |
        | blur             | 0           |
        | saturation       | 1           |
        | brightness       | 0           |
        | tint             | "#00000000" |
        | fill             | "#00000000" |
        | lensing          | 0           |
        | edge             | 0           |
        | dispersion       | 0           |
        | rim              | 0           |
        | lightAngle       | -45         |
        | highlight        | 0           |
        | fallbackColor    | "#f2f2f2"   |
        | quality          | 0           |

  Rule: What it draws

    Scenario: With nothing set it shows what lies beneath unchanged
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#3366cc"
          BackdropEffect { x: 50; y: 50; width: 100; height: 100 }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 100 of the window is within 2 of "#3366cc"

    Scenario: It blurs what lies beneath
      # Stripes of 4 pixels, black and white, under a blur of 20: the
      # middle is their mean, half white.
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          Repeater {
            model: 25
            Rectangle { x: index * 8; width: 4; height: 200; fill: "#ffffff" }
          }
          BackdropEffect { x: 50; y: 50; width: 100; height: 100; blur: 20 }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 100 of the window is within 12 of "#808080"
      And the pixel at 101, 100 of the window is within 12 of "#808080"
      And the pixel at 17, 20 of the window is "#ffffff"

    Scenario: Saturation 0 shows what lies beneath in grey
      # Red's luma: 0.299 × 255 = 76.
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#ff0000"
          BackdropEffect { x: 50; y: 50; width: 100; height: 100; saturation: 0 }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 100 of the window is within 2 of "#4c4c4c"
      And the pixel at 20, 20 of the window is "#ff0000"

    Scenario: The fill lies over what it shows
      # Half white over black: 0.5 × 255.
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          BackdropEffect { x: 50; y: 50; width: 100; height: 100; fill: "#80ffffff" }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 100 of the window is within 2 of "#808080"

    Scenario: Outside its rounded corners what lies beneath shows untouched
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#ff0000"
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100; radius: 30
            saturation: 0
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 52, 52 of the window is "#ff0000"
      And the pixel at 100, 52 of the window is within 2 of "#4c4c4c"

    Scenario: Lensing at the rim shows what lies just outside the shape
      # A white band ends 4 pixels before the shape does: with a lens of 12
      # pixels the rim inside the shape bends it in, so the pixel 2 inside
      # the left edge is light though what lies beneath it is black.
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          Rectangle { x: 0; width: 46; height: 200; fill: "#ffffff" }
          BackdropEffect { x: 50; y: 50; width: 100; height: 100; lensing: 12; edge: 12 }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 52, 100 of the window is within 60 of "#ffffff"
      And the pixel at 100, 100 of the window is within 2 of "#000000"

    Scenario: Items it covers that are drawn after it are not in its picture
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          BackdropEffect { x: 50; y: 50; width: 100; height: 100; blur: 20 }
          Rectangle { x: 90; y: 90; width: 20; height: 20; fill: "#ffffff" }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 100 of the window is "#ffffff"
      And the pixel at 75, 100 of the window is within 2 of "#000000"

    Scenario: It follows what lies beneath when that changes
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          objectName: "back"
          width: 200; height: 200; fill: "#000000"
          BackdropEffect { x: 50; y: 50; width: 100; height: 100; blur: 10 }
        }
        """
      When 100 milliseconds pass
      And the property "fill" of "back" is set to "#ffffff"
      And 100 milliseconds pass
      Then the pixel at 100, 100 of the window is within 2 of "#ffffff"

  Rule: When the user asks for less transparency

    Scenario: It draws its fallback colour, opaque
      Given the system setting "reduced transparency" is true
      And the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#ff0000"
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100; blur: 20
            fallbackColor: "#202020"
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 100 of the window is "#202020"

    Scenario: It turns opaque while the application runs
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#ff0000"
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            fallbackColor: "#202020"
          }
        }
        """
      When 100 milliseconds pass
      And the system setting "reduced transparency" changes to true
      And 100 milliseconds pass
      Then the pixel at 100, 100 of the window is "#202020"

    Scenario: A chosen quality is kept over the setting
      Given the system setting "reduced transparency" is true
      And the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#ff0000"
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            quality: BackdropEffect.Full; fallbackColor: "#202020"
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 100 of the window is within 2 of "#ff0000"

  Rule: Whether what lies beneath is light or dark

    Scenario Outline: It measures what lies beneath
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "<back>"
          BackdropEffect { objectName: "glass"; x: 50; y: 50; width: 100; height: 100 }
        }
        """
      When 100 milliseconds pass
      Then the property "contentIsDark" of "glass" is <dark>

      Examples:
        | back    | dark  |
        | #ffffff | false |
        | #f0f0f0 | false |
        | #000000 | true  |
        | #1e3a8a | true  |

    Scenario: The answer changes once what lies beneath changes clearly
      # A little past the middle and back does not flip it: the answer
      # holds until the luminance passes the middle by 0.1 either way.
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          objectName: "back"
          width: 200; height: 200; fill: "#ffffff"
          BackdropEffect { objectName: "glass"; x: 50; y: 50; width: 100; height: 100 }
        }
        """
      When 100 milliseconds pass
      And the property "fill" of "back" is set to "#000000"
      And 100 milliseconds pass
      Then the property "contentIsDark" of "glass" is true
      When the property "fill" of "back" is set to "#8a8a8a"
      And 100 milliseconds pass
      Then the property "contentIsDark" of "glass" is true

  Rule: A group flows its effects together

    Scenario: Two effects nearer than the group's spacing join
      # The gap is 10 and the spacing 20: the bridge between the capsules
      # covers the middle of the gap whenever the gap is under the spacing.
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#ff0000"
          BackdropGroup {
            anchors.fill: parent
            spacing: 20
            BackdropEffect { x: 20; y: 80; width: 60; height: 40; radius: 20; saturation: 0 }
            BackdropEffect { x: 90; y: 80; width: 60; height: 40; radius: 20; saturation: 0 }
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 85, 100 of the window is within 8 of "#4c4c4c"

    Scenario: Effects further apart than its spacing stay apart
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#ff0000"
          BackdropGroup {
            anchors.fill: parent
            spacing: 4
            BackdropEffect { x: 20; y: 80; width: 60; height: 40; radius: 20; saturation: 0 }
            BackdropEffect { x: 90; y: 80; width: 60; height: 40; radius: 20; saturation: 0 }
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 85, 100 of the window is "#ff0000"

  Rule: It costs nothing while nothing changes

    # Only a shell's process can be read, so this runs in the desktop sandbox.
    # It settles a whole second before counting, as rest-wakes.feature does:
    # a window collects once after it settles, and that wake is the rest's,
    # not the glass's. Counted from 200 ms, it is the one wake seen.
    @desktop
    Scenario: A still window with glass sleeps
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#3366cc"
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100; radius: 20
            blur: 20; lensing: 10; edge: 12; rim: 0.6
          }
        }
        """
      When 1000 milliseconds pass
      And the wakes of the application's threads are counted
      And 2000 milliseconds pass
      Then the window's thread woke at most 0 times since the wakes were counted
      And no thread but the window's woke since they were counted

  Rule: A frame that changes only part of the window

    # The GL painter keeps each effect's blurred picture while what lies
    # beneath is the same (crates/ljos_shell/src/gl_backdrop.rs), and
    # draws only where the frame changed.
    Scenario: Something changing away from it leaves its picture as it was
      Given the QML:
        """qml
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          Rectangle {
            objectName: "corner"
            width: 20; height: 20; fill: "#ff0000"
          }
          BackdropEffect { x: 100; y: 100; width: 60; height: 60; blur: 10 }
        }
        """
      When 100 milliseconds pass
      And the property "fill" of "corner" is set to "#00ff00"
      And 100 milliseconds pass
      Then the pixel at 10, 10 of the window is "#00ff00"
      And the pixel at 130, 130 of the window is within 2 of "#000000"
