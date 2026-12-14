# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick3d-resourceloader.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-renderstats.html
# What a frame uploads is counted by Ljós's renderer, so only Ljós is held
# to these numbers (as in performance.feature).

@ljos-only
Feature: ResourceLoader
  A ResourceLoader keeps the textures, meshes and geometries it lists in
  the GPU's memory, uploaded before any model draws with them and kept
  there while nothing does, until they leave its lists or it goes. A
  model that later draws with one of them uploads nothing new for it.

  # 64 by 64 texels of four bytes: 16384 bytes for the texture.
  Background:
    Given a 64 by 64 image file "checker.png" filled with "#3366cc"
    And the QML:
      """qml
      import QtQuick
      import QtQuick3D
      import QtQuick3D.Helpers
      Rectangle {
        id: root; objectName: "root"; width: 100; height: 100; color: "black"
        property bool listed: true
        property bool shown: false
        readonly property int kept: resources.textures.length
        Texture { id: checker; source: "checker.png" }
        View3D {
          anchors.fill: parent
          environment: SceneEnvironment { clearColor: "black"; backgroundMode: SceneEnvironment.Color }
          OrthographicCamera { z: 300 }
          ResourceLoader {
            id: resources; objectName: "resources"
            textures: root.listed ? [checker] : []; meshSources: ["#Sphere"]
          }
          Model {
            visible: root.shown; source: "#Rectangle"
            materials: DefaultMaterial { lighting: DefaultMaterial.NoLighting; diffuseMap: checker }
          }
        }
        RenderStatistics { id: stats; objectName: "stats" }
        Timer { interval: 100; repeat: true; running: true; onTriggered: stats.refresh() }
      }
      """

  Rule: What it lists is uploaded before anything draws with it

    Scenario: A listed texture is uploaded while no model shows it
      When 100 milliseconds pass
      Then the pixel at 50, 50 of the window is within 2 of "#000000"
      When 200 milliseconds pass
      Then the property "textureUploadBytes" of "stats" is at least 16384

    Scenario: A model that then draws with it uploads nothing new
      When 100 milliseconds pass
      Then the pixel at 50, 50 of the window is within 2 of "#000000"
      When 200 milliseconds pass
      And the property "shown" of "root" is set to true
      Then the pixel at 50, 50 of the window is within 2 of "#3366cc"
      When 200 milliseconds pass
      Then the property "textureUploads" of "stats" is 0

  Rule: What it does not list is not uploaded for it

    Scenario: A texture no model shows and no ResourceLoader lists is not uploaded
      When the property "listed" of "root" is set to false
      And 100 milliseconds pass
      Then the pixel at 50, 50 of the window is within 2 of "#000000"
      When 200 milliseconds pass
      Then the property "textureUploadBytes" of "stats" is at most 0

  Rule: Its lists are what it was given

    Scenario: The textures it keeps are read back
      Then the property "kept" of "root" is 1

  Rule: A built-in mesh it lists is made, not read

    Scenario: "#Sphere" in its mesh sources is not looked for as a file
      When 100 milliseconds pass
      Then the log has no warning matching "Sphere"
