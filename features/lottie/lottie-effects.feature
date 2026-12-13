# Sources:
#   https://lottiefiles.github.io/lottie-docs/effects/
#   https://helpx.adobe.com/after-effects/using/generate-effects.html (Fill)
#   https://helpx.adobe.com/after-effects/using/color-correction-effects.html (Tint, Tritone)
#   https://helpx.adobe.com/after-effects/using/blur-sharpen-effects.html (Gaussian Blur)
#   https://helpx.adobe.com/after-effects/using/perspective-effects.html (Drop Shadow)
# The numbers are those of the two players the conformance suite compares
# with, ThorVG (dotLottie) and lottie-web: a blur's blurriness is three
# tenths of a standard deviation, a drop shadow's opacity runs to 255 and
# its direction is clockwise from straight up.

@ljos-only
Feature: A layer's effects change how it is drawn
  A layer's effects `ef` work on the layer as drawn, everything inside it
  included, one after another in their order: Fill paints it one colour,
  Tint maps its dark to one colour and its light to another, Tritone maps
  its shadows, midtones and highlights to three colours, Gaussian Blur
  softens it, and Drop Shadow lays a soft copy of it in one colour behind
  it. An effect that is switched off does nothing.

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
