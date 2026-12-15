# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick3d-skymaterial.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-sceneenvironment.html#skyMaterial-prop
#   https://doc.qt.io/qt-6/qml-qtquick3d-sceneenvironment.html#backgroundMode-prop
# Measured on qml6 6.12.1 with Qt Quick on OpenGL, off-screen: the oracle
# draws Qt Quick in software, where QtQuick3D draws nothing, so these
# scenarios run on Ljós only and every pixel in them is the one qml6 drew.

@ljos-only
Feature: A sky drawn by a shader
  A SkyMaterial is a fragment shader that colours each direction round the
  scene. Its MAIN writes FRAGCOLOR for the direction qt_eyeDir, and the
  properties the material declares are its uniforms. Set as a
  SceneEnvironment's skyMaterial it lights the models, unless enableIBL is
  off or a lightProbe is set, and with the SkyMaterial background it is
  drawn behind them. With no shader the sky is Qt's picture of the cube's
  faces: each face in its axis's colour, the positive ones brighter, with a
  white plus or minus in the middle and a white rim.

  Background:
    Given a 64 by 32 Radiance image file "red.hdr" filled with 0.5, 0, 0
    And the QML:
      """qml
      import QtQuick
      import QtQuick3D
      Rectangle {
        width: 200; height: 200; color: "black"
        View3D {
          anchors.fill: parent
          environment: SceneEnvironment {
            objectName: "env"; backgroundMode: SceneEnvironment.SkyMaterial
            property bool probed: false
            lightProbe: probed ? red : null
            skyMaterial: SkyMaterial {
              objectName: "sky"
              property color tint: "#ff8040"
              property TextureInput picture: TextureInput { texture: red }
              fragmentShaderCode: "void MAIN() { FRAGCOLOR = vec4(normalize(qt_eyeDir) * 0.5 + 0.5, 1.0); }"
            }
          }
          Texture { id: red; source: "red.hdr" }
          PerspectiveCamera { objectName: "camera"; fieldOfView: 90 }
          Model {
            objectName: "card"; source: "#Rectangle"; z: -150; scale: Qt.vector3d(0.5, 0.5, 1); visible: false
            materials: PrincipledMaterial { baseColor: "white"; roughness: 1 }
          }
        }
      }
      """

  Scenario: A new sky material's properties
    Then the property "radianceMapSize" of "sky" is 512
    And the property "enableIBL" of "sky" is true
    And the property "iblSampleCount" of "sky" is 32
    And the property "iblRenderFrames" of "sky" is 0
    And the property "skyboxMode" of "sky" is 0

  Scenario: The background modes have Qt's numbers
    Then the property "backgroundMode" of "env" is 5

  Rule: The shader colours each direction

    Scenario: Each pixel shows the direction it looks along
      # The light is brought into range as 1 - e^-x before it is shown.
      Then the pixel at 100, 100 of the window is within 3 of "#a8a800"
      And the pixel at 100, 5 of the window is within 3 of "#a8c664"
      And the pixel at 5, 100 of the window is within 3 of "#6aa864"
      And the pixel at 5, 5 of the window is within 3 of "#7ac276"

    Scenario: Turning the camera turns the sky
      When the property "eulerRotation.y" of "camera" is set to 180
      Then the pixel at 100, 100 of the window is within 3 of "#a8a8d0"

    Scenario Outline: The sky drawn on the screen is the cube's
      When the property "skyboxMode" of "sky" is set to <mode>
      Then the pixel at 100, 100 of the window is within 3 of "#a8a800"
      And the pixel at 5, 5 of the window is within 4 of "#7ac276"

      Examples:
        | mode |
        | 1    |
        | 2    |
        | 3    |

    Scenario: A colour property is light, as its colour is
      When the property "fragmentShaderCode" of "sky" is set to "void MAIN() { FRAGCOLOR = tint; }"
      Then the pixel at 100, 100 of the window is within 3 of "#d07a3f"

    Scenario: A texture property is sampled by the shader
      # red.hdr is 0.5, 0, 0 everywhere.
      When the property "fragmentShaderCode" of "sky" is set to "void MAIN() { FRAGCOLOR = vec4(texture(picture, vec2(0.5)).rgb, 1.0); }"
      Then the pixel at 100, 100 of the window is within 3 of "#a80000"

    # Above the horizon the sky is 0.5, below it 0. Sharp, just below the
    # horizon is black; blurred, it mixes towards linear 0.25, #898989.
    Scenario: A blurred sky box mixes the sky across the horizon
      When the property "fragmentShaderCode" of "sky" is set to "void MAIN() { FRAGCOLOR = vec4(vec3(step(0.0, normalize(qt_eyeDir).y) * 0.5), 1.0); }"
      Then the pixel at 100, 110 of the window is within 3 of "#000000"
      When the property "skyboxBlurAmount" of "env" is set to 1
      Then the pixel at 100, 110 of the window is within 40 of "#898989"

    # The fragment shader's file is read when there is no shader code.
    Scenario: The shader can come from a file
      Given the text file "sky.frag":
        """
        void MAIN() { FRAGCOLOR = vec4(0.5, 0.0, 0.0, 1.0); }
        """
      When the property "fragmentShaderCode" of "sky" is set to ""
      And the property "fragmentShader" of "sky" is set to "sky.frag"
      Then the pixel at 100, 100 of the window is within 3 of "#a80000"

    # The sky is drawn into a cube radianceMapSize texels across and read
    # back filtered, so on a small cube the horizon spreads over a texel.
    Scenario: A small radiance map blurs the horizon
      When the property "fragmentShaderCode" of "sky" is set to "void MAIN() { FRAGCOLOR = vec4(vec3(step(0.0, normalize(qt_eyeDir).y) * 0.5), 1.0); }"
      Then the pixel at 100, 110 of the window is within 3 of "#000000"
      When the property "radianceMapSize" of "sky" is set to 8
      Then the pixel at 100, 110 of the window is not "#000000"

    Scenario: Light brighter than white still shows
      When the property "fragmentShaderCode" of "sky" is set to "void MAIN() { FRAGCOLOR = vec4(2.0, 0.25, 0.0, 1.0); }"
      Then the pixel at 100, 100 of the window is within 3 of "#ef8100"

  Rule: With no shader the sky shows the cube's faces

    Background:
      When the property "fragmentShaderCode" of "sky" is set to ""

    Scenario: Looking along -z is the dimmer blue face with a minus
      Then the pixel at 100, 100 of the window is within 3 of "#d0d0d0"
      And the pixel at 100, 40 of the window is within 3 of "#0000a8"
      And the pixel at 100, 60 of the window is within 3 of "#0000a8"
      And the pixel at 100, 1 of the window is within 3 of "#d0d0d0"

    Scenario: Looking along +z is the brighter blue face with a plus
      When the property "eulerRotation.y" of "camera" is set to 180
      Then the pixel at 100, 40 of the window is within 3 of "#0000d0"
      And the pixel at 100, 60 of the window is within 3 of "#d0d0d0"

    Scenario: Looking up is the brighter green face
      When the property "eulerRotation.x" of "camera" is set to 90
      Then the pixel at 100, 40 of the window is within 3 of "#00d000"

  Rule: The sky lights the scene

    Scenario: A rough white card is lit by a grey sky
      When the property "fragmentShaderCode" of "sky" is set to "void MAIN() { FRAGCOLOR = vec4(0.2158605, 0.2158605, 0.2158605, 1.0); }"
      And the property "visible" of "card" is set to true
      Then the pixel at 100, 100 of the window is within 4 of "#797979"
      And the pixel at 5, 5 of the window is within 3 of "#7a7a7a"

    Scenario Outline: The light is Qt's whatever the sample count
      When the property "fragmentShaderCode" of "sky" is set to "void MAIN() { FRAGCOLOR = vec4(vec3(pow(max(normalize(qt_eyeDir).z, 0.0), 8.0)), 1.0); }"
      And the property "iblSampleCount" of "sky" is set to <count>
      And the property "visible" of "card" is set to true
      Then the pixel at 100, 100 of the window is within 3 of "#757575"

      Examples:
        | count |
        | 1     |
        | 32    |
        | 1024  |

    Scenario: The sky lights the scene whatever the background
      When the property "fragmentShaderCode" of "sky" is set to "void MAIN() { FRAGCOLOR = vec4(0.2158605, 0.2158605, 0.2158605, 1.0); }"
      And the property "visible" of "card" is set to true
      And the property "backgroundMode" of "env" is set to 0
      Then the pixel at 100, 100 of the window is within 4 of "#797979"
      And the pixel at 5, 5 of the window is "#000000"

    Scenario: With image based lighting off the sky lights nothing
      When the property "enableIBL" of "sky" is set to false
      And the property "visible" of "card" is set to true
      Then the pixel at 100, 100 of the window is within 2 of "#000000"
      And the pixel at 5, 5 of the window is within 3 of "#7ac276"

    Scenario: A light probe lights the scene in the sky's place and hides it
      When the property "visible" of "card" is set to true
      And the property "probed" of "env" is set to true
      Then the pixel at 100, 100 of the window is not "#000000"
      And the pixel at 5, 5 of the window is "#000000"
