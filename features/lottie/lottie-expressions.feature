# Sources:
#   https://lottiefiles.github.io/lottie-docs/expressions/ (where `x` sits, `$bm_rt`)
#   https://lottie.github.io/lottie-spec/1.0.1/specs/properties/ (keyframes, easing)
#   Adobe After Effects expression language reference: loopIn, loopOut,
#   valueAtTime, thisComp.layer(), effect(), toComp, pointOnPath
#   docs/ARCHITECTURE.md section 7.7 (Lottie)
# Qt's Lottie player evaluates no expressions: it draws each property's own
# value. lottie-web and ThorVG run them, and the pictures this crate is held
# against are theirs.

@ljos-only
Feature: A property's expression decides its value
  A Lottie property can carry an After Effects expression (`x`), JavaScript
  whose result replaces the property's own value at each frame. The loops
  After Effects writes most (`loopOut` and `loopIn`, as `cycle`, `pingpong`,
  `offset` and `continue`) repeat the property's own keyframes, and are
  drawn exactly, with or without a JavaScript engine. Any other expression
  runs on QuickJS, against the composition's layers, effects, masks and
  paths, once the file is read. An expression that fails, or does not end
  in time, leaves its property with its own value, and the file still plays.

  Every file here is 100 by 100 at ten frames a second, and the window
  behind it is black. A white square 10 wide stands for the property: its
  layer's position is its centre. Its keyframes are linear.

  Rule: A loop repeats the keyframes after the last key or before the first

    Scenario: A cycle starts the keyframes again after the last
      Given the text file "cycle.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{
        "p":{"a":1,"k":[{"t":0,"s":[10,50],"o":{"x":[0],"y":[0]},"i":{"x":[1],"y":[1]}},{"t":10,"s":[40,50]}],
        "x":"var $bm_rt;\n$bm_rt = loopOut('cycle');"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { objectName: "anim"; source: "cycle.json"; autoPlay: false }
        }
        """
      When the method "gotoAndStop" of "anim" is called with 13
      Then the pixel at 19, 50 of the window is "#ffffff"
      And the pixel at 40, 50 of the window is "#000000"

    Scenario: A ping-pong plays the keyframes backwards after the last
      Given the text file "pingpong.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{
        "p":{"a":1,"k":[{"t":0,"s":[10,50],"o":{"x":[0],"y":[0]},"i":{"x":[1],"y":[1]}},{"t":10,"s":[40,50]}],
        "x":"var $bm_rt;\n$bm_rt = loopOut('pingpong');"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { objectName: "anim"; source: "pingpong.json"; autoPlay: false }
        }
        """
      When the method "gotoAndStop" of "anim" is called with 13
      Then the pixel at 31, 50 of the window is "#ffffff"
      And the pixel at 19, 50 of the window is "#000000"
      And the pixel at 40, 50 of the window is "#000000"

    Scenario: An offset loop starts again from where the last cycle ended
      Given the text file "offset.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{
        "p":{"a":1,"k":[{"t":0,"s":[10,50],"o":{"x":[0],"y":[0]},"i":{"x":[1],"y":[1]}},{"t":10,"s":[40,50]}],
        "x":"var $bm_rt;\n$bm_rt = loopOut('offset');"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { objectName: "anim"; source: "offset.json"; autoPlay: false }
        }
        """
      When the method "gotoAndStop" of "anim" is called with 13
      Then the pixel at 49, 50 of the window is "#ffffff"
      And the pixel at 19, 50 of the window is "#000000"
      And the pixel at 40, 50 of the window is "#000000"

    Scenario: Continuing goes on at the speed the last key arrived with
      Given the text file "continue.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{
        "p":{"a":1,"k":[{"t":0,"s":[10,50],"o":{"x":[0],"y":[0]},"i":{"x":[1],"y":[1]}},
        {"t":5,"s":[40,50],"o":{"x":[0],"y":[0]},"i":{"x":[1],"y":[1]}},{"t":10,"s":[50,50]}],
        "x":"var $bm_rt;\n$bm_rt = loopOut('continue');"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { objectName: "anim"; source: "continue.json"; autoPlay: false }
        }
        """
      When the method "gotoAndStop" of "anim" is called with 15
      Then the pixel at 60, 50 of the window is "#ffffff"
      And the pixel at 50, 50 of the window is "#000000"

    Scenario: A loop of the last keyframes alone repeats only those
      Given the text file "last-keys.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{
        "p":{"a":1,"k":[{"t":0,"s":[10,50],"o":{"x":[0],"y":[0]},"i":{"x":[1],"y":[1]}},
        {"t":5,"s":[40,50],"o":{"x":[0],"y":[0]},"i":{"x":[1],"y":[1]}},{"t":10,"s":[70,50]}],
        "x":"var $bm_rt;\n$bm_rt = loopOut('cycle', 1);"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { objectName: "anim"; source: "last-keys.json"; autoPlay: false }
        }
        """
      When the method "gotoAndStop" of "anim" is called with 13
      Then the pixel at 58, 50 of the window is "#ffffff"
      And the pixel at 28, 50 of the window is "#000000"

    Scenario: A loop in repeats the keyframes before the first
      Given the text file "loop-in.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{
        "p":{"a":1,"k":[{"t":10,"s":[10,50],"o":{"x":[0],"y":[0]},"i":{"x":[1],"y":[1]}},{"t":20,"s":[40,50]}],
        "x":"var $bm_rt;\n$bm_rt = loopIn('cycle');"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { objectName: "anim"; source: "loop-in.json"; autoPlay: false }
        }
        """
      When the method "gotoAndStop" of "anim" is called with 3
      Then the pixel at 19, 50 of the window is "#ffffff"
      And the pixel at 10, 50 of the window is "#000000"

    Scenario: A loop of the last seconds repeats the keyframes in them
      Given the text file "last-seconds.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{
        "p":{"a":1,"k":[{"t":0,"s":[10,50],"o":{"x":[0],"y":[0]},"i":{"x":[1],"y":[1]}},
        {"t":5,"s":[40,50],"o":{"x":[0],"y":[0]},"i":{"x":[1],"y":[1]}},
        {"t":10,"s":[70,50]}],
        "x":"var $bm_rt;\n$bm_rt = loopOutDuration('cycle', 0.5);"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { objectName: "anim"; source: "last-seconds.json"; autoPlay: false }
        }
        """
      When the method "gotoAndStop" of "anim" is called with 13
      Then the pixel at 58, 50 of the window is "#ffffff"
      And the pixel at 28, 50 of the window is "#000000"

    Scenario: A loop of the first seconds repeats the keyframes in them before the first
      Given the text file "first-seconds.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{
        "p":{"a":1,"k":[{"t":10,"s":[10,50],"o":{"x":[0],"y":[0]},"i":{"x":[1],"y":[1]}},
        {"t":15,"s":[40,50],"o":{"x":[0],"y":[0]},"i":{"x":[1],"y":[1]}},
        {"t":20,"s":[70,50]}],
        "x":"var $bm_rt;\n$bm_rt = loopInDuration('cycle', 0.5);"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { objectName: "anim"; source: "first-seconds.json"; autoPlay: false }
        }
        """
      When the method "gotoAndStop" of "anim" is called with 7
      Then the pixel at 22, 50 of the window is "#ffffff"
      And the pixel at 52, 50 of the window is "#000000"

    Scenario: A loop of seconds that end between two keys repeats from that time
      Given the text file "between-keys.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{
        "p":{"a":1,"k":[{"t":0,"s":[10,50],"o":{"x":[0],"y":[0]},"i":{"x":[1],"y":[1]}},
        {"t":10,"s":[40,50]}],
        "x":"var $bm_rt;\n$bm_rt = loopOutDuration('cycle', 0.5);"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { objectName: "anim"; source: "between-keys.json"; autoPlay: false }
        }
        """
      When the method "gotoAndStop" of "anim" is called with 13
      Then the pixel at 34, 50 of the window is "#ffffff"
      And the pixel at 19, 50 of the window is "#000000"

  Rule: Any other expression runs as JavaScript against the composition

    Scenario: An expression reads the time
      Given the text file "time.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{
        "p":{"a":0,"k":[10,50],"x":"var $bm_rt;\n$bm_rt = [value[0] + time * 60, value[1]];"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { objectName: "anim"; source: "time.json"; autoPlay: false }
        }
        """
      When the method "gotoAndStop" of "anim" is called with 5
      Then the pixel at 40, 50 of the window is "#ffffff"
      And the pixel at 10, 50 of the window is "#000000"

    Scenario: An expression reads its property ahead of time
      Given the text file "ahead.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{
        "p":{"a":1,"k":[{"t":0,"s":[10,50],"o":{"x":[0],"y":[0]},"i":{"x":[1],"y":[1]}},{"t":10,"s":[40,50]}],
        "x":"var $bm_rt;\n$bm_rt = valueAtTime(time + 0.5);"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { objectName: "anim"; source: "ahead.json"; autoPlay: false }
        }
        """
      When the method "gotoAndStop" of "anim" is called with 2
      Then the pixel at 31, 50 of the window is "#ffffff"
      And the pixel at 16, 50 of the window is "#000000"

    Scenario: A fill takes its colour from another layer's effect
      Given the text file "effect-colour.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[
        {"ty":4,"ind":1,"ip":0,"op":40,"st":0,"ks":{"p":{"a":0,"k":[50,50]}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1],"x":"var $bm_rt;\n$bm_rt = thisComp.layer('Palette').effect('Tint')('Color');"},"o":{"a":0,"k":100}}]},
        {"ty":3,"nm":"Palette","ind":2,"ip":0,"op":40,"st":0,"ks":{},"ef":[{"ty":5,"nm":"Tint","mn":"ADBE Color Control",
        "ef":[{"ty":2,"nm":"Color","mn":"ADBE Color Control-0001","v":{"a":0,"k":[1,0,0,1]}}]}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "effect-colour.json"; autoPlay: false }
        }
        """
      Then the pixel at 50, 50 of the window is "#ff0000"

    Scenario: A layer follows a point along another layer's path
      Given the text file "on-path.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[
        {"ty":4,"ind":1,"ip":0,"op":40,"st":0,"ks":{"p":{"a":0,"k":[10,50],
        "x":"var $bm_rt;\nvar track = thisComp.layer('Track');\n$bm_rt = track.toComp(track.content('Line').path.pointOnPath(0.5));"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]},
        {"ty":4,"nm":"Track","ind":2,"ip":0,"op":40,"st":0,"ks":{"p":{"a":0,"k":[0,20]}},"shapes":[
        {"ty":"sh","nm":"Line","ks":{"a":0,"k":{"c":false,"v":[[10,30],[90,30]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "on-path.json"; autoPlay: false }
        }
        """
      Then the pixel at 50, 50 of the window is "#ffffff"
      And the pixel at 10, 50 of the window is "#000000"

    Scenario: An expression that fails leaves the property its own value
      Given the text file "fails.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{
        "p":{"a":0,"k":[30,50],"x":"var $bm_rt;\n$bm_rt = thisComp.layer('Nowhere').transform.position;"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "fails.json"; autoPlay: false }
        }
        """
      Then the pixel at 30, 50 of the window is "#ffffff"
      And the log has an info matching "expression.*Nowhere"

    Scenario: A random number seeded to be timeless is the same at every time
      Given the text file "timeless.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[
        {"ty":4,"ind":1,"ip":0,"op":40,"st":0,"ks":{"p":{"a":0,"k":[30,50],
        "x":"var $bm_rt;\nvar o = thisComp.layer('Dice').transform.opacity;\n$bm_rt = [o.valueAtTime(0) == o.valueAtTime(1) ? 50 : 10, 50];"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]},
        {"ty":3,"nm":"Dice","ind":2,"ip":0,"op":40,"st":0,"ks":{"o":{"a":0,"k":100,
        "x":"var $bm_rt;\nseedRandom(4, true);\n$bm_rt = random() * 100;"}}}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "timeless.json"; autoPlay: false }
        }
        """
      Then the pixel at 50, 50 of the window is "#ffffff"
      And the pixel at 10, 50 of the window is "#000000"

    Scenario: A seeded random number still changes with time
      Given the text file "seeded.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[
        {"ty":4,"ind":1,"ip":0,"op":40,"st":0,"ks":{"p":{"a":0,"k":[30,50],
        "x":"var $bm_rt;\nvar o = thisComp.layer('Dice').transform.opacity;\n$bm_rt = [o.valueAtTime(0) == o.valueAtTime(1) ? 50 : 10, 50];"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]},
        {"ty":3,"nm":"Dice","ind":2,"ip":0,"op":40,"st":0,"ks":{"o":{"a":0,"k":100,
        "x":"var $bm_rt;\nseedRandom(4);\n$bm_rt = random() * 100;"}}}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "seeded.json"; autoPlay: false }
        }
        """
      Then the pixel at 10, 50 of the window is "#ffffff"
      And the pixel at 50, 50 of the window is "#000000"

    Scenario: Another seed gives another wiggle
      Given the text file "wiggle-seed.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{
        "p":{"a":0,"k":[30,50],"x":"var $bm_rt;\nseedRandom(1);\nvar a = wiggle(2, 30);\nseedRandom(2);\nvar b = wiggle(2, 30);\n$bm_rt = [a[0] != b[0] ? 50 : 10, 50];"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "wiggle-seed.json"; autoPlay: false }
        }
        """
      Then the pixel at 50, 50 of the window is "#ffffff"
      And the pixel at 10, 50 of the window is "#000000"
      And the pixel at 30, 50 of the window is "#000000"

    Scenario: An expression draws a path that moves
      Given the text file "moving-path.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{},"shapes":[
        {"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[5,45],[15,45],[15,55],[5,55]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]},
        "x":"var $bm_rt;\nvar x = 10 + time * 60;\n$bm_rt = createPath([[x - 5, 45], [x + 5, 45], [x + 5, 55], [x - 5, 55]], [], [], true);"}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { objectName: "anim"; source: "moving-path.json"; autoPlay: false }
        }
        """
      When the method "gotoAndStop" of "anim" is called with 5
      Then the pixel at 40, 50 of the window is "#ffffff"
      And the pixel at 10, 50 of the window is "#000000"

    Scenario: An expression on a text document is refused and the file still plays
      Given the text file "text-document.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[
        {"ty":4,"ind":1,"ip":0,"op":40,"st":0,"ks":{"p":{"a":0,"k":[30,50]}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]},
        {"ty":5,"nm":"Label","ind":2,"ip":0,"op":40,"st":0,"ks":{},"t":{
        "d":{"k":[{"s":{"t":"hi","s":10,"f":"Sans","fc":[1,1,1]},"t":0}],"x":"var $bm_rt;\n$bm_rt = 'bye';"},
        "p":{},"m":{},"a":[]}}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "text-document.json"; autoPlay: false }
        }
        """
      Then the pixel at 30, 50 of the window is "#ffffff"
      And the log has an info matching "Label.*not a number, a list or a path"

    Scenario: An expression that never ends is stopped and the file still plays
      Given the text file "endless.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":40,"st":0,"ks":{
        "p":{"a":0,"k":[30,50],"x":"var $bm_rt;\nwhile (true) {}\n$bm_rt = [80, 50];"}},"shapes":[
        {"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100}}]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { objectName: "anim"; source: "endless.json"; autoPlay: false }
        }
        """
      Then the property "status" of "anim" is 2
      And the pixel at 30, 50 of the window is "#ffffff"
      And the pixel at 80, 50 of the window is "#000000"
      And the log has an info matching "did not end in time"
