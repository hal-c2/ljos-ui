# Sources:
#   https://lottie.github.io/lottie-spec/1.0.1/specs/shapes/#shape-direction
#   https://lottie.github.io/lottie-spec/1.0.1/specs/shapes/#trim-path
#   https://lottiefiles.github.io/lottie-docs/shapes/#shape
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A shape drawn the other way round
  A rectangle, ellipse, path or star with direction 3 is drawn the other
  way round. A non-zero fill counts it against the shapes drawn the usual
  way, so a reversed shape inside one cuts a hole in it, and a trim path
  follows it from its start the other way round. An ellipse starts at its
  top either way.

  Every file here is 100 by 100 and the window behind it is black.

  Scenario: A reversed ellipse inside a rectangle cuts a hole in a non-zero fill
    Given the text file "reversed-hole.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
      {"ty":"rc","d":1,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[80,80]},"r":{"a":0,"k":0}},
      {"ty":"el","d":3,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]}},
      {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
      ]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "reversed-hole.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#000000"
    And the pixel at 20, 20 of the window is "#ffffff"

  Scenario: An ellipse drawn the usual way inside a rectangle is filled over
    Given the text file "forward-no-hole.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
      {"ty":"rc","d":1,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[80,80]},"r":{"a":0,"k":0}},
      {"ty":"el","d":1,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]}},
      {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
      ]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "forward-no-hole.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 50 of the window is "#ffffff"
    And the pixel at 20, 20 of the window is "#ffffff"

  Scenario: A trim follows a reversed ellipse from its top to the left
    Given the text file "reversed-trim.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
      {"ty":"el","d":3,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[60,60]}},
      {"ty":"tm","s":{"a":0,"k":0},"e":{"a":0,"k":25},"o":{"a":0,"k":0},"m":1},
      {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":10},"lc":1,"lj":1}
      ]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "reversed-trim.json"; autoPlay: false }
      }
      """
    Then the pixel at 29, 29 of the window is "#ffffff"
    And the pixel at 71, 29 of the window is "#000000"
