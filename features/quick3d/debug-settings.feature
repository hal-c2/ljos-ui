# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick3d-debugsettings.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-sceneenvironment.html#debugSettings-prop
# Measured on qml6 6.12.0 off-screen on its OpenGL backend. Not tagged
# @qt-parity: the nightly oracle has no QtQuick3D.

Feature: An environment's debug settings
  Every SceneEnvironment has a DebugSettings of its own. wireframeEnabled
  draws each mesh's triangles as lines, in the colour the material shades
  them. materialOverride draws, in place of the shaded picture, one of the
  terms the material is shaded from: the colours as light (base colour,
  diffuse, specular, emission) as the picture shows light, and the rest
  (roughness, metalness, shadow occlusion, ambient occlusion, the directions
  and F0) as their plain values, a direction from -1 to 1 taken to 0 to 1.

  # A square of PrincipledMaterial fills most of the view, facing the
  # camera, under a directional light turned 30° down and 20° aside. Its
  # surface is the same everywhere but for the light's highlight.
  Background:
    Given the file "Square.qml":
      """qml
      import QtQuick3D
      Model {
        source: "#Rectangle"; scale: Qt.vector3d(3, 3, 1)
        materials: PrincipledMaterial {
          baseColor: "#4080c0"; metalness: 0.25; roughness: 0.6
          emissiveFactor: Qt.vector3d(0.1, 0.2, 0.3)
        }
      }
      """
    And the QML:
      """qml
      import QtQuick
      import QtQuick3D
      Rectangle {
        id: root; objectName: "root"
        width: 100; height: 100; color: "black"
        property int term: DebugSettings.None
        function showF0() { term = DebugSettings.F0 }
        property bool lines: false
        property bool wire: env.debugSettings.wireframeEnabled
        property int shown: env.debugSettings.materialOverride
        property bool cascades: env.debugSettings.drawCascades
        View3D {
          anchors.fill: parent
          environment: SceneEnvironment {
            id: env
            clearColor: "#000000"; backgroundMode: SceneEnvironment.Color
            debugSettings.materialOverride: root.term
            debugSettings.wireframeEnabled: root.lines
          }
          PerspectiveCamera { z: 300 }
          DirectionalLight { eulerRotation.x: -30; eulerRotation.y: 20 }
          Square {}
        }
      }
      """

  Rule: An environment's debug settings start as Qt's do

    Scenario: Nothing is overridden at first
      Then the property "wire" of "root" is false
      And the property "shown" of "root" is 0
      And the property "cascades" of "root" is false
      And the pixel at 50, 50 of the window is within 4 of "#6699c8"

    Scenario: What is set through the environment reads back
      When the property "term" of "root" is set to 9
      And the property "lines" of "root" is set to true
      Then the property "shown" of "root" is 9
      And the property "wire" of "root" is true

  Rule: A wireframe draws the triangles' edges and nothing between them

    Scenario: The square's edges are drawn in its shaded colour
      When the property "lines" of "root" is set to true
      Then the pixel at 30, 50 of the window is "#000000"
      And the pixel at 70, 40 of the window is "#000000"

    Scenario: The square is whole again with the wireframe off
      When the property "lines" of "root" is set to true
      And the property "lines" of "root" is set to false
      Then the pixel at 30, 50 of the window is within 4 of "#6699c8"

  Rule: A material override draws one term of the shading

    Scenario Outline: The term <name>
      When the property "term" of "root" is set to <term>
      Then the pixel at 30, 30 of the window is within <near> of "<colour>"

      Examples:
        | name             | term | colour  | near |
        | BaseColor        | 1    | #4080c0 | 2    |
        | Roughness        | 2    | #999999 | 2    |
        | Metalness        | 3    | #404040 | 2    |
        | Diffuse          | 4    | #2a5986 | 4    |
        | Specular         | 5    | #182535 | 8    |
        | ShadowOcclusion  | 6    | #ffffff | 2    |
        | Emission         | 7    | #597b95 | 2    |
        | AmbientOcclusion | 8    | #ffffff | 2    |
        | Normals          | 9    | #8080ff | 2    |
        | Tangents         | 10   | #ff8080 | 2    |
        | Binormals        | 11   | #80ff80 | 2    |
        | F0               | 12   | #0b1529 | 2    |

    Scenario: Each term is named on DebugSettings
      When the method "showF0" of "root" is called
      Then the property "shown" of "root" is 12

  Rule: Shadow occlusion is how much of a light a shadow leaves

    # A cube between the light and the square throws its whole shadow
    # (shadowFactor 100) on the square just right of the middle.
    Scenario: Where the shadow falls is black, elsewhere white
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          width: 100; height: 100
          environment: SceneEnvironment {
            clearColor: "#000000"; backgroundMode: SceneEnvironment.Color
            debugSettings.materialOverride: DebugSettings.ShadowOcclusion
          }
          PerspectiveCamera { z: 300 }
          DirectionalLight { castsShadow: true; shadowFactor: 100; eulerRotation.y: -40 }
          Model {
            source: "#Rectangle"; scale: Qt.vector3d(3, 3, 1)
            materials: PrincipledMaterial { baseColor: "#4080c0" }
          }
          Model {
            source: "#Cube"; x: -60; z: 100; scale: Qt.vector3d(0.6, 0.6, 0.6)
            receivesShadows: false
            materials: PrincipledMaterial { baseColor: "#4080c0" }
          }
        }
        """
      Then the pixel at 56, 50 of the window is within 2 of "#000000"
      And the pixel at 56, 30 of the window is within 2 of "#ffffff"
