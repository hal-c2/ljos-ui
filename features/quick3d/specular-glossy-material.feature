# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick3d-specularglossymaterial.html
#   https://github.com/KhronosGroup/glTF/tree/main/extensions/2.0/Archived/KHR_materials_pbrSpecularGlossiness
# Measured on qml6 6.12.1 off-screen (OpenGL), but for the glTF file: that
# qml6 has no asset import plugin, so the file's square is expected to look
# as the same material written in QML does. Not tagged @qt-parity: the
# nightly oracle has no QtQuick3D.

Feature: SpecularGlossyMaterial lights a model by its specular colour and glossiness
  A SpecularGlossyMaterial is the specular/glossiness way of describing a
  physically based surface: albedoColor is the colour it scatters,
  specularColor the colour it reflects, and glossiness how sharp the
  reflection is, the opposite of roughness. The brighter the specular
  colour, the less of the albedo is scattered. Maps multiply each value, a
  glossiness map read from its alpha unless glossinessChannel says
  otherwise; the rest of its properties are PrincipledMaterial's.

  # A square, 100 units across, faces an orthographic camera and a
  # directional light that shines the way the camera looks, in front of a
  # background of #202020.
  Background:
    Given a 4 by 4 image file "half.png" filled with "#808080"
    And a 4 by 4 image file "orange.png" filled with "#ff8000"
    And a 4 by 4 image file "red.png" filled with "#ff0000"

  Rule: The colours, glossiness and opacity light the square

    Scenario Outline: <what>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment { clearColor: "#202020"; backgroundMode: SceneEnvironment.Color }
            OrthographicCamera { z: 600 }
            DirectionalLight { }
            Model {
              source: "#Rectangle"
              materials: SpecularGlossyMaterial { <properties> }
            }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 3 of "<colour>"

      Examples:
        | what                                                   | properties                                                                     | colour  |
        | A new material is white                                |                                                                                | #ffffff |
        | A black specular colour leaves the albedo              | albedoColor: "red"; specularColor: "black"; glossiness: 0.5                    | #ff0000 |
        | A grey albedo is scattered as it is                    | albedoColor: "#808080"; specularColor: "black"; glossiness: 0.5                | #808080 |
        | The specular colour is the reflection's                | albedoColor: "black"; specularColor: "red"; glossiness: 0.5                    | #ff0000 |
        | A grey specular colour reflects grey                   | albedoColor: "black"; specularColor: "#808080"; glossiness: 0.5                | #8f8f8f |
        | Albedo and specular add up                             | albedoColor: "#808080"; specularColor: "#808080"; glossiness: 0.5              | #b2b2b2 |
        | A full specular colour scatters no albedo              | albedoColor: "blue"; specularColor: "red"; glossiness: 0.5                     | #ff0000 |
        | Glossiness of 0 spreads the reflection out             | albedoColor: "black"; specularColor: "white"; glossiness: 0                    | #505050 |
        | Glossiness of 0.3 spreads it less                      | albedoColor: "black"; specularColor: "white"; glossiness: 0.3                  | #9c9c9c |
        | A dim reflection grows with glossiness                 | albedoColor: "black"; specularColor: "#404040"; glossiness: 0.6                | #6f6f6f |
        | NoLighting shows the albedo                            | albedoColor: "red"; lighting: SpecularGlossyMaterial.NoLighting                | #ff0000 |
        | emissiveFactor adds its light                          | albedoColor: "black"; specularColor: "black"; emissiveFactor: Qt.vector3d(0, 0.5, 0) | #00bb00 |
        | opacity blends the square over what is behind it       | albedoColor: "red"; specularColor: "black"; opacity: 0.5                       | #8e0f0f |

  Rule: Maps multiply what they stand for

    Scenario Outline: <what>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment { clearColor: "#202020"; backgroundMode: SceneEnvironment.Color }
            OrthographicCamera { z: 600 }
            DirectionalLight { }
            Model {
              source: "#Rectangle"
              materials: SpecularGlossyMaterial {
                <properties>
                <map>: Texture { source: "<file>" }
              }
            }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 3 of "<colour>"

      Examples:
        | what                                                  | map           | file       | properties                                                                                           | colour  |
        | The albedo map is a colour                            | albedoMap     | orange.png | albedoColor: "white"; specularColor: "black"                                                         | #ff8000 |
        | One channel of the albedo map is grey                 | albedoMap     | orange.png | albedoColor: "white"; specularColor: "black"; albedoSingleChannelEnabled: true; albedoChannel: Material.G | #808080 |
        | The specular map is a colour                          | specularMap   | red.png    | albedoColor: "black"; glossiness: 0.5                                                                | #ff0000 |
        | A grey specular map is read as sRGB                   | specularMap   | half.png   | albedoColor: "black"; glossiness: 0.5                                                                | #8f8f8f |
        | One channel of the specular map is grey               | specularMap   | orange.png | albedoColor: "black"; glossiness: 0.5; specularSingleChannelEnabled: true; specularChannel: Material.G | #8f8f8f |
        | The glossiness map's red, as asked, halves it         | glossinessMap | half.png   | albedoColor: "black"; specularColor: "#404040"; glossinessChannel: Material.R                        | #494949 |
        | The glossiness map is read from its alpha by default  | glossinessMap | half.png   | albedoColor: "black"; specularColor: "#404040"                                                       | #ffffff |
        | The glossiness map multiplies glossiness              | glossinessMap | half.png   | albedoColor: "black"; specularColor: "#404040"; glossiness: 0.3; glossinessChannel: Material.R       | #151515 |
        | One channel of the emissive map is grey               | emissiveMap   | orange.png | albedoColor: "black"; specularColor: "black"; emissiveFactor: Qt.vector3d(1, 1, 1); emissiveSingleChannelEnabled: true; emissiveChannel: Material.G | #808080 |

  Rule: Vertex colours tint the albedo and, through masks, stand for other values

    # The meshes, made by features/quick3d/models/gen.py, are squares 100
    # units across whose four corners have the same colour: red in
    # colored.mesh, (0.5, 0, 0, 1) in half-red.mesh and (0.5, 1, 0, 1) in
    # half-red-green.mesh. The colours were measured on qml6 with a
    # ProceduralMesh square of the same vertex colours; Ljós's ProceduralMesh
    # keeps colours but does not draw them yet.
    Scenario Outline: <what>
      Given the model file "<mesh>"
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
            DirectionalLight { }
            Model {
              source: "<mesh>"
              materials: SpecularGlossyMaterial { <properties> }
            }
          }
        }
        """
      When 100 milliseconds pass
      Then the pixel at 100, 100 of the window is within 3 of "<colour>"

      Examples:
        | what                                              | mesh                | properties                                                                                                     | colour  |
        | A vertex colour tints the albedo                  | colored.mesh        | albedoColor: "white"; specularColor: "black"                                                                   | #ff0000 |
        | vertexColorsEnabled false leaves the albedo alone | colored.mesh        | albedoColor: "white"; specularColor: "black"; vertexColorsEnabled: false                                       | #ffffff |
        | Masks on still tint the albedo                    | colored.mesh        | albedoColor: "white"; specularColor: "black"; vertexColorsMaskEnabled: true                                    | #ff0000 |
        | A red glossiness mask sets the glossiness         | half-red.mesh       | albedoColor: "black"; specularColor: "#404040"; vertexColorsMaskEnabled: true; vertexColorRedMask: SpecularGlossyMaterial.GlossinessMask | #484848 |
        | A mask does nothing until masks are enabled       | half-red.mesh       | albedoColor: "black"; specularColor: "#404040"; vertexColorRedMask: SpecularGlossyMaterial.GlossinessMask      | #ffffff |
        | The first channel with the mask is the one read   | half-red-green.mesh | albedoColor: "black"; specularColor: "#404040"; vertexColorsMaskEnabled: true; vertexColorRedMask: SpecularGlossyMaterial.GlossinessMask; vertexColorGreenMask: SpecularGlossyMaterial.GlossinessMask | #484848 |

  Rule: A light probe lights the material as it lights a PrincipledMaterial

    Scenario: A grey probe lights both colours
      Given a 64 by 32 image file "grey.png" filled with "#808080"
      And the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment {
              clearColor: "#202020"; backgroundMode: SceneEnvironment.Color
              lightProbe: Texture { source: "grey.png" }
            }
            OrthographicCamera { z: 600 }
            Model {
              source: "#Rectangle"
              materials: SpecularGlossyMaterial { albedoColor: "#808080"; specularColor: "#808080"; glossiness: 0 }
            }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 4 of "#3d3d3d"

  Rule: A new material has the documented values

    Scenario: The defaults of a SpecularGlossyMaterial
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        SpecularGlossyMaterial { objectName: "sg" }
        """
      Then the property "glossiness" of "sg" is 1
      And the property "glossinessChannel" of "sg" is 3
      And the property "opacityChannel" of "sg" is 3
      And the property "clearcoatRoughnessChannel" of "sg" is 1
      And the property "thicknessChannel" of "sg" is 1
      And the property "minHeightMapSamples" of "sg" is 8
      And the property "maxHeightMapSamples" of "sg" is 32
      And the property "vertexColorsEnabled" of "sg" is true
      And the property "vertexColorsMaskEnabled" of "sg" is false
      And the property "lighting" of "sg" is 1
      And the property "alphaMode" of "sg" is 0
      And the property "blendMode" of "sg" is 0

    Scenario: The masks' values
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        SpecularGlossyMaterial {
          objectName: "sg"
          property int gloss: SpecularGlossyMaterial.GlossinessMask
          property int occlusion: SpecularGlossyMaterial.OcclusionAmountMask
          property int transmission: SpecularGlossyMaterial.TransmissionFactorMask
        }
        """
      Then the property "gloss" of "sg" is 1
      And the property "occlusion" of "sg" is 256
      And the property "transmission" of "sg" is 1024

  Rule: A glTF file's specular-glossiness material is one

    Scenario: A RuntimeLoader draws KHR_materials_pbrSpecularGlossiness
      Given the model file "specgloss.gltf"
      And the QML:
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.AssetUtils
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment { clearColor: "#202020"; backgroundMode: SceneEnvironment.Color }
            OrthographicCamera { z: 600 }
            DirectionalLight { }
            RuntimeLoader { objectName: "loader"; source: "specgloss.gltf" }
          }
        }
        """
      When 100 milliseconds pass
      Then the property "status" of "loader" is 1
      And the property "errorString" of "loader" is ""
      And the pixel at 100, 100 of the window is within 3 of "#8f8f8f"
