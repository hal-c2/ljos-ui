# Sources:
#   https://lottie.github.io/lottie-spec/1.0.1/specs/layers/#visual-layer (tt, tp, td)
#   https://lottie.github.io/lottie-spec/1.0.1/specs/constants/#matte-mode
#   https://lottie.github.io/lottie-spec/1.0.1/specs/helpers/#mask
#   https://lottiefiles.github.io/lottie-docs/layers/#masks
#   https://github.com/LottieFiles/dotlottie-rs (ThorVG) and https://github.com/airbnb/lottie-web (5.13.0),
#   the pictures these were checked against
# The cat on HAL-C2's dashboard drew its eyelids as four peach rectangles:
# each is a layer drawn through the eye above it (tt 1), and the eye, its
# matte source (td 1), was hidden while the eyelid was drawn whole.
# Held against ThorVG's and lottie-web's pictures and the format, not against Qt.

@ljos-only
Feature: Track mattes and masks cut a Lottie layer
  A layer with a track matte (`tt`) is seen only through another layer's
  picture, its matte source: the layer just above it, or the one `tp`
  names. An alpha matte lets the layer through where the source is opaque,
  a luma matte where it is light, and the inverted ones where it is not.
  A matte source (`td`) is never drawn on its own. A layer's masks
  (`masksProperties`) cut its content by outlines in its own coordinates,
  joined in order: added, subtracted, intersected, lightened, darkened or
  differenced, each at its opacity, inverted or grown as the mask says;
  an open mask cuts nothing. In a file older than bodymovin 4.4.18, a
  mask's outline or a path's is closed as the mask or the shape says.
  What a mask, a matte, a layer's or a group's opacity lets through
  applies once, to the picture its shapes make together, so a shape hidden
  under another stays hidden however faint both become.

  Every file here is 100 by 100 and the window behind it is black. The
  layer cut is a white square that fills the file; a matte source is a
  red circle 60 across in the middle, unless the scenario says otherwise.

  Rule: A track matte shows the layer through another layer's picture

  Scenario: An alpha matte shows the layer where its source is, and not the source
    Given the text file "matte-alpha.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"td":1,"shapes":[{"ty":"el","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[60,60]}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}}]},
      {"ty":4,"ind":2,"ip":0,"op":10,"st":0,"ks":{},"tt":1,"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "matte-alpha.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#ffffff"
    And the pixel at 50, 25 of the window is "#ffffff"
    And the pixel at 5, 5 of the window is "#000000"
    And the pixel at 95, 50 of the window is "#000000"

  Scenario: An inverted alpha matte shows the layer where its source is not
    Given the text file "matte-inverted.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"td":1,"shapes":[{"ty":"el","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[60,60]}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}}]},
      {"ty":4,"ind":2,"ip":0,"op":10,"st":0,"ks":{},"tt":2,"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "matte-inverted.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#000000"
    And the pixel at 5, 5 of the window is "#ffffff"

  # The source is white on the left and opaque black on the right: an alpha
  # matte would show both halves.
  Scenario: A luma matte shows the layer where its source is light
    Given the text file "matte-luma.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"td":1,"shapes":[{"ty":"rc","p":{"a":0,"k":[25,50]},"s":{"a":0,"k":[50,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"rc","p":{"a":0,"k":[75,50]},"s":{"a":0,"k":[50,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0,0,0,1]},"o":{"a":0,"k":100}}]},
      {"ty":4,"ind":2,"ip":0,"op":10,"st":0,"ks":{},"tt":3,"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "matte-luma.json"; autoPlay: false }
      }
      """
    Then the pixel at 25, 50 of the window is "#ffffff"
    And the pixel at 75, 50 of the window is "#000000"

  Scenario: An inverted luma matte shows the layer where its source is dark
    Given the text file "matte-luma-inverted.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"td":1,"shapes":[{"ty":"rc","p":{"a":0,"k":[25,50]},"s":{"a":0,"k":[50,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"rc","p":{"a":0,"k":[75,50]},"s":{"a":0,"k":[50,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0,0,0,1]},"o":{"a":0,"k":100}}]},
      {"ty":4,"ind":2,"ip":0,"op":10,"st":0,"ks":{},"tt":4,"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "matte-luma-inverted.json"; autoPlay: false }
      }
      """
    Then the pixel at 25, 50 of the window is "#000000"
    And the pixel at 75, 50 of the window is "#ffffff"

  Scenario: tp names the matte source wherever it is in the list
    Given the text file "matte-named.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"tt":1,"tp":2,"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]},
      {"ty":4,"ind":2,"ip":0,"op":10,"st":0,"ks":{},"td":1,"shapes":[{"ty":"el","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[60,60]}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "matte-named.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#ffffff"
    And the pixel at 5, 5 of the window is "#000000"

  # The square is seen through the circle and is itself the matte source of
  # a green square below it, inverted: the green is outside what the circle
  # leaves of the square, not outside the whole square (Skia's
  # skottie-chained-mattes.json).
  Scenario: A matte source with a matte of its own lends what that matte leaves
    Given the text file "matte-chained.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"td":1,"shapes":[{"ty":"el","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[60,60]}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}}]},
      {"ty":4,"ind":2,"ip":0,"op":10,"st":0,"ks":{},"tt":1,"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]},
      {"ty":4,"ind":3,"ip":0,"op":10,"st":0,"ks":{},"tt":2,"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0,1,0,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "matte-chained.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#ffffff"
    And the pixel at 5, 5 of the window is "#00ff00"

  # The cat's eyes, reduced: an eye (td 1) and a stroked peach eyelid (tt 1)
  # below it, both under a parent that places them. Before the fix the
  # eyelid was a whole rectangle, peach at 10, 40 too.
  Scenario: An eyelid is drawn only inside its eye
    Given the text file "matte-eyelid.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":3,"ind":1,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[50,50,0]},"o":{"a":0,"k":0}}},
      {"ty":4,"ind":2,"ip":0,"op":10,"st":0,"ks":{},"td":1,"parent":1,"shapes":[{"ty":"el","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[60,60]}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]},
      {"ty":4,"ind":3,"ip":0,"op":10,"st":0,"ks":{},"tt":1,"parent":1,"shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[0,-30]},"s":{"a":0,"k":[100,60]},"r":{"a":0,"k":0}},{"ty":"st","c":{"a":0,"k":[0.2,0.2,0.2,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":6},"lc":1,"lj":1},{"ty":"fl","c":{"a":0,"k":[1,0.78,0.58,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "matte-eyelid.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 35 of the window is within 2 of "#ffc794"
    And the pixel at 50, 50 of the window is within 2 of "#333333"
    And the pixel at 50, 65 of the window is "#000000"
    And the pixel at 10, 40 of the window is "#000000"
    And the pixel at 90, 40 of the window is "#000000"

  # Each square names the other as its matte source: following them would
  # never end, so neither lends anything and neither is seen.
  Scenario: Layers that name each other as matte sources are not seen
    Given the text file "matte-cycle.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"tt":1,"tp":2,"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]},
      {"ty":4,"ind":2,"ip":0,"op":10,"st":0,"ks":{},"tt":1,"tp":1,"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "matte-cycle.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#000000"
    And the pixel at 5, 5 of the window is "#000000"

  # The source holds ten thousand red dots, more layers than one frame may
  # visit. The inverse of the part drawn before the frame ran out would
  # show the white square where the rest would hide it, so the frame stops
  # there: neither the square nor the green half above it is drawn.
  Scenario: A matte source too big for the frame shows nothing through it
    Given the text file "matte-too-big.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"assets":[
      {"id":"a0","layers":[{"ty":1,"sc":"#ff0000","sw":1,"sh":1,"ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"a1","layers":[{"ty":0,"refId":"a0","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a0","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a0","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a0","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a0","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a0","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a0","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a0","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a0","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a0","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"a2","layers":[{"ty":0,"refId":"a1","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a1","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a1","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a1","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a1","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a1","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a1","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a1","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a1","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a1","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"a3","layers":[{"ty":0,"refId":"a2","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a2","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a2","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a2","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a2","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a2","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a2","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a2","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a2","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a2","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"a4","layers":[{"ty":0,"refId":"a3","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a3","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a3","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a3","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a3","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a3","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a3","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a3","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a3","ip":0,"op":10,"st":0,"ks":{}},{"ty":0,"refId":"a3","ip":0,"op":10,"st":0,"ks":{}}]}
      ],"layers":[
      {"ty":1,"sc":"#00ff00","sw":50,"sh":100,"ip":0,"op":10,"st":0,"ks":{}},
      {"ty":0,"refId":"a4","td":1,"ip":0,"op":10,"st":0,"ks":{}},
      {"ty":1,"sc":"#ffffff","sw":100,"sh":100,"tt":2,"ip":0,"op":10,"st":0,"ks":{}}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "matte-too-big.json"; autoPlay: false }
      }
      """
    Then the pixel at 25, 50 of the window is "#000000"
    And the pixel at 75, 50 of the window is "#000000"

  # The red square that would hide the white one lies 17 compositions
  # down, past the 16 a frame follows. An inverse of nothing would show all
  # of the white square, so it is not drawn; the cap stops only that
  # branch, so the green half above it and the blue square below still are.
  Scenario: A matte source nested past the depth cap shows nothing through it
    Given the text file "matte-too-deep.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"assets":[
      {"id":"d0","layers":[{"ty":1,"sc":"#ff0000","sw":100,"sh":100,"ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d1","layers":[{"ty":0,"refId":"d0","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d2","layers":[{"ty":0,"refId":"d1","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d3","layers":[{"ty":0,"refId":"d2","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d4","layers":[{"ty":0,"refId":"d3","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d5","layers":[{"ty":0,"refId":"d4","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d6","layers":[{"ty":0,"refId":"d5","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d7","layers":[{"ty":0,"refId":"d6","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d8","layers":[{"ty":0,"refId":"d7","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d9","layers":[{"ty":0,"refId":"d8","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d10","layers":[{"ty":0,"refId":"d9","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d11","layers":[{"ty":0,"refId":"d10","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d12","layers":[{"ty":0,"refId":"d11","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d13","layers":[{"ty":0,"refId":"d12","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d14","layers":[{"ty":0,"refId":"d13","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d15","layers":[{"ty":0,"refId":"d14","ip":0,"op":10,"st":0,"ks":{}}]},
      {"id":"d16","layers":[{"ty":0,"refId":"d15","ip":0,"op":10,"st":0,"ks":{}}]}
      ],"layers":[
      {"ty":1,"sc":"#00ff00","sw":50,"sh":100,"ip":0,"op":10,"st":0,"ks":{}},
      {"ty":0,"refId":"d16","td":1,"ip":0,"op":10,"st":0,"ks":{}},
      {"ty":1,"sc":"#ffffff","sw":100,"sh":100,"tt":2,"ip":0,"op":10,"st":0,"ks":{}},
      {"ty":1,"sc":"#0000ff","sw":100,"sh":100,"ip":0,"op":10,"st":0,"ks":{}}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "matte-too-deep.json"; autoPlay: false }
      }
      """
    Then the pixel at 25, 50 of the window is "#00ff00"
    And the pixel at 75, 50 of the window is "#0000ff"

  Rule: Masks cut a layer by outlines

  Scenario: An added mask keeps what is inside it
    Given the text file "mask-add.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"masksProperties":[{"mode":"a","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[30,30],[70,30],[70,70],[30,70]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":100},"x":{"a":0,"k":0}}],"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-add.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#ffffff"
    And the pixel at 20, 50 of the window is "#000000"

  Scenario: A subtracted mask takes away what is inside it
    Given the text file "mask-subtract.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"masksProperties":[{"mode":"s","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[30,30],[70,30],[70,70],[30,70]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":100},"x":{"a":0,"k":0}}],"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-subtract.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#000000"
    And the pixel at 20, 50 of the window is "#ffffff"

  Scenario: An inverted mask keeps what is outside it
    Given the text file "mask-inverted.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"masksProperties":[{"mode":"a","inv":true,"pt":{"a":0,"k":{"c":true,"v":[[30,30],[70,30],[70,70],[30,70]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":100},"x":{"a":0,"k":0}}],"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-inverted.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#000000"
    And the pixel at 20, 50 of the window is "#ffffff"

  Scenario: An intersecting mask keeps only what both masks hold
    Given the text file "mask-intersect.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"masksProperties":[{"mode":"a","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[10,10],[60,10],[60,60],[10,60]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":100},"x":{"a":0,"k":0}},{"mode":"i","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[40,40],[90,40],[90,90],[40,90]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":100},"x":{"a":0,"k":0}}],"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-intersect.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#ffffff"
    And the pixel at 20, 20 of the window is "#000000"
    And the pixel at 80, 80 of the window is "#000000"

  Scenario: A mask at half opacity lets half of the layer through
    Given the text file "mask-half.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"masksProperties":[{"mode":"a","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[30,30],[70,30],[70,70],[30,70]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":50},"x":{"a":0,"k":0}}],"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-half.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 2 of "#808080"
    And the pixel at 10, 10 of the window is "#000000"

  # Lighten, darken and difference join a mask to those before it as ThorVG
  # does; lottie-web 5.13.0 adds them all. The squares run 10 to 60 and 40 to
  # 90, each at half: where both are, adding would give #bfbfbf and
  # intersecting #404040, lightening and darkening the half both hold.
  Scenario: A lightening mask keeps the more of the two
    Given the text file "mask-lighten.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"masksProperties":[{"mode":"a","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[10,10],[60,10],[60,60],[10,60]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":50},"x":{"a":0,"k":0}},{"mode":"l","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[40,40],[90,40],[90,90],[40,90]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":50},"x":{"a":0,"k":0}}],"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-lighten.json"; autoPlay: false }
      }
      """
    Then the pixel at 25, 25 of the window is within 2 of "#808080"
    And the pixel at 50, 50 of the window is within 2 of "#808080"
    And the pixel at 75, 75 of the window is within 2 of "#808080"

  Scenario: A darkening mask keeps the less of the two
    Given the text file "mask-darken.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"masksProperties":[{"mode":"a","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[10,10],[60,10],[60,60],[10,60]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":50},"x":{"a":0,"k":0}},{"mode":"d","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[40,40],[90,40],[90,90],[40,90]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":50},"x":{"a":0,"k":0}}],"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-darken.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 2 of "#808080"
    And the pixel at 25, 25 of the window is "#000000"
    And the pixel at 75, 75 of the window is "#000000"

  Scenario: A difference mask keeps where only one of the two is
    Given the text file "mask-difference.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"masksProperties":[{"mode":"a","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[10,10],[60,10],[60,60],[10,60]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":100},"x":{"a":0,"k":0}},{"mode":"f","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[40,40],[90,40],[90,90],[40,90]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":100},"x":{"a":0,"k":0}}],"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-difference.json"; autoPlay: false }
      }
      """
    Then the pixel at 25, 25 of the window is "#ffffff"
    And the pixel at 50, 50 of the window is "#000000"
    And the pixel at 75, 75 of the window is "#ffffff"

  # A darkening mask first in the list starts from the whole layer, so it
  # keeps what is inside it as an added one would.
  Scenario: A first mask of any mode keeps what is inside it
    Given the text file "mask-darken-first.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"masksProperties":[{"mode":"d","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[30,30],[70,30],[70,70],[30,70]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":50},"x":{"a":0,"k":0}}],"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-darken-first.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 2 of "#808080"
    And the pixel at 10, 10 of the window is "#000000"

  # The mask is the square from 30 to 70; grown by 10 it reaches 80.
  Scenario: A mask's expansion grows its outline
    Given the text file "mask-expansion.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"masksProperties":[{"mode":"a","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[30,30],[70,30],[70,70],[30,70]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":100},"x":{"a":0,"k":10}}],"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-expansion.json"; autoPlay: false }
      }
      """
    Then the pixel at 75, 50 of the window is "#ffffff"
    And the pixel at 85, 50 of the window is "#000000"

  # The layer is stretched twice as wide and half as tall: its mask, the
  # square from 30 to 70 grown by 10, runs from 40 to 160 across and from
  # 10 to 40 down in the window.
  Scenario: A mask grows in its layer's own units
    Given the text file "mask-expansion-scaled.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{"s":{"a":0,"k":[200,50]}},"masksProperties":[{"mode":"a","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[30,30],[70,30],[70,70],[30,70]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":100},"x":{"a":0,"k":10}}],"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-expansion-scaled.json"; autoPlay: false }
      }
      """
    Then the pixel at 45, 25 of the window is "#ffffff"
    And the pixel at 50, 7 of the window is "#000000"
    And the pixel at 50, 45 of the window is "#000000"

  # After Effects leaves an open mask out of what the layer shows: it is
  # there for effects and strokes to follow. lottie-web draws it as an empty
  # outline, and a layer whose masks are all open as if it had none.
  Scenario: An open mask cuts nothing
    Given the text file "mask-open.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"masksProperties":[{"mode":"a","inv":false,"pt":{"a":0,"k":{"c":false,"v":[[30,30],[70,30],[70,70],[30,70]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":100},"x":{"a":0,"k":0}}],"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-open.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#ffffff"
    And the pixel at 10, 10 of the window is "#ffffff"

  Rule: An outline from a file older than 4.4.18 is closed as its owner says

  # Files written before bodymovin 4.4.18 keep whether an outline is closed
  # on what holds it, `cl` on a mask and `closed` on a path shape, and not
  # as `c` on the outline. The outline here closes with a curve that bulges
  # left to 15 across at 50 down; closed with a straight line instead, the
  # layer would stop at 30.
  Scenario: A mask from an old file is closed as its cl says
    Given the text file "mask-old-closed.json":
      """
      {"v":"4.4.11","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"hasMask":true,"masksProperties":[{"mode":"a","inv":false,"cl":true,"pt":{"a":0,"k":{"v":[[30,30],[70,30],[70,70],[30,70]],"i":[[-20,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[-20,0]]}},"o":{"a":0,"k":100},"x":{"a":0,"k":0}}],"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-old-closed.json"; autoPlay: false }
      }
      """
    Then the pixel at 20, 50 of the window is "#ffffff"
    And the pixel at 10, 50 of the window is "#000000"
    And the pixel at 80, 50 of the window is "#000000"

  Scenario: A mask from an old file that cl says is open cuts nothing
    Given the text file "mask-old-open.json":
      """
      {"v":"4.4.11","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"hasMask":true,"masksProperties":[{"mode":"a","inv":false,"cl":false,"pt":{"a":0,"k":{"v":[[30,30],[70,30],[70,70],[30,70]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":100},"x":{"a":0,"k":0}}],"shapes":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-old-open.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#ffffff"
    And the pixel at 10, 10 of the window is "#ffffff"

  Scenario: A path from an old file is closed as its shape's closed says
    Given the text file "path-old-closed.json":
      """
      {"v":"4.4.11","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"shapes":[{"ty":"sh","closed":true,"ks":{"a":0,"k":{"v":[[30,30],[70,30],[70,70],[30,70]],"i":[[-20,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[-20,0]]}}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "path-old-closed.json"; autoPlay: false }
      }
      """
    Then the pixel at 20, 50 of the window is "#ffffff"
    And the pixel at 10, 50 of the window is "#000000"

  Rule: What lets a picture through applies once, to all of it

  # In each of these a white square 50 across lies on a red one that fills
  # the file, both opaque, and something lets half of the pair through: the
  # middle is white at half, as the white square alone would be, and the
  # red under it does not show through it.
  Scenario: A half opaque mask shows the shapes under it at half, as one picture
    Given the text file "mask-half-pair.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"masksProperties":[{"mode":"a","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[0,0],[100,0],[100,100],[0,100]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":50},"x":{"a":0,"k":0}}],"shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[50,50]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]},{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-half-pair.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 2 of "#808080"
    And the pixel at 10, 10 of the window is within 2 of "#800000"

  Scenario: A half opaque matte shows the shapes it mattes at half, as one picture
    Given the text file "matte-half-pair.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"td":1,"shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":50}},{"ty":"tr"}]}]},
      {"ty":4,"ind":2,"ip":0,"op":10,"st":0,"ks":{},"tt":1,"shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[50,50]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]},{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "matte-half-pair.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 2 of "#808080"
    And the pixel at 10, 10 of the window is within 2 of "#800000"

  # Skia's skottie-chained-mattes.json: a stroked ring at 70 % over its own
  # fill showed the fill through the ring.
  Scenario: A half opaque layer fades its shapes as one picture
    Given the text file "layer-half-pair.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{"o":{"a":0,"k":50}},"shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[50,50]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]},{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "layer-half-pair.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 2 of "#808080"
    And the pixel at 10, 10 of the window is within 2 of "#800000"

  Scenario: A half opaque group fades its shapes as one picture
    Given the text file "group-half-pair.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"shapes":[{"ty":"gr","it":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[50,50]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]},{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]},{"ty":"tr","o":{"a":0,"k":50}}]}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "group-half-pair.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 2 of "#808080"
    And the pixel at 10, 10 of the window is within 2 of "#800000"

  # The cowboy emoji's hat, its group fading in and at 99 %, showed a pale
  # seam along every shape's edge, where the shape under it was cut away.
  # Here the white square's left edge halves the column of pixels at 25 and
  # the group is at 98 %: that column is half white and half red, as the
  # pair faded whole would be, not darker red where the two pieces meet.
  Scenario: A nearly opaque group fades its shapes with no seam where one hides another
    Given the text file "group-nearly-opaque-pair.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"shapes":[{"ty":"gr","it":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50.5,50]},"s":{"a":0,"k":[50,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]},{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]},{"ty":"tr","o":{"a":0,"k":98}}]}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "group-nearly-opaque-pair.json"; autoPlay: false }
      }
      """
    Then the pixel at 25, 50 of the window is within 4 of "#fa7d7d"
    And the pixel at 50, 50 of the window is within 6 of "#fafafa"
    And the pixel at 10, 50 of the window is within 2 of "#fa0000"

  # The source runs from white on the left to black on the right: the layer
  # shows as the same ramp, not as the grey the ramp averages to.
  Scenario: A luma matte drawn with a gradient lets the layer through by its colour at each point
    Given the text file "matte-linear-gradient.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"td":1,"shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"gf","t":1,"s":{"a":0,"k":[0,50]},"e":{"a":0,"k":[100,50]},"g":{"p":2,"k":{"a":0,"k":[0,1,1,1,1,0,0,0]}},"o":{"a":0,"k":100}},{"ty":"tr"}]}]},
      {"ty":4,"ind":2,"ip":0,"op":10,"st":0,"ks":{},"tt":3,"shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "matte-linear-gradient.json"; autoPlay: false }
      }
      """
    Then the pixel at 10, 50 of the window is within 3 of "#e4e4e4"
    And the pixel at 50, 50 of the window is within 3 of "#7e7e7e"
    And the pixel at 90, 50 of the window is within 3 of "#181818"

  # White in the middle, black 50 out and beyond.
  Scenario: A luma matte drawn with a radial gradient lets the layer through ring by ring
    Given the text file "matte-radial-gradient.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"td":1,"shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"gf","t":2,"s":{"a":0,"k":[50,50]},"e":{"a":0,"k":[100,50]},"g":{"p":2,"k":{"a":0,"k":[0,1,1,1,1,0,0,0]}},"o":{"a":0,"k":100}},{"ty":"tr"}]}]},
      {"ty":4,"ind":2,"ip":0,"op":10,"st":0,"ks":{},"tt":3,"shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "matte-radial-gradient.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 3 of "#fcfcfc"
    And the pixel at 75, 50 of the window is within 3 of "#7d7d7d"
    And the pixel at 5, 5 of the window is "#000000"

  # Two masks meet halfway across a column of pixels, one letting the white
  # square through at half, the other whole: that column is three quarters
  # white, as the two halves of each pixel make together, with no darker
  # seam where the pieces meet.
  Scenario: Where two amounts meet inside a pixel, the pixel shows both, with no seam
    Given the text file "mask-two-amounts.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{},"masksProperties":[{"mode":"a","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[0,0],[50.5,0],[50.5,100],[0,100]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":50},"x":{"a":0,"k":0}},{"mode":"a","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[50.5,0],[100,0],[100,100],[50.5,100]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":100},"x":{"a":0,"k":0}}],"shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}},{"ty":"tr"}]}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "mask-two-amounts.json"; autoPlay: false }
      }
      """
    Then the pixel at 20, 50 of the window is within 2 of "#808080"
    And the pixel at 50, 50 of the window is within 3 of "#bfbfbf"
    And the pixel at 80, 50 of the window is "#ffffff"
