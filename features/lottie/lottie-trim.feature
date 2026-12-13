# Sources:
#   https://lottie.github.io/lottie-spec/1.0.1/specs/shapes/#trim-path
#   https://lottie.github.io/lottie-spec/1.0.1/specs/shapes/#shapes
#   https://lottiefiles.github.io/lottie-docs/shapes/#trim-path
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A trim path cuts every shape before it
  A trim path keeps a stretch of the shapes before it in its group, those
  of the groups before it there included, and every stroke draws them as
  they are cut, whether it comes before the trim or after it. Each shape
  is cut on its own, or all of them as one long path in their order.

  Every file here is 100 by 100 and the window behind it is black. Each
  line runs from x 10 to x 90 and is stroked 10 wide with flat ends.

  Scenario: A trim after a group cuts the stroke inside it
    Given the text file "trim-group.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
      {"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":false,"v":[[10,50],[90,50]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}},
      {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":10},"lc":1,"lj":1},
      {"ty":"tr"}]},
      {"ty":"tm","s":{"a":0,"k":0},"e":{"a":0,"k":50},"o":{"a":0,"k":0},"m":1}
      ]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "trim-group.json"; autoPlay: false }
      }
      """
    Then the pixel at 30, 50 of the window is "#ffffff"
    And the pixel at 70, 50 of the window is "#000000"

  Scenario: A trim after a stroke still cuts what it draws
    Given the text file "trim-after-stroke.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
      {"ty":"sh","ks":{"a":0,"k":{"c":false,"v":[[10,50],[90,50]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}},
      {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":10},"lc":1,"lj":1},
      {"ty":"tm","s":{"a":0,"k":50},"e":{"a":0,"k":100},"o":{"a":0,"k":0},"m":1}
      ]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "trim-after-stroke.json"; autoPlay: false }
      }
      """
    Then the pixel at 30, 50 of the window is "#000000"
    And the pixel at 70, 50 of the window is "#ffffff"

  Scenario: A simultaneous trim cuts each group's line on its own
    Given the text file "trim-simultaneously.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
      {"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":false,"v":[[10,30],[90,30]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}},
      {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":10},"lc":1,"lj":1},
      {"ty":"tr"}]},
      {"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":false,"v":[[10,70],[90,70]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}},
      {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":10},"lc":1,"lj":1},
      {"ty":"tr"}]},
      {"ty":"tm","s":{"a":0,"k":0},"e":{"a":0,"k":50},"o":{"a":0,"k":0},"m":1}
      ]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "trim-simultaneously.json"; autoPlay: false }
      }
      """
    Then the pixel at 30, 30 of the window is "#ffffff"
    And the pixel at 70, 30 of the window is "#000000"
    And the pixel at 30, 70 of the window is "#ffffff"
    And the pixel at 70, 70 of the window is "#000000"

  # Qt cuts each line on its own from 25 % to 75 % when the trim runs
  # them as one path (m 2). The Lottie format and the After Effects
  # pictures of the conformance corpus run them in their order.
  @qt-diverges
  Scenario: A sequential trim runs the groups' lines as one path
    # The two lines are 160 long together: 25 % to 75 % is the second
    # half of the first line and the first half of the second.
    Given the text file "trim-sequentially.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
      {"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":false,"v":[[10,30],[90,30]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}},
      {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":10},"lc":1,"lj":1},
      {"ty":"tr"}]},
      {"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":false,"v":[[10,70],[90,70]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}},
      {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":10},"lc":1,"lj":1},
      {"ty":"tr"}]},
      {"ty":"tm","s":{"a":0,"k":25},"e":{"a":0,"k":75},"o":{"a":0,"k":0},"m":2}
      ]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "trim-sequentially.json"; autoPlay: false }
      }
      """
    Then the pixel at 30, 30 of the window is "#000000"
    And the pixel at 70, 30 of the window is "#ffffff"
    And the pixel at 30, 70 of the window is "#ffffff"
    And the pixel at 70, 70 of the window is "#000000"

  # Qt cuts each line on its own here too. ThorVG measures as Ljós does.
  @qt-diverges
  Scenario: A sequential trim adds the lengths as the trim's group sees them
    # The second line is 40 long in its group, which scales it 2 times:
    # 80 to the trim, after the first line's 20. Half of the 100 is the
    # first line whole and the second from x 10 to x 40.
    Given the text file "trim-sequentially-scaled.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
      {"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":false,"v":[[10,20],[30,20]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}},
      {"ty":"tr"}]},
      {"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":false,"v":[[5,40],[45,40]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}},
      {"ty":"tr","s":{"a":0,"k":[200,200]}}]},
      {"ty":"tm","s":{"a":0,"k":0},"e":{"a":0,"k":50},"o":{"a":0,"k":0},"m":2},
      {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":10},"lc":1,"lj":1}
      ]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "trim-sequentially-scaled.json"; autoPlay: false }
      }
      """
    Then the pixel at 25, 20 of the window is "#ffffff"
    And the pixel at 35, 80 of the window is "#ffffff"
    And the pixel at 45, 80 of the window is "#000000"

  Scenario: A rectangle is cut from its top right corner, clockwise
    # The square's sides are 80 and its outline 320 long. The first
    # quarter of it is the right side, from the top right corner down.
    Given the text file "trim-rectangle.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
      {"ty":"rc","p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[80,80]},"r":{"a":0,"k":0}},
      {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":10},"lc":1,"lj":1},
      {"ty":"tm","s":{"a":0,"k":0},"e":{"a":0,"k":25},"o":{"a":0,"k":0},"m":1}
      ]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation { source: "trim-rectangle.json"; autoPlay: false }
      }
      """
    Then the pixel at 90, 50 of the window is "#ffffff"
    And the pixel at 50, 10 of the window is "#000000"
    And the pixel at 10, 50 of the window is "#000000"
