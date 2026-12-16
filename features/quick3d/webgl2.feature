# Sources:
#   https://registry.khronos.org/webgl/specs/latest/2.0/
#   https://www.w3.org/TR/webgpu/#limits
#   https://doc.qt.io/qt-6/qml-qtquick3d-debugsettings.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-bakedlightmap.html

# Blocked: the runner has no web surface, and draws 3D on the first adapter
# wgpu ranks, never on its GL backend alone (WebGL 2's). The renderer's own
# test draws these scenes there, a lightmapped wall's among them, which a
# scenario cannot bake and then draw (crates/ljos_3d/tests/it/gl_backend.rs).
# The colours are debug-settings.feature's, whose square this is.
@ljos-only @blocked
Feature: 3D on WebGL 2
  A browser without WebGPU draws a View3D with WebGL 2, and so does a
  device whose only GPU driver is OpenGL ES. Each draw there binds its
  textures from one table of 16, however they are shared out among the
  stages that read them. A model is drawn with its material's maps, the
  shadows, the light probe's two cube maps and, when its light is baked,
  its lightmap; its wireframe also reads the corners of its triangles. The
  renderer keeps every draw within the 16, so a scene draws there as it
  does on WebGPU, rather than the page falling back to another renderer.
  Where a draw would need a 17th, the wireframe of a lightmapped model, its
  edges are lit by the scene's lights as the model would be with no
  lightmap.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick3D
      Rectangle {
        id: root; objectName: "root"
        width: 100; height: 100; color: "black"
        property bool lines: false
        View3D {
          anchors.fill: parent
          environment: SceneEnvironment {
            clearColor: "#000000"; backgroundMode: SceneEnvironment.Color
            debugSettings.wireframeEnabled: root.lines
          }
          PerspectiveCamera { z: 300 }
          DirectionalLight { eulerRotation.x: -30; eulerRotation.y: 20 }
          Model {
            source: "#Rectangle"; scale: Qt.vector3d(3, 3, 1)
            materials: PrincipledMaterial {
              baseColor: "#4080c0"; metalness: 0.25; roughness: 0.6
              emissiveFactor: Qt.vector3d(0.1, 0.2, 0.3)
            }
          }
        }
      }
      """

  Rule: Every draw binds 16 textures or fewer

    Scenario: A shaded square is drawn on WebGL 2
      Then the pixel at 30, 50 of the window is within 8 of "#6699c8"

    Scenario: A shaded square's wireframe is drawn on WebGL 2
      When the property "lines" of "root" is set to true
      Then the pixel at 6, 50 of the window is within 8 of "#6699c8"
      And the pixel at 93, 50 of the window is within 8 of "#6699c8"
      And the pixel at 30, 50 of the window is "#000000"
