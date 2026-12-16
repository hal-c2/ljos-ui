# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick3d-lightmapper.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-bakedlightmap.html
#   https://doc.qt.io/qt-6/quick3d-lightmap.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-model.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-light.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-bakedlightmap-obsolete.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-model-obsolete.html
# Not yet verified on Qt: QtQuick3D is not installed beside qml6 on the
# reference machine. The expectations come from the documentation; each
# Rule is tagged as checked against Qt once qml6 has checked it.

Feature: Baked lightmaps
  A scene's light can be baked ahead of time into lightmaps: pictures of
  the light that falls on each model, direct and bounced. A Lightmapper
  in the scene's environment says how to bake and which file holds the
  maps. A model takes part when it is used in baked lighting and its
  BakedLightmap gives it a key; a light takes part by its bake mode.
  Started with --bake-lightmaps, the application bakes the scene it
  shows, writes the file and quits. Run normally, it draws each keyed
  model with its map from the file, and a missing file draws the scene
  as it would be without one.

  Rule: A bake asked for on the command line writes the file and quits

    # The scene: a lit wall the camera looks at, its map at "maps". It is
    # loaded once the application has its command line.
    Background:
      Given the file "Scene.qml":
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          id: view; objectName: "view"; width: 40; height: 40
          environment: SceneEnvironment {
            lightmapper: Lightmapper {
              objectName: "lightmapper"
              source: "file:///maps/lightmaps.bin"
              samples: 4; bounces: 1; texelsPerUnit: 0.5; denoiseSigma: 0
            }
          }
          OrthographicCamera { z: 300 }
          DirectionalLight { objectName: "sun"; bakeMode: Light.BakeModeAll }
          Model {
            objectName: "wall"; source: "#Rectangle"; scale: Qt.vector3d(0.2, 0.2, 1)
            usedInBakedLighting: true
            bakedLightmap: BakedLightmap { objectName: "map"; key: "wall" }
            materials: DefaultMaterial { }
          }
        }
        """

    Scenario: --bake-lightmaps bakes the scene, writes the maps and quits
      Given the application is started with the arguments "--bake-lightmaps"
      And the application may write files under "maps"
      And the text file "maps/README.txt":
        """
        Lightmaps baked from Scene.qml.
        """
      When "Scene.qml" is loaded
      And 3 seconds pass
      Then the application was asked to quit
      And the file "maps/lightmaps.bin" has been written
      And the file "maps/lightmaps.bin.raw" has been written
      And the log has no warning matching "Lightmapper"

    # two-squares.mesh (features/quick3d/models/gen.py): two sub-meshes,
    # each a square 40 across, either side of the origin. Both are laid out
    # in the model's one map.
    Scenario: A model drawn by a mesh file's sub-meshes is baked into its one map
      Given the model file "two-squares.mesh"
      And the file "Pair.qml":
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          width: 200; height: 200
          environment: SceneEnvironment {
            lightmapper: Lightmapper {
              source: "file:///maps/lightmaps.bin"
              samples: 4; bounces: 1; texelsPerUnit: 0.5; denoiseSigma: 0
            }
          }
          OrthographicCamera { z: 300 }
          DirectionalLight { bakeMode: Light.BakeModeAll }
          Model {
            source: "two-squares.mesh"
            usedInBakedLighting: true
            bakedLightmap: BakedLightmap { key: "pair" }
            materials: [ DefaultMaterial { }, DefaultMaterial { } ]
          }
        }
        """
      And the application is started with the arguments "--bake-lightmaps"
      And the application may write files under "maps"
      And the text file "maps/README.txt":
        """
        Lightmaps baked from Pair.qml.
        """
      When "Pair.qml" is loaded
      And 3 seconds pass
      Then the application was asked to quit
      And the file "maps/lightmaps.bin" has been written
      And the log has no warning matching "Lightmapper"

    Scenario: A bake where the application may not write warns and still quits
      Given the application is started with the arguments "--bake-lightmaps"
      When "Scene.qml" is loaded
      And 3 seconds pass
      Then the file "maps/lightmaps.bin" does not exist
      And the application was asked to quit
      And the log has a warning matching "Lightmapper: .*may not write"

    Scenario: Without being asked, the application bakes nothing and runs on
      Given the application may write files under "maps"
      When "Scene.qml" is loaded
      And 3 seconds pass
      Then the file "maps/lightmaps.bin" does not exist
      And the application was not asked to quit
      And the log has no warning matching "Lightmapper"

  Rule: What a scene says about baking, and what it leaves as the defaults

    Scenario: The scene's settings are kept
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          width: 40; height: 40
          environment: SceneEnvironment {
            lightmapper: Lightmapper {
              objectName: "lightmapper"; samples: 4; bounces: 1; texelsPerUnit: 0.5
            }
          }
          DirectionalLight { objectName: "sun"; bakeMode: Light.BakeModeAll }
          Model {
            objectName: "wall"; source: "#Rectangle"; usedInBakedLighting: true
            bakedLightmap: BakedLightmap { objectName: "map"; key: "wall" }
          }
        }
        """
      Then the property "samples" of "lightmapper" is 4
      And the property "bounces" of "lightmapper" is 1
      And the property "texelsPerUnit" of "lightmapper" is 0.5
      And the property "key" of "map" is "wall"
      And the property "usedInBakedLighting" of "wall" is true
      And the property "bakeMode" of "sun" is 2

    Scenario: A Lightmapper, a BakedLightmap, a model and a light left alone
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          width: 40; height: 40
          environment: SceneEnvironment {
            lightmapper: Lightmapper { objectName: "lightmapper" }
          }
          DirectionalLight { objectName: "sun" }
          Model {
            objectName: "wall"; source: "#Rectangle"
            bakedLightmap: BakedLightmap { objectName: "map" }
          }
        }
        """
      Then the property "opacityThreshold" of "lightmapper" is 0.5
      And the property "bias" of "lightmapper" is 0.005
      And the property "adaptiveBiasEnabled" of "lightmapper" is true
      And the property "indirectLightEnabled" of "lightmapper" is true
      And the property "samples" of "lightmapper" is 256
      And the property "indirectLightWorkgroupSize" of "lightmapper" is 32
      And the property "bounces" of "lightmapper" is 3
      And the property "indirectLightFactor" of "lightmapper" is 1
      And the property "denoiseSigma" of "lightmapper" is 8
      And the property "texelsPerUnit" of "lightmapper" is 1
      And the property "source" of "lightmapper" is "file:lightmaps.bin"
      And the property "enabled" of "map" is true
      And the property "key" of "map" is ""
      And the property "loadPrefix" of "map" is ""
      And the property "usedInBakedLighting" of "wall" is false
      And the property "lightmapBaseResolution" of "wall" is 1024
      And the property "bakeMode" of "sun" is 0

  Rule: loadPrefix and lightmapBaseResolution are kept and change nothing

    # Since 6.10 the file is the Lightmapper's source and a map is sized
    # by texelsPerUnit: the documentation gives both as having no effect.

    Scenario: A load prefix and a base resolution are kept as written
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          width: 40; height: 40
          Model {
            objectName: "wall"; source: "#Rectangle"; lightmapBaseResolution: 128
            bakedLightmap: BakedLightmap {
              objectName: "map"; key: "wall"; loadPrefix: "qrc:/elsewhere"
            }
          }
        }
        """
      Then the property "loadPrefix" of "map" is "qrc:/elsewhere"
      And the property "lightmapBaseResolution" of "wall" is 128

    Scenario: A bake writes the Lightmapper's source whatever the load prefix
      Given the file "Scene.qml":
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          width: 40; height: 40
          environment: SceneEnvironment {
            lightmapper: Lightmapper {
              source: "file:///maps/lightmaps.bin"
              samples: 4; bounces: 1; texelsPerUnit: 0.5; denoiseSigma: 0
            }
          }
          OrthographicCamera { z: 300 }
          DirectionalLight { bakeMode: Light.BakeModeAll }
          Model {
            source: "#Rectangle"; scale: Qt.vector3d(0.2, 0.2, 1)
            usedInBakedLighting: true; lightmapBaseResolution: 128
            bakedLightmap: BakedLightmap { key: "wall"; loadPrefix: "elsewhere" }
            materials: DefaultMaterial { }
          }
        }
        """
      And the application is started with the arguments "--bake-lightmaps"
      And the application may write files under "maps"
      And the text file "maps/README.txt":
        """
        Where the maps go.
        """
      When "Scene.qml" is loaded
      And 3 seconds pass
      Then the application was asked to quit
      And the file "maps/lightmaps.bin" has been written
      And the file "elsewhere/lightmaps.bin" does not exist
