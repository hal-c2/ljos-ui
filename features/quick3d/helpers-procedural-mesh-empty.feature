# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick3d-helpers-proceduralmesh.html
# Qt 6.11 (qml6, offscreen) draws nothing for an empty ProceduralMesh and
# prints nothing; QtQuick3D is not installed beside the reference machine's
# qml6, so this runs on Ljós only.

@ljos-only
Feature: An empty mesh made from lists
  A script fills positions in later, or empties them when there is nothing
  to show right now. An empty list is a mesh of nothing, not a mistake: it
  draws nothing and says nothing.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick3D
      import QtQuick3D.Helpers
      Rectangle {
        id: scene; objectName: "scene"
        property bool shown: false
        width: 200; height: 200; color: "black"
        View3D {
          anchors.fill: parent
          environment: SceneEnvironment { clearColor: "#202020"; backgroundMode: SceneEnvironment.Color }
          OrthographicCamera { z: 300 }
          Model {
            geometry: ProceduralMesh {
              positions: scene.shown ? [Qt.vector3d(-40, -40, 0), Qt.vector3d(40, -40, 0), Qt.vector3d(0, 40, 0)] : []
            }
            materials: DefaultMaterial { lighting: DefaultMaterial.NoLighting; diffuseColor: "red"; cullMode: DefaultMaterial.NoCulling }
          }
        }
      }
      """

  Scenario: A mesh with no positions draws nothing and says nothing
    Then the pixel at 100, 110 of the window is "#1e1e1e"
    And the log has no warnings

  Scenario: A mesh whose positions empty again says nothing
    When the property "shown" of "scene" is set to true
    Then the pixel at 100, 110 of the window is "#ff0000"
    When the property "shown" of "scene" is set to false
    Then the pixel at 100, 110 of the window is "#1e1e1e"
    And the log has no warnings
