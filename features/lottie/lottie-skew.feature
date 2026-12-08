# Sources:
#   https://lottie.github.io/lottie-spec/1.0.1/specs/concepts/#transform
#   https://lottiefiles.github.io/lottie-docs/concepts/#transform
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A transform skews along its skew axis
  A transform's skew `sk` slants what it moves by that many degrees, and
  its skew axis `sa` turns the direction it slants along: the shape is
  turned back by the axis, slanted across, and turned by the axis again,
  before it is rotated and moved. With an axis of 0 the top of a square
  slides right and its bottom left.

  Every file here is 100 by 100 and the window behind it is black. Each
  square is 40 by 40, filled white, and centred at 50, 50.

  Scenario: A skew with no axis slides the top right and the bottom left
    Given the text file "skew.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[50,50]}},"shapes":[
      {"ty":"gr","it":[{"ty":"rc","d":1,"p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
      {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1},
      {"ty":"tr","p":{"a":0,"k":[0,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"o":{"a":0,"k":100},"sk":{"a":0,"k":45},"sa":{"a":0,"k":0}}]}
      ]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "skew.json"; autoPlay: false }
      }
      """
    Then the pixel at 78, 35 of the window is "#ffffff"
    And the pixel at 20, 35 of the window is "#000000"

  Scenario: A skew along a 45° axis stretches a square from its top to its bottom
    Given the text file "skew-axis.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[50,50]}},"shapes":[
      {"ty":"gr","it":[{"ty":"rc","d":1,"p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
      {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1},
      {"ty":"tr","p":{"a":0,"k":[0,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"o":{"a":0,"k":100},"sk":{"a":0,"k":45},"sa":{"a":0,"k":45}}]}
      ]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "skew-axis.json"; autoPlay: false }
      }
      """
    Then the pixel at 50, 16 of the window is "#ffffff"
    And the pixel at 50, 84 of the window is "#ffffff"
    And the pixel at 82, 50 of the window is "#000000"
    And the pixel at 18, 50 of the window is "#000000"
