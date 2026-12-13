# Sources:
#   https://lottie.github.io/lottie-spec/1.0.1/specs/layers/#layer (st, sr)
#   https://lottie.github.io/lottie-spec/1.0.1/specs/layers/#precomposition-layer (tm)
#   https://lottiefiles.github.io/lottie-docs/layers/#precomposition-layer
#   https://github.com/airbnb/lottie-web (5.13.0, the pictures these were checked against)
# The ball on HAL-C2's dashboard cat has `st: -1`: read on the layer's own
# keyframes, that start time put the ball a step ahead of lottie-web's and
# ThorVG's.
# Held against lottie-web's and ThorVG's pictures and the format, not against Qt.

@ljos-only
Feature: A layer's start time moves what a precomposition shows
  A layer's start time (`st`) and stretch (`sr`) say where the time inside
  a precomposition starts and how fast it runs. A layer's own keyframes,
  its transform and its shapes, are on the time of the composition it sits
  in, whatever its start time.

  A time remap (`tm`) replaces both: it says, in seconds, which moment of
  the inside is shown, and it runs on the outer time unstretched.

  Each file is 100 by 100, keyed ten times a second, and the window behind
  it is black. A white bar 10 wide slides from x 0 at time zero to x 100
  at one second.

  Scenario: A layer's own keyframes do not follow its start time
    Given the text file "own-time.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":-3,"sr":2,"ks":{"p":{"a":1,"k":[{"t":0,"s":[0,0],"i":{"x":1,"y":1},"o":{"x":0,"y":0}},{"t":10,"s":[100,0]}]}},"shapes":[{"ty":"rc","p":{"a":0,"k":[5,50]},"s":{"a":0,"k":[10,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}
      ]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { objectName: "anim"; source: "own-time.json"; autoPlay: false }
      }
      """
    When the method "gotoAndStop" of "anim" is called with 5
    Then the pixel at 55, 50 of the window is "#ffffff"
    And the pixel at 85, 50 of the window is "#000000"

  # At 0.8 s the inside is at (0.8 - 0.2) / 2 = 0.3 s: the bar is at x 30.
  Scenario: A precomposition's start time and stretch move what is inside it
    Given the text file "precomp-time.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,
      "assets":[{"id":"inside","layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{"p":{"a":1,"k":[{"t":0,"s":[0,0],"i":{"x":1,"y":1},"o":{"x":0,"y":0}},{"t":10,"s":[100,0]}]}},"shapes":[{"ty":"rc","p":{"a":0,"k":[5,50]},"s":{"a":0,"k":[10,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}],
      "layers":[{"ty":0,"ind":1,"refId":"inside","ip":0,"op":10,"st":2,"sr":2,"w":100,"h":100,"ks":{}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { objectName: "anim"; source: "precomp-time.json"; autoPlay: false }
      }
      """
    When the method "gotoAndStop" of "anim" is called with 8
    Then the pixel at 35, 50 of the window is "#ffffff"
    And the pixel at 85, 50 of the window is "#000000"

  # The remap runs from 0 s to 1 s over the first second: at 0.5 s it shows
  # the inside at 0.5 s, the bar at x 50, whatever the stretch (lottie-web
  # 5.13.0's reading; the format's 1.0.1 spec would stretch it to 0.25 s).
  Scenario: A time remap is read on the outer time, unstretched
    Given the text file "remap-stretch.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,
      "assets":[{"id":"inside","layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{"p":{"a":1,"k":[{"t":0,"s":[0,0],"i":{"x":1,"y":1},"o":{"x":0,"y":0}},{"t":10,"s":[100,0]}]}},"shapes":[{"ty":"rc","p":{"a":0,"k":[5,50]},"s":{"a":0,"k":[10,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}],
      "layers":[{"ty":0,"ind":1,"refId":"inside","ip":0,"op":10,"st":0,"sr":2,"w":100,"h":100,"ks":{},"tm":{"a":1,"k":[{"t":0,"s":[0],"i":{"x":[1],"y":[1]},"o":{"x":[0],"y":[0]}},{"t":10,"s":[1]}]}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { objectName: "anim"; source: "remap-stretch.json"; autoPlay: false }
      }
      """
    When the method "gotoAndStop" of "anim" is called with 5
    Then the pixel at 55, 50 of the window is "#ffffff"
    And the pixel at 30, 50 of the window is "#000000"

  # The remap reaches 1 s, the precomposition's end, at 0.8 s and holds:
  # there it shows the inside a tenth of a second before its end, the bar
  # at x 90, as lottie-web does, not nothing.
  Scenario: A time remap held at the precomposition's end shows its last moment
    Given the text file "remap-end.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,
      "assets":[{"id":"inside","layers":[
      {"ty":4,"ind":1,"ip":0,"op":10,"st":0,"ks":{"p":{"a":1,"k":[{"t":0,"s":[0,0],"i":{"x":1,"y":1},"o":{"x":0,"y":0}},{"t":10,"s":[100,0]}]}},"shapes":[{"ty":"rc","p":{"a":0,"k":[5,50]},"s":{"a":0,"k":[10,100]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}],
      "layers":[{"ty":0,"ind":1,"refId":"inside","ip":0,"op":10,"st":0,"w":100,"h":100,"ks":{},"tm":{"a":1,"k":[{"t":0,"s":[0],"i":{"x":[1],"y":[1]},"o":{"x":[0],"y":[0]}},{"t":8,"s":[1]}]}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { objectName: "anim"; source: "remap-end.json"; autoPlay: false }
      }
      """
    When the method "gotoAndStop" of "anim" is called with 9
    Then the pixel at 95, 50 of the window is "#ffffff"
    And the pixel at 50, 50 of the window is "#000000"
