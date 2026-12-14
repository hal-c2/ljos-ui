# Sources:
#   https://lottie.github.io/lottie-spec/1.0.1/specs/shapes/#pucker-bloat
#   https://lottie.github.io/lottie-spec/1.0.1/specs/shapes/#rounded-corners
#   https://lottie.github.io/lottie-spec/1.0.1/specs/shapes/#polystar
#   https://lottiefiles.github.io/lottie-docs/shapes/#modifiers
#   After Effects' pictures of the conformance corpus's shape-modifiers files.
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: Modifiers reshape the shapes before them
  A modifier changes the shapes before it in its group, those of the
  groups before it there included, before any style paints them. Pucker
  and bloat, rounded corners and zig-zag move and add points; an offset
  path grows or shrinks an outline; merge paths makes one outline of
  several; a repeater draws everything before it again, each copy moved
  on and faded. A polystar's roundness bends its sides.

  Every file here is 100 by 100 and the window behind it is black. Shapes
  are filled white, and lines are stroked white 4 wide with flat ends.

  # Qt's Lottie player draws none of these modifiers: the shapes before
  # them are drawn as they are.
  @qt-diverges
  Rule: Pucker and bloat, rounded corners and zig-zag move and add points
    The square of these files runs from 20 to 80 each way.

    # The corners go halfway to the centre, and the edges bulge out past
    # where the square was.
    Scenario: A positive pucker and bloat pulls the corners in and pushes the edges out
      Given the text file "bloat.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[60,60]},"r":{"a":0,"k":0}},
        {"ty":"pb","a":{"a":0,"k":50}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "bloat.json"; autoPlay: false }
        }
        """
      Then the pixel at 50, 15 of the window is "#ffffff"
      And the pixel at 22, 22 of the window is "#000000"
      And the pixel at 50, 50 of the window is "#ffffff"

    Scenario: A negative pucker and bloat pushes the corners out and pulls the edges in
      Given the text file "pucker.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[60,60]},"r":{"a":0,"k":0}},
        {"ty":"pb","a":{"a":0,"k":-50}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "pucker.json"; autoPlay: false }
        }
        """
      Then the pixel at 50, 22 of the window is "#000000"
      And the pixel at 50, 40 of the window is "#ffffff"

    Scenario: Rounded corners round each corner between two straight edges
      Given the text file "round-corners.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[60,60]},"r":{"a":0,"k":0}},
        {"ty":"rd","r":{"a":0,"k":20}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "round-corners.json"; autoPlay: false }
        }
        """
      Then the pixel at 23, 23 of the window is "#000000"
      And the pixel at 30, 30 of the window is "#ffffff"
      And the pixel at 50, 22 of the window is "#ffffff"
      And the pixel at 77, 77 of the window is "#000000"

    # One ridge halfway along: the line runs from 10, 50 up to 50, 30 and down
    # to 90, 50, the ridge to the left of the way the line goes.
    Scenario: A zig-zag bends a line into ridges and leaves its ends
      Given the text file "zig-zag.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"sh","ks":{"a":0,"k":{"c":false,"v":[[10,50],[90,50]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}},
        {"ty":"zz","s":{"a":0,"k":20},"r":{"a":0,"k":1},"pt":{"a":0,"k":1}},
        {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":4},"lc":1,"lj":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "zig-zag.json"; autoPlay: false }
        }
        """
      Then the pixel at 30, 40 of the window is "#ffffff"
      And the pixel at 70, 40 of the window is "#ffffff"
      And the pixel at 50, 31 of the window is "#ffffff"
      And the pixel at 50, 50 of the window is "#000000"
      And the pixel at 30, 50 of the window is "#000000"

    Scenario: A smooth zig-zag curves through the same ridge
      Given the text file "zig-zag-smooth.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"sh","ks":{"a":0,"k":{"c":false,"v":[[10,50],[90,50]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}},
        {"ty":"zz","s":{"a":0,"k":20},"r":{"a":0,"k":1},"pt":{"a":0,"k":2}},
        {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":4},"lc":1,"lj":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "zig-zag-smooth.json"; autoPlay: false }
        }
        """
      Then the pixel at 50, 31 of the window is "#ffffff"
      And the pixel at 50, 50 of the window is "#000000"
      And the pixel at 50, 36 of the window is "#000000"

  # Qt's Lottie player draws none of these modifiers: the shapes before
  # them are drawn as they are.
  @qt-diverges
  Rule: An offset path grows or shrinks an outline
    The square of these files runs from 30 to 70 each way; the line from
    20 to 80 at 50 down.

    Scenario: An offset path grows a square with mitred corners
      Given the text file "offset-miter.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
        {"ty":"op","a":{"a":0,"k":10},"lj":1,"ml":{"a":0,"k":4}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "offset-miter.json"; autoPlay: false }
        }
        """
      Then the pixel at 22, 22 of the window is "#ffffff"
      And the pixel at 78, 78 of the window is "#ffffff"
      And the pixel at 15, 50 of the window is "#000000"
      And the pixel at 50, 50 of the window is "#ffffff"

    Scenario: An offset path with round joins rounds the corners it grows
      Given the text file "offset-round.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
        {"ty":"op","a":{"a":0,"k":10},"lj":2,"ml":{"a":0,"k":4}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "offset-round.json"; autoPlay: false }
        }
        """
      Then the pixel at 21, 21 of the window is "#000000"
      And the pixel at 23, 23 of the window is "#ffffff"
      And the pixel at 21, 50 of the window is "#ffffff"
      And the pixel at 50, 21 of the window is "#ffffff"

    Scenario: A negative offset path shrinks a square
      Given the text file "offset-in.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
        {"ty":"op","a":{"a":0,"k":-10},"lj":1,"ml":{"a":0,"k":4}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "offset-in.json"; autoPlay: false }
        }
        """
      Then the pixel at 35, 50 of the window is "#000000"
      And the pixel at 45, 50 of the window is "#ffffff"

    Scenario: An offset path makes an open line an outline with flat ends
      Given the text file "offset-line.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"sh","ks":{"a":0,"k":{"c":false,"v":[[20,50],[80,50]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}},
        {"ty":"op","a":{"a":0,"k":10},"lj":1,"ml":{"a":0,"k":4}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "offset-line.json"; autoPlay: false }
        }
        """
      Then the pixel at 50, 42 of the window is "#ffffff"
      And the pixel at 50, 58 of the window is "#ffffff"
      And the pixel at 15, 50 of the window is "#000000"
      And the pixel at 50, 62 of the window is "#000000"

    Scenario: An offset line with round joins has round ends
      Given the text file "offset-line-round.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"sh","ks":{"a":0,"k":{"c":false,"v":[[20,50],[80,50]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}},
        {"ty":"op","a":{"a":0,"k":10},"lj":2,"ml":{"a":0,"k":4}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "offset-line-round.json"; autoPlay: false }
        }
        """
      Then the pixel at 13, 50 of the window is "#ffffff"
      And the pixel at 87, 50 of the window is "#ffffff"
      And the pixel at 11, 41 of the window is "#000000"

  # Qt's Lottie player draws none of these modifiers: the shapes before
  # them are drawn as they are.
  @qt-diverges
  Rule: Merge paths makes one outline of the shapes before it
    The first square runs from 20 to 60 each way, the second from 40 to 80.

    Scenario: Merge paths subtracts the shapes after the first from it
      Given the text file "merge-subtract.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[40,40]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
        {"ty":"rc","d":1,"p":{"a":0,"k":[60,60]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
        {"ty":"mm","mm":3},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "merge-subtract.json"; autoPlay: false }
        }
        """
      Then the pixel at 30, 30 of the window is "#ffffff"
      And the pixel at 50, 50 of the window is "#000000"
      And the pixel at 70, 70 of the window is "#000000"

    Scenario: Merge paths keeps where the shapes overlap
      Given the text file "merge-intersect.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[40,40]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
        {"ty":"rc","d":1,"p":{"a":0,"k":[60,60]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
        {"ty":"mm","mm":4},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "merge-intersect.json"; autoPlay: false }
        }
        """
      Then the pixel at 30, 30 of the window is "#000000"
      And the pixel at 50, 50 of the window is "#ffffff"
      And the pixel at 70, 70 of the window is "#000000"

    Scenario: Merge paths keeps where only one shape is
      Given the text file "merge-exclude.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[40,40]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
        {"ty":"rc","d":1,"p":{"a":0,"k":[60,60]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
        {"ty":"mm","mm":5},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "merge-exclude.json"; autoPlay: false }
        }
        """
      Then the pixel at 30, 30 of the window is "#ffffff"
      And the pixel at 50, 50 of the window is "#000000"
      And the pixel at 70, 70 of the window is "#ffffff"

    # Every outline stays whole: the fill fills both squares and where they
    # overlap, and the red stroke over it runs along each square's edge,
    # inside the other square too.
    Scenario: Merge paths in its plain mode keeps every outline
      Given the text file "merge-plain.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[40,40]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
        {"ty":"rc","d":1,"p":{"a":0,"k":[60,60]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
        {"ty":"mm","mm":1},
        {"ty":"st","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":4},"lc":1,"lj":1},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "merge-plain.json"; autoPlay: false }
        }
        """
      Then the pixel at 30, 30 of the window is "#ffffff"
      And the pixel at 70, 70 of the window is "#ffffff"
      And the pixel at 50, 50 of the window is "#ffffff"
      And the pixel at 60, 50 of the window is "#ff0000"
      And the pixel at 50, 60 of the window is "#ff0000"
      And the pixel at 30, 70 of the window is "#000000"

    # Where each square's edge runs inside the other, the outline does not.
    Scenario: Merge paths adds the shapes into one outline a stroke follows
      Given the text file "merge-add.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[40,40]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
        {"ty":"rc","d":1,"p":{"a":0,"k":[60,60]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
        {"ty":"mm","mm":2},
        {"ty":"st","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":4},"lc":1,"lj":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "merge-add.json"; autoPlay: false }
        }
        """
      Then the pixel at 30, 20 of the window is "#ffffff"
      And the pixel at 80, 70 of the window is "#ffffff"
      And the pixel at 50, 60 of the window is "#000000"
      And the pixel at 60, 50 of the window is "#000000"

    # The group's red stroke paints both squares before the merge, so the
    # merge leaves them whole, and the white fill after it fills both.
    # Skia draws its merge paths test file so.
    Scenario: Merge paths leaves the shapes a style above it has painted and merges the rest
      Given the text file "merge-before.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"gr","it":[
          {"ty":"rc","d":1,"p":{"a":0,"k":[40,40]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
          {"ty":"rc","d":1,"p":{"a":0,"k":[60,60]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
          {"ty":"st","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100},"w":{"a":0,"k":4},"lc":1,"lj":1},
          {"ty":"tr","p":{"a":0,"k":[0,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"o":{"a":0,"k":100}}
        ]},
        {"ty":"gr","it":[
          {"ty":"rc","d":1,"p":{"a":0,"k":[15,85]},"s":{"a":0,"k":[20,20]},"r":{"a":0,"k":0}},
          {"ty":"rc","d":1,"p":{"a":0,"k":[25,85]},"s":{"a":0,"k":[20,20]},"r":{"a":0,"k":0}},
          {"ty":"tr","p":{"a":0,"k":[0,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"o":{"a":0,"k":100}}
        ]},
        {"ty":"mm","mm":4},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "merge-before.json"; autoPlay: false }
        }
        """
      Then the pixel at 20, 30 of the window is "#ff0000"
      And the pixel at 80, 70 of the window is "#ff0000"
      And the pixel at 50, 50 of the window is "#ffffff"
      And the pixel at 30, 30 of the window is "#ffffff"
      And the pixel at 70, 70 of the window is "#ffffff"
      And the pixel at 30, 70 of the window is "#000000"
      And the pixel at 20, 85 of the window is "#ffffff"
      And the pixel at 10, 85 of the window is "#000000"
      And the pixel at 30, 85 of the window is "#000000"

    Scenario: Merge paths takes the shapes of a group no style paints
      Given the text file "merge-group.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"gr","it":[
          {"ty":"rc","d":1,"p":{"a":0,"k":[40,40]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
          {"ty":"rc","d":1,"p":{"a":0,"k":[60,60]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
          {"ty":"tr","p":{"a":0,"k":[0,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"o":{"a":0,"k":100}}
        ]},
        {"ty":"mm","mm":4},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "merge-group.json"; autoPlay: false }
        }
        """
      Then the pixel at 30, 30 of the window is "#000000"
      And the pixel at 50, 50 of the window is "#ffffff"
      And the pixel at 70, 70 of the window is "#000000"

  @qt-parity
  Rule: A repeater draws the shapes before it again, each copy moved on
    A copy is moved by the repeater's transform once more than the copy
    before it. The square of these files is 10 wide, centred at 15, 50.

    Scenario: A repeater draws the shapes before it again, each moved on
      Given the text file "repeater.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[15,50]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1},
        {"ty":"rp","c":{"a":0,"k":3},"o":{"a":0,"k":0},"m":1,"tr":{"ty":"tr","p":{"a":0,"k":[30,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"so":{"a":0,"k":100},"eo":{"a":0,"k":100}}}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "repeater.json"; autoPlay: false }
        }
        """
      Then the pixel at 15, 50 of the window is "#ffffff"
      And the pixel at 45, 50 of the window is "#ffffff"
      And the pixel at 75, 50 of the window is "#ffffff"
      And the pixel at 30, 50 of the window is "#000000"
      And the pixel at 60, 50 of the window is "#000000"

    Scenario: A repeater's offset starts the copies further on
      Given the text file "repeater-offset.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[15,50]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1},
        {"ty":"rp","c":{"a":0,"k":2},"o":{"a":0,"k":1},"m":1,"tr":{"ty":"tr","p":{"a":0,"k":[30,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"so":{"a":0,"k":100},"eo":{"a":0,"k":100}}}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "repeater-offset.json"; autoPlay: false }
        }
        """
      Then the pixel at 15, 50 of the window is "#000000"
      And the pixel at 45, 50 of the window is "#ffffff"
      And the pixel at 75, 50 of the window is "#ffffff"

    Scenario: A repeater with no copies draws nothing
      Given the text file "repeater-none.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[15,50]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1},
        {"ty":"rp","c":{"a":0,"k":0},"o":{"a":0,"k":0},"m":1,"tr":{"ty":"tr","p":{"a":0,"k":[30,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"so":{"a":0,"k":100},"eo":{"a":0,"k":100}}}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "repeater-none.json"; autoPlay: false }
        }
        """
      Then the pixel at 15, 50 of the window is "#000000"

    # Qt drops the fraction and draws one copy.
    @qt-diverges
    Scenario: A repeater draws a fraction of a copy as a whole one
      Given the text file "repeater-fraction.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[15,50]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1},
        {"ty":"rp","c":{"a":0,"k":1.2},"o":{"a":0,"k":0},"m":1,"tr":{"ty":"tr","p":{"a":0,"k":[30,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"so":{"a":0,"k":100},"eo":{"a":0,"k":100}}}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "repeater-fraction.json"; autoPlay: false }
        }
        """
      Then the pixel at 15, 50 of the window is "#ffffff"
      And the pixel at 45, 50 of the window is "#ffffff"
      And the pixel at 75, 50 of the window is "#000000"

    # The square is 40 wide, centred at 20, 50, and each step quarters it
    # about its middle and moves it 30 right. Half a step moves it 15 and
    # scales it by 1 + (0.25 - 1) / 2: 25 wide, centred at 35. The second
    # copy is a step further on, a quarter of that. Qt fills 49, 50, past
    # the first copy's right edge.
    @qt-diverges
    Scenario: A repeater's fractional offset moves its copies part of a step on
      Given the text file "repeater-offset-fraction.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[20,50]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1},
        {"ty":"rp","c":{"a":0,"k":2},"o":{"a":0,"k":0.5},"m":1,"tr":{"ty":"tr","p":{"a":0,"k":[30,0]},"a":{"a":0,"k":[20,50]},"s":{"a":0,"k":[25,25]},"r":{"a":0,"k":0},"so":{"a":0,"k":100},"eo":{"a":0,"k":100}}}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "repeater-offset-fraction.json"; autoPlay: false }
        }
        """
      Then the pixel at 35, 50 of the window is "#ffffff"
      And the pixel at 46, 50 of the window is "#ffffff"
      And the pixel at 49, 50 of the window is "#000000"
      And the pixel at 59, 50 of the window is "#000000"
      And the pixel at 63, 50 of the window is "#ffffff"
      And the pixel at 70, 50 of the window is "#000000"

    # The square is 24 wide, centred at 50, 50, and each step doubles it
    # about its middle and moves it 30 right. An offset of -1.5 takes a
    # step and a half back: half the size, then 1 / (1 + (2 - 1) / 2) of
    # that, 8 wide at 5. Each copy after it is a whole step on: 16 wide at
    # 35, then 32 wide at 65. Qt's copies grow far larger: its picture is
    # white from x 11 on, so 12, 50 and 45, 50, between the copies here,
    # are filled there.
    @qt-diverges
    Scenario: A repeater's negative offset starts the copies back, smaller
      Given the text file "repeater-offset-back.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[24,24]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1},
        {"ty":"rp","c":{"a":0,"k":3},"o":{"a":0,"k":-1.5},"m":1,"tr":{"ty":"tr","p":{"a":0,"k":[30,0]},"a":{"a":0,"k":[50,50]},"s":{"a":0,"k":[200,200]},"r":{"a":0,"k":0},"so":{"a":0,"k":100},"eo":{"a":0,"k":100}}}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "repeater-offset-back.json"; autoPlay: false }
        }
        """
      Then the pixel at 5, 50 of the window is "#ffffff"
      And the pixel at 12, 50 of the window is "#000000"
      And the pixel at 35, 50 of the window is "#ffffff"
      And the pixel at 45, 50 of the window is "#000000"
      And the pixel at 50, 50 of the window is "#ffffff"
      And the pixel at 80, 50 of the window is "#ffffff"
      And the pixel at 82, 50 of the window is "#000000"
      And the pixel at 65, 64 of the window is "#ffffff"
      And the pixel at 65, 67 of the window is "#000000"

    # The square is 10 wide, centred at 15, 30. The first repeater draws it
    # again 30 right, the fill fills both, and the second repeater draws
    # all of that again 40 down. Qt fills only the first square and repeats
    # that, as Skia does.
    @qt-diverges
    Scenario: A fill between two repeaters fills every copy of the first in each copy of the second
      Given the text file "repeater-stacked.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[15,30]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"rp","c":{"a":0,"k":2},"o":{"a":0,"k":0},"m":1,"tr":{"ty":"tr","p":{"a":0,"k":[30,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"so":{"a":0,"k":100},"eo":{"a":0,"k":100}}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1},
        {"ty":"rp","c":{"a":0,"k":2},"o":{"a":0,"k":0},"m":1,"tr":{"ty":"tr","p":{"a":0,"k":[0,40]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"so":{"a":0,"k":100},"eo":{"a":0,"k":100}}}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "repeater-stacked.json"; autoPlay: false }
        }
        """
      Then the pixel at 15, 30 of the window is "#ffffff"
      And the pixel at 45, 30 of the window is "#ffffff"
      And the pixel at 15, 70 of the window is "#ffffff"
      And the pixel at 45, 70 of the window is "#ffffff"
      And the pixel at 30, 30 of the window is "#000000"
      And the pixel at 75, 30 of the window is "#000000"
      And the pixel at 15, 50 of the window is "#000000"

    # The first copy has the start opacity and the last the end one, as the
    # format describes them; Qt fades them the other way round.
    @qt-diverges
    Scenario: A repeater fades its copies from its start to its end opacity
      Given the text file "repeater-opacity.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[15,50]},"s":{"a":0,"k":[10,10]},"r":{"a":0,"k":0}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1},
        {"ty":"rp","c":{"a":0,"k":3},"o":{"a":0,"k":0},"m":1,"tr":{"ty":"tr","p":{"a":0,"k":[30,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"so":{"a":0,"k":100},"eo":{"a":0,"k":0}}}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "repeater-opacity.json"; autoPlay: false }
        }
        """
      Then the pixel at 15, 50 of the window is "#ffffff"
      And the pixel at 45, 50 of the window is within 3 of "#808080"
      And the pixel at 75, 50 of the window is "#000000"

    # Each copy is one group, a white square with a black middle, and the
    # second is 8 further right. Qt draws the first copy over the second here.
    @qt-diverges
    Scenario: A repeater composited above draws each copy over the one before
      Given the text file "repeater-above.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"gr","it":[
          {"ty":"gr","it":[{"ty":"rc","d":1,"p":{"a":0,"k":[40,50]},"s":{"a":0,"k":[6,6]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0,0,0,1]},"o":{"a":0,"k":100},"r":1},{"ty":"tr"}]},
          {"ty":"gr","it":[{"ty":"rc","d":1,"p":{"a":0,"k":[40,50]},"s":{"a":0,"k":[20,20]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1},{"ty":"tr"}]},
          {"ty":"tr"}]},
        {"ty":"rp","c":{"a":0,"k":2},"o":{"a":0,"k":0},"m":1,"tr":{"ty":"tr","p":{"a":0,"k":[8,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"so":{"a":0,"k":100},"eo":{"a":0,"k":100}}}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "repeater-above.json"; autoPlay: false }
        }
        """
      Then the pixel at 40, 50 of the window is "#ffffff"
      And the pixel at 48, 50 of the window is "#000000"

    # Qt draws the second copy over the first here.
    @qt-diverges
    Scenario: A repeater composited below draws each copy under the one before
      Given the text file "repeater-below.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"gr","it":[
          {"ty":"gr","it":[{"ty":"rc","d":1,"p":{"a":0,"k":[40,50]},"s":{"a":0,"k":[6,6]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0,0,0,1]},"o":{"a":0,"k":100},"r":1},{"ty":"tr"}]},
          {"ty":"gr","it":[{"ty":"rc","d":1,"p":{"a":0,"k":[40,50]},"s":{"a":0,"k":[20,20]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1},{"ty":"tr"}]},
          {"ty":"tr"}]},
        {"ty":"rp","c":{"a":0,"k":2},"o":{"a":0,"k":0},"m":2,"tr":{"ty":"tr","p":{"a":0,"k":[8,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"so":{"a":0,"k":100},"eo":{"a":0,"k":100}}}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "repeater-below.json"; autoPlay: false }
        }
        """
      Then the pixel at 40, 50 of the window is "#000000"
      And the pixel at 48, 50 of the window is "#ffffff"
      And the pixel at 54, 50 of the window is "#ffffff"

    # The copies stack item by item: every copy of the lower group, then
    # every copy of the one above it, so the second copy's white square
    # leaves the first copy's black one showing. Skia draws its repeater
    # test file so, a group of stars over a group of circles.
    @qt-diverges
    Scenario: A repeater draws every copy of an item before the item above it
      Given the text file "repeater-items.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"gr","it":[{"ty":"rc","d":1,"p":{"a":0,"k":[40,50]},"s":{"a":0,"k":[6,6]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[0,0,0,1]},"o":{"a":0,"k":100},"r":1},{"ty":"tr"}]},
        {"ty":"gr","it":[{"ty":"rc","d":1,"p":{"a":0,"k":[40,50]},"s":{"a":0,"k":[20,20]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1},{"ty":"tr"}]},
        {"ty":"rp","c":{"a":0,"k":2},"o":{"a":0,"k":0},"m":1,"tr":{"ty":"tr","p":{"a":0,"k":[8,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"so":{"a":0,"k":100},"eo":{"a":0,"k":100}}}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "repeater-items.json"; autoPlay: false }
        }
        """
      Then the pixel at 40, 50 of the window is "#000000"
      And the pixel at 48, 50 of the window is "#000000"
      And the pixel at 44, 50 of the window is "#ffffff"

  # Qt's Lottie player leaves a polystar's sides straight.
  @qt-diverges
  Rule: A polystar's roundness bends its sides

    # A diamond 40 from its middle to each corner; its sides bow out.
    Scenario: A polygon's outer roundness bends its sides into curves
      Given the text file "polygon-round.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"sr","sy":2,"d":1,"pt":{"a":0,"k":4},"p":{"a":0,"k":[50,50]},"r":{"a":0,"k":0},"or":{"a":0,"k":40},"os":{"a":0,"k":100}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "polygon-round.json"; autoPlay: false }
        }
        """
      Then the pixel at 72, 28 of the window is "#ffffff"
      And the pixel at 28, 72 of the window is "#ffffff"
      And the pixel at 50, 50 of the window is "#ffffff"
      And the pixel at 80, 20 of the window is "#000000"

    # A two-pointed star, its tips 45 above and below its middle and its
    # inner corners 25 to either side. Each inner corner's handles, a
    # quarter of the circle through it long, run across its radius, so
    # the sides swell out past where the straight sides run: 66, 30 and
    # 33, 69 are outside the straight star by more than two pixels and
    # inside this one.
    Scenario: A star's inner roundness bends the sides through its inner corners
      Given the text file "star-inner-round.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"sr","sy":1,"d":1,"pt":{"a":0,"k":2},"p":{"a":0,"k":[50,50]},"r":{"a":0,"k":0},"or":{"a":0,"k":45},"ir":{"a":0,"k":25},"os":{"a":0,"k":0},"is":{"a":0,"k":100}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "star-inner-round.json"; autoPlay: false }
        }
        """
      Then the pixel at 66, 30 of the window is "#ffffff"
      And the pixel at 33, 69 of the window is "#ffffff"
      And the pixel at 50, 50 of the window is "#ffffff"
      And the pixel at 85, 15 of the window is "#000000"

  # Qt's Lottie player says nothing of a twist.
  @ljos-only
  Rule: A twist is not drawn, and the log says so

    Scenario: A twist leaves the shapes before it as they are and says so
      Given the text file "twist.json":
        """
        {"v":"5.7.0","fr":10,"ip":0,"op":10,"w":100,"h":100,"layers":[{"ty":4,"ip":0,"op":10,"st":0,"ks":{},"shapes":[
        {"ty":"rc","d":1,"p":{"a":0,"k":[50,50]},"s":{"a":0,"k":[60,60]},"r":{"a":0,"k":0}},
        {"ty":"tw","a":{"a":0,"k":90},"c":{"a":0,"k":[50,50]}},
        {"ty":"fl","c":{"a":0,"k":[1,1,1,1]},"o":{"a":0,"k":100},"r":1}
        ]}]}
        """
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          width: 100; height: 100
          LottieAnimation { source: "twist.json"; autoPlay: false }
        }
        """
      Then the pixel at 22, 22 of the window is "#ffffff"
      And the pixel at 78, 78 of the window is "#ffffff"
      And the pixel at 50, 50 of the window is "#ffffff"
      And the log has an info matching "a twist .tw. is not drawn"
