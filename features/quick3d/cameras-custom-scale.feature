# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick3d-customcamera.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-directionallight.html
# Not tagged @qt-parity: the nightly oracle has no QtQuick3D.

Feature: A camera's projection scaled as a whole
  A projection maps a point to homogeneous coordinates that are divided by
  their w, so a CustomCamera's matrix multiplied through by any positive
  number draws the same picture, as long as its entries stay ones an f32
  holds; a negative one turns w below zero, which clips everything. What is
  worked out from its inverse, as a directional light's cascaded shadow is,
  comes out the same too.

  # The shadows feature's scene through a CustomCamera: a white wall 400
  # units across faces the camera, an orthographic projection one scene unit
  # to a pixel, with the view's centre on the scene's origin. A cube 100
  # across stands 100 in front of the wall's middle, and the sun, turned 45°
  # about y, casts its shadow on the wall from x -200 to 0, through one
  # cascade: pixel 25, 100 is in it and pixel 175, 100 is not. The matrix is
  # Qt's orthographic one for near 10 and far 10000, and "shrink" multiplies
  # it through by 2^-35, which leaves its determinant too small for an f32.
  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick3D
      Rectangle {
        id: root; objectName: "root"; width: 200; height: 200; color: "black"
        function shrink() {
          const k = Math.pow(2, -35)
          custom.projection = Qt.matrix4x4(k / 100, 0, 0, 0, 0, k / 100, 0, 0,
            0, 0, -2 * k / 9990, -10010 * k / 9990, 0, 0, 0, k)
        }
        View3D {
          anchors.fill: parent; camera: custom
          environment: SceneEnvironment { clearColor: "#202020"; backgroundMode: SceneEnvironment.Color }
          CustomCamera {
            id: custom; z: 600
            projection: Qt.matrix4x4(1 / 100, 0, 0, 0, 0, 1 / 100, 0, 0,
              0, 0, -2 / 9990, -10010 / 9990, 0, 0, 0, 1)
          }
          DirectionalLight { eulerRotation.y: 45; castsShadow: true; csmNumSplits: 1 }
          Model { source: "#Rectangle"; scale: Qt.vector3d(4, 4, 1); materials: DefaultMaterial {} }
          Model { source: "#Cube"; z: 100; materials: DefaultMaterial {} }
        }
      }
      """

  Rule: A projection scaled as a whole casts the same shadows

    Scenario: The cube's shadow falls on the wall through the matrix as given
      Then the pixel at 25, 100 of the window is within 8 of "#757575"
      And the pixel at 175, 100 of the window is within 4 of "#dbdbdb"

    Scenario: The cube's shadow falls in the same place through the matrix scaled down
      When the method "shrink" of "root" is called
      Then the pixel at 25, 100 of the window is within 8 of "#757575"
      And the pixel at 175, 100 of the window is within 4 of "#dbdbdb"
