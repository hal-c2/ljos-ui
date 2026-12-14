# Sources:
#   https://lottie.github.io/lottie-spec/1.0.1/specs/layers/#image-layer
#   https://lottie.github.io/lottie-spec/1.0.1/specs/assets/#image
#   https://lottie.github.io/lottie-spec/1.0.1/specs/layers/#visual-layer
#   https://lottie.github.io/lottie-spec/1.0.1/specs/concepts/#transform
#   https://lottiefiles.github.io/lottie-docs/concepts/#transform
#   https://lottiefiles.github.io/lottie-docs/shapes/#gradients
# Qt's player draws no image layers, does not turn a layer along its path and
# has no 3D layers, so the oracle is the format and the conformance corpus's
# reference pictures (ThorVG's), not Qt.

@ljos-only
Feature: Layers move along their paths and in depth, and show pictures
  An image layer shows a picture from the file's assets, embedded in the
  file as a `data:` URL or a file beside it, stretched to the size the asset
  declares and moved as any layer is. The picture is decoded off the UI
  thread and drawn once it arrives. A picture file is read only at or below
  the animation's folder: one named outside it is not read, its layer draws
  nothing and the log says why. A layer that orients itself along its path (`ao`) turns
  to face the way its position moves, keeps facing so while it stops, and
  before it first moves faces the way it will set off. A 3D layer (`ddd`)
  also turns about x (`rx`) and y (`ry`): it is seen straight on, so a turn
  about y narrows it and one about x flattens it; it turns about z first,
  then y, then x. A stroke is drawn in its group's space, so a layer
  stretched one way, or skewed, stretches its lines with it. A gradient's
  opacity stops blend with its colours before the colour is laid down, so a
  colour fading out still turns into the next one.

  Every file here is 100 by 100 and the window behind it is black.

  Scenario: An image layer shows its embedded picture, moved and scaled
    Given the text file "image.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,
      "assets":[{"id":"red","w":20,"h":20,"u":"","e":1,"p":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABQAAAAUCAYAAACNiR0NAAAAHklEQVR42mP4z8Dwn5qYYdTAUQNHDRw1cNTAkWogAPbLHQ5BMeA0AAAAAElFTkSuQmCC"}],
      "layers":[{"ty":2,"refId":"red","ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[50,50]},"a":{"a":0,"k":[10,10]},"s":{"a":0,"k":[200,200]}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "image.json"; autoPlay: false }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 50, 50 of the window is "#ff0000"
    And the pixel at 35, 65 of the window is "#ff0000"
    And the pixel at 25, 50 of the window is "#000000"
    And the pixel at 50, 75 of the window is "#000000"

  Scenario: A picture smaller than its asset is stretched to the asset's size
    Given the text file "image-stretched.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,
      "assets":[{"id":"blue","w":40,"h":40,"u":"","e":1,"p":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAEElEQVR42mNgYPj/H4KhDAA/0gf5XBPgQgAAAABJRU5ErkJggg=="}],
      "layers":[{"ty":2,"refId":"blue","ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[50,50]},"a":{"a":0,"k":[20,20]}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "image-stretched.json"; autoPlay: false }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 35, 35 of the window is "#0000ff"
    And the pixel at 65, 65 of the window is "#0000ff"
    And the pixel at 25, 25 of the window is "#000000"

  Scenario: A picture named outside the animation's folder is not read
    The file is in a folder of its own. Its left layer names a picture by a
    URL of its own, outside that folder; its right layer one in a folder
    below it.

    Given a 20 by 20 image file "outside.png" filled with "#ff0000"
    And a 20 by 20 image file "anim/images/inside.png" filled with "#0000ff"
    And the text file "anim/escape.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,
      "assets":[{"id":"out","w":20,"h":20,"u":"","p":"file:///outside.png"},
      {"id":"in","w":20,"h":20,"u":"images/","p":"inside.png"}],
      "layers":[{"ty":2,"refId":"out","ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[25,50]},"a":{"a":0,"k":[10,10]}}},
      {"ty":2,"refId":"in","ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[75,50]},"a":{"a":0,"k":[10,10]}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "anim/escape.json"; autoPlay: false }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 25, 50 of the window is "#000000"
    And the pixel at 75, 50 of the window is "#0000ff"
    And the log has an info matching "an image asset is not drawn: .*outside.png.* is outside the animation's folder"

  Scenario: A layer that orients along its path turns the way it moves
    The bar lies across, 60 by 10, and the layer moves straight down from
    50, 10, so at its first frame it is turned a quarter and stands upright.

    Given the text file "auto-orient.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ao":1,"ip":0,"op":10,"st":0,
      "ks":{"p":{"a":1,"k":[{"t":0,"s":[50,10],"i":{"x":1,"y":1},"o":{"x":0,"y":0}},{"t":10,"s":[50,90]}]}},
      "shapes":[{"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[60,10]},"r":{"a":0,"k":0}},
      {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "auto-orient.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 30 of the window is "#ffffff"
    And the pixel at 70, 10 of the window is "#000000"

  Scenario: A layer that stops on its path keeps facing the way it came
    The layer moves straight down until frame 5 and then stays at 50, 50.
    The file starts at frame 7, in the stop: the bar still stands upright,
    as it did when it arrived, and does not fall back across.

    Given the text file "auto-orient-stop.json":
      """
      {"v":"5.7.0","fr":10,"ip":7,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ao":1,"ip":0,"op":10,"st":0,
      "ks":{"p":{"a":1,"k":[{"t":0,"s":[50,10],"i":{"x":1,"y":1},"o":{"x":0,"y":0}},
      {"t":5,"s":[50,50],"i":{"x":1,"y":1},"o":{"x":0,"y":0}},{"t":10,"s":[50,50]}]}},
      "shapes":[{"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[60,10]},"r":{"a":0,"k":0}},
      {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "auto-orient-stop.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 70 of the window is "#ffffff"
    And the pixel at 70, 50 of the window is "#000000"

  Scenario: A layer that waits on its path already faces the way it will go
    The layer stays at 50, 50 until frame 5 and then moves straight down.
    At frame 2 the bar already stands upright, as it will when it moves.

    Given the text file "auto-orient-wait.json":
      """
      {"v":"5.7.0","fr":10,"ip":2,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ao":1,"ip":0,"op":10,"st":0,
      "ks":{"p":{"a":1,"k":[{"t":0,"s":[50,50],"i":{"x":1,"y":1},"o":{"x":0,"y":0}},
      {"t":5,"s":[50,50],"i":{"x":1,"y":1},"o":{"x":0,"y":0}},{"t":10,"s":[50,90]}]}},
      "shapes":[{"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[60,10]},"r":{"a":0,"k":0}},
      {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "auto-orient-wait.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 70 of the window is "#ffffff"
    And the pixel at 70, 50 of the window is "#000000"

  Scenario: A 3D layer turned about y is seen narrower
    The square is 60 wide; turned 60 degrees about y it is seen 30 wide.

    Given the text file "turn-y.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"ddd":1,"layers":[{"ty":4,"ddd":1,"ip":0,"op":10,"st":0,
      "ks":{"p":{"a":0,"k":[50,50,0]},"ry":{"a":0,"k":60}},
      "shapes":[{"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[60,60]},"r":{"a":0,"k":0}},
      {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "turn-y.json"; autoPlay: false }
      }
      """
    Then the pixel at 40, 50 of the window is "#ffffff"
    And the pixel at 50, 25 of the window is "#ffffff"
    And the pixel at 30, 50 of the window is "#000000"
    And the pixel at 70, 50 of the window is "#000000"

  Scenario: A 3D layer turns about z before it turns about x
    The bar is 60 by 20. Turned a quarter about z it stands 20 by 60, and
    turned 60 degrees about x after that it is seen 30 high. Turned about x
    first it would be seen 10 by 60.

    Given the text file "turn-order.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"ddd":1,"layers":[{"ty":4,"ddd":1,"ip":0,"op":10,"st":0,
      "ks":{"p":{"a":0,"k":[50,50,0]},"rx":{"a":0,"k":60},"rz":{"a":0,"k":90}},
      "shapes":[{"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[60,20]},"r":{"a":0,"k":0}},
      {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "turn-order.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 40 of the window is "#ffffff"
    And the pixel at 57, 50 of the window is "#ffffff"
    And the pixel at 50, 30 of the window is "#000000"
    And the pixel at 63, 50 of the window is "#000000"

  Scenario: A line stretched three times as wide is three times as thick across
    A 20 by 20 square outlined 4 wide, on a layer scaled to 300 % across
    and 100 % down: its sides are 12 wide, from 14 to 26, and its top and
    bottom stay 4 thick, from 38 to 42.

    Given the text file "stroke-stretched.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,
      "ks":{"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[300,100]}},"shapes":[
      {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[20,20]},"r":{"a":0,"k":0}},
      {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":4},"lc":2,"lj":1,"ml":4}
      ]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "stroke-stretched.json"; autoPlay: false }
      }
      """
    Then the pixel at 15, 50 of the window is "#ffffff"
    And the pixel at 50, 39 of the window is "#ffffff"
    And the pixel at 50, 37 of the window is "#000000"
    And the pixel at 50, 50 of the window is "#000000"

  Scenario: A colour fading out still turns into the next colour
    Red fades into blue across the square while the opacity falls from
    whole to none. Halfway the colour is half red and half blue, at half
    opacity: a dark purple over black, not a dark red.

    Given the text file "gradient-fade.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
      {"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0}},
      {"ty":"gf","t":1,"s":{"a":0,"k":[0,50]},"e":{"a":0,"k":[100,50]},"o":{"a":0,"k":100},
      "g":{"p":2,"k":{"a":0,"k":[0,1,0,0, 1,0,0,1, 0,1, 1,0]}}}
      ]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "gradient-fade.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is within 6 of "#400040"
