# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-shapes-shapepath.html#fillItem-prop
#   https://doc.qt.io/qt-6/qml-qtquick-shapes-shapepath.html#fillTransform-prop
#   https://doc.qt.io/qt-6/qml-qtquick-planartransform.html
# Verified on Qt 6.12.0 (qml6, offscreen).
# The pictures of a fillItem were measured with qmltestrunner on a Wayland
# window, as Qt's offscreen platform leaves a fillItem's texture white.

Feature: A ShapePath filled with an item's picture, and the fill's transform
  A ShapePath's fillItem names an item that is a texture: an Image, a
  ShaderEffectSource or an item with a layer. The fill shows its picture
  from the Shape's origin, one texture pixel to a pixel, and repeats the
  picture's edge outside it unless a ShaderEffectSource asks to repeat.
  fillTransform maps the picture, or a fillGradient, into the Shape.
  PlanarTransform makes the matrices it takes.

  @qt-parity
  Rule: PlanarTransform makes 2D matrices

    Scenario Outline: <call>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string said: String(PlanarTransform.<call>)
        }
        """
      Then the property "said" of "root" is "<said>"

      Examples:
        | call                             | said                                                                   |
        | identity()                       | QMatrix4x4(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)             |
        | fromTranslate(3, 4)              | QMatrix4x4(1, 0, 0, 3, 0, 1, 0, 4, 0, 0, 1, 0, 0, 0, 0, 1)             |
        | fromScale(2, 3)                  | QMatrix4x4(2, 0, 0, 0, 0, 3, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)             |
        | fromScale(2, 3, 10, 20)          | QMatrix4x4(2, 0, 0, -10, 0, 3, 0, -40, 0, 0, 1, 0, 0, 0, 0, 1)         |
        | fromScale(2, 2, 10)              | QMatrix4x4(2, 0, 0, -10, 0, 2, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)           |
        | fromRotate(90, 10)               | QMatrix4x4(0, -1, 0, 10, 1, 0, 0, -10, 0, 0, 1, 0, 0, 0, 0, 1)         |
        | fromShear(0.5, 0.25)             | QMatrix4x4(1, 0.5, 0, 0, 0.25, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)        |
        | fromShear(0.5, 0.5, 10)          | QMatrix4x4(1, 0.5, 0, 0, 0.5, 1, 0, -5, 0, 0, 1, 0, 0, 0, 0, 1)        |
        | fromAffineMatrix(1, 2, 3, 4, 5, 6) | QMatrix4x4(1, 3, 0, 5, 2, 4, 0, 6, 0, 0, 1, 0, 0, 0, 0, 1)           |

    Scenario Outline: <call> with too few numbers throws, and extra ones are left out
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string said: {
            try {
              return String(PlanarTransform.<call>)
            } catch (e) {
              return "throws " + e.message.split("\n")[0]
            }
          }
        }
        """
      Then the property "said" of "root" is "<said>"

      Examples:
        | call                            | said                                                           |
        | fromScale(2)                    | throws Unable to determine callable overload.  Candidates are: |
        | fromRotate()                    | throws Unable to determine callable overload.  Candidates are: |
        | fromShear(1)                    | throws Unable to determine callable overload.  Candidates are: |
        | fromTranslate(3)                | throws Insufficient arguments                                  |
        | fromAffineMatrix(1, 2, 3, 4, 5) | throws Insufficient arguments                                  |
        | fromTranslate(3, 4, 5)          | QMatrix4x4(1, 0, 0, 3, 0, 1, 0, 4, 0, 0, 1, 0, 0, 0, 0, 1)     |

    Scenario: An overloaded call names its overloads
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string said: {
            try {
              PlanarTransform.fromScale(2)
            } catch (e) {
              return e.message.split("\n").map(l => l.trim()).join(" / ")
            }
          }
        }
        """
      Then the property "said" of "root" is "Unable to determine callable overload.  Candidates are: / fromScale(float,float) / fromScale(float,float,float) / fromScale(float,float,float,float)"

    Scenario: A rotation turns clockwise on the screen, about a point
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property var m: PlanarTransform.fromRotate(90, 10, 20)
          property real tx: m.m14
          property real ty: m.m24
          property real across: Math.round(m.m12)
          property real down: Math.round(m.m21)
        }
        """
      Then the property "tx" of "root" is 30
      And the property "ty" of "root" is 10
      And the property "across" of "root" is -1
      And the property "down" of "root" is 1

    Scenario: A matrix maps a point and a rectangle
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property var p: PlanarTransform.fromScale(2, 3).map(Qt.point(1, 1))
          property var r: PlanarTransform.fromScale(2, 3).mapRect(Qt.rect(1, 1, 2, 2))
          property string said: p.x + "," + p.y + " " + r.x + "," + r.y + " " + r.width + "x" + r.height
        }
        """
      Then the property "said" of "root" is "2,3 2,3 4x6"

  @qt-parity
  Rule: The properties

    Scenario: A new ShapePath has no fill item and the identity transform
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Item {
          objectName: "root"
          property bool noItem: path.fillItem === null
          property string matrix: String(path.fillTransform)
          Shape { ShapePath { id: path } }
        }
        """
      Then the property "noItem" of "root" is true
      And the property "matrix" of "root" is "QMatrix4x4(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)"

    Scenario: The fill item is the item set, and may be cleared
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Item {
          objectName: "root"
          property bool same: path.fillItem === source
          property bool cleared: false
          Item { id: source; layer.enabled: true }
          Shape { ShapePath { id: path; fillItem: source } }
          Component.onCompleted: { same = path.fillItem === source; path.fillItem = null; cleared = path.fillItem === null }
        }
        """
      Then the property "same" of "root" is true
      And the property "cleared" of "root" is true

  # Measured on qmltestrunner on a Wayland window: Qt's offscreen platform,
  # which the oracle runs on, draws a fillItem's texture white.
  @ljos-only
  Rule: The picture fills the path from the Shape's origin

    Scenario: A layer's picture starts at the Shape's origin and its edge carries on
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Rectangle {
          width: 100; height: 100
          Row {
            id: tile; width: 20; height: 20; layer.enabled: true; visible: false
            Rectangle { width: 10; height: 20; color: "red" }
            Rectangle { width: 10; height: 20; color: "blue" }
          }
          Shape {
            width: 100; height: 100
            ShapePath {
              fillItem: tile; strokeColor: "transparent"
              PathRectangle { x: 20; y: 20; width: 80; height: 60 }
            }
          }
        }
        """
      Then the pixel at 5, 5 of the window is "#ffffff"
      And the pixel at 25, 25 of the window is "#0000ff"
      And the pixel at 95, 75 of the window is "#0000ff"

    Scenario: The fill's transform scales the picture
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Rectangle {
          width: 100; height: 100
          Row {
            id: tile; width: 20; height: 20; layer.enabled: true; visible: false
            Rectangle { width: 10; height: 20; color: "red" }
            Rectangle { width: 10; height: 20; color: "blue" }
          }
          Shape {
            width: 100; height: 100
            ShapePath {
              fillItem: tile; fillTransform: PlanarTransform.fromScale(2, 2)
              strokeColor: "transparent"
              PathRectangle { width: 100; height: 100 }
            }
          }
        }
        """
      Then the pixel at 5, 5 of the window is "#ff0000"
      And the pixel at 18, 5 of the window is "#ff0000"
      And the pixel at 22, 5 of the window is "#0000ff"
      And the pixel at 95, 95 of the window is "#0000ff"

    Scenario: The fill's transform moves the picture, and the edge carries on before it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Rectangle {
          width: 100; height: 100
          Row {
            id: tile; width: 20; height: 20; layer.enabled: true; visible: false
            Rectangle { width: 10; height: 20; color: "red" }
            Rectangle { width: 10; height: 20; color: "blue" }
          }
          Shape {
            width: 100; height: 100
            ShapePath {
              fillItem: tile; fillTransform: PlanarTransform.fromTranslate(30, 0)
              strokeColor: "transparent"
              PathRectangle { width: 100; height: 100 }
            }
          }
        }
        """
      Then the pixel at 5, 5 of the window is "#ff0000"
      And the pixel at 35, 5 of the window is "#ff0000"
      And the pixel at 45, 5 of the window is "#0000ff"
      And the pixel at 95, 5 of the window is "#0000ff"

    Scenario: A ShaderEffectSource that repeats tiles the path
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Rectangle {
          width: 100; height: 100
          Row {
            id: tile; width: 20; height: 20; visible: false
            Rectangle { width: 10; height: 20; color: "red" }
            Rectangle { width: 10; height: 20; color: "blue" }
          }
          ShaderEffectSource {
            id: tiles; sourceItem: tile; visible: false
            width: 20; height: 20; wrapMode: ShaderEffectSource.Repeat
          }
          Shape {
            width: 100; height: 100
            ShapePath {
              fillItem: tiles; strokeColor: "transparent"
              PathRectangle { width: 100; height: 100 }
            }
          }
        }
        """
      Then the pixel at 5, 5 of the window is "#ff0000"
      And the pixel at 15, 5 of the window is "#0000ff"
      And the pixel at 25, 5 of the window is "#ff0000"
      And the pixel at 35, 5 of the window is "#0000ff"

    Scenario: The fill item wins over the fill colour, whatever its alpha
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Rectangle {
          width: 100; height: 100
          Row {
            id: tile; width: 20; height: 20; layer.enabled: true; visible: false
            Rectangle { width: 10; height: 20; color: "red" }
            Rectangle { width: 10; height: 20; color: "blue" }
          }
          Shape {
            width: 100; height: 100
            ShapePath {
              fillItem: tile; fillColor: "#80ffffff"; strokeColor: "transparent"
              PathRectangle { width: 100; height: 100 }
            }
          }
        }
        """
      Then the pixel at 5, 5 of the window is "#ff0000"
      And the pixel at 15, 5 of the window is "#0000ff"
      And the pixel at 50, 5 of the window is "#0000ff"

    Scenario: A gradient wins over the fill item
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Rectangle {
          width: 100; height: 100
          Row {
            id: tile; width: 20; height: 20; layer.enabled: true; visible: false
            Rectangle { width: 10; height: 20; color: "red" }
            Rectangle { width: 10; height: 20; color: "blue" }
          }
          Shape {
            width: 100; height: 100
            ShapePath {
              fillItem: tile; strokeColor: "transparent"
              fillGradient: LinearGradient {
                x2: 100
                GradientStop { position: 0; color: "black" }
                GradientStop { position: 1; color: "white" }
              }
              PathRectangle { width: 100; height: 100 }
            }
          }
        }
        """
      Then the pixel at 5, 5 of the window is within 6 of "#0d0d0d"
      And the pixel at 50, 5 of the window is within 6 of "#808080"

    Scenario: An item that is not a texture leaves the fill colour
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Rectangle {
          width: 100; height: 100
          Rectangle { id: plain; width: 20; height: 20; color: "green"; visible: false }
          Shape {
            width: 100; height: 100
            ShapePath {
              fillItem: plain; fillColor: "yellow"; strokeColor: "transparent"
              PathRectangle { width: 100; height: 100 }
            }
          }
        }
        """
      Then the pixel at 5, 5 of the window is "#ffff00"
      And the pixel at 50, 50 of the window is "#ffff00"

    Scenario: An Image's pixels fill one to a pixel, upright, moved by the fill's transform
      Given a 20 by 20 image file "quadrants.png" of quadrants "#ff0000, #00ff00, #0000ff, #ffff00"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Rectangle {
          width: 100; height: 100
          Image { id: picture; source: "quadrants.png"; visible: false }
          Shape {
            width: 100; height: 100
            ShapePath {
              fillItem: picture; fillTransform: PlanarTransform.fromTranslate(30, 30)
              strokeColor: "transparent"
              PathRectangle { width: 100; height: 100 }
            }
          }
        }
        """
      Then the pixel at 35, 35 of the window is "#ff0000"
      And the pixel at 45, 35 of the window is "#00ff00"
      And the pixel at 35, 45 of the window is "#0000ff"
      And the pixel at 45, 45 of the window is "#ffff00"
      And the pixel at 5, 5 of the window is "#ff0000"
      And the pixel at 95, 35 of the window is "#00ff00"
      And the pixel at 5, 95 of the window is "#0000ff"
      And the pixel at 95, 95 of the window is "#ffff00"

  @qt-parity
  Rule: The fill's transform moves a gradient, never a plain colour

    Scenario: A scaled gradient ends sooner
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Rectangle {
          width: 100; height: 100
          Shape {
            width: 100; height: 100
            ShapePath {
              strokeColor: "transparent"
              fillTransform: PlanarTransform.fromScale(0.5, 1)
              fillGradient: LinearGradient {
                x2: 100
                GradientStop { position: 0; color: "black" }
                GradientStop { position: 1; color: "white" }
              }
              PathRectangle { width: 100; height: 100 }
            }
          }
        }
        """
      Then the pixel at 10, 5 of the window is within 6 of "#343434"
      And the pixel at 40, 5 of the window is within 6 of "#cecece"
      And the pixel at 60, 5 of the window is "#ffffff"

    Scenario: A plain colour stays where it is
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Rectangle {
          width: 100; height: 100
          Shape {
            width: 100; height: 100
            ShapePath {
              fillColor: "red"; strokeColor: "transparent"
              fillTransform: PlanarTransform.fromTranslate(30, 0)
              PathRectangle { width: 100; height: 100 }
            }
          }
        }
        """
      Then the pixel at 5, 5 of the window is "#ff0000"
      And the pixel at 35, 5 of the window is "#ff0000"
