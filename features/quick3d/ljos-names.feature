# Sources:
#   docs/DIALECT.md §4.1 (modules), §6.1 (what the pass lowers)
#   https://github.com/hal-c2/ljos-ui/issues/1248
# Qt has no `Ljos.Scene3D`: every scenario is `@ljos-only`. The scenes are
# the ones the QtQuick3D features draw, imported under Ljós's names.

@ljos-only
Feature: Ljós's names for Qt's 3D scenes
  `Ljos.Scene3D` has every type of `QtQuick3D` under its own name, and
  `Ljos.Scene3D.Helpers`, `Ljos.Scene3D.Particles`,
  `Ljos.Scene3D.Physics` and `Ljos.Scene3D.Effects` have those of
  `QtQuick3D.Helpers`, `QtQuick3D.Particles3D`, `QtQuick3D.Physics` and
  `QtQuick3D.Effects`. A file in Ljós's API
  imports them beside `Ljos.Ui`, and they are the same types as Qt's
  modules make.

  Rule: A file in Ljós's API draws a scene with Ljós's names

    Scenario: A model in Ljos.Scene3D is drawn as QtQuick3D's is
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Scene3D
        Rectangle {
          width: 200; height: 200; fill: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment { clearColor: "#202020"; backgroundMode: SceneEnvironment.Color }
            OrthographicCamera { z: 600 }
            Model {
              source: "#Rectangle"
              materials: DefaultMaterial { lighting: DefaultMaterial.NoLighting; diffuseColor: "red" }
            }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 4 of "#ff0000"
      And the pixel at 10, 10 of the window is within 4 of "#202020"

    # `AxisHelper` is written in QML: Ljós's name for the module takes the
    # same file.
    Scenario: The helpers, particles and physics are in their own modules of the family
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Scene3D
        import Ljos.Scene3D.Helpers
        import Ljos.Scene3D.Particles
        import Ljos.Scene3D.Physics
        Item {
          width: 200; height: 200
          View3D {
            anchors.fill: parent
            PerspectiveCamera { z: 300 }
            AxisHelper { objectName: "axes"; enableXYGrid: true }
            Model { geometry: GridGeometry { objectName: "grid"; horizontalLines: 4 } }
            ParticleSystem3D { objectName: "particles"; running: false }
          }
          PhysicsWorld { objectName: "world"; running: false }
        }
        """
      Then the property "enableXYGrid" of "axes" is true
      And the property "horizontalLines" of "grid" is 4
      And the property "running" of "particles" is false
      And the property "running" of "world" is false

  Rule: Qt's 3D scene lowered to Ljós's API is drawn the same

    Scenario: A QtQuick3D scene lowered to Ljos.Scene3D is drawn as written
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment { clearColor: "#202020"; backgroundMode: SceneEnvironment.Color }
            OrthographicCamera { z: 600 }
            Model {
              source: "#Rectangle"
              materials: DefaultMaterial { lighting: DefaultMaterial.NoLighting; diffuseColor: "red" }
            }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 4 of "#ff0000"
      And the pixel at 10, 10 of the window is within 4 of "#202020"
