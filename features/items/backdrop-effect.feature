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
# numbers, the item only draws them.
# Expected colours are worked by hand in each comment from the formulas in
# crates/ljos_render/src/backdrop.rs (luma 0.299, 0.587, 0.114, as
# MultiEffect's saturation).

@ljos-only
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
        """ljos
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
        | blurTail         | 0           |
        | blurTailScale    | 2.5         |
        | saturation       | 1           |
        | brightness       | 0           |
        | tint             | "#00000000" |
        | fill             | "#00000000" |
        | lensing          | 0           |
        | edge             | 0           |
        | lensFalloff      | 2           |
        | dispersion       | 0           |
        | rim              | 0           |
        | rimWidth         | 1           |
        | lightAngle       | -45         |
        | rimOpposite      | 0.35        |
        | toneKnee         | 1           |
        | toneSlope        | 1           |
        | spill            | 0           |
        | spillWidth       | 0           |
        | toneWidth        | 0.2         |
        | clarity          | 0           |
        | contrastFill     | "#00000000" |
        | rimSpike         | 0           |
        | rimSpikeWidth    | 0.64        |
        | highlight        | 0           |
        | shadowSides      | 1           |
        | fallbackColor    | "#f2f2f2"   |
        | quality          | 0           |

  Rule: What it draws

    Scenario: With nothing set it shows what lies beneath unchanged
      Given the QML:
        """ljos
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
        """ljos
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
        """ljos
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
        """ljos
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
        """ljos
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
        """ljos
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

    Scenario: A negative lens reads inward and magnifies a capsule's end
      # Apple's capsules bend what lies under their ends inward: a stripe
      # 10 pixels inside a 44-tall capsule's end shows again at its very
      # rim (docs/research/liquid-glass.md §10.2). Lensing -12.5 over an
      # edge of 10: the pixel at depth u reads u + 12.5 × (1 - u/10)²
      # inside, so depths 0.5 and 1.5 read 11.8 and 10.5, inside the
      # stripe from 10 to 14, and depth 5.5 reads 8.0, short of it.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          Rectangle { x: 60; width: 4; height: 200; fill: "#ffffff" }
          BackdropEffect {
            x: 50; y: 80; width: 100; height: 44; radius: 22
            lensing: -12.5; edge: 10
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 50, 102 of the window is within 30 of "#ffffff"
      And the pixel at 51, 102 of the window is within 30 of "#ffffff"
      And the pixel at 55, 102 of the window is within 10 of "#000000"
      And the pixel at 61, 102 of the window is "#ffffff"

    Scenario: A frost with a tail carries a step further
      # blurTail of the frost is a second gaussian blurTailScale times as
      # wide, which gives the kernel the long tails Apple's frost has (Mac
      # round 9). White left of 100 under a blur of 4: 10 pixels past the
      # step one gaussian has let go (0.006 of white, 2 levels); half of
      # one 10 wide still carries 0.16 of it, 0.08 in all, 21 levels.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          Rectangle { width: 100; height: 200; fill: "#ffffff" }
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            blur: 4; blurTail: 0.5; blurTailScale: 2.5
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 110, 100 of the window is within 6 of "#151515"

    Scenario Outline: A steeper lens fall-off folds the picture at the rim
      # The pixel at depth u reads u + 20 × (1 - u/20)^lensFalloff inside.
      # A white stripe lies 10 to 12 in. At 5.5 in, a fall-off of 2 reads
      # 16.0 in, past the stripe; one of 4 keeps the bend at the outline
      # and reads 11.0, the stripe, which then shows twice: the picture
      # turns back on itself, as `.clear` glass's does.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          Rectangle { x: 60; width: 2; height: 200; fill: "#ffffff" }
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            lensing: -20; edge: 20; lensFalloff: <falloff>
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 55, 100 of the window is within <within> of "<colour>"

      Examples:
        | falloff | within | colour  |
        | 2       | 10     | #000000 |
        | 4       | 30     | #ffffff |

    Scenario: The saturation turns colours about the luma it is given
      # saturationLuma weighs red, green and blue in the luma saturation
      # turns about (Rec. 601's when empty). Rec. 709's weighs green more,
      # as Apple's glass does (Mac round 10, the hue sweep): #66cc66 at
      # saturation 1.5 is 0.686 + (c - 0.686) × 1.5, #42db42, where Rec.
      # 601's luma of 0.635 makes it #48e148.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#66cc66"
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            saturation: 1.5; saturationLuma: [0.2126, 0.7152, 0.0722]
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 100 of the window is within 2 of "#42db42"

    Scenario: The tone curve can leave a colour its chroma
      # toneChroma is how much of the tone curve's scale the chroma takes.
      # #cc6666 has a Rec. 601 luma of 0.5196; a knee at 0 and a slope of
      # 0.5 halve it to 0.2598. At toneChroma 1 every channel is halved,
      # #663333; at 0 the chroma is kept, 0.2598 + (c - 0.5196): #8a2424.
      # Apple's light Clear glass keeps a bright colour's chroma (Mac
      # round 10's hue sweep, #1146).
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#cc6666"
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            toneKnee: 0; toneSlope: 0.5; toneWidth: 0.01; toneChroma: 0
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 100 of the window is within 2 of "#8a2424"

    Scenario: A lens profile reshapes the fall-off across the band
      # lensProfile multiplies the bend by a spline through its knots,
      # spread evenly from the outline to the band's inner side: fitted
      # shapes the power alone cannot take (Mac round 9, `.clear`'s fold).
      # Halved everywhere, 5.5 in reads 5.5 + 10.5 / 2 = 10.75, the
      # stripe, where the power alone read 16.0, past it.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          Rectangle { x: 60; width: 2; height: 200; fill: "#ffffff" }
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            lensing: -20; edge: 20; lensProfile: [0.5, 0.5]
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 55, 100 of the window is within 30 of "#ffffff"

    Scenario: A lens band wider than the corner bends along a rounded outline
      # The bend follows the outline rounded by at least the band's width,
      # so it turns smoothly through a corner where the outline's own
      # normal turns at once on the diagonal: Apple's `.clear` glass, its
      # band wider than its corners, draws closed nested loops over
      # stripes (Mac round 7). A square corner, an edge of 40 and lensing
      # -20 falling off as a line. 10.5 in from the left side, mid-way
      # down, the bend is 20 × (1 - 10.5/40) = 14.75 straight in: x 75.25,
      # white. 20.5 down from the top it is the same 14.75, but along the
      # normal of a 40-wide corner, (-0.834, -0.551): x 72.8, black.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          Rectangle { x: 74; width: 126; height: 200; fill: "#ffffff" }
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            lensing: -20; edge: 40; lensFalloff: 1
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 60, 100 of the window is within 10 of "#ffffff"
      And the pixel at 60, 70 of the window is within 10 of "#000000"

    Scenario: Light from beyond the edge spills into a band inside it
      # The light at the nearest edge is mixed in by spill × k², k going
      # from 1 at the edge to 0 spillWidth in: white ends at 60, past the
      # edge at 50, and black lies beneath from there. 15.5 in, 0.5 ×
      # 0.6125² = 0.188 of white, 48 levels; 20.5 in, 30; 30.5 in, 7;
      # 50.5 in, none.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          Rectangle { x: 0; width: 60; height: 200; fill: "#ffffff" }
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            spill: 0.5; spillWidth: 40
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 65, 100 of the window is within 3 of "#303030"
      And the pixel at 70, 100 of the window is within 3 of "#1e1e1e"
      And the pixel at 80, 100 of the window is within 3 of "#070707"
      And the pixel at 100, 100 of the window is within 1 of "#000000"
      And the pixel at 55, 100 of the window is "#ffffff"

    Scenario: The spill carries the edge's light, not its hue
      # What spills in is the edge's luma, so a red edge lights a grey
      # band: beside an orange bar Apple's yellow stays as green of red as
      # it is (Mac round 9: with the frost's tail carrying the hue, the
      # colour bars read 3.48 / 2.95 ΔE Clear against 3.51 / 3.08 keeping
      # it). Red's luma is 76; 15.5 in, 0.188 of it, 14; 20.5 in, 9.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          Rectangle { x: 0; width: 60; height: 200; fill: "#ff0000" }
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            spill: 0.5; spillWidth: 40
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 65, 100 of the window is within 2 of "#0e0e0e"
      And the pixel at 70, 100 of the window is within 2 of "#090909"
      And the pixel at 55, 100 of the window is "#ff0000"

    Scenario: The rim is a line on the edges that face the light
      # The light from above and as bright opposite it: the top and bottom
      # edges are lit, the sides are not. The rim line is 1 pixel wide
      # whatever the lens band: at the edge pixel's centre, half a width
      # in, it adds 0.25 × rim_profile(0.5) = 0.25 × 0.747 of white, 48
      # levels; a pixel further in, 0.25 × 0.15, 10 levels.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            rim: 0.25; rimWidth: 1; lightAngle: -90; rimOpposite: 1
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 50 of the window is within 3 of "#303030"
      And the pixel at 100, 149 of the window is within 3 of "#303030"
      And the pixel at 100, 51 of the window is within 3 of "#0a0a0a"
      And the pixel at 50, 100 of the window is within 1 of "#000000"
      And the pixel at 100, 100 of the window is "#000000"

    Scenario: Past the tone's knee what lies beneath is compressed
      # Knee 0.5, slope 0.5: the curve bends between 0.4 and 0.6. #404040
      # (0.25) is under it and stays; #c0c0c0 (0.753) is over it and comes
      # out 0.5 + 0.253 × 0.5 = 0.627, 160 levels.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#404040"
          Rectangle { x: 100; width: 100; height: 200; fill: "#c0c0c0" }
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            toneKnee: 0.5; toneSlope: 0.5
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 75, 100 of the window is within 2 of "#404040"
      And the pixel at 125, 100 of the window is within 2 of "#a0a0a0"
      And the pixel at 175, 100 of the window is "#c0c0c0"

    Scenario: A wider knee starts bending sooner
      # Knee 0.5, slope 0, width 0.6: the curve bends from 0.2. #808080
      # (0.502) is 0.302 into it and comes out 0.502 - 0.302² / 1.2 =
      # 0.426, 109 levels. The default width, 0.2, would leave it at 121.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#808080"
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            toneKnee: 0.5; toneSlope: 0; toneWidth: 0.6
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 100 of the window is within 2 of "#6d6d6d"

    Scenario Outline: Clarity shows the sharp picture beneath through the blur
      # Black up to 100, white past it, under a blur of 8: at 98 the blur
      # alone reads about 0.43 of white; clarity 1 shows the black as it is.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          Rectangle { x: 100; width: 100; height: 200; fill: "#ffffff" }
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            blur: 8; clarity: <clarity>
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 98, 100 of the window is within <near> of "<left>"
      And the pixel at 102, 100 of the window is within <near> of "<right>"

      Examples:
        | clarity | near | left    | right   |
        | 1       | 1    | #000000 | #ffffff |
        | 0       | 20   | #6c6c6c | #939393 |

    Scenario: The contrast fill thickens the glass over a busy backdrop only
      # Clarity 1 over 4 px stripes blurred by 6: the sharp picture is 0 or
      # 1 where the blur reads a half, a difference that counts fully, so
      # half of white is laid over: a black stripe reads half white. Over
      # the flat grey the two pictures agree and nothing is laid over.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#404040"
          Repeater {
            model: 12
            Rectangle { x: index * 8; width: 4; height: 200; fill: "#ffffff" }
          }
          Rectangle { x: 4; width: 4; height: 200; fill: "#000000" }
          Repeater {
            model: 11
            Rectangle { x: 12 + index * 8; width: 4; height: 200; fill: "#000000" }
          }
          BackdropEffect {
            x: 10; y: 50; width: 180; height: 100
            blur: 6; clarity: 1; contrastFill: "#80ffffff"
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 46, 100 of the window is within 4 of "#808080"
      And the pixel at 42, 100 of the window is within 2 of "#ffffff"
      And the pixel at 160, 100 of the window is within 1 of "#404040"

    Scenario: The rim's spike follows the light beyond the edge, on every edge
      # White ends 10 px before the glass's left edge, black elsewhere. The
      # spike reads the picture an edge band (20) beyond the outline: white
      # on the left, black above, below and on the right. 0.64 of a point
      # wide (at 2x the outline's device pixel and 0.28 of the next, as
      # Apple's is), at 1x it covers 0.64 of the edge pixel: 0.5 × 0.64 of
      # white, 82 levels.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          Rectangle { width: 40; height: 200; fill: "#ffffff" }
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            edge: 20; rimSpike: 0.5
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 50, 100 of the window is within 2 of "#525252"
      And the pixel at 51, 100 of the window is "#000000"
      And the pixel at 149, 100 of the window is "#000000"
      And the pixel at 100, 50 of the window is "#000000"

    Scenario: A wider spike lights more of the pixel inside the outline
      # rimSpikeWidth sets the spike's width in points. A point wide at 1x
      # it covers the whole edge pixel, 0.5 of white (128 levels), and
      # still nothing inside it. Apple's light glass carries its spike
      # 0.69 of a point, its dark 0.64 (docs/research/liquid-glass.md
      # §10.4).
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          Rectangle { width: 40; height: 200; fill: "#ffffff" }
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            edge: 20; rimSpike: 0.5; rimSpikeWidth: 1
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 50, 100 of the window is within 2 of "#808080"
      And the pixel at 51, 100 of the window is "#000000"

    Scenario: A shadow cast down is lighter beside the glass and lighter still above
      # The shadow is offset 6 down. shadowSides keeps it whole below,
      # that share of it beside and its square above. The pixels beside
      # and below are both 7.5 past the offset outline, where an even
      # shadow of blur 16 and alpha 0.6 takes 27 levels off white; beside,
      # a quarter of that. Above, 9.5 past it, 16 levels become one. Apple's
      # glass darkens beside it about a third as much as below
      # (docs/research/liquid-glass.md §10.8).
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#ffffff"
          BackdropEffect {
            x: 60; y: 60; width: 80; height: 80
            shadowColor: "#99000000"; shadowBlur: 16; shadowOffsetY: 6
            shadowSides: 0.25
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 52, 100 of the window is within 2 of "#f8f8f8"
      And the pixel at 100, 153 of the window is within 2 of "#e4e4e4"
      And the pixel at 100, 56 of the window is within 2 of "#fefefe"

    Scenario: Under the tone curve a colour keeps its hue
      # Apple's dark glass, its numbers: saturation 1.4, brightness 0.14,
      # knee 0.58, slope 0.3. #6666cc saturated and lifted is (133, 133,
      # 276), luma 149, which the curve takes to 144: every channel × 0.967
      # is (129, 129, 267), and 255 at most. A curve on each channel would
      # have pulled the blue down to 186. #cccc66 is (244, 244, 102), luma
      # 228, to 172: × 0.754 is (184, 184, 77).
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#6666cc"
          Rectangle { x: 100; width: 100; height: 200; fill: "#cccc66" }
          BackdropEffect {
            x: 50; y: 50; width: 100; height: 100
            saturation: 1.4; brightness: 0.14; toneKnee: 0.58; toneSlope: 0.3
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 75, 100 of the window is within 3 of "#8181ff"
      And the pixel at 125, 100 of the window is within 3 of "#b8b84d"

    Scenario: Items it covers that are drawn after it are not in its picture
      Given the QML:
        """ljos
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
        """ljos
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
        """ljos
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
        """ljos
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
        """ljos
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
        """ljos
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
        """ljos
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

    Scenario: Two effects nearer than half the group's spacing join
      # The gap is 10 and the spacing 30: the smooth union pulls the shape
      # in by spacing / 4 where the capsules are equally near, so the gap's
      # middle lies 5 - 7.5 = 2.5 inside the bridge.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#ff0000"
          BackdropGroup {
            anchors.fill: parent
            spacing: 30
            BackdropEffect { x: 20; y: 80; width: 60; height: 40; radius: 20; saturation: 0 }
            BackdropEffect { x: 90; y: 80; width: 60; height: 40; radius: 20; saturation: 0 }
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 85, 100 of the window is within 8 of "#4c4c4c"

    Scenario: A gap of half the spacing meets at a point, open above and below it
      # Apple's GlassEffectContainer, measured on macOS 27 (round 4), draws
      # two capsules half its spacing apart into the gap until they meet
      # tip to tip at its middle (docs/research/liquid-glass.md §10.9).
      # Gap 10, spacing 20: at the gap's middle the union just reaches the
      # middle, and 10 above it, where the caps curve away 6.3 and 7.2
      # pixels, it pulls in 4.5 and leaves 1.7 open.
      Given the QML:
        """ljos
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
      Then the pixel at 85, 90 of the window is "#ff0000"
      And the pixel at 85, 110 of the window is "#ff0000"

    Scenario: Where two effects meet, the glass is solid up to the meeting pixel
      # Near the neck the union's value slopes by as little as 0.05, so
      # antialiased by the value alone the neck faded over three pixels
      # (206 and 155 at 82 and 83). Antialiased by its distance, the
      # glass is whole up to the pixel the outlines meet in, and the gap
      # above stays open (docs/research/liquid-glass.md §10.9).
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#000000"
          BackdropGroup {
            anchors.fill: parent
            spacing: 20
            BackdropEffect { x: 20; y: 80; width: 60; height: 40; radius: 20; fill: "#ffffff" }
            BackdropEffect { x: 90; y: 80; width: 60; height: 40; radius: 20; fill: "#ffffff" }
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 82, 100 of the window is within 4 of "#ffffff"
      And the pixel at 83, 100 of the window is within 4 of "#ffffff"
      And the pixel at 82, 94 of the window is "#000000"

    Scenario: Where two effects meet, their outline's light fades
      # Apple's neck shows its body's colour right up to the seam (Mac
      # round 6 #4). The outline's light, the rim line and its spike,
      # fades with the field's slope: none at 0.1 and below, all from 0.6.
      # Over white, the spike adds half the white beside it to grey glass:
      # at the left end the field slopes by 1 and the pixel is white; 1.5
      # from the gap's middle on the centre row it slopes by 0.15, keeps
      # 0.1 of the spike and reads 0.502 + 0.05, 141 levels, not 255.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#ffffff"
          BackdropGroup {
            anchors.fill: parent
            spacing: 20
            BackdropEffect {
              x: 20; y: 80; width: 60; height: 40; radius: 20
              fill: "#808080"; rimSpike: 0.5; rimSpikeWidth: 2
            }
            BackdropEffect {
              x: 90; y: 80; width: 60; height: 40; radius: 20
              fill: "#808080"; rimSpike: 0.5; rimSpikeWidth: 2
            }
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 20, 100 of the window is within 6 of "#ffffff"
      And the pixel at 83, 100 of the window is within 10 of "#8d8d8d"

    Scenario: Effects further apart than its spacing stay apart
      Given the QML:
        """ljos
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

  Rule: A union draws a run of near effects as one shape around them

    # SwiftUI's glassEffectUnion: effects "combined into a single shape",
    # and the one capsule macOS 26 draws under a toolbar group's icon items.
    # Effects nearer each other than half the spacing are one box around
    # them, its corners the ends' own; runs further apart stay their own.

    Scenario: Two capsules a gap apart are one capsule across the gap
      # Gap 10, spacing 24: half the spacing is 12, so they join. Flowed
      # together the gap's middle 2 below the top stays open: 4.5 outside
      # once pulled in by the smooth union. As one shape it is inside.
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#ff0000"
          BackdropGroup {
            anchors.fill: parent
            spacing: 24
            union: true
            BackdropEffect { x: 20; y: 80; width: 40; height: 40; radius: 20; saturation: 0 }
            BackdropEffect { x: 70; y: 80; width: 40; height: 40; radius: 20; saturation: 0 }
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 65, 82 of the window is within 8 of "#4c4c4c"
      And the pixel at 21, 81 of the window is "#ff0000"

    Scenario: A run further than half the spacing away keeps its own shape
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 200; height: 200; fill: "#ff0000"
          BackdropGroup {
            anchors.fill: parent
            spacing: 24
            union: true
            BackdropEffect { x: 20; y: 80; width: 40; height: 40; radius: 20; saturation: 0 }
            BackdropEffect { x: 70; y: 80; width: 40; height: 40; radius: 20; saturation: 0 }
            BackdropEffect { x: 140; y: 80; width: 40; height: 40; radius: 20; saturation: 0 }
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 125, 100 of the window is "#ff0000"

    Scenario: A pressed effect stays in its group's shape
      # A press lights one item: its glow is the group's, where it is, and
      # it does not leave the union to draw alone.
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Rectangle {
          width: 200; height: 200; fill: "#ff0000"
          BackdropGroup {
            anchors.fill: parent
            spacing: 24
            union: true
            BackdropEffect { x: 20; y: 80; width: 40; height: 40; radius: 20; saturation: 0 }
            BackdropEffect {
              x: 70; y: 80; width: 40; height: 40; radius: 20; saturation: 0
              highlight: 1; highlightAt: point(20, 20)
            }
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 65, 82 of the window is not "#ff0000"

  Rule: It costs nothing while nothing changes

    # Only a shell's process can be read, so this runs in the desktop sandbox.
    # It settles a whole second before counting, as rest-wakes.feature does:
    # a window collects once after it settles, and that wake is the rest's,
    # not the glass's. Counted after that rest, no wake is seen. The desktop
    # answered the application's start-up questions before it settled, so a
    # late answer cannot wake the threads that hear the bus while counting
    # (features/tooling/desktop-sandbox-portal.feature).
    @desktop
    Scenario: A still window with glass sleeps
      Given the QML:
        """ljos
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
      Then the session bus answered each call the application made within 500 milliseconds
      And the window's thread woke at most 0 times since the wakes were counted
      And no thread but the window's woke since they were counted

  Rule: A frame that changes only part of the window

    # The GL painter keeps each effect's blurred picture while what lies
    # beneath is the same (crates/ljos_shell/src/gl_backdrop.rs), and
    # draws only where the frame changed.
    Scenario: Something changing away from it leaves its picture as it was
      Given the QML:
        """ljos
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

  Rule: It blurs again only when what lies beneath it changes

    # What the glass costs is counted as a painter that keeps its blurred
    # picture draws it (ljos::testing::TestWindow::backdrop_frames says the
    # same to an application's own tests).
    Background:
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          id: scene
          objectName: "window"
          width: 200; height: 200; fill: "#000000"
          property bool streaming: false
          property int ticks: 0
          Rectangle { objectName: "under"; width: 200; height: 120; fill: "#000000" }
          Rectangle { objectName: "corner"; x: 180; y: 180; width: 20; height: 20; fill: "#ff0000" }
          Text { y: 150; text: `${scene.ticks}` }
          Timer { interval: 16; repeat: true; running: scene.streaming; onTriggered: scene.ticks++ }
          BackdropEffect { x: 20; y: 20; width: 60; height: 60; radius: 10; blur: 10 }
        }
        """
      When 100 milliseconds pass
      And what the window's glass costs is counted

    Scenario: A window at rest blurs nothing
      When 1 second passes
      Then the glass's picture of what lies beneath was taken again at most 0 times since that was counted

    Scenario: Content streaming away from the glass blurs nothing
      When the property "streaming" of "window" is set to true
      And 500 milliseconds pass
      Then the property "ticks" of "window" is at least 10
      And the glass's picture of what lies beneath was taken again at most 0 times since that was counted

    Scenario: A change beneath the glass blurs it again
      When the property "fill" of "under" is set to "#ffffff"
      And 100 milliseconds pass
      Then the glass was blurred again at least once since that was counted
