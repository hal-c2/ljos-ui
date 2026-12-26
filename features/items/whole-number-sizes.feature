# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-image.html#sourceSize-prop
#   https://doc.qt.io/qt-6/qml-qtquick-canvas.html#tileSize-prop
#   https://doc.qt.io/qt-6/qml-size.html
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).
@qt-parity
Feature: A size that counts pixels is a size of whole numbers
  `Image.sourceSize` and the sizes of textures count pixels, so they hold whole numbers and print
  as Qt's `QSize`, where a `size` a file declares holds reals. The two are equal where their
  numbers are.

  # https://github.com/ljos-ui/ljos-ui/issues/2058
  Scenario Outline: The sourceSize of <type> given <given> prints as <is>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string is
        <type> { id: image }
        function give() {
          <given>
          is = "" + image.sourceSize
        }
      }
      """
    When the method "give" of "root" is called
    Then the property "is" of "root" is "<is>"

    Examples:
      | type          | given                                                                | is          |
      | Image         |                                                                      | QSize(0, 0) |
      | Image         | image.sourceSize = Qt.size(3, 4)                                     | QSize(3, 4) |
      | Image         | image.sourceSize = Qt.size(2.5, 3.5)                                 | QSize(3, 4) |
      | Image         | image.sourceSize.width = 2.5                                         | QSize(3, 0) |
      | Image         | image.sourceSize.width = 7.6                                         | QSize(8, 0) |
      | Image         | image.sourceSize = "5x6"                                             | QSize(5, 6) |
      | Image         | image.sourceSize = Qt.size(3, 4); image.sourceSize = undefined       | QSize(0, 0) |
      | BorderImage   |                                                                      | QSize(0, 0) |
      | AnimatedImage |                                                                      | QSize(0, 0) |

  Scenario Outline: <size> starts as <first> and rounds 2.5 by 3 to whole numbers
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string first
        property string then
        Canvas { id: canvas; width: 20; height: 10 }
        ShaderEffectSource { id: source }
        Item { id: item }
        function give() {
          first = "" + <size>
          <size> = Qt.size(2.5, 3)
          then = "" + <size>
        }
      }
      """
    When the method "give" of "root" is called
    Then the property "first" of "root" is "<first>"
    And the property "then" of "root" is "QSize(3, 3)"

    Examples:
      | size                      | first         |
      | canvas.tileSize           | QSize(20, 10) |
      | source.textureSize        | QSize(0, 0)   |
      | item.layer.textureSize    | QSize(-1, -1) |
      | item.Drag.imageSourceSize | QSize(-1, -1) |

  Scenario: A size that a file declares takes a sourceSize and prints as a size of reals
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property size held: image.sourceSize
        property var kept: image.sourceSize
        property string is: held + " " + kept
        Image { id: image; sourceSize: Qt.size(3, 4) }
      }
      """
    Then the property "is" of "root" is "QSizeF(3, 4) QSize(3, 4)"

  Scenario Outline: A sourceSize of 3 by 4 compared: <compared> is <is>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property size held: Qt.size(3, 4)
        property var is: { const whole = image.sourceSize; return <compared> }
        Image { id: image; sourceSize: Qt.size(3, 4) }
      }
      """
    Then the property "is" of "root" is <is>

    Examples:
      | compared                                     | is    |
      | whole == Qt.size(3, 4)                       | true  |
      | whole === Qt.size(3, 4)                      | true  |
      | Qt.size(3, 4) === whole                      | true  |
      | whole !== Qt.size(3, 4)                      | false |
      | whole === held                               | true  |
      | whole === Qt.size(3, 5)                      | false |
      | whole === Qt.point(3, 4)                     | false |
      | whole == "QSize(3, 4)"                       | true  |
      | whole == "QSizeF(3, 4)"                      | false |
      | Object.is(whole, Qt.size(3, 4))              | true  |
      | [Qt.size(3, 4)].indexOf(whole)               | 0     |
      | [whole].indexOf(Qt.size(3, 4))               | 0     |
      | [Qt.size(3, 4)].includes(whole)              | true  |
      | new Set([whole, Qt.size(3, 4)]).size         | 1     |
      | new Map([[Qt.size(3, 4), 7]]).get(whole)     | 7     |

  Scenario: An animated size of whole numbers rounds each step
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property bool rounded: true
        property bool done
        property size exact
        Canvas { id: canvas }
        function look() { rounded = rounded && canvas.tileSize.width === Math.round(exact.width) }
        FrameAnimation { running: !root.done; onTriggered: root.look() }
        id: root
        SequentialAnimation {
          running: true
          ParallelAnimation {
            PropertyAnimation {
              target: root; property: "exact"; duration: 200
              from: Qt.size(0, 0); to: Qt.size(40, 40)
            }
            PropertyAnimation {
              target: canvas; property: "tileSize"; duration: 200
              from: Qt.size(0, 0); to: Qt.size(40, 40)
            }
          }
          ScriptAction { script: root.done = true }
        }
      }
      """
    When 500 milliseconds pass
    Then the property "done" of "root" is true
    And the property "rounded" of "root" is true
