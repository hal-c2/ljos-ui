# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#containmentMask-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#clip-prop
#   https://doc.qt.io/qt-6/qml-qtquick-mousearea.html#containsMouse-prop
#   https://doc.qt.io/qt-6/qml-qtquick-taphandler.html#gesturePolicy-prop
#   https://doc.qt.io/qt-6/qml-qtquick-pointerhandler.html#margin-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#closePolicy-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQuick.Item.containmentMask
Feature: The pointer finds an item where its containment mask says it is
  An item with a containmentMask is pressed, tapped, hovered, dragged,
  turned over and dropped on where the mask holds the point, and what is
  under it is found everywhere else. Which points a mask holds is in
  items/containment-mask.feature.

  Rule: Two small targets that overlap share the space between them

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 200; height: 200
          property string log: ""
          component Target: MouseArea {
            id: target
            property real from: -1e9
            property real to: 1e9
            width: 24; height: 24
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            containmentMask: QtObject {
              function contains(p: point): bool { return p.x >= target.from && p.x < target.to && p.x >= 0 && p.x < 24 && p.y >= 0 && p.y < 24 }
            }
            onClicked: root.log += objectName
          }
          Target { objectName: "left"; x: 50; y: 50; to: 18 }
          Target { objectName: "right"; x: 62; y: 50; from: 6 }
        }
        """

    Scenario Outline: Each takes the presses on its own side, and never both
      When the user presses the pointer at <x>, 60
      And the user releases the pointer at <x>, 60
      Then the property "log" of "root" is "<log>"

      Examples:
        | x  | log   |
        | 52 | left  |
        | 64 | left  |
        | 67 | left  |
        | 68 | right |
        | 80 | right |
        | 90 |       |

    Scenario Outline: The one that takes the press is the one hovered
      When the user moves the pointer to <x>, 60
      Then the property "containsMouse" of "left" is <left>
      And the property "containsMouse" of "right" is <right>

      Examples:
        | x  | left  | right |
        | 52 | true  | false |
        | 64 | true  | false |
        | 70 | false | true  |

    Scenario: The hover goes over from one to the other
      When the user moves the pointer to 64, 60
      And the user moves the pointer to 70, 60
      Then the property "containsMouse" of "left" is false
      And the property "containsMouse" of "right" is true
      When the user moves the pointer to 64, 60
      Then the property "containsMouse" of "left" is true
      And the property "containsMouse" of "right" is false

    @ljos-only
    Scenario: The cursor follows the mask
      When the property "to" of "left" is set to 10
      And the user moves the pointer to 55, 60
      Then the pointer shows the "PointingHandCursor" cursor
      When the user moves the pointer to 64, 60
      Then the pointer shows the "ArrowCursor" cursor

    Scenario: A press dragged to the part given up is no click
      When the user presses the pointer at 55, 60
      Then the property "containsPress" of "left" is true
      When the user moves the pointer to 71, 60
      Then the property "containsPress" of "left" is false
      And the property "pressed" of "left" is true
      When the user releases the pointer at 71, 60
      Then the property "log" of "root" is ""

    # What the mask reads may change under a pointer that is still; both
    # sides have caught up by the pointer's next move.
    Scenario: A mask that changes counts from the pointer's next move
      When the user moves the pointer to 64, 60
      And the property "to" of "left" is set to 5
      And the user moves the pointer to 65, 60
      Then the property "containsMouse" of "left" is false
      When the property "to" of "left" is set to 18
      And the user moves the pointer to 64, 60
      Then the property "containsMouse" of "left" is true

  Rule: Handlers of an item hear only what its mask holds

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 300; height: 300
          property int taps: 0
          property int beneath: 0
          property int turns: 0
          TapHandler { onTapped: root.beneath += 1 }
          Item {
            id: area
            objectName: "area"
            x: 100; y: 100; width: 100; height: 100
            property alias hovered: hover.hovered
            containmentMask: QtObject { function contains(p: point): bool { return p.x >= 0 && p.x < 50 && p.y >= 0 && p.y < 100 } }
            TapHandler { id: tap; objectName: "tap"; gesturePolicy: TapHandler.ReleaseWithinBounds; onTapped: root.taps += 1 }
            HoverHandler { id: hover }
            WheelHandler { onWheel: root.turns += 1 }
            DragHandler { objectName: "drag"; target: null; onActiveChanged: if (active) began += 1; property int began: 0 }
          }
        }
        """

    Scenario Outline: A tap
      When the user presses the pointer at <x>, 150
      And the user releases the pointer at <x>, 150
      Then the property "taps" of "root" is <taps>

      Examples:
        | x   | taps |
        | 120 | 1    |
        | 170 | 0    |

    Scenario Outline: A finger's tap
      When the user taps <x>, 150 with a finger
      Then the property "taps" of "root" is <taps>

      Examples:
        | x   | taps |
        | 120 | 1    |
        | 170 | 0    |

    Scenario Outline: The hover
      When the user moves the pointer to <x>, 150
      Then the property "hovered" of "area" is <hovered>

      Examples:
        | x   | hovered |
        | 120 | true    |
        | 170 | false   |

    Scenario Outline: A drag
      When the user drags from <x>, 150 to <x>, 220
      Then the property "began" of "drag" is <began>

      Examples:
        | x   | began |
        | 120 | 1     |
        | 170 | 0     |

    @ljos-only
    Scenario Outline: The wheel
      When the user turns the wheel 1 notch down at <x>, 150
      Then the property "turns" of "root" is <turns>

      Examples:
        | x   | turns |
        | 120 | 1     |
        | 170 | 0     |

    Scenario: The part given up belongs to what is beneath
      When the user presses the pointer at 170, 150
      And the user releases the pointer at 170, 150
      Then the property "beneath" of "root" is 1
      And the property "taps" of "root" is 0

    Scenario: A tap let go in the part given up is none under ReleaseWithinBounds
      When the user presses the pointer at 140, 150
      And the user moves the pointer to 145, 150
      Then the property "pressed" of "tap" is true
      When the user moves the pointer to 155, 150
      And the user releases the pointer at 155, 150
      Then the property "taps" of "root" is 0

    Scenario: Under WithinBounds the press ends as it enters that part
      When the property "gesturePolicy" of "tap" is set to 1
      And the user presses the pointer at 147, 150
      Then the property "pressed" of "tap" is true
      When the user moves the pointer to 152, 150
      Then the property "pressed" of "tap" is false

    # The item ends at x 200, its mask at 150. A margin is around the item's
    # rectangle and takes in the whole of it.
    Scenario Outline: A tap let go at <x> with a margin of <margin> under policy <policy>
      When the property "gesturePolicy" of "tap" is set to <policy>
      And the property "margin" of "tap" is set to <margin>
      And the user presses the pointer at 146, 150
      And the user moves the pointer to <x>, 150
      And the user releases the pointer at <x>, 150
      Then the property "taps" of "root" is <taps>

      Examples:
        | policy | margin | x   | taps |
        | 0      | 0      | 149 | 1    |
        | 1      | 0      | 149 | 1    |
        | 2      | 0      | 149 | 1    |
        | 3      | 0      | 149 | 1    |
        | 0      | 0      | 150 | 0    |
        | 1      | 0      | 150 | 0    |
        | 2      | 0      | 150 | 0    |
        | 3      | 0      | 150 | 0    |
        | 0      | 1      | 153 | 1    |
        | 2      | 1      | 153 | 1    |
        | 0      | -4     | 149 | 1    |
        | 0      | -4     | 153 | 0    |

  Rule: Beyond the item's own bounds

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 300; height: 300
          property string log: ""
          Item {
            objectName: "holder"
            x: 100; y: 100; width: 40; height: 40
            MouseArea {
              id: area
              objectName: "area"
              width: 40; height: 40
              hoverEnabled: true
              containmentMask: Item { x: -20; y: -20; width: 80; height: 80 }
              onClicked: root.log += "click"
            }
          }
        }
        """

    # Qt's own documentation gives the mask as the way to a target larger
    # than the item, and Item.contains says the point is in it, but Qt's
    # delivery passes over the item for most points outside its bounds.
    # Ljós does what the documentation says.
    @qt-diverges
    Scenario Outline: A mask larger than its item makes a larger target
      When the user moves the pointer to <x>, <y>
      Then the property "containsMouse" of "area" is <in>
      When the user presses the pointer at <x>, <y>
      And the user releases the pointer at <x>, <y>
      Then the property "log" of "root" is "<log>"

      Examples:
        | x   | y   | in    | log   |
        | 120 | 120 | true  | click |
        | 90  | 120 | true  | click |
        | 155 | 155 | true  | click |
        | 75  | 120 | false |       |
        | 165 | 120 | false |       |

    Scenario Outline: An item and what it is in clip by their rectangles, whatever the mask
      When the property "clip" of "<clips>" is set to true
      And the user moves the pointer to 90, 120
      Then the property "containsMouse" of "area" is false
      When the user presses the pointer at 90, 120
      And the user releases the pointer at 90, 120
      Then the property "log" of "root" is ""
      When the user moves the pointer to 120, 120
      Then the property "containsMouse" of "area" is true

      Examples:
        | clips  |
        | holder |
        | area   |

    Scenario: A press dragged out of the item but not out of its mask clicks
      When the user presses the pointer at 120, 120
      And the user moves the pointer to 90, 120
      Then the property "containsPress" of "area" is true
      When the user releases the pointer at 90, 120
      Then the property "log" of "root" is "click"

  Rule: A mask is its item's alone

    Scenario Outline: An item's children are found where its mask is not
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 200; height: 200
          property int clicks: 0
          Item {
            x: 50; y: 50; width: 100; height: 100
            clip: <clip>
            containmentMask: Item { width: 10; height: 10 }
            MouseArea { objectName: "child"; anchors.fill: parent; hoverEnabled: true; onClicked: root.clicks += 1 }
          }
        }
        """
      When the user moves the pointer to 120, 120
      Then the property "containsMouse" of "child" is true
      When the user presses the pointer at 120, 120
      And the user releases the pointer at 120, 120
      Then the property "clicks" of "root" is 1

      Examples:
        | clip  |
        | false |
        | true  |

  Rule: Types that take the pointer themselves

    Scenario Outline: A Button is pressed and hovered where its mask is
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          width: 200; height: 200
          property int clicks: 0
          Button {
            objectName: "button"
            x: 50; y: 50; width: 100; height: 40
            hoverEnabled: true
            containmentMask: Item { width: 50; height: 40 }
            onClicked: root.clicks += 1
          }
        }
        """
      When the user moves the pointer to <x>, 70
      Then the property "hovered" of "button" is <in>
      When the user presses the pointer at <x>, 70
      Then the property "pressed" of "button" is <in>
      When the user releases the pointer at <x>, 70
      Then the property "clicks" of "root" is <clicks>

      Examples:
        | x   | in    | clicks |
        | 70  | true  | 1      |
        | 120 | false | 0      |

    Scenario Outline: A Flickable is flicked where its mask is
      Given the QML:
        """qml
        import QtQuick
        Item {
          width: 200; height: 200
          Flickable {
            objectName: "view"
            width: 200; height: 200
            contentHeight: 1000
            containmentMask: Item { width: 100; height: 200 }
            property bool moved: false
            onContentYChanged: moved = true
          }
        }
        """
      When the user drags from <x>, 150 to <x>, 50
      Then the property "moved" of "view" is <moved>

      Examples:
        | x   | moved |
        | 50  | true  |
        | 150 | false |

    Scenario Outline: A MultiPointTouchArea is touched where its mask is
      Given the QML:
        """qml
        import QtQuick
        Item {
          width: 200; height: 200
          MultiPointTouchArea {
            objectName: "touch"
            width: 200; height: 200
            property int count: 0
            containmentMask: Item { width: 100; height: 200 }
            onPressed: count += 1
          }
        }
        """
      When the user taps <x>, 100 with a finger
      Then the property "count" of "touch" is <count>

      Examples:
        | x   | count |
        | 50  | 1     |
        | 150 | 0     |

    # As in the rule above, Qt mostly passes over an item outside its bounds.
    @qt-diverges
    Scenario Outline: A tap in a mask larger than its item, let go at <x> with a margin of <margin> under policy <policy>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 300; height: 300
          property int taps: 0
          Item {
            x: 100; y: 100; width: 40; height: 40
            containmentMask: Item { x: -20; y: -20; width: 80; height: 80 }
            TapHandler { gesturePolicy: <policy>; margin: <margin>; onTapped: root.taps += 1 }
          }
        }
        """
      When the user presses the pointer at 84, 120
      And the user moves the pointer to <x>, 120
      And the user releases the pointer at <x>, 120
      Then the property "taps" of "root" is <taps>

      Examples:
        | policy                         | margin | x  | taps |
        | TapHandler.DragThreshold       | 0      | 82 | 1    |
        | TapHandler.DragThreshold       | 5      | 82 | 1    |
        | TapHandler.DragThreshold       | 0      | 78 | 0    |
        | TapHandler.DragThreshold       | 5      | 78 | 0    |
        | TapHandler.ReleaseWithinBounds | 0      | 82 | 1    |
        | TapHandler.ReleaseWithinBounds | 5      | 82 | 1    |
        | TapHandler.ReleaseWithinBounds | 5      | 78 | 0    |

    Scenario Outline: A DropArea is entered where its mask is
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 300; height: 200
          property alias over: drop.containsDrag
          function start() { thing.Drag.active = true }
          DropArea { id: drop; x: 50; y: 50; width: 100; height: 100; containmentMask: Item { width: 50; height: 100 } }
          Item { id: thing; objectName: "thing"; x: 250; y: 100; width: 10; height: 10 }
        }
        """
      When the method "start" of "root" is called
      And the property "x" of "thing" is set to <x>
      And 50 milliseconds pass
      Then the property "over" of "root" is <over>

      Examples:
        | x   | over  |
        | 70  | true  |
        | 120 | false |

    # Its own clip is not asked, as on Qt.
    Scenario Outline: A DropArea is not entered where an item it is in clips it away
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 400; height: 200
          property alias over: drop.containsDrag
          function start() { thing.Drag.active = true }
          Item {
            x: 50; y: 50; width: 50; height: 100
            clip: <holder>
            Item {
              width: 100; height: 100
              DropArea { id: drop; width: 100; height: 100; clip: <own>; containmentMask: <mask> }
            }
          }
          Item { id: thing; objectName: "thing"; x: 350; y: 100; width: 10; height: 10 }
        }
        """
      When the method "start" of "root" is called
      And the property "x" of "thing" is set to <x>
      And 50 milliseconds pass
      Then the property "over" of "root" is <over>

      Examples:
        | x   | holder | own   | mask                                             | over  |
        | 70  | true   | false | null                                             | true  |
        | 120 | false  | false | null                                             | true  |
        | 120 | true   | false | null                                             | false |
        | 170 | false  | false | Item { x: -20; y: -20; width: 180; height: 180 } | true  |
        | 170 | true   | false | Item { x: -20; y: -20; width: 180; height: 180 } | false |
        | 170 | false  | true  | Item { x: -20; y: -20; width: 180; height: 180 } | true  |

    # The mask of a popup is that of the item its content is in.
    Scenario Outline: A press in the part a Popup's item gave up is beside it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 300; height: 300
          Popup {
            objectName: "popup"
            x: 100; y: 100; width: 100; height: 100
            visible: true
            closePolicy: Popup.CloseOnPressOutside
            enter: null; exit: null
            Component.onCompleted: contentItem.parent.containmentMask = mask
            property Item mask: Item { width: 50; height: 100 }
          }
        }
        """
      When the user presses the pointer at <x>, 150
      And the user releases the pointer at <x>, 150
      Then the property "visible" of "popup" is <open>

      Examples:
        | x   | open  |
        | 120 | true  |
        | 170 | false |
