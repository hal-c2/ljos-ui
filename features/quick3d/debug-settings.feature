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

    # Kept and read back; Ljós draws none of them yet (docs/quick3d.md).
    Scenario Outline: The shadow switch <member> starts off and is kept
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          width: 100; height: 100
          environment: SceneEnvironment {
            debugSettings: DebugSettings { objectName: "settings" }
          }
        }
        """
      Then the property "<member>" of "settings" is false
      When the property "<member>" of "settings" is set to true
      Then the property "<member>" of "settings" is true

      Examples:
        | member                           |
        | disableShadowCameraUpdate        |
        | drawDirectionalLightShadowBoxes  |
        | drawPointLightShadowBoxes        |
        | drawSceneCascadeIntersection     |
        | drawShadowCastingBounds          |
        | drawShadowReceivingBounds        |

  Rule: A wireframe draws the triangles' edges and nothing between them

    # The square's sides fall on columns 6 and 93, and lines drawn as
    # lines and lines drawn from an edge list light the same pixels there.
    Scenario: The square's edges are drawn in its shaded colour
      When the property "lines" of "root" is set to true
      Then the pixel at 6, 50 of the window is within 8 of "#6699c8"
      And the pixel at 93, 50 of the window is within 8 of "#6699c8"
      And the pixel at 30, 50 of the window is "#000000"
      And the pixel at 70, 40 of the window is "#000000"

    # Turned away from the camera with nothing culled, the square shows its
    # back, which is shaded as a front turned to the camera: its normal
    # flipped. Outlined by the rasterizer or drawn from an edge list (where
    # the device cannot outline triangles: WebGL2, GLES), the edges take
    # the face's side, as line fragments do not know it. The renderer's
    # own test draws the square both ways on one device
    # (crates/ljos_3d/tests/it/wireframe.rs).
    Scenario Outline: The edges of a square turned away are shaded as its face (<name>)
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          width: 100; height: 100
          environment: SceneEnvironment {
            clearColor: "#000000"; backgroundMode: SceneEnvironment.Color
            debugSettings.wireframeEnabled: true
            debugSettings.materialOverride: <term>
          }
          PerspectiveCamera { z: 300 }
          DirectionalLight { eulerRotation.x: -30; eulerRotation.y: 20 }
          Model {
            source: "#Rectangle"; scale: Qt.vector3d(3, 3, 1); eulerRotation.y: 180
            materials: PrincipledMaterial {
              baseColor: "#4080c0"; metalness: 0.25; roughness: 0.6
              emissiveFactor: Qt.vector3d(0.1, 0.2, 0.3)
              cullMode: Material.NoCulling
            }
          }
        }
        """
      Then the pixel at 6, 50 of the window is within 8 of "<colour>"
      And the pixel at 93, 50 of the window is within 8 of "<colour>"
      And the pixel at 30, 50 of the window is "#000000"

      Examples:
        | name    | term                  | colour  |
        | shaded  | DebugSettings.None    | #6699c8 |
        | Normals | DebugSettings.Normals | #8080ff |

    # The square faces the camera, and its CustomMaterial's own vertex
    # program turns it half about y: the camera sees its back, though the
    # mesh shows its front. The program leaves the normal as the mesh has
    # it, towards the camera, so the back's, flipped, points away. Each
    # edge takes the side of its triangle as the program places all three
    # of its corners. The material is shaded, as only a shaded fragment
    # shader has NORMAL (#1429); with no light its emissive colour is all it
    # shows, 0.5 of light as #bc. Measured on qml6 6.12.1: #bbbb00 at both.
    Scenario: The edges of a square its vertex program turned away are shaded as its back
      Given the text file "over.vert":
        """
        void MAIN()
        {
            VERTEX = vec3(-VERTEX.x, VERTEX.y, -VERTEX.z);
        }
        """
      And the text file "normal.frag":
        """
        void MAIN()
        {
            BASE_COLOR = vec4(0.0, 0.0, 0.0, 1.0);
            EMISSIVE_COLOR = normalize(NORMAL) * 0.5 + 0.5;
        }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          width: 100; height: 100
          environment: SceneEnvironment {
            clearColor: "#000000"; backgroundMode: SceneEnvironment.Color
            debugSettings.wireframeEnabled: true
          }
          PerspectiveCamera { z: 300 }
          Model {
            source: "#Rectangle"; scale: Qt.vector3d(3, 3, 1)
            materials: CustomMaterial {
              cullMode: Material.NoCulling
              vertexShader: "over.vert"; fragmentShader: "normal.frag"
            }
          }
        }
        """
      Then the pixel at 6, 50 of the window is within 8 of "#bcbc00"
      And the pixel at 93, 50 of the window is within 8 of "#bcbc00"
      And the pixel at 30, 50 of the window is "#000000"

    # The Strip in the module Fixtures is 20 units wide and 100 tall, from
    # the origin up; its top row follows the second joint alone. Moved down
    # past the strip's foot and aside, not turned, that joint turns the
    # two top triangles over, each with corners on both joints, while every
    # corner's normal still points at the camera. Their edges show the back
    # the triangles show, its normal flipped away: the bottom one runs
    # along row 100 from column 150 to 170, clear of the rest.
    @ljos-only
    Scenario: The edges of skinned triangles their joints turned over are shaded as their back
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        import Fixtures
        View3D {
          width: 200; height: 200
          environment: SceneEnvironment {
            clearColor: "#000000"; backgroundMode: SceneEnvironment.Color
            debugSettings.wireframeEnabled: true
            debugSettings.materialOverride: DebugSettings.Normals
          }
          OrthographicCamera { z: 600 }
          Node { id: hip }
          Node { id: knee; x: 60.5; y: -50.5 }
          Model {
            geometry: Strip {}
            skin: Skin {
              joints: [hip, knee]
              inverseBindPoses: [Qt.matrix4x4(), Qt.matrix4x4(1, 0, 0, 0, 0, 1, 0, -50, 0, 0, 1, 0, 0, 0, 0, 1)]
            }
            materials: PrincipledMaterial { cullMode: Material.NoCulling }
          }
        }
        """
      Then the pixel at 160, 100 of the window is within 8 of "#808000"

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

  Rule: An unlit material shows its colour and nothing light makes

    Scenario Outline: The unlit term <name>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          id: view; objectName: "view"; width: 100; height: 100
          property int term: DebugSettings.None
          environment: SceneEnvironment {
            clearColor: "#000000"; backgroundMode: SceneEnvironment.Color
            debugSettings.materialOverride: view.term
          }
          PerspectiveCamera { z: 300 }
          Model {
            source: "#Rectangle"; scale: Qt.vector3d(3, 3, 1)
            materials: DefaultMaterial {
              lighting: DefaultMaterial.NoLighting; diffuseColor: "#4080c0"
            }
          }
        }
        """
      When the property "term" of "view" is set to <term>
      Then the pixel at 30, 30 of the window is within 2 of "<colour>"

      Examples:
        | name             | term | colour  |
        | BaseColor        | 1    | #4080c0 |
        | Roughness        | 2    | #000000 |
        | Metalness        | 3    | #000000 |
        | Diffuse          | 4    | #000000 |
        | Specular         | 5    | #000000 |
        | ShadowOcclusion  | 6    | #ffffff |
        | Emission         | 7    | #000000 |
        | AmbientOcclusion | 8    | #ffffff |
        | Normals          | 9    | #8080ff |

  Rule: Colours are tone mapped as the picture is, and the rest only by an effect

    # The environment's own tone mapping maps the colours a term shows;
    # an amount is shown as it is.
    Scenario Outline: The term <name> under ACES
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          id: view; objectName: "view"; width: 100; height: 100
          property int term: DebugSettings.None
          environment: SceneEnvironment {
            clearColor: "#000000"; backgroundMode: SceneEnvironment.Color
            tonemapMode: SceneEnvironment.TonemapModeAces
            debugSettings.materialOverride: view.term
          }
          PerspectiveCamera { z: 300 }
          DirectionalLight { eulerRotation.x: -30; eulerRotation.y: 20 }
          Square {}
        }
        """
      When the property "term" of "view" is set to <term>
      Then the pixel at 30, 30 of the window is within <near> of "<colour>"

      Examples:
        | name      | term | colour  | near |
        | BaseColor | 1    | #3c9ad0 | 4    |
        | Roughness | 2    | #999999 | 2    |

    # With an effect the tone mapping is the last pass's, and it maps
    # whatever the term left: a colour once, as the picture's light, and
    # an amount or a direction as though it were light too.
    Scenario Outline: The term <name> through an effect
      Given the text file "copy.frag":
        """
        void MAIN()
        {
            FRAGCOLOR = texture(INPUT, INPUT_UV);
        }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          id: view; objectName: "view"; width: 100; height: 100
          property int term: DebugSettings.None
          environment: SceneEnvironment {
            clearColor: "#000000"; backgroundMode: SceneEnvironment.Color
            debugSettings.materialOverride: view.term
            effects: Effect { passes: Pass { shaders: Shader { shader: "copy.frag" } } }
          }
          PerspectiveCamera { z: 300 }
          DirectionalLight { eulerRotation.x: -30; eulerRotation.y: 20 }
          Square {}
        }
        """
      When the property "term" of "view" is set to <term>
      Then the pixel at 30, 30 of the window is within 2 of "<colour>"

      Examples:
        | name      | term | colour  |
        | BaseColor | 1    | #4080c0 |
        | Roughness | 2    | #cbcbcb |
        | Normals   | 9    | #bbbbff |

    # Measured on qml6 6.12.1: through an effect an ACES environment shows
    # an emission of 1 as #e7e7e7 and one of 4 as #fcfcfc, so the term is
    # not clipped at 1 before the last pass tone maps it.
    Scenario Outline: An emission of <factor> through an effect under ACES
      Given the text file "copy.frag":
        """
        void MAIN()
        {
            FRAGCOLOR = texture(INPUT, INPUT_UV);
        }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          width: 100; height: 100
          environment: SceneEnvironment {
            clearColor: "#000000"; backgroundMode: SceneEnvironment.Color
            tonemapMode: SceneEnvironment.TonemapModeAces
            debugSettings.materialOverride: DebugSettings.Emission
            effects: Effect { passes: Pass { shaders: Shader { shader: "copy.frag" } } }
          }
          PerspectiveCamera { z: 300 }
          Model {
            source: "#Rectangle"; scale: Qt.vector3d(3, 3, 1)
            materials: PrincipledMaterial {
              emissiveFactor: Qt.vector3d(<factor>, <factor>, <factor>)
            }
          }
        }
        """
      Then the pixel at 30, 30 of the window is within 4 of "<colour>"

      Examples:
        | factor | colour  |
        | 1      | #e7e7e7 |
        | 4      | #fcfcfc |

  Rule: An environment can be given DebugSettings of its own

    Scenario: Settings bound in later are used
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          id: view; objectName: "view"; width: 100; height: 100
          property bool ready: false
          environment: SceneEnvironment {
            clearColor: "#000000"; backgroundMode: SceneEnvironment.Color
            debugSettings: view.ready ? settings : null
          }
          DebugSettings { id: settings; materialOverride: DebugSettings.BaseColor }
          PerspectiveCamera { z: 300 }
          DirectionalLight { eulerRotation.x: -30; eulerRotation.y: 20 }
          Square {}
        }
        """
      Then the pixel at 50, 50 of the window is within 4 of "#6699c8"
      When the property "ready" of "view" is set to true
      Then the pixel at 30, 30 of the window is within 2 of "#4080c0"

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
