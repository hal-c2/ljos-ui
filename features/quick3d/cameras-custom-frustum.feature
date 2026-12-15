# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick3d-customcamera.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-frustumcamera.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-camera.html
# Measured on qml6 6.12.0 off-screen on its OpenGL backend. Not tagged
# @qt-parity: the nightly oracle has no QtQuick3D.

Feature: Cameras with a projection of their own
  A CustomCamera draws through the projection matrix the application gives
  it, written as OpenGL writes one. A FrustumCamera is a perspective camera
  whose top, bottom, left and right say where the view's edges cross the
  near plane, so its view can lie off to one side of where it looks.

  # A red square 60 units across, 300 units in front of the camera, in a
  # view twice as wide as it is tall. The frustum reaches from x -50 to 150
  # and y -50 to 50 at the near plane 100 units out: three times that, from
  # -150 to 450 and -150 to 150, where the square is. So the square covers
  # pixels 40 to 59 across and down, a quarter of the way in, and not the
  # middle. The custom camera's matrix is the same frustum's.
  Background:
    Given the file "Measured.qml":
      """qml
      import QtQuick
      import QtQuick3D
      Rectangle {
        width: 200; height: 100; color: "black"
        property View3D view
        property real toX: 0; property real toY: 0; property real toZ: 0
        property real fromX: -1; property real fromZ: -1
        property real asideX: 0; property real asideY: 0; property real asideZ: -1
        property string hit: ""
        function measure() {
          const at = view.camera.mapToViewport(Qt.vector3d(0, 0, 0))
          toX = at.x; toY = at.y; toZ = at.z
          const back = view.camera.mapFromViewport(Qt.vector3d(0.25, 0.5, 200))
          fromX = back.x; fromZ = back.z
        }
        function measureAside() {
          const p = view.camera.mapFromViewport(Qt.vector3d(0.5, 0.25, 200))
          asideX = p.x; asideY = p.y; asideZ = p.z
        }
        function centre() { view.camera.projection.m13 = 0 }
        function endless() { view.camera.projection = Qt.matrix4x4(1, 0, 0.5, 0, 0, 2, 0, 0, 0, 0, -1, -200, 0, 0, -1, 0) }
        function pickAt(x, y) { const r = view.pick(x, y); hit = r.objectHit ? r.objectHit.objectName : "nothing" }
      }
      """
    And the file "Square.qml":
      """qml
      import QtQuick3D
      Model {
        objectName: "square"; source: "#Rectangle"; pickable: true
        scale: Qt.vector3d(0.6, 0.6, 1)
        materials: DefaultMaterial {
          lighting: DefaultMaterial.NoLighting; diffuseColor: "red"
        }
      }
      """
    And the QML:
      """qml
      import QtQuick
      import QtQuick3D
      Measured {
        id: root; objectName: "root"; view: view
        property bool custom: false
        readonly property string blankRows: [1, 2, 3, 4].map(r => [1, 2, 3, 4].map(c => blank.projection["m" + r + c]).join(",")).join(";")
        View3D {
          id: view; anchors.fill: parent
          environment: SceneEnvironment { clearColor: "#202020"; backgroundMode: SceneEnvironment.Color }
          camera: root.custom ? custom : frustum
          FrustumCamera {
            id: frustum; objectName: "frustum"; z: 300; clipNear: 100
            left: -50; right: 150; top: 50; bottom: -50
          }
          FrustumCamera { objectName: "plain" }
          CustomCamera {
            id: custom; objectName: "custom"; z: 300
            projection: Qt.matrix4x4(1, 0, 0.5, 0, 0, 2, 0, 0, 0, 0, -1100 / 900,
                                     -200000 / 900, 0, 0, -1, 0)
          }
          CustomCamera { id: blank; objectName: "blank" }
          Square {}
        }
      }
      """

  Rule: Each starts as Qt's does

    Scenario: A new frustum is all zero and a new projection is the identity
      Then the property "top" of "plain" is 0
      And the property "bottom" of "plain" is 0
      And the property "left" of "plain" is 0
      And the property "right" of "plain" is 0
      And the property "clipFar" of "plain" is 10000
      And the property "frustumCullingEnabled" of "blank" is false
      And the property "blankRows" of "root" is "1,0,0,0;0,1,0,0;0,0,1,0;0,0,0,1"

  Rule: A FrustumCamera's edges are where its near plane is cut

    Scenario: The square is drawn a quarter of the way across
      Then the pixel at 50, 50 of the window is within 2 of "#ff0000"
      And the pixel at 40, 40 of the window is within 2 of "#ff0000"
      And the pixel at 100, 50 of the window is "#1e1e1e"
      And the pixel at 36, 50 of the window is "#1e1e1e"
      And the pixel at 63, 50 of the window is "#1e1e1e"

    Scenario: A frustum made even draws the square in the middle
      When the property "left" of "frustum" is set to -100
      And the property "right" of "frustum" is set to 100
      Then the pixel at 100, 50 of the window is within 2 of "#ff0000"
      And the pixel at 50, 50 of the window is "#1e1e1e"

    # A frustum with no width or no height sees nothing, as on qml6 6.12.1.
    Scenario Outline: A frustum of no <span> draws nothing
      When the property "<low>" of "frustum" is set to 20
      And the property "<high>" of "frustum" is set to 20
      Then the pixel at 50, 50 of the window is "#1e1e1e"
      And the pixel at 100, 50 of the window is "#1e1e1e"

      Examples:
        | span   | low    | high  |
        | width  | left   | right |
        | height | bottom | top   |

  Rule: A CustomCamera draws through the matrix it is given

    Scenario: The same frustum, given as a matrix, draws the same picture
      When the property "custom" of "root" is set to true
      Then the pixel at 50, 50 of the window is within 2 of "#ff0000"
      And the pixel at 100, 50 of the window is "#1e1e1e"
      And the pixel at 63, 50 of the window is "#1e1e1e"

    Scenario: Writing one member of the matrix redraws through the new one
      When the property "custom" of "root" is set to true
      And the method "centre" of "root" is called
      Then the pixel at 100, 50 of the window is within 2 of "#ff0000"
      And the pixel at 50, 50 of the window is "#1e1e1e"

    # The far plane at infinity: the matrix's depth row is -1, -2 × near.
    Scenario: A matrix with no far plane keeps its near one
      When the property "custom" of "root" is set to true
      And the method "endless" of "root" is called
      And the method "measure" of "root" is called
      Then the pixel at 50, 50 of the window is within 2 of "#ff0000"
      And the property "toX" of "root" is within 0.001 of 0.25
      And the property "toZ" of "root" is within 0.01 of 200

    Scenario: A camera that culls leaves out what is out of its view
      When the property "custom" of "root" is set to true
      And the property "frustumCullingEnabled" of "custom" is set to true
      Then the pixel at 50, 50 of the window is within 2 of "#ff0000"
      When the property "x" of "square" is set to 2000
      Then the pixel at 50, 50 of the window is "#1e1e1e"

  Rule: Each maps a point to the view where it draws it, and back

    Scenario Outline: A point maps to the view and back through <camera>
      When the property "custom" of "root" is set to <custom>
      And the method "measure" of "root" is called
      Then the property "toX" of "root" is within 0.001 of 0.25
      And the property "toY" of "root" is within 0.001 of 0.5
      And the property "toZ" of "root" is within 0.01 of 200
      And the property "fromX" of "root" is within 0.01 of 0
      And the property "fromZ" of "root" is within 0.01 of 0

      Examples:
        | camera                | custom |
        | the frustum's edges   | false  |
        | the matrix            | true   |

  # Qt 6.12's View3D.pick sends its ray through the middle of the view for
  # these cameras whatever their frustum, so it hits the square at the
  # view's middle, where nothing is drawn. Ljós picks what is drawn.
  @ljos-only
  Rule: A pick goes through the camera's own projection

    Scenario Outline: Picking where the square is drawn
      When the property "custom" of "root" is set to <custom>
      And the method "pickAt" of "root" is called with 50, 50
      Then the property "hit" of "root" is "square"
      When the method "pickAt" of "root" is called with 100, 50
      Then the property "hit" of "root" is "nothing"

      Examples:
        | custom |
        | false  |
        | true   |

    # With its far plane at infinity the far end of every ray is a point at
    # infinity, a direction. Qt 6.12 picks through the middle here as well.
    Scenario: A matrix with no far plane still picks
      When the property "custom" of "root" is set to true
      And the method "endless" of "root" is called
      And the method "pickAt" of "root" is called with 50, 50
      Then the property "hit" of "root" is "square"
      When the method "pickAt" of "root" is called with 100, 50
      Then the property "hit" of "root" is "nothing"

    # Qt 6.12 maps the point aside to 137.3, 68.6, 25.4, short of the
    # square's plane; the point 200 past the near plane is on it, at
    # 150, 75, 0.
    Scenario: A matrix with no far plane maps a point back
      When the property "custom" of "root" is set to true
      And the method "endless" of "root" is called
      And the method "measureAside" of "root" is called
      Then the property "asideX" of "root" is within 0.01 of 150
      And the property "asideY" of "root" is within 0.01 of 75
      And the property "asideZ" of "root" is within 0.01 of 0
