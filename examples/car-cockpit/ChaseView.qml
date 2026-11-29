// This car on the road, as the cluster shows it: the same CarModel the car
// panel has, seen from behind and a little above, through the assist's
// own camera (its height, its distance and its focal length), so the car
// is drawn at the scale of the road and the traffic around it. Nothing moves here unless the car does, so
// it draws only when the drive changes it.
//
// This file stays in the QtQuick3D vocabulary: Ljós runs it as it is.
import QtQuick
import QtQuick3D
import QtQuick3D.Helpers

View3D {
    id: chase

    property bool bloom: true
    property bool dark: true
    property color stripTint: "#00e5ff"
    property color tailTint: "#ff0d59"
    // A turn of the whole car, in degrees, as it changes lanes or takes a
    // corner. The wheels stay still.
    property real sway: 0
    // Its lean through a corner, in degrees, as the springs give.
    property real bank: 0
    // The camera: metres above the road and behind the car, and its
    // vertical field of view. Level, so the horizon is the view's middle.
    property real eye: 2.35
    property real back: 11
    property real fov: 30

    readonly property real m: 100

    environment: ExtendedSceneEnvironment {
        backgroundMode: SceneEnvironment.Transparent
        antialiasingMode: SceneEnvironment.MSAA
        antialiasingQuality: SceneEnvironment.High
        tonemapMode: SceneEnvironment.TonemapModeFilmic
        glowEnabled: chase.bloom
        glowStrength: 1.1
        glowIntensity: chase.dark ? 0.9 : 0.5
        glowBloom: 0.25
        glowHDRMinimumValue: 1.8
        glowLevel: ExtendedSceneEnvironment.GlowLevel.Two
            | ExtendedSceneEnvironment.GlowLevel.Three
    }

    // Behind the car (its nose is +z), above it, looking level down the
    // road.
    Node {
        y: chase.eye * chase.m
        eulerRotation.y: 180
        PerspectiveCamera {
            z: chase.back * chase.m
            fieldOfView: chase.fov
            clipNear: 10
            clipFar: 5000
        }
    }

    DirectionalLight {
        eulerRotation.x: -50
        eulerRotation.y: 200
        brightness: chase.dark ? 2.2 : 1.5
    }
    DirectionalLight {
        eulerRotation.x: -20
        eulerRotation.y: 30
        color: chase.dark ? "#c04ab8" : "#ffffff"
        brightness: chase.dark ? 0.8 : 0.5
    }
    DirectionalLight {
        eulerRotation.x: -12
        eulerRotation.y: 180
        color: chase.dark ? "#6fa8c8" : "#ffffff"
        brightness: chase.dark ? 1.4 : 0.8
    }

    CarModel {
        eulerRotation.y: chase.sway
        eulerRotation.z: chase.bank
        stripTint: chase.stripTint
        tailTint: chase.tailTint
    }
}
