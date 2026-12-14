# Sources:
#   https://lottiefiles.github.io/lottie-docs/effects/
#   https://helpx.adobe.com/after-effects/using/generate-effects.html (Fill)
#   https://helpx.adobe.com/after-effects/using/color-correction-effects.html
#     (Tint, Tritone, Levels, Black & White, Brightness & Contrast,
#     Hue/Saturation)
#   https://helpx.adobe.com/after-effects/using/blur-sharpen-effects.html (Gaussian Blur)
#   https://helpx.adobe.com/after-effects/using/perspective-effects.html (Drop Shadow)
#   https://helpx.adobe.com/after-effects/using/distort-effects.html (Transform)
#   https://helpx.adobe.com/after-effects/using/channel-effects.html (Invert)
#   https://helpx.adobe.com/after-effects/using/stylize-effects.html (Threshold)
# The numbers of the effects lottie-web draws are lottie-web 5.13.0's: a
# blur's blurriness is three tenths of a standard deviation, a drop
# shadow's softness four of them, its opacity runs to 255 and its direction
# is clockwise from straight up; Tint and Tritone weigh the channels evenly
# in linear light. After Effects writes the effects a player need not know
# as type 5 with their match name (`mn`); those are drawn as Skia's Skottie
# draws them, the one player that does.

@ljos-only
Feature: A layer's effects change how it is drawn
  A layer's effects `ef` work on the layer as drawn, everything inside it
  included, one after another in their order: Fill paints it one colour,
  Tint maps its dark to one colour and its light to another, Tritone maps
  its shadows, midtones and highlights to three colours, Gaussian Blur
  softens it, and Drop Shadow lays a soft copy of it in one colour behind
  it. Levels maps each channel's range to another, Transform moves, scales,
  turns and fades the layer, and Black & White, Threshold, Invert,
  Brightness & Contrast and Hue/Saturation change its colours as their
  names say. An effect that is switched off does nothing.

  Every file here is 100 by 100 and the window behind it is black. The
  square is 40 wide, from 30 to 70 both ways, in its own shape layer.

  Scenario: Fill paints a layer one colour and keeps its shape
    Given the text file "fill.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":21,"nm":"Fill","en":1,"ef":[{"ty":10,"v":{"a":0,"k":0}},{"ty":7,"v":{"a":0,"k":0}},{"ty":2,"v":{"a":0,"k":[0,1,0,1]}},{"ty":7,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}}]}],
      "shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "fill.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#00ff00"
    And the pixel at 20, 50 of the window is "#000000"

  # The layer starts at -4, and its Fill turns from red to green at 7:
  # were the keyframes on the layer's own time, frame 4 would read 8 and be
  # green already. They are on the composition's time, as its transform's
  # are, so frame 4 is still red and frame 8 is green.
  Scenario: A layer's effects keep the time of the composition it sits in
    Given the text file "fill-time.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":-4,"ks":{},
      "ef":[{"ty":21,"nm":"Fill","en":1,"ef":[{"ty":10,"v":{"a":0,"k":0}},{"ty":7,"v":{"a":0,"k":0}},{"ty":2,"v":{"a":1,"k":[{"t":0,"s":[1,0,0,1],"h":1},{"t":7,"s":[0,1,0,1]}]}},{"ty":7,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}}]}],
      "shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { objectName: "anim"; source: "fill-time.json"; autoPlay: false }
      }
      """
    When the method "gotoAndStop" of "anim" is called with 4
    Then the pixel at 50, 50 of the window is "#ff0000"
    When the method "gotoAndStop" of "anim" is called with 8
    Then the pixel at 50, 50 of the window is "#00ff00"

  Scenario: Fill at half opacity lets half the layer through
    Given the text file "fill-half.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":21,"nm":"Fill","en":1,"ef":[{"ty":10,"v":{"a":0,"k":0}},{"ty":7,"v":{"a":0,"k":0}},{"ty":2,"v":{"a":0,"k":[0,1,0,1]}},{"ty":7,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0.5}}]}],
      "shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "fill-half.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "#008000"

  Scenario: Fill on a precomposition paints every layer inside it
    Given the text file "fill-precomp.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,
      "assets":[{"id":"inner","layers":[
      {"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[{"ty":"rc","p":{"a":0,"k":[40,50]},"s":{"a":0,"k":[20,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}}]},
      {"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[{"ty":"rc","p":{"a":0,"k":[60,50]},"s":{"a":0,"k":[20,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0,0,1,1]},"o":{"a":0,"k":100}}]}]}],
      "layers":[{"ty":0,"refId":"inner","w":100,"h":100,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":21,"nm":"Fill","en":1,"ef":[{"ty":10,"v":{"a":0,"k":0}},{"ty":7,"v":{"a":0,"k":0}},{"ty":2,"v":{"a":0,"k":[1,1,1,1]}},{"ty":7,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "fill-precomp.json"; autoPlay: false }
      }
      """
    Then the pixel at 40, 50 of the window is "#ffffff"
    And the pixel at 60, 50 of the window is "#ffffff"

  Scenario: An effect that is switched off does nothing
    Given the text file "fill-off.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":21,"nm":"Fill","en":0,"ef":[{"ty":10,"v":{"a":0,"k":0}},{"ty":7,"v":{"a":0,"k":0}},{"ty":2,"v":{"a":0,"k":[0,1,0,1]}},{"ty":7,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}}]}],
      "shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "fill-off.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#ff0000"

  Scenario: Tint maps the layer's light to one colour
    Given the text file "tint.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":20,"nm":"Tint","en":1,"ef":[{"ty":2,"v":{"a":0,"k":[1,0,0,1]}},{"ty":2,"v":{"a":0,"k":[0,0,1,1]}},{"ty":0,"v":{"a":0,"k":100}}]}],
      "shapes":[{"ty":"rc","p":{"a":0,"k":[40,50]},"s":{"a":0,"k":[20,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},
      {"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[60,50]},"s":{"a":0,"k":[20,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0,0,0,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "tint.json"; autoPlay: false }
      }
      """
    Then the pixel at 40, 50 of the window is "#0000ff"
    And the pixel at 60, 50 of the window is "#ff0000"

  Scenario: Tritone maps shadows, midtones and highlights to three colours
    Given the text file "tritone.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":23,"nm":"Tritone","en":1,"ef":[{"ty":2,"v":{"a":0,"k":[1,1,0,1]}},{"ty":2,"v":{"a":0,"k":[0,1,0,1]}},{"ty":2,"v":{"a":0,"k":[1,0,0,1]}},{"ty":0,"v":{"a":0,"k":0}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[20,50]},"s":{"a":0,"k":[20,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0,0,0,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]},
      {"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[20,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.5,0.5,0.5,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]},
      {"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[80,50]},"s":{"a":0,"k":[20,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "tritone.json"; autoPlay: false }
      }
      """
    Then the pixel at 20, 50 of the window is "#ff0000"
    And the pixel at 50, 50 of the window is within 3 of "#00ff00"
    And the pixel at 80, 50 of the window is "#ffff00"

  Scenario: Tritone maps the colours of the layer as drawn, where shapes overlap
    # Black at half opacity over white is midtone grey, which Tritone maps
    # to its midtone colour, not to a blend of its shadow and highlight.
    Given the text file "tritone-overlap.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":23,"nm":"Tritone","en":1,"ef":[{"ty":2,"v":{"a":0,"k":[1,1,0,1]}},{"ty":2,"v":{"a":0,"k":[0,1,0,1]}},{"ty":2,"v":{"a":0,"k":[1,0,0,1]}},{"ty":0,"v":{"a":0,"k":0}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[60,50]},"s":{"a":0,"k":[20,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0,0,0,1]},"o":{"a":0,"k":50}},{"ty":"tr"}]},
      {"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[60,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "tritone-overlap.json"; autoPlay: false }
      }
      """
    Then the pixel at 60, 50 of the window is within 6 of "#00ff00"
    And the pixel at 30, 50 of the window is "#ffff00"

  Scenario: Gaussian Blur softens a layer's edges
    Given the text file "blur.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":29,"nm":"Gaussian Blur","en":1,"ef":[{"ty":0,"v":{"a":0,"k":20}},{"ty":7,"v":{"a":0,"k":1}},{"ty":7,"v":{"a":0,"k":0}}]}],
      "shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "blur.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "#ffffff"
    And the pixel at 30, 50 of the window is within 24 of "#808080"
    And the pixel at 25, 50 of the window is within 24 of "#3a3a3a"
    And the pixel at 10, 50 of the window is "#000000"

  Scenario: Gaussian Blur along one dimension softens only that way
    Given the text file "blur-across.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":29,"nm":"Gaussian Blur","en":1,"ef":[{"ty":0,"v":{"a":0,"k":20}},{"ty":7,"v":{"a":0,"k":2}},{"ty":7,"v":{"a":0,"k":0}}]}],
      "shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "blur-across.json"; autoPlay: false }
      }
      """
    Then the pixel at 30, 50 of the window is within 24 of "#808080"
    And the pixel at 50, 31 of the window is within 3 of "#ffffff"
    And the pixel at 50, 28 of the window is "#000000"

  Scenario: Drop Shadow lays a copy of the layer behind it
    Given the text file "shadow.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":25,"nm":"Drop Shadow","en":1,"ef":[{"ty":2,"v":{"a":0,"k":[1,0,0,1]}},{"ty":0,"v":{"a":0,"k":255}},{"ty":1,"v":{"a":0,"k":135}},{"ty":0,"v":{"a":0,"k":20}},{"ty":0,"v":{"a":0,"k":0}}]}],
      "shapes":[{"ty":"rc","p":{"a":0,"k":[40,40]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "shadow.json"; autoPlay: false }
      }
      """
    Then the pixel at 40, 40 of the window is "#ffffff"
    And the pixel at 70, 70 of the window is "#ff0000"
    And the pixel at 25, 70 of the window is "#000000"
    And the pixel at 70, 25 of the window is "#000000"

  Scenario: Tritone weighs a colour's channels evenly in linear light
    # Pure blue is a third of white's light, linear: 0.61 in sRGB, a little
    # past the midtone, so the midtone's green with a little of the
    # highlight's yellow. BT.709 luma, 0.07, would make it nearly the
    # shadow's red.
    Given the text file "tritone-colour.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":23,"nm":"Tritone","en":1,"ef":[{"ty":2,"v":{"a":0,"k":[1,1,0,1]}},{"ty":2,"v":{"a":0,"k":[0,1,0,1]}},{"ty":2,"v":{"a":0,"k":[1,0,0,1]}},{"ty":0,"v":{"a":0,"k":0}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0,0,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "tritone-colour.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 6 of "#39ff00"

  Scenario: Drop Shadow's softness is four times the shadow's standard deviation
    # Softness 40 is a standard deviation of 10: 9.5 out from the left edge
    # and 20 in from the top and bottom ones is 16 % of the shadow, 19.5 out
    # is 2.4 %; at three tenths of the softness they would be 19 % and 4.7 %.
    Given the text file "shadow-soft.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":25,"nm":"Drop Shadow","en":1,"ef":[{"ty":2,"v":{"a":0,"k":[1,0,0,1]}},{"ty":0,"v":{"a":0,"k":255}},{"ty":1,"v":{"a":0,"k":135}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":40}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "shadow-soft.json"; autoPlay: false }
      }
      """
    Then the pixel at 20, 50 of the window is within 6 of "#2a0000"
    And the pixel at 10, 50 of the window is within 4 of "#060000"
    And the pixel at 50, 50 of the window is "#ffffff"

  Scenario: Drop Shadow moves its copy by a part of a pixel
    Given the text file "shadow-subpixel.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":25,"nm":"Drop Shadow","en":1,"ef":[{"ty":2,"v":{"a":0,"k":[1,0,0,1]}},{"ty":0,"v":{"a":0,"k":255}},{"ty":1,"v":{"a":0,"k":90}},{"ty":0,"v":{"a":0,"k":0.5}},{"ty":0,"v":{"a":0,"k":0}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "shadow-subpixel.json"; autoPlay: false }
      }
      """
    Then the pixel at 70, 50 of the window is within 8 of "#800000"
    And the pixel at 71, 50 of the window is "#000000"

  Scenario: Pro Levels maps each channel's input range to its output range
    # The red output white is 0, so every colour loses its red; then the
    # composite input white is a half, so a quarter doubles to a half and
    # white stays white.
    Given the text file "prolevels.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":24,"nm":"Levels (Individual Controls)","mn":"ADBE Pro Levels2","en":1,"ef":[{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0.5}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":3}},{"ty":0,"v":{"a":0,"k":3}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[30,50]},"s":{"a":0,"k":[20,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.25,0.25,0.25,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]},{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[70,50]},"s":{"a":0,"k":[20,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "prolevels.json"; autoPlay: false }
      }
      """
    Then the pixel at 30, 50 of the window is within 3 of "#008080"
    And the pixel at 70, 50 of the window is "#00ffff"

  Scenario: Levels raising alpha's output black colours the layer's box grown by a tenth
    # The precomposition draws a square from 20 to 40. Its alpha output
    # black is a half and its composite output black is white, so its
    # clear pixels turn white at half opacity, as far as lottie-web's SVG
    # filter reaches: the box of what the layer draws, grown by a tenth
    # of its size each way (18 to 42), not the precomposition's 60.
    Given the text file "levels-alpha.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,
      "assets":[{"id":"inner","layers":[
      {"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[{"ty":"rc","p":{"a":0,"k":[30,30]},"s":{"a":0,"k":[20,20]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}}]}]}],
      "layers":[{"ty":0,"refId":"inner","w":60,"h":60,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":24,"nm":"Levels (Individual Controls)","mn":"ADBE Pro Levels2","en":1,"ef":[{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0.5}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":3}},{"ty":0,"v":{"a":0,"k":3}}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "levels-alpha.json"; autoPlay: false }
      }
      """
    Then the pixel at 30, 30 of the window is "#ffffff"
    And the pixel at 19, 19 of the window is within 3 of "#808080"
    And the pixel at 41, 41 of the window is within 3 of "#808080"
    And the pixel at 45, 45 of the window is "#000000"

  Scenario: Pro Levels bends the midtones by its gamma
    # A gamma of 2 raises a quarter to its square root, a half.
    Given the text file "prolevels-gamma.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":24,"nm":"Levels (Individual Controls)","mn":"ADBE Pro Levels2","en":1,"ef":[{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":2}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":3}},{"ty":0,"v":{"a":0,"k":3}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.25,0.25,0.25,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "prolevels-gamma.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "#808080"

  Scenario: Pro Levels with a gamma of 0 takes even a full channel to the output black
    # lottie-web draws Pro Levels as a table of 256 steps whose last
    # falls just short of 1, so a gamma of 0 brings white down to the
    # output black, a quarter, too.
    Given the text file "prolevels-gamma-0.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":24,"nm":"Levels (Individual Controls)","mn":"ADBE Pro Levels2","en":1,"ef":[{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0.25}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":3}},{"ty":0,"v":{"a":0,"k":3}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "prolevels-gamma-0.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "#404040"

  Scenario: Transform moves, scales and fades a layer before its own transform
    # Anchor 50,50 moves to 30,50 at half the size: the square is 20 wide,
    # from 20 to 40, at half opacity; then the layer's own move takes it 20
    # right, to 40 to 60. The other way round it would end at 30 to 50.
    Given the text file "transform-effect.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[20,0]}},
      "ef":[{"ty":35,"nm":"Transform","en":1,"ef":[{"ty":0,"v":{"a":0,"k":[50,50]}},{"ty":0,"v":{"a":0,"k":[30,50]}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":50}},{"ty":0,"v":{"a":0,"k":50}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":50}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "transform-effect.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "#808080"
    And the pixel at 35, 50 of the window is "#000000"
    And the pixel at 65, 50 of the window is "#000000"

  Scenario: Transform written as an expression-only effect is the same Transform
    # After Effects writes effects a player need not know as type 5 with
    # their match name; ADBE Geometry2 is Transform.
    Given the text file "transform-geometry.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[20,0]}},
      "ef":[{"ty":5,"nm":"Transform","en":1,"ef":[{"ty":0,"v":{"a":0,"k":[50,50]}},{"ty":0,"v":{"a":0,"k":[30,50]}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":50}},{"ty":0,"v":{"a":0,"k":50}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":50}}],"mn":"ADBE Geometry2"}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "transform-geometry.json"; autoPlay: false }
      }
      """
    # Moved 20 right by the layer after the effect, as above.
    Then the pixel at 50, 50 of the window is within 3 of "#808080"
    And the pixel at 35, 50 of the window is "#000000"

  Scenario: Easy Levels maps the layer's input range to its output range
    Given the text file "levels.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":5,"nm":"Levels","mn":"ADBE Easy Levels2","en":1,"ef":[{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0.5}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.25,0.25,0.25,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "levels.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "#808080"

  Scenario Outline: Easy Levels on one channel maps only that channel
    # The channel control: 2 red, 3 green, 4 blue, 5 alpha. A quarter goes
    # to a half on that channel and stays a quarter on the others; at a
    # quarter's opacity, alpha raised to a half shows twice as much grey.
    Given the text file "levels-channel.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":5,"nm":"Levels","mn":"ADBE Easy Levels2","en":1,"ef":[{"ty":0,"v":{"a":0,"k":<channel>}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0.5}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.25,0.25,0.25,1]},"o":{"a":0,"k":<opacity>}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "levels-channel.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "<colour>"

    Examples:
      | channel | opacity | colour  |
      | 2       | 100     | #804040 |
      | 3       | 100     | #408040 |
      | 4       | 100     | #404080 |
      | 5       | 25      | #202020 |

  Scenario: Easy Levels on a channel it does not have leaves the layer as it is
    # As Skottie draws it: channels run from 1 to 5, any other is no curve.
    Given the text file "levels-no-channel.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":5,"nm":"Levels","mn":"ADBE Easy Levels2","en":1,"ef":[{"ty":0,"v":{"a":0,"k":6}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0.5}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":1}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.25,0.25,0.25,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "levels-no-channel.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "#404040"

  Scenario: Black & White turns each hue into its own grey
    # Red weighs its reds, 40 %; yellow its yellows, 60 %.
    Given the text file "black-and-white.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":5,"nm":"Black & White","mn":"ADBE Black&White","en":1,"ef":[{"ty":0,"v":{"a":0,"k":40}},{"ty":0,"v":{"a":0,"k":60}},{"ty":0,"v":{"a":0,"k":40}},{"ty":0,"v":{"a":0,"k":60}},{"ty":0,"v":{"a":0,"k":20}},{"ty":0,"v":{"a":0,"k":80}},{"ty":0,"v":{"a":0,"k":0}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[30,50]},"s":{"a":0,"k":[20,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]},{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[70,50]},"s":{"a":0,"k":[20,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,0,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "black-and-white.json"; autoPlay: false }
      }
      """
    Then the pixel at 30, 50 of the window is within 3 of "#666666"
    And the pixel at 70, 50 of the window is within 3 of "#999999"

  Scenario: Threshold turns light pixels white and dark ones black
    Given the text file "threshold.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":5,"nm":"Threshold","mn":"ADBE Threshold2","en":1,"ef":[{"ty":0,"v":{"a":0,"k":0.5}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[30,50]},"s":{"a":0,"k":[20,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.4,0.4,0.4,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]},{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[70,50]},"s":{"a":0,"k":[20,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.6,0.6,0.6,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "threshold.json"; autoPlay: false }
      }
      """
    Then the pixel at 30, 50 of the window is "#000000"
    And the pixel at 70, 50 of the window is "#ffffff"

  Scenario: Invert turns each colour to its opposite
    Given the text file "invert.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":5,"nm":"Invert","mn":"ADBE Invert","en":1,"ef":[{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "invert.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#00ffff"

  Scenario: Brightness & Contrast brightens the layer
    # Brightness 50 of 150 raises 1 - c to the power 2^0.6: a half to 0.65.
    Given the text file "brightness.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":5,"nm":"Brightness & Contrast","mn":"ADBE Brightness & Contrast 2","en":1,"ef":[{"ty":0,"v":{"a":0,"k":50}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.5,0.5,0.5,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "brightness.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "#a6a6a6"

  Scenario: Brightness & Contrast in its legacy mode adds to each channel
    Given the text file "brightness-legacy.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":5,"nm":"Brightness & Contrast","mn":"ADBE Brightness & Contrast 2","en":1,"ef":[{"ty":0,"v":{"a":0,"k":51}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":1}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.4,0.4,0.4,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "brightness-legacy.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "#999999"

  Scenario: Hue/Saturation turns the hue round the colour wheel
    Given the text file "hue-saturation.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":5,"nm":"Hue/Saturation","mn":"ADBE HUE SATURATION","en":1,"ef":[{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":120}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":25}},{"ty":0,"v":{"a":0,"k":0}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "hue-saturation.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "#00ff00"

  Scenario: Hue/Saturation takes the colour out of the layer
    # Saturation -100 pulls every channel to the middle of the colour's
    # range: orange's 1 and 0 meet at a half.
    Given the text file "saturation.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":5,"nm":"Hue/Saturation","mn":"ADBE HUE SATURATION","en":1,"ef":[{"ty":0,"v":{"a":0,"k":1}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":-100}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":25}},{"ty":0,"v":{"a":0,"k":0}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0.5,0,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "saturation.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "#808080"

  Scenario: Hue/Saturation on one channel range leaves the layer as it is
    # The channel control at 2, the reds: only the master controls (1) are
    # drawn, as Skottie draws them, so the red is not turned to green.
    Given the text file "hue-saturation-reds.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},
      "ef":[{"ty":5,"nm":"Hue/Saturation","mn":"ADBE HUE SATURATION","en":1,"ef":[{"ty":0,"v":{"a":0,"k":2}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":120}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":0}},{"ty":0,"v":{"a":0,"k":25}},{"ty":0,"v":{"a":0,"k":0}}]}],
      "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "hue-saturation-reds.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#ff0000"
