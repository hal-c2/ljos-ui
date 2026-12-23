# Sources:
#   docs/ARCHITECTURE.md goal 7 (targets) and goal 1 (malleable software: the compiler is the app's choice)
#   docs/research/14-tree-shaking.md (what a program carries is what its files reach)
#   docs/research/16-small-devices.md (what the runtime and the smartwatch link today, and the budget)
#   https://www.espressif.com/sites/default/files/documentation/esp32-s3_datasheet_en.pdf (512 KB SRAM, light sleep)
#   https://docs.rust-embedded.org/book/intro/no-std.html
#   https://docs.esp-rs.org/esp-hal/ (the hardware layer the board's program is written on)
# A microcontroller target is Ljós's own: Qt has nothing to compare it with.
# The runtime's memory is what Ljós's own parts take: the engine, its tables, the renderer's lines
# and the event loop's stacks. What the app's objects, strings and pictures take is the app's, and
# it is reported beside the runtime's, not inside it.

@ljos-only @headless
Feature: A program runs on a small device in the runtime's 256 KB
  The same parts that run an app on a desktop run it on a
  microcontroller with half a megabyte of memory and no operating
  system. A program whose scripts are all typed is compiled ahead of
  time, so it carries no JavaScript engine; the core needs no standard
  library, only an allocator; and the runtime itself keeps within
  256 KB, so the rest of the device's memory is the app's.

  Rule: A program whose scripts all compile ahead of time carries no JavaScript engine

    # The watch's clock alone: every binding and handler of it compiles
    # ahead of time, so it keeps time with no JavaScript engine. 18 November
    # 2026 is a Wednesday; 0 is January.
    Scenario: The smartwatch's clock built without the JavaScript engine keeps time
      Given the file "WallClock.ljos" of the example "smartwatch"
      And the file "Main.ljos":
        """ljos
        import Ljos.Core
        WallClock { objectName: "clock" }
        """
      And the system clock reads "2026-11-18T09:41:07Z"
      And the time zone is UTC+01:00
      And the files are compiled ahead of time
      And the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      Then the program carries no JavaScript engine
      And the property "hours" of "clock" is 10
      And the property "minutes" of "clock" is 41
      And the property "seconds" of "clock" is 0
      And the property "weekday" of "clock" is 3
      And the property "day" of "clock" is 18
      And the property "month" of "clock" is 10
      When the property "precise" of "clock" is set to true
      Then the property "seconds" of "clock" is 7
      When 60 seconds pass
      Then the property "minutes" of "clock" is 42
      And the property "seconds" of "clock" is 7
      And the program carries no JavaScript engine

    Scenario: The smartwatch built without the JavaScript engine runs and keeps time
      Given the files of the example "smartwatch"
      And the system clock reads "2026-11-18T09:41:07Z"
      And the files are compiled ahead of time
      And the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      Then the program carries no JavaScript engine
      And the property "minutes" of "watch" is 41

    # The face the desktop draws with the JavaScript engine (`ljos render
    # examples/smartwatch --now 2026-11-18T09:41:00Z`, 1.5 s on its clock),
    # which the device's build of the watch is held to as well, on QEMU's
    # panel (esp32-qemu.feature) and in its own crate's test.
    Scenario: The smartwatch built without the JavaScript engine shows the desktop's face
      Given the files of the example "smartwatch"
      And the system clock reads "2026-11-18T09:41:00Z"
      And the time zone is UTC+00:00
      And the files are compiled ahead of time
      And the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      And the window is 454 by 454 pixels
      And 1500 milliseconds pass
      Then the program carries no JavaScript engine
      And the top left of the window looks like the picture "tooling/small-devices/smartwatch-0941.png": at most 3 % of its pixels differ by more than ΔE 10

    @backlog
    Scenario: A handler only the JavaScript engine can run is refused where it is written
      Given the file "Main.ljos":
        """qml
        import Ljos.Core
        Item {
          property var bag: ({})
          Component.onCompleted: eval("bag.x = 1")
        }
        """
      And the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      Then loading fails with "Main.ljos:4:26: this handler needs the JavaScript engine, which this program was built without"

  # The device's build of a file is held to the desktop's own picture of
  # it: the same file drawn by the same scenario, once as the desktop
  # draws it and once as a device does (no JavaScript engine, the
  # device's own types, its panel's 16-bit colours, drawn a few lines at a
  # time). A part of Ljos.Ui is on the device when it draws as the desktop
  # does; each window is sized to what it shows, so a part the device
  # leaves out is more than the pixels allowed apart.
  Rule: A device draws a file as the desktop draws it

    Scenario: Rectangles and text on a device are the desktop's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          fill: "#202830"
          Rectangle { x: 10; y: 10; width: 60; height: 40; radius: 8; fill: "#e05030" }
          Rectangle {
            x: 80; y: 10; width: 60; height: 40
            fill: "transparent"; border.width: 3; border.color: "#40c0f0"
          }
          Text { x: 10; y: 60; text: "Hello"; color: "white"; font.pixelSize: 18 }
        }
        """
      When "Main.ljos" is loaded
      And the window is 150 by 90 pixels
      Then a device draws the window as the desktop does

    Scenario Outline: A Shape filled with a <kind> gradient on a device is the desktop's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          fill: "black"
          Shape {
            ShapePath {
              strokeWidth: -1
              fillGradient: <gradient> {
                <where>; spread: ShapeGradient.<spread>
                GradientStop { position: 0; color: "#ff4020" }
                GradientStop { position: 0.5; color: "#20c040" }
                GradientStop { position: 1; color: "#2040ff" }
              }
              PathMove { x: 10; y: 10 }
              PathLine { x: 110; y: 10 }
              PathLine { x: 110; y: 90 }
              PathLine { x: 10; y: 90 }
            }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 120 by 100 pixels
      Then a device draws the window as the desktop does

      Examples:
        | kind             | gradient        | where                                                              | spread        |
        | linear           | LinearGradient  | x1: 30; y1: 20; x2: 90; y2: 70                                     | PadSpread     |
        | repeating linear | LinearGradient  | x1: 30; y1: 20; x2: 60; y2: 20                                     | RepeatSpread  |
        | radial           | RadialGradient  | centerX: 60; centerY: 50; centerRadius: 40; focalX: 50; focalY: 40 | PadSpread     |
        | reflected radial | RadialGradient  | centerX: 60; centerY: 50; centerRadius: 20; focalX: 60; focalY: 50 | ReflectSpread |
        | conical          | ConicalGradient | centerX: 60; centerY: 50; angle: 30                                | PadSpread     |

    Scenario: A Shape filled with an item's picture on a device is the desktop's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          fill: "black"
          Rectangle {
            id: tile
            width: 20; height: 20; fill: "#3060e0"; visible: false
            layer.enabled: true
            Rectangle { width: 10; height: 10; fill: "#f0c020" }
          }
          Shape {
            ShapePath {
              strokeWidth: -1; fillColor: "red"; fillItem: tile
              PathMove { x: 5; y: 5 }
              PathLine { x: 75; y: 5 }
              PathLine { x: 40; y: 55 }
            }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 80 by 60 pixels
      Then a device draws the window as the desktop does

    Scenario: A Grid on a device lays out as the desktop's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Rectangle {
          fill: "black"
          Grid {
            x: 5; y: 5; columns: 3; columnSpacing: 4; rowSpacing: 6
            horizontalItemAlignment: Align.HCenter
            Rectangle { width: 30; height: 20; fill: "#e05030" }
            Rectangle { width: 16; height: 30; fill: "#30e050" }
            Rectangle { width: 24; height: 12; fill: "#3050e0" }
            Rectangle { width: 10; height: 10; fill: "#e0e030" }
            Rectangle { width: 40; height: 16; fill: "#30e0e0"; Layout.columnSpan: 2 }
            Rectangle { width: 20; height: 20; fill: "#e030e0"; Layout.alignment: Align.Right }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 120 by 80 pixels
      Then a device draws the window as the desktop does

    Scenario: A Grid filled top to bottom on a device lays out as the desktop's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Rectangle {
          fill: "black"
          Grid {
            x: 5; y: 5; rows: 2; spacing: 5; flow: Grid.TopToBottom
            verticalItemAlignment: Align.Bottom
            Rectangle { width: 30; height: 20; fill: "#e05030" }
            Rectangle { width: 16; height: 30; fill: "#30e050" }
            Rectangle { width: 24; height: 12; fill: "#3050e0" }
            Rectangle { width: 10; height: 10; fill: "#e0e030" }
            Rectangle { width: 20; height: 26; fill: "#30e0e0" }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 120 by 80 pixels
      Then a device draws the window as the desktop does

    Scenario: A Flow on a device wraps as the desktop's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Rectangle {
          fill: "black"
          Flow {
            x: 5; y: 5; width: 90; spacing: 4
            Rectangle { width: 30; height: 20; fill: "#e05030" }
            Rectangle { width: 26; height: 14; fill: "#30e050" }
            Rectangle { width: 24; height: 22; fill: "#3050e0" }
            Rectangle { width: 40; height: 10; fill: "#e0e030" }
            Rectangle { width: 20; height: 20; fill: "#30e0e0" }
            Rectangle { width: 50; height: 12; fill: "#e030e0" }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 100 by 90 pixels
      Then a device draws the window as the desktop does

    Scenario: A Flow running top to bottom, right to left, on a device wraps as the desktop's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Rectangle {
          fill: "black"
          Flow {
            x: 5; y: 5; width: 110; height: 60; spacing: 4
            flow: Flow.TopToBottom; layoutDirection: Direction.RightToLeft
            Rectangle { width: 30; height: 20; fill: "#e05030" }
            Rectangle { width: 26; height: 14; fill: "#30e050" }
            Rectangle { width: 24; height: 22; fill: "#3050e0" }
            Rectangle { width: 40; height: 10; fill: "#e0e030" }
            Rectangle { width: 20; height: 20; fill: "#30e0e0" }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 120 by 70 pixels
      Then a device draws the window as the desktop does

    Scenario: A Drag along one axis on a device stops where the desktop's does
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          fill: "black"
          Rectangle {
            objectName: "knob"
            x: 10; y: 20; width: 20; height: 20; radius: 10; fill: "#40c0f0"
            Drag {
              xAxis.minimum: 0; xAxis.maximum: 90
              yAxis.enabled: false
            }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 120 by 60 pixels
      And the user drags from 20, 30 to 140, 55
      Then the property "x" of "knob" is 90
      And the property "y" of "knob" is 20
      And a device draws the window as the desktop does

    Scenario: A Drag pressed beside its target on a device snaps it under the finger as the desktop's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 120; height: 60
          fill: "#202830"
          Rectangle {
            id: knob
            objectName: "knob"
            x: 10; y: 20; width: 20; height: 20; radius: 10; fill: "#40c0f0"
          }
          Drag {
            target: knob
            xAxis.minimum: 0; xAxis.maximum: 100
            yAxis.minimum: 0; yAxis.maximum: 40
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 120 by 60 pixels
      And the user drags from 80, 15 to 70, 40
      Then the property "x" of "knob" is 60
      And the property "y" of "knob" is 30
      And a device draws the window as the desktop does

    Scenario: A Drag snaps a scaled target's centre under the finger on a device as on the desktop
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 120; height: 60
          fill: "#202830"
          Rectangle {
            id: knob
            objectName: "knob"
            x: 10; y: 20; width: 20; height: 20; radius: 10; scale: 2; fill: "#40c0f0"
          }
          Drag {
            target: knob
            xAxis.minimum: 0; xAxis.maximum: 100
            yAxis.minimum: 0; yAxis.maximum: 40
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 120 by 60 pixels
      And the user drags from 80, 15 to 70, 40
      Then the property "x" of "knob" is 60
      And the property "y" of "knob" is 30
      And a device draws the window as the desktop does

    Scenario: A Drag's axis that is off keeps its persistent translation however often it is dragged
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          fill: "black"
          Rectangle {
            x: 10; width: 20; height: 20; fill: "#40c0f0"
            Drag {
              objectName: "drag"
              yAxis.enabled: false; yAxis.minimum: 10
            }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 120 by 60 pixels
      And the user drags from 20, 10 to 50, 10
      And the user drags from 50, 10 to 80, 10
      Then the property "persistentTranslation.x" of "drag" is 60
      And the property "persistentTranslation.y" of "drag" is 0
      And a device draws the window as the desktop does

    Scenario Outline: A MultiEffect that <does> on a device is the desktop's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          fill: "black"
          Item {
            id: lit
            x: 20; y: 20; width: 80; height: 50
            Rectangle { x: 10; y: 5; width: 40; height: 30; radius: 6; fill: "#e05030" }
            Text { x: 30; y: 25; text: "Hi"; color: "#40c0f0"; font.pixelSize: 20 }
          }
          MultiEffect {
            anchors.fill: lit
            source: lit
            <effect>
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 120 by 90 pixels
      Then a device draws the window as the desktop does

      Examples:
        | does                    | effect                                                                                                                          |
        | glows around text       | shadowEnabled: true; shadowColor: "#40c0f0"; shadowBlur: 0.6; shadowHorizontalOffset: 0; shadowVerticalOffset: 0; blurMax: 16 |
        | blurs                   | blurEnabled: true; blur: 0.5; blurMax: 12                                                                                       |
        | brightens and contrasts | brightness: 0.3; contrast: 0.4                                                                                                  |
        | takes the colour out    | saturation: -1                                                                                                                  |
        | colours what it shows   | colorization: 0.7; colorizationColor: "#30e050"                                                                                 |

    Scenario: A MultiEffect masked by an item on a device is the desktop's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          fill: "black"
          Rectangle { id: lit; x: 10; y: 10; width: 80; height: 50; fill: "#e05030"; visible: false }
          Rectangle {
            id: hole
            width: 80; height: 50; radius: 25; fill: "white"
            visible: false; layer.enabled: true
          }
          MultiEffect {
            anchors.fill: lit
            source: lit
            maskEnabled: true
            maskSource: hole
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 100 by 70 pixels
      Then a device draws the window as the desktop does

    Scenario Outline: A Rectangle filled with a <kind> gradient on a device is the desktop's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          fill: "black"
          Rectangle {
            x: 10; y: 10; width: 100; height: 60; radius: 8
            border.width: 3; border.color: "white"
            gradient: Gradient {
              orientation: Gradient.<orientation>
              GradientStop { position: <first>; color: "#e05030" }
              GradientStop { position: 0.6; color: "#30e050" }
              GradientStop { position: <last>; color: "#3050e0" }
            }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 120 by 80 pixels
      Then a device draws the window as the desktop does

      Examples:
        | kind                           | orientation | first | last |
        | vertical                       | Vertical    | 0.0   | 1.0  |
        | horizontal                     | Horizontal  | 0.0   | 1.0  |
        | vertical, its stops off a side | Vertical    | 0.2   | 1.4  |

    # In QML, whose rect and size a string gives as Qt's does: Ljós's
    # `rect(…)` and `size(…)` are script, which a device runs only compiled
    # ahead. `wrapMode` and `textureMirroring` are ShaderEffectSource's
    # numbers: a device has no ShaderEffectSource to name them by.
    Scenario Outline: A Shape filled with a layer <how> on a device is the desktop's
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Shapes
        Rectangle {
          color: "black"
          Rectangle {
            id: tile
            width: 20; height: 20; color: "#3060e0"; visible: false
            layer.enabled: true
            <layer>
            Rectangle { width: 10; height: 10; color: "#f0c020" }
            Rectangle { x: 10; y: 10; width: 10; height: 10; color: "#30e050" }
          }
          Shape {
            ShapePath {
              strokeWidth: -1; fillColor: "red"; fillItem: tile
              PathMove { x: 5; y: 5 }
              PathLine { x: 75; y: 5 }
              PathLine { x: 40; y: 55 }
            }
          }
        }
        """
      When "Main.qml" is loaded
      And the window is 80 by 60 pixels
      Then a device draws the window as the desktop does

      Examples:
        | how                               | layer                                                                                                   |
        | cut to its sourceRect             | layer.sourceRect: "5,5,10x10"                                                                           |
        | sized down to its textureSize     | layer.textureSize: "8x8"                                                                                |
        | sized up smoothly                 | layer.textureSize: "40x40"; layer.smooth: true                                                          |
        | repeated both ways                | layer.wrapMode: 3                                                                                       |
        | mirrored and repeated across      | layer.wrapMode: 1; layer.textureMirroring: 1                                                            |
        | cut, sized, mirrored and repeated | layer.sourceRect: "0,0,15x15"; layer.textureSize: "10x10"; layer.wrapMode: 3; layer.textureMirroring: 3 |

    Scenario: A Shape filled with a layer that is not live on a device keeps its first picture as the desktop's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          fill: "black"
          Rectangle {
            id: tile
            width: 20; height: 20; fill: "#3060e0"; visible: false
            layer.enabled: true; layer.live: false
            Rectangle { id: spot; width: 10; height: 10; fill: "#f0c020" }
          }
          Shape {
            ShapePath {
              strokeWidth: -1; fillColor: "red"; fillItem: tile
              PathMove { x: 5; y: 5 }
              PathLine { x: 75; y: 5 }
              PathLine { x: 40; y: 55 }
            }
          }
          SequentialAnimation {
            running: true
            PauseAnimation { duration: 100 }
            NumberAnimation { target: spot; property: "x"; to: 10; duration: 0 }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 80 by 60 pixels
      And 300 milliseconds pass
      Then a device draws the window as the desktop does

    # A layer that is not live has the other pictures in it as they are when
    # it is first shown, whichever is declared first. The colours here are
    # those Qt draws: that a device draws what the desktop does would not
    # tell when both leave a picture out.
    Scenario Outline: A layer that is not live on a device has another layer's picture in it, declared <when>
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          fill: "black"
          <before>
          Rectangle {
            id: outer
            width: 40; height: 30; fill: "#205030"; visible: false
            layer.enabled: true; layer.live: false
            Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: inner; PathRectangle { x: 5; y: 5; width: 30; height: 20 } } }
          }
          <after>
          Shape { ShapePath { strokeWidth: -1; fillColor: "magenta"; fillItem: outer; PathRectangle { width: 80; height: 60 } } }
          SequentialAnimation {
            running: true
            PauseAnimation { duration: 100 }
            NumberAnimation { target: spot; property: "x"; to: 10; duration: 0 }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 80 by 60 pixels
      Then the pixel at 8, 15 of the window is "#f0c020"
      And the pixel at 18, 15 of the window is "#3060e0"
      And a device draws the window as the desktop does
      When 300 milliseconds pass
      Then the pixel at 8, 15 of the window is "#f0c020"
      And a device draws the window as the desktop does

      Examples:
        | when   | before                                                                                                                                                               | after                                                                                                                                                                |
        | before | Rectangle { id: inner; width: 20; height: 20; fill: "#3060e0"; visible: false; layer.enabled: true; Rectangle { id: spot; width: 10; height: 20; fill: "#f0c020" } } |                                                                                                                                                                      |
        | after  |                                                                                                                                                                      | Rectangle { id: inner; width: 20; height: 20; fill: "#3060e0"; visible: false; layer.enabled: true; Rectangle { id: spot; width: 10; height: 20; fill: "#f0c020" } } |

    Scenario Outline: A layer that is not live on a device has the pictures <how many> layers deep in it
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          fill: "black"
          Rectangle {
            id: outer
            width: 60; height: 50; fill: "#502030"; visible: false
            layer.enabled: true; layer.live: false
            Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: <first>; PathRectangle { x: 5; y: 5; width: 50; height: 40 } } }
          }
          Rectangle {
            id: middle
            width: 50; height: 40; fill: "#205030"; visible: false
            layer.enabled: true; layer.live: <live>
            Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: inner; PathRectangle { width: 40; height: 30 } } }
          }
          Rectangle { id: extra; width: 50; height: 40; fill: "#805030"; visible: false; layer.enabled: true; layer.live: false
            Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: middle; PathRectangle { width: 45; height: 35 } } } }
          Rectangle { id: inner; width: 20; height: 20; fill: "#3060e0"; visible: false; layer.enabled: true; Rectangle { id: spot; width: 10; height: 20; fill: "#f0c020" } }
          Shape { ShapePath { strokeWidth: -1; fillColor: "magenta"; fillItem: outer; PathRectangle { width: 80; height: 60 } } }
        }
        """
      When "Main.ljos" is loaded
      And the window is 80 by 60 pixels
      Then the pixel at 2, 2 of the window is "#502030"
      And the pixel at 8, 15 of the window is "#f0c020"
      And the pixel at 18, 15 of the window is "#3060e0"
      And a device draws the window as the desktop does

      Examples:
        | how many                   | first  | live  |
        | two                        | middle | true  |
        | two, neither of them live, | middle | false |
        | three                      | extra  | true  |
        | three, none of them live,  | extra  | false |

    # The effect's source is filled with the inner layer, half of which each
    # colour covers, and the two change places.
    Scenario Outline: A layer with an effect of another layer's picture in it on a device is the desktop's, <kind>
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          fill: "black"
          Rectangle {
            id: outer
            width: 40; height: 30; fill: "#205030"; visible: false
            layer.enabled: true; layer.live: <live>
            MultiEffect { x: 20; y: 5; width: 15; height: 20; source: lit; brightness: -0.4 }
          }
          Item {
            id: lit
            width: 15; height: 20; visible: false
            Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: inner; PathRectangle { width: 15; height: 20 } } }
          }
          Rectangle { id: inner; width: 20; height: 20; fill: "#3060e0"; visible: false; layer.enabled: true; Rectangle { id: spot; width: 10; height: 20; fill: "#f0c020" } }
          Shape { ShapePath { strokeWidth: -1; fillColor: "magenta"; fillItem: outer; PathRectangle { width: 80; height: 60 } } }
          SequentialAnimation {
            running: true
            PauseAnimation { duration: 100 }
            NumberAnimation { target: spot; property: "x"; to: 10; duration: 0 }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 80 by 60 pixels
      Then the pixel at 22, 15 of the window is within 4 of "#8a5a00"
      And the pixel at 32, 15 of the window is within 4 of "#00007a"
      And a device draws the window as the desktop does
      When 300 milliseconds pass
      Then the pixel at 22, 15 of the window is within 4 of "<later>"
      And a device draws the window as the desktop does

      Examples:
        | kind                          | live  | later   |
        | not live, as it first was     | false | #8a5a00 |
        | live, following what it is of | true  | #00007a |

    # Without the other layer's picture the mask would cover all of the
    # effect, not its left half.
    Scenario: A layer that is not live on a device has an effect in it masked by another layer's picture
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          fill: "black"
          Rectangle {
            id: outer; width: 40; height: 30; fill: "#205030"; visible: false
            layer.enabled: true; layer.live: false
            MultiEffect { x: 5; y: 5; width: 30; height: 20; source: pic; maskEnabled: true; maskSource: hole }
          }
          Rectangle { id: pic; width: 30; height: 20; fill: "white"; visible: false; layer.enabled: true }
          Item {
            id: hole; width: 30; height: 20; visible: false; layer.enabled: true
            Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: half; PathRectangle { width: 30; height: 20 } } }
          }
          Item { id: half; width: 30; height: 20; visible: false; layer.enabled: true; Rectangle { width: 15; height: 20; fill: "white" } }
          Shape { ShapePath { strokeWidth: -1; fillColor: "magenta"; fillItem: outer; PathRectangle { width: 80; height: 60 } } }
        }
        """
      When "Main.ljos" is loaded
      And the window is 80 by 60 pixels
      Then the pixel at 8, 15 of the window is "#ffffff"
      And the pixel at 28, 15 of the window is "#205030"
      And a device draws the window as the desktop does

    # Both Shapes draw the one path, so what it is filled with is in the
    # layer whichever of them is declared last.
    Scenario Outline: A layer <kind> on a device has the picture of a path another Shape draws too, declared <when>
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          id: root
          property real on: 0
          fill: "black"
          <before>
          Rectangle {
            id: outer; width: 40; height: 30; fill: "#205030"; visible: false
            layer.enabled: true; layer.live: <live>
            Shape { data: [path] }
          }
          Rectangle { id: inner; width: 20; height: 20; fill: root.on > 0 ? "#f0c020" : "#3060e0"; visible: false; layer.enabled: true }
          <after>
          ShapePath { id: path; strokeWidth: -1; fillColor: "red"; fillItem: inner; PathRectangle { x: 5; y: 5; width: 10; height: 20 } }
          Shape { ShapePath { strokeWidth: -1; fillColor: "magenta"; fillItem: outer; PathRectangle { width: 40; height: 30 } } }
          SequentialAnimation {
            running: true
            PauseAnimation { duration: 100 }
            NumberAnimation { target: root; property: "on"; to: 1; duration: 0 }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 80 by 60 pixels
      Then the pixel at 8, 15 of the window is "#3060e0"
      And the pixel at 68, 15 of the window is "#3060e0"
      And a device draws the window as the desktop does
      When 300 milliseconds pass
      Then the pixel at 8, 15 of the window is "<later>"
      And the pixel at 68, 15 of the window is "#f0c020"
      And a device draws the window as the desktop does

      Examples:
        | kind             | live  | when   | before                        | after                         | later   |
        | that is not live | false | before | Shape { x: 60; data: [path] } |                               | #3060e0 |
        | that is not live | false | after  |                               | Shape { x: 60; data: [path] } | #3060e0 |
        | that is live     | true  | before | Shape { x: 60; data: [path] } |                               | #f0c020 |
        | that is live     | true  | after  |                               | Shape { x: 60; data: [path] } | #f0c020 |

    Scenario Outline: An effect <n> effects deep on a device shows what the first is of
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          id: root
          property real on: 0
          fill: "black"
          Rectangle { id: e0; width: 30; height: 30; fill: root.on > 0 ? "#f0c020" : "#3060e0"; visible: false; Item {} }
          MultiEffect { id: e1; width: 30; height: 30; visible: false; source: e0 }
          MultiEffect { id: e2; width: 30; height: 30; visible: false; source: e1 }
          MultiEffect { id: e3; width: 30; height: 30; visible: false; source: e2 }
          MultiEffect { id: e4; width: 30; height: 30; visible: false; source: e3 }
          MultiEffect { id: e5; width: 30; height: 30; visible: false; source: e4 }
          MultiEffect { id: e6; width: 30; height: 30; visible: false; source: e5 }
          MultiEffect { x: 40; width: 30; height: 30; source: e<n> }
          SequentialAnimation {
            running: true
            PauseAnimation { duration: 100 }
            NumberAnimation { target: root; property: "on"; to: 1; duration: 0 }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 80 by 60 pixels
      Then the pixel at 60, 15 of the window is "#3060e0"
      And a device draws the window as the desktop does
      When 300 milliseconds pass
      Then the pixel at 60, 15 of the window is "#f0c020"
      And a device draws the window as the desktop does

      Examples:
        | n |
        | 2 |
        | 6 |

    Scenario Outline: A layer <kind> on a device has an effect <n> effects deep in it
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          id: root
          property real on: 0
          fill: "black"
          Rectangle { id: e0; width: 30; height: 30; fill: root.on > 0 ? "#f0c020" : "#3060e0"; visible: false; Item {} }
          MultiEffect { id: e1; width: 30; height: 30; visible: false; source: e0 }
          MultiEffect { id: e2; width: 30; height: 30; visible: false; source: e1 }
          MultiEffect { id: e3; width: 30; height: 30; visible: false; source: e2 }
          MultiEffect { id: e4; width: 30; height: 30; visible: false; source: e3 }
          Rectangle { id: outer; width: 40; height: 30; fill: "#205030"; visible: false; layer.enabled: true; layer.live: <live>
            MultiEffect { width: 30; height: 30; source: e<n> } }
          Shape { ShapePath { strokeWidth: -1; fillColor: "magenta"; fillItem: outer; PathRectangle { width: 40; height: 30 } } }
          SequentialAnimation {
            running: true
            PauseAnimation { duration: 100 }
            NumberAnimation { target: root; property: "on"; to: 1; duration: 0 }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 80 by 60 pixels
      Then the pixel at 8, 15 of the window is "#3060e0"
      And the pixel at 38, 15 of the window is "#205030"
      And a device draws the window as the desktop does
      When 300 milliseconds pass
      Then the pixel at 8, 15 of the window is "<later>"
      And a device draws the window as the desktop does

      Examples:
        | kind             | live  | n | later   |
        | that is not live | false | 2 | #3060e0 |
        | that is not live | false | 4 | #3060e0 |
        | that is live     | true  | 4 | #f0c020 |

    # What a layer that is not live was taken without stays out of it, as in
    # Qt, also when it stops being live with the change that brings it.
    Scenario Outline: A layer that is not live on a device stays without a picture that comes <when>
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          id: root
          property real on: 0
          fill: "black"
          Rectangle {
            id: outer
            width: 40; height: 30; fill: "#205030"; visible: false
            layer.enabled: true; layer.live: <live>
            Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: inner; PathRectangle { x: 5; y: 5; width: 30; height: 20 } } }
          }
          Rectangle { id: inner; width: 20; height: 20; fill: "#3060e0"; visible: false; layer.enabled: root.on > 0 }
          Shape { ShapePath { strokeWidth: -1; fillColor: "magenta"; fillItem: outer; PathRectangle { width: 80; height: 60 } } }
          SequentialAnimation {
            running: true
            PauseAnimation { duration: 100 }
            NumberAnimation { target: root; property: "on"; to: 1; duration: 0 }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 80 by 60 pixels
      Then the pixel at 8, 15 of the window is "#ff0000"
      And a device draws the window as the desktop does
      When 300 milliseconds pass
      Then the pixel at 8, 15 of the window is "#ff0000"
      And the pixel at 2, 2 of the window is "#205030"
      And a device draws the window as the desktop does

      Examples:
        | when                   | live          |
        | later                  | false         |
        | as it stops being live | root.on === 0 |

    Scenario: A glow in a layer a Shape is filled with on a device is the desktop's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          fill: "black"
          Item {
            id: tile
            width: 60; height: 40; visible: false
            layer.enabled: true
            Rectangle { id: lit; x: 15; y: 10; width: 30; height: 20; radius: 4; fill: "#e05030" }
            MultiEffect {
              anchors.fill: lit; source: lit
              shadowEnabled: true; shadowColor: "#40c0f0"; shadowBlur: 0.6; blurMax: 16
            }
          }
          Shape {
            ShapePath {
              strokeWidth: -1; fillColor: "red"; fillItem: tile
              PathRectangle { x: 5; y: 5; width: 110; height: 70 }
            }
          }
          SequentialAnimation {
            running: true
            PauseAnimation { duration: 100 }
            NumberAnimation { target: lit; property: "width"; to: 20; duration: 0 }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 120 by 80 pixels
      Then a device draws the window as the desktop does
      When 300 milliseconds pass
      Then a device draws the window as the desktop does

    # A child with no width takes no place, so a width that changes is a
    # child leaving (`move` for those after it) or joining (`add`), with no
    # script for a device to run.
    Scenario Outline: A <kind> on a device runs populate, add and move as the desktop's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Rectangle {
          fill: "black"
          <kind> {
            x: 5; y: 5; spacing: 4<more>
            populate: Transition { NumberAnimation { properties: "x,y"; from: 0; duration: 200 } }
            add: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 200 } }
            move: Transition { NumberAnimation { properties: "x,y"; duration: 200 } }
            Rectangle { id: first; width: 20; height: 20; fill: "#e05030" }
            Rectangle { width: 20; height: 20; fill: "#30e050" }
            Rectangle { width: 20; height: 20; fill: "#3050e0" }
            Rectangle { id: late; width: 0; height: 20; fill: "#e0e030" }
          }
          SequentialAnimation {
            running: true
            PauseAnimation { duration: 300 }
            NumberAnimation { target: first; property: "width"; to: 0; duration: 0 }
            NumberAnimation { target: late; property: "width"; to: 20; duration: 0 }
          }
        }
        """
      When "Main.ljos" is loaded
      And the window is 110 by 100 pixels
      And 100 milliseconds pass
      Then a device draws the window as the desktop does
      When 300 milliseconds pass
      Then a device draws the window as the desktop does
      When 300 milliseconds pass
      Then a device draws the window as the desktop does

      Examples:
        | kind   | more         |
        | Row    |              |
        | Column |              |
        | Grid   | ; columns: 2 |
        | Flow   | ; width: 50  |

    Scenario: A Flow's children on a device know their places as the desktop's
      Given the file "Main.qml":
        """qml
        import QtQuick
        Rectangle {
          color: "black"
          Flow {
            x: 5; y: 5; width: 50; spacing: 4
            Rectangle {
              width: 20; height: 20; opacity: 0.4 + Positioner.index * 0.15
              color: Positioner.isLastItem ? "#3050e0" : Positioner.isFirstItem ? "#e05030" : "#30e050"
            }
            Rectangle { width: 0; height: 20; color: "white" }
            Rectangle {
              width: 20; height: 20; opacity: 0.4 + Positioner.index * 0.15
              color: Positioner.isLastItem ? "#3050e0" : Positioner.isFirstItem ? "#e05030" : "#30e050"
            }
            Rectangle {
              width: 20; height: 20; opacity: 0.4 + Positioner.index * 0.15
              color: Positioner.isLastItem ? "#3050e0" : Positioner.isFirstItem ? "#e05030" : "#30e050"
            }
            Rectangle {
              width: 20; height: 20; opacity: 0.4 + Positioner.index * 0.15
              color: Positioner.isLastItem ? "#3050e0" : Positioner.isFirstItem ? "#e05030" : "#30e050"
            }
          }
        }
        """
      When "Main.qml" is loaded
      And the window is 60 by 60 pixels
      Then a device draws the window as the desktop does

  @backlog
  Rule: The runtime of a small device keeps within 256 KB

    Scenario: The smartwatch's runtime stays under its budget while it is used
      Given the files of the example "smartwatch"
      And the system clock reads "2026-11-18T09:41:07Z"
      And the files are compiled ahead of time
      And the program is built without the JavaScript engine
      And memory is counted with the runtime's allocations apart from the app's
      When "Main.ljos" is loaded
      And the user presses the pointer at 227, 227
      And the user releases the pointer at 227, 227
      And 61 seconds pass
      Then the runtime's high-water mark is at most 262144 bytes
      And the app's high-water mark is reported

    Scenario: The memory gate says which part went over
      When the author runs "mise run check:memory --budget 1024"
      Then the command exits with status 1
      And the command's output mentions "is not under the runtime's budget of 1024 bytes"

  @backlog
  Rule: The core builds with no standard library

    Scenario: The core checks for a microcontroller target
      When the author runs "mise run check:nostd"
      Then the command exits with status 0

    Scenario: The board's program checks for the ESP32-S3
      When the author runs "mise run check:esp32"
      Then the command exits with status 0

  @backlog
  Rule: The smartwatch runs on the board

    Background:
      Given the example "smartwatch" is flashed to the board

    Scenario: The watch draws its dial when the board starts
      When the board starts
      Then the board's log mentions "dial drawn"
      And the board's log mentions "runtime high-water mark"

    Scenario: The watch answers a touch and the button
      When the board starts
      And the board's screen is touched at 240,240
      And the board's button is pressed
      Then the board's log mentions "touch 240,240"
      And the board's log mentions "button pressed"

    Scenario: The board sleeps while nothing changes
      When the board starts
      And 5 seconds pass with no input
      Then the board's log mentions "light sleep"
