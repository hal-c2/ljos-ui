// FrustumCamera, CustomCamera and SceneEnvironment.debugSettings side by
// side, as plain QtQuick3D so qml6 runs it too:
//   mise run run crates/ljos_quick3d/examples/cameras-debug.qml
// Top left: an off-centre frustum. Top right: the same frustum as a matrix.
// Bottom left: the wireframe. Bottom right: the normals, and a click cycles
// through every material override.
import QtQuick
import QtQuick3D

Rectangle {
    id: root
    width: 640
    height: 480
    color: "#202020"

    property int term: DebugSettings.Normals

    component Shapes: Node {
        DirectionalLight {
            eulerRotation.x: -35
            eulerRotation.y: 25
            castsShadow: true
        }
        Model {
            source: "#Cube"
            y: -20
            eulerRotation.y: 30
            eulerRotation.x: 15
            materials: PrincipledMaterial {
                baseColor: "#4080c0"
                metalness: 0.25
                roughness: 0.5
            }
        }
        Model {
            source: "#Sphere"
            x: 110
            y: 10
            scale: Qt.vector3d(0.8, 0.8, 0.8)
            materials: PrincipledMaterial {
                baseColor: "#d06040"
                roughness: 0.3
            }
        }
        Model {
            source: "#Rectangle"
            y: -80
            eulerRotation.x: -90
            scale: Qt.vector3d(5, 3, 1)
            materials: PrincipledMaterial { baseColor: "#a0a0a0" }
        }
    }

    Grid {
        anchors.fill: parent
        columns: 2

        View3D {
            width: root.width / 2
            height: root.height / 2
            environment: SceneEnvironment {
                clearColor: "#303840"
                backgroundMode: SceneEnvironment.Color
            }
            Shapes {}
            FrustumCamera {
                z: 300
                clipNear: 100
                clipFar: 1000
                left: -50
                right: 150
                top: 75
                bottom: -75
            }
        }

        View3D {
            width: root.width / 2
            height: root.height / 2
            environment: SceneEnvironment {
                clearColor: "#303840"
                backgroundMode: SceneEnvironment.Color
            }
            Shapes {}
            // The frustum on the left written as a matrix: x and y scaled
            // by 2 near / width and 2 near / height, shifted by the frustum's
            // centre, and OpenGL's depth from near 100 to far 1000.
            CustomCamera {
                z: 300
                projection: Qt.matrix4x4(1, 0, 0.5, 0,
                                         0, 1.3333, 0, 0,
                                         0, 0, -1100 / 900, -200000 / 900,
                                         0, 0, -1, 0)
            }
        }

        View3D {
            width: root.width / 2
            height: root.height / 2
            environment: SceneEnvironment {
                clearColor: "#101010"
                backgroundMode: SceneEnvironment.Color
                debugSettings.wireframeEnabled: true
            }
            Shapes {}
            PerspectiveCamera { z: 400 }
        }

        View3D {
            width: root.width / 2
            height: root.height / 2
            environment: SceneEnvironment {
                clearColor: "#101010"
                backgroundMode: SceneEnvironment.Color
                debugSettings.materialOverride: root.term
            }
            Shapes {}
            PerspectiveCamera { z: 400 }
            TapHandler {
                onTapped: root.term = (root.term + 1) % 13
            }
        }
    }
}
