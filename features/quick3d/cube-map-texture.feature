# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick3d-cubemaptexture.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-sceneenvironment.html#skyBoxCubeMap-prop
#   https://doc.qt.io/qt-6/qml-qtquick3d-textureinput.html
# Measured on qml6 6.12.1 off-screen (OpenGL). Not tagged @qt-parity: the
# nightly oracle has no QtQuick3D.

Feature: A CubeMapTexture is six pictures around the scene
  A CubeMapTexture is a Texture of six square faces, in the order X+, X-,
  Y+, Y-, Z+ and Z-: a .ktx file holding a cube, a list of six files parted
  by ";", or one name with "%p" in it, which stands for posx, negx, posy,
  negy, posz and negz in turn. With backgroundMode SkyBoxCubeMap the view
  shows it behind the scene, each face upright and unmirrored as one looks
  at it from inside, tone mapped as the scene is; the light probe's
  orientation, exposure and blur are not the cube's. A CustomMaterial or an
  Effect reads one through a TextureInput as a samplerCube, by direction.

  # Each face is one colour: posx red, negx green, posy blue, negy yellow,
  # posz magenta, negz cyan. A camera at the origin looks down -Z, so with
  # nothing turned it sees the face that lies that way.
  Background:
    Given a 8 by 8 image file "sky_posx.png" filled with "#ff0000"
    And a 8 by 8 image file "sky_negx.png" filled with "#00ff00"
    And a 8 by 8 image file "sky_posy.png" filled with "#0000ff"
    And a 8 by 8 image file "sky_negy.png" filled with "#ffff00"
    And a 8 by 8 image file "sky_posz.png" filled with "#ff00ff"
    And a 8 by 8 image file "sky_negz.png" filled with "#00ffff"

  Rule: SkyBoxCubeMap shows the cube behind the scene

    Scenario Outline: The camera sees the face <face> looking <where>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment {
              backgroundMode: SceneEnvironment.SkyBoxCubeMap
              skyBoxCubeMap: CubeMapTexture { source: "sky_%p.png" }
            }
            PerspectiveCamera { <turn> }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 2 of "<colour>"

      Examples:
        | where   | turn                  | face | colour  |
        | ahead   |                       | negz | #00ffff |
        | along X | eulerRotation.y: -90  | negx | #00ff00 |
        | back    | eulerRotation.y: 90   | posx | #ff0000 |
        | along Z | eulerRotation.y: 180  | posz | #ff00ff |
        | up      | eulerRotation.x: 90   | posy | #0000ff |
        | down    | eulerRotation.x: -90  | negy | #ffff00 |

    Scenario: Six files parted by ";" are the faces in order
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment {
              backgroundMode: SceneEnvironment.SkyBoxCubeMap
              skyBoxCubeMap: CubeMapTexture {
                source: "sky_posx.png;sky_negx.png;sky_posy.png;sky_negy.png;sky_posz.png;sky_negz.png"
              }
            }
            PerspectiveCamera { eulerRotation.y: -90 }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 2 of "#00ff00"

    # The projection's rows are (1,0,0,0; 0,1,0,0; 0,0,-1,-2; 0,0,-1,0):
    # near 1 and a far plane at infinity, whose corners have w 0.
    Scenario Outline: The cube shows through a far plane at infinity, looking <where>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment {
              backgroundMode: SceneEnvironment.SkyBoxCubeMap
              skyBoxCubeMap: CubeMapTexture { source: "sky_%p.png" }
            }
            CustomCamera {
              <turn>
              projection: Qt.matrix4x4(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, -1, -2, 0, 0, -1, 0)
            }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 2 of "<colour>"
      And the pixel at 20, 20 of the window is within 2 of "<colour>"

      Examples:
        | where   | turn                 | colour  |
        | ahead   |                      | #00ffff |
        | along X | eulerRotation.y: -90 | #00ff00 |

    # Each face is red, green, blue and white from its top left to its
    # bottom right.
    Scenario Outline: A face is seen <how> looking <where>
      Given a 8 by 8 image file "q_posx.png" of quadrants "#ff0000, #00ff00, #0000ff, #ffffff"
      And a 8 by 8 image file "q_negx.png" of quadrants "#ff0000, #00ff00, #0000ff, #ffffff"
      And a 8 by 8 image file "q_posy.png" of quadrants "#ff0000, #00ff00, #0000ff, #ffffff"
      And a 8 by 8 image file "q_negy.png" of quadrants "#ff0000, #00ff00, #0000ff, #ffffff"
      And a 8 by 8 image file "q_posz.png" of quadrants "#ff0000, #00ff00, #0000ff, #ffffff"
      And a 8 by 8 image file "q_negz.png" of quadrants "#ff0000, #00ff00, #0000ff, #ffffff"
      And the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment {
              backgroundMode: SceneEnvironment.SkyBoxCubeMap
              skyBoxCubeMap: CubeMapTexture { source: "q_%p.png" }
            }
            PerspectiveCamera { <turn> }
          }
        }
        """
      Then the pixel at 60, 60 of the window is within 2 of "<top left>"
      And the pixel at 140, 60 of the window is within 2 of "<top right>"
      And the pixel at 60, 140 of the window is within 2 of "<bottom left>"
      And the pixel at 140, 140 of the window is within 2 of "<bottom right>"

      Examples:
        | how                   | where | turn                 | top left | top right | bottom left | bottom right |
        | upright               | ahead |                      | #ff0000  | #00ff00   | #0000ff     | #ffffff      |
        | upright               | back  | eulerRotation.y: 90  | #ff0000  | #00ff00   | #0000ff     | #ffffff      |
        | turned half way round | up    | eulerRotation.x: 90  | #ffffff  | #0000ff   | #00ff00     | #ff0000      |
        | turned half way round | down  | eulerRotation.x: -90 | #ffffff  | #0000ff   | #00ff00     | #ff0000      |

    # The cube's upper half is light of 1 and its lower half 0.25, which is
    # #898989 in sRGB: a cube's light is shown as it is, with no exposure.
    Scenario: A KTX cube is a sky box too
      Given a 8 KTX cube file "halves.ktx" with an upper half of 1 and a lower half of 0.25
      And the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment {
              backgroundMode: SceneEnvironment.SkyBoxCubeMap
              skyBoxCubeMap: CubeMapTexture { source: "halves.ktx" }
            }
            PerspectiveCamera { }
          }
        }
        """
      Then the pixel at 100, 60 of the window is within 3 of "#ffffff"
      And the pixel at 100, 140 of the window is within 3 of "#898989"

    # A face of #808080 is shown as it is: its sRGB is read as light and
    # tone mapped back.
    Scenario: The light probe's orientation, exposure and blur leave the cube alone
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment {
              backgroundMode: SceneEnvironment.SkyBoxCubeMap
              probeOrientation: Qt.vector3d(0, 90, 0)
              probeExposure: 0.3
              skyboxBlurAmount: 1
              skyBoxCubeMap: CubeMapTexture { source: "sky_%p.png" }
            }
            PerspectiveCamera { }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 2 of "#00ffff"

    Scenario: A grey face shows the grey it is
      Given a 8 by 8 image file "g_posx.png" filled with "#808080"
      And a 8 by 8 image file "g_negx.png" filled with "#808080"
      And a 8 by 8 image file "g_posy.png" filled with "#808080"
      And a 8 by 8 image file "g_negy.png" filled with "#808080"
      And a 8 by 8 image file "g_posz.png" filled with "#808080"
      And a 8 by 8 image file "g_negz.png" filled with "#808080"
      And the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment {
              backgroundMode: SceneEnvironment.SkyBoxCubeMap
              skyBoxCubeMap: CubeMapTexture { source: "g_%p.png" }
            }
            PerspectiveCamera { }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 2 of "#808080"

  Rule: A cube that cannot be made shows the clear colour and says why

    # Qt 6.12 draws black for either, after an internal error; Ljós treats
    # a cube with no picture as no cube at all (docs/quick3d.md).
    Scenario: A list of five files is no cube
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment {
              backgroundMode: SceneEnvironment.SkyBoxCubeMap; clearColor: "#336699"
              skyBoxCubeMap: CubeMapTexture {
                source: "sky_posx.png;sky_negx.png;sky_posy.png;sky_negy.png;sky_posz.png"
              }
            }
            PerspectiveCamera { }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 2 of "#336699"
      And the log has a warning matching "six faces"

    Scenario: A cube with no source shows the clear colour
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment {
              backgroundMode: SceneEnvironment.SkyBoxCubeMap; clearColor: "#336699"
              skyBoxCubeMap: CubeMapTexture { }
            }
            PerspectiveCamera { }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 2 of "#336699"

    Scenario: Faces of different sizes are no cube
      Given a 4 by 4 image file "odd_posx.png" filled with "#ff0000"
      And a 8 by 8 image file "odd_negx.png" filled with "#00ff00"
      And a 8 by 8 image file "odd_posy.png" filled with "#0000ff"
      And a 8 by 8 image file "odd_negy.png" filled with "#ffff00"
      And a 8 by 8 image file "odd_posz.png" filled with "#ff00ff"
      And a 8 by 8 image file "odd_negz.png" filled with "#00ffff"
      And the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment {
              backgroundMode: SceneEnvironment.SkyBoxCubeMap; clearColor: "#336699"
              skyBoxCubeMap: CubeMapTexture { source: "odd_%p.png" }
            }
            PerspectiveCamera { }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 2 of "#336699"
      And the log has a warning matching "same size"

  Rule: A TextureInput of a CubeMapTexture is a samplerCube

    # The faces are read as they are stored, as a CustomMaterial's 2D
    # textures are.
    Scenario Outline: A CustomMaterial reads the face toward <direction>
      Given the text file "cube.frag":
        """
        void MAIN()
        {
            FRAGCOLOR = texture(cube, vec3(<direction>));
        }
        """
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
              materials: CustomMaterial {
                shadingMode: CustomMaterial.Unshaded; fragmentShader: "cube.frag"
                property TextureInput cube: TextureInput {
                  texture: CubeMapTexture { source: "sky_%p.png" }
                }
              }
            }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 2 of "<colour>"

      Examples:
        | direction      | colour  |
        | 1.0, 0.0, 0.0  | #ff0000 |
        | -1.0, 0.0, 0.0 | #00ff00 |
        | 0.0, 1.0, 0.0  | #0000ff |
        | 0.0, 0.0, 1.0  | #ff00ff |
        | 0.0, 0.0, -1.0 | #00ffff |

    Scenario: An Effect reads a cube by direction
      Given the text file "up.frag":
        """
        void MAIN()
        {
            FRAGCOLOR = texture(cube, vec3(0.0, 1.0, 0.0));
        }
        """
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
              effects: Effect {
                property TextureInput cube: TextureInput {
                  texture: CubeMapTexture { source: "sky_%p.png" }
                }
                passes: Pass { shaders: Shader { stage: Shader.Fragment; shader: "up.frag" } }
              }
            }
            PerspectiveCamera { }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 2 of "#0000ff"

  Rule: A CubeMapTexture is a Texture

    # Counted as textures.feature counts them: Repeat is 2 and Linear 2 (Qt
    # 6.12 numbers Repeat 3).
    Scenario: A new CubeMapTexture has a Texture's defaults
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        CubeMapTexture { objectName: "cube" }
        """
      Then the property "tilingModeHorizontal" of "cube" is 2
      And the property "minFilter" of "cube" is 2
      And the property "mipFilter" of "cube" is 0
      And the property "generateMipmaps" of "cube" is false
      And the property "scaleU" of "cube" is 1

    # The documentation says a cube map does not support them; Qt 6.12 draws
    # black with one set. Ljós warns and shows the source.
    Scenario: A sourceItem is not a cube's
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        Rectangle {
          width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment {
              backgroundMode: SceneEnvironment.SkyBoxCubeMap
              skyBoxCubeMap: CubeMapTexture {
                source: "sky_%p.png"
                sourceItem: Rectangle { width: 8; height: 8; color: "#00ff00" }
              }
            }
            PerspectiveCamera { }
          }
        }
        """
      Then the pixel at 100, 100 of the window is within 2 of "#00ffff"
      And the log has a warning matching "sourceItem"
