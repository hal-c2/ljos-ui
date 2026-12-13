# Sources:
#   https://lottie.github.io/lottie-spec/1.0.1/specs/layers/#text-layer
#   https://lottie.github.io/lottie-spec/1.0.1/specs/text/
#   https://lottiefiles.github.io/lottie-docs/text/
#   https://github.com/airbnb/lottie-web (MIT): player/js/utils/text,
#   how lottie-web lays text out and applies its animators
# Qt's lottieqt draws no text layers, so these are Ljós's own.

@ljos-only
Feature: Text layers are laid out and drawn
  A text layer shows the document in force at its time: each character
  drawn as its glyph, from the file's own glyphs (`chars`) when it
  carries them, else from the font the file names, at the document's
  size, one after the other by its advance and the tracking. Lines break
  at a line break or where a paragraph box wraps them, a line height
  apart, and are aligned as the document's justification says.
  Animators move, scale, colour and hide the characters their range
  selectors pick, each by its share.

  Every file here is 100 by 100 and the window behind it is black. The
  file's glyph "a" is a square 50 wide and 50 high on the baseline, with
  an advance of 60, and its space has an advance of 30; at the size most
  documents here use, 20, a letter is a 10 by 10 square and the next one
  starts 12 further on. Most layers have their origin at 10, 50.
  Scenario: A character is drawn as its glyph from the file, in the document's fill
    Given the text file "text-glyph.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":40,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,0,0]},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-glyph.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 20, 40 of the window is "#ff0000"
    And the pixel at 40, 40 of the window is "#000000"

  Scenario: A character without a glyph in the file is drawn from a font
    Given the text file "text-font.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Sans","fFamily":"sans-serif","fStyle":"Regular"}]},"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[50,90]}},"t":{"d":{"k":[{"s":{"t":"I","f":"Sans","s":100,"j":2,"tr":0,"lh":24,"ls":0,"fc":[1,1,1]},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-font.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 50, 60 of the window is not "#000000"
    And the pixel at 10, 60 of the window is "#000000"

  Scenario: A file with glyphs of its own draws no character it lacks, and gives it no room
    Given the text file "text-missing-glyph.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"aWa","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,0,0]},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-missing-glyph.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 27, 45 of the window is "#ff0000"
    And the pixel at 39, 45 of the window is "#000000"

  Scenario: Characters follow each other by their advance and the tracking
    Given the text file "text-tracking.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"aa","f":"Box","s":20,"j":0,"tr":500,"lh":24,"ls":0,"fc":[1,1,1]},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-tracking.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 37, 45 of the window is "#ffffff"
    And the pixel at 27, 45 of the window is "#000000"

  Scenario: Right justified text ends at the layer's origin
    Given the text file "text-right.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[90,50]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":20,"j":1,"tr":0,"lh":24,"ls":0,"fc":[1,1,1]},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-right.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 83, 45 of the window is "#ffffff"
    And the pixel at 15, 45 of the window is "#000000"

  Scenario: Centred text is centred on the layer's origin
    Given the text file "text-centre.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[50,50]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":20,"j":2,"tr":0,"lh":24,"ls":0,"fc":[1,1,1]},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-centre.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 49, 45 of the window is "#ffffff"
    And the pixel at 57, 45 of the window is "#000000"

  Scenario: A line break starts the next line a line height lower
    Given the text file "text-lines.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,40]}},"t":{"d":{"k":[{"s":{"t":"a\ra","f":"Box","s":20,"j":0,"tr":0,"lh":30,"ls":0,"fc":[1,1,1]},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-lines.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 15, 65 of the window is "#ffffff"
    And the pixel at 15, 52 of the window is "#000000"

  Scenario: A baseline shift raises the letters
    Given the text file "text-baseline.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":10,"fc":[1,1,1]},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-baseline.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 15, 35 of the window is "#ffffff"
    And the pixel at 15, 45 of the window is "#000000"

  Scenario: All caps draws each letter's capital
    Given the text file "text-caps.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"A","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,1,1],"ca":1},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-caps.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 15, 45 of the window is "#ffffff"

  Scenario: A paragraph box wraps lines at a space
    Given the text file "text-box.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,10]}},"t":{"d":{"k":[{"s":{"t":"aa aa","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,1,1],"sz":[30,100],"ps":[0,0]},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-box.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 15, 45 of the window is "#ffffff"
    And the pixel at 50, 20 of the window is "#000000"

  Scenario: A document keyframe holds until the next one
    Given the text file "text-keyframes.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,0,0]},"t":0},{"s":{"t":"a","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[0,1,0]},"t":5}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-keyframes.json"
            autoPlay: false
            onStatusChanged: if (status === LottieAnimation.Ready) gotoAndStop(6)
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 15, 45 of the window is "#00ff00"

  Scenario: A stroke is drawn under the fill
    Given the text file "text-stroke-under.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":40,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,0,0],"sc":[0,1,0],"sw":4},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-stroke-under.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 11, 40 of the window is "#ff0000"
    And the pixel at 9, 40 of the window is "#00ff00"

  Scenario: A stroke over the fill hides its edge
    Given the text file "text-stroke-over.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":40,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,0,0],"sc":[0,1,0],"sw":4,"of":true},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-stroke-over.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 11, 40 of the window is "#00ff00"
    And the pixel at 20, 40 of the window is "#ff0000"

  Scenario: A stroke turns its corners round unless the file asks for mitres
    Given the text file "text-stroke-join.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[20,50]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":40,"j":0,"tr":0,"lh":24,"ls":0,"sc":[0,1,0],"sw":20},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}},{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[60,50]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":40,"j":0,"tr":0,"lh":24,"ls":0,"sc":[0,1,0],"sw":20,"lj":1},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-stroke-join.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 11, 21 of the window is "#000000"
    And the pixel at 51, 21 of the window is "#00ff00"

  Scenario: An animator moves only the letters its range selects
    Given the text file "text-animator-position.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"aa","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,1,1]},"t":0}]},"a":[{"nm":"Animator","s":{"t":0,"r":1,"b":1,"sh":1,"s":{"a":0,"k":0},"e":{"a":0,"k":50},"o":{"a":0,"k":0},"a":{"a":0,"k":100}},"a":{"p":{"a":0,"k":[0,-20]}}}],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-animator-position.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 15, 25 of the window is "#ffffff"
    And the pixel at 15, 45 of the window is "#000000"
    And the pixel at 27, 45 of the window is "#ffffff"

  Scenario: An animator colours the letters it selects
    Given the text file "text-animator-fill.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,1,1]},"t":0}]},"a":[{"nm":"Animator","s":{"t":0,"r":1,"b":1,"sh":1,"s":{"a":0,"k":0},"e":{"a":0,"k":100},"o":{"a":0,"k":0},"a":{"a":0,"k":100}},"a":{"fc":{"a":0,"k":[0,0,1,1]}}}],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-animator-fill.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 15, 45 of the window is "#0000ff"

  Scenario: A selector based on words hides the first word
    Given the text file "text-animator-words.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"aa aa","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,1,1]},"t":0}]},"a":[{"nm":"Animator","s":{"t":0,"r":1,"b":3,"sh":1,"s":{"a":0,"k":0},"e":{"a":0,"k":50},"o":{"a":0,"k":0},"a":{"a":0,"k":100}},"a":{"o":{"a":0,"k":0}}}],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-animator-words.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 15, 45 of the window is "#000000"
    And the pixel at 45, 45 of the window is "#ffffff"

  Scenario: An animator scales a letter about its middle on the baseline
    Given the text file "text-animator-scale.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,1,1]},"t":0}]},"a":[{"nm":"Animator","s":{"t":0,"r":1,"b":1,"sh":1,"s":{"a":0,"k":0},"e":{"a":0,"k":100},"o":{"a":0,"k":0},"a":{"a":0,"k":100}},"a":{"s":{"a":0,"k":[200,200]}}}],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-animator-scale.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 22, 35 of the window is "#ffffff"
    And the pixel at 6, 45 of the window is "#ffffff"

  Scenario: Grouped as a whole, the letters scale about the middle of the text
    The two lines' letters stand at 10 to 32 across, on baselines at 50
    and 74; grouped as a whole (`m.g` 4) they are doubled about 22, 62,
    where grouped by line the first line would stay on its baseline.
    Given the text file "text-grouping-all.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"aa\ra","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,1,1]},"t":0}]},"a":[{"nm":"Animator","s":{"t":0,"r":1,"b":1,"sh":1,"s":{"a":0,"k":0},"e":{"a":0,"k":100},"o":{"a":0,"k":0},"a":{"a":0,"k":100}},"a":{"s":{"a":0,"k":[200,200]}}}],"m":{"a":{"a":0,"k":[0,0]},"g":4},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-grouping-all.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 30, 22 of the window is "#ffffff"
    And the pixel at 30, 45 of the window is "#000000"
    And the pixel at 10, 80 of the window is "#ffffff"
    And the pixel at 22, 60 of the window is "#000000"

  Scenario: A ramp selector moves the letters by how far along they are
    Given the text file "text-animator-ramp.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"aaa","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,1,1]},"t":0}]},"a":[{"nm":"Animator","s":{"t":0,"r":1,"b":1,"sh":2,"s":{"a":0,"k":0},"e":{"a":0,"k":100},"o":{"a":0,"k":0},"a":{"a":0,"k":100}},"a":{"p":{"a":0,"k":[0,-20]}}}],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-animator-ramp.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 15, 38 of the window is "#ffffff"
    And the pixel at 39, 25 of the window is "#ffffff"
    And the pixel at 39, 45 of the window is "#000000"

  Scenario: Text on a path starts at the path's first margin
    Given the text file "text-path.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[0,0]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,1,1]},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{"m":0,"f":{"a":0,"k":40},"l":{"a":0,"k":0},"r":{"a":0,"k":0},"a":{"a":0,"k":0},"p":{"a":0,"k":1}}},"masksProperties":[{"mode":"n","inv":false,"pt":{"a":0,"k":{"c":false,"v":[[10,30],[90,30]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}},"o":{"a":0,"k":100}}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-path.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 55, 25 of the window is "#ffffff"
    And the pixel at 15, 45 of the window is "#000000"

  Scenario: A document keyframe counts in the composition's time, whatever the layer's start
    Given the text file "text-start-time.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":5,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,0,0]},"t":0},{"s":{"t":"a","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[0,1,0]},"t":5}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-start-time.json"
            autoPlay: false
            onStatusChanged: if (status === LottieAnimation.Ready) gotoAndStop(6)
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 15, 45 of the window is "#00ff00"

  Scenario: Text on a closed path goes round again past its end
    Given the text file "text-path-closed.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","data":{"shapes":[{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,"v":[[0,-50],[50,-50],[50,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}]}]}},{"ch":" ","size":100,"style":"Regular","w":30,"fFamily":"Box","data":{"shapes":[]}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[0,0]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,1,1]},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{"m":0,"f":{"a":0,"k":290},"l":{"a":0,"k":0},"r":{"a":0,"k":0},"a":{"a":0,"k":0},"p":{"a":0,"k":1}}},"masksProperties":[{"mode":"n","inv":false,"pt":{"a":0,"k":{"c":true,"v":[[10,30],[90,30],[90,90],[10,90]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}},"o":{"a":0,"k":100}}]}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-path-closed.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 25, 25 of the window is "#ffffff"
    And the pixel at 9, 9 of the window is "#000000"

  Scenario: A glyph that is a composition is drawn as it, in its own colours
    Given the text file "text-glyph-composition.json":
      """
      {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"assets":[{"id":"glyph","layers":[{"ty":1,"sc":"#00ff00","sw":50,"sh":50,"ip":0,"op":10,"st":0,"ks":{}}]}],"fonts":{"list":[{"fName":"Box","fFamily":"Box","fStyle":"Regular","ascent":75}]},"chars":[{"ch":"a","size":100,"style":"Regular","w":60,"fFamily":"Box","t":1,"data":{"refId":"glyph","ip":0,"op":99999,"st":0,"sr":1,"ks":{"p":{"a":0,"k":[0,-50]}}}}],"layers":[{"ty":5,"ip":0,"op":10,"st":0,"ks":{"p":{"a":0,"k":[10,50]}},"t":{"d":{"k":[{"s":{"t":"a","f":"Box","s":20,"j":0,"tr":0,"lh":24,"ls":0,"fc":[1,0,0]},"t":0}]},"a":[],"m":{"a":{"a":0,"k":[0,0]},"g":1},"p":{}}}]}
      """
    And the QML:
      """qml
      import QtQuick
      import Qt.labs.lottieqt
      Item {
        width: 100; height: 100
        LottieAnimation {
            source: "text-glyph-composition.json"
            autoPlay: false
        }
      }
      """
    When 100 milliseconds pass
    Then the pixel at 15, 45 of the window is "#00ff00"
    And the pixel at 25, 45 of the window is "#000000"
