// A sky box from six pictures (CubeMapTexture with a "%p" name), a mirror
// ball reading the same cube as a samplerCube, and two balls in
// SpecularGlossyMaterial: a glossy red plastic and a rough gold.
//
// Run it: ljos run examples/cube-sky/main.qml
import QtQuick
import QtQuick3D

Rectangle {
    width: 640
    height: 400
    color: "black"

    View3D {
        anchors.fill: parent
        environment: SceneEnvironment {
            backgroundMode: SceneEnvironment.SkyBoxCubeMap
            skyBoxCubeMap: CubeMapTexture { id: skyCube; source: "sky/%p.png" }
        }

        Node {
            id: rig
            PerspectiveCamera { z: 420; y: 40; eulerRotation.x: -6 }
            NumberAnimation on eulerRotation.y {
                from: 0; to: 360; duration: 24000; loops: Animation.Infinite
            }
        }

        DirectionalLight { eulerRotation.x: -40; eulerRotation.y: 30; brightness: 1.2 }

        Model {
            source: "#Sphere"
            materials: CustomMaterial {
                shadingMode: CustomMaterial.Unshaded
                vertexShader: "reflect.vert"
                fragmentShader: "reflect.frag"
                property TextureInput sky: TextureInput { texture: skyCube }
            }
        }
        Model {
            source: "#Sphere"
            x: -150
            scale: Qt.vector3d(0.7, 0.7, 0.7)
            materials: SpecularGlossyMaterial {
                albedoColor: "#c02020"
                specularColor: "#383838"
                glossiness: 0.9
            }
        }
        Model {
            source: "#Sphere"
            x: 150
            scale: Qt.vector3d(0.7, 0.7, 0.7)
            materials: SpecularGlossyMaterial {
                albedoColor: "black"
                specularColor: "#ffc860"
                glossiness: 0.45
            }
        }
    }
}
