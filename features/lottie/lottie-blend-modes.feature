# Sources:
#   https://www.w3.org/TR/compositing-1/ (§5.1 the source-over formula,
#     §5.8 the separable modes, §5.9 the non-separable ones, §9.1.1
#     plus-lighter)
#   https://lottiefiles.github.io/lottie-docs/constants/#blendmode
# The expected colours are those formulas worked by hand for the two
# colours here: the source #e06020 over the backdrop #4080c0, both opaque,
# in the sRGB values as they are stored, which is how the web and Lottie's
# players mix them. Lottie numbers its modes in the order W3C lists them,
# then 16 for add, which is plus-lighter.

@ljos-only
Feature: A layer's or a style's blend mode mixes it with what is below it
  A layer's blend mode `bm` mixes the layer, drawn whole, with the layers
  below it; a fill's or stroke's mixes what that style paints with what is
  drawn below it. Normal lays one over the other. The others work each
  colour of the two out from both, separately per channel (multiply,
  screen, darken…) or from their hue, saturation and luminosity together
  (hue, saturation, color, luminosity); add sums them.

  Every file here is 100 by 100. Its lowest layer fills it with #4080c0;
  the layer above it is a square 40 wide, from 30 to 70 both ways, in
  #e06020.

  Scenario Outline: A layer in <mode> mode mixes with the layer below it
    Given the text file "blend.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ip":0,"op":10,"st":0,"bm":<bm>,"ks":{},"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.878431,0.376471,0.12549,1]},"o":{"a":0,"k":100}}]},
      {"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.25098,0.501961,0.752941,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "blend.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "<mixed>"
    And the pixel at 15, 50 of the window is within 1 of "#4080c0"

    Examples:
      | bm | mode         | mixed   |
      | 0  | normal       | #e06020 |
      | 1  | multiply     | #383018 |
      | 2  | screen       | #e8b0c8 |
      | 3  | overlay      | #706191 |
      | 4  | darken       | #406020 |
      | 5  | lighten      | #e080c0 |
      | 6  | color-dodge  | #ffcddc |
      | 7  | color-burn   | #260000 |
      | 8  | hard-light   | #d16030 |
      | 9  | soft-light   | #70709c |
      | 10 | difference   | #a020a0 |
      | 11 | exclusion    | #b080b0 |
      | 12 | hue          | #b45f34 |
      | 13 | saturation   | #2686e6 |
      | 14 | color        | #d45414 |
      | 15 | luminosity   | #4c8ccc |
      | 16 | add          | #ffe0e0 |

  Scenario: A fill's own blend mode mixes what it paints
    Given the text file "fill-blend.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","bm":4,"c":{"a":0,"k":[0.878431,0.376471,0.12549,1]},"o":{"a":0,"k":100}}]},
      {"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.25098,0.501961,0.752941,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "fill-blend.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "#406020"

  Scenario: A layer is mixed as a whole, not shape by shape
    The upper layer lays a white square over its #e06020 one, in normal
    mode inside the layer: where they overlap the layer is white, and white
    multiplied keeps the backdrop. Mixing each shape on its own would
    multiply the white by #e06020 first.
    Given the text file "layer-whole.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ip":0,"op":10,"st":0,"bm":1,"ks":{},"shapes":[
      {"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[60,50]},"s":{"a":0,"k":[20,20]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]},
      {"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.878431,0.376471,0.12549,1]},"o":{"a":0,"k":100}}]}]},
      {"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0.25098,0.501961,0.752941,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "layer-whole.json"; autoPlay: false }
      }
      """
    Then the pixel at 62, 50 of the window is within 3 of "#4080c0"
    And the pixel at 38, 50 of the window is within 3 of "#383018"
