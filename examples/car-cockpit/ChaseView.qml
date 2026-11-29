// What the driving assist sees, in 3D: the road and its lanes, what
// stands by it, the traffic, and this car, the same CarModel the car
// panel has, seen by a camera that chases it from the road behind. Where
// each is and how large it is drawn comes from that camera alone. The
// scene's unit is the metre; `meshes` (once a drive step) and `frame`
// (each frame, while the car moves) come from logic/road.ts.
//
// This file stays in the QtQuick3D vocabulary: Ljós runs it as it is.
import QtQuick
import QtQuick3D
import QtQuick3D.Helpers

View3D {
    id: chase

    property bool bloom: true
    property bool dark: true
    property bool assisting: false
    property color stripTint: "#00e5ff"
    property color tailTint: "#ff0d59"
    property color lineTint: "#7a8aa0"
    property color heldTint: "#00e5ff"
    property color bodyTint: "#1a2230"
    property color redTint: "#ff3355"
    property color amberTint: "#ffb000"
    property color greenTint: "#22dd88"
    property color headTint: "#e8f0ff"
    property color signTint: "#ff3355"
    // The filled scene: the road and its paint, the houses' walls and
    // ends and roofs and the trees' crowns, each fading into `pageTint`, the page
    // behind the view, band by band away from the car.
    property color asphaltTint: "#1d2536"
    property color paintTint: "#8796ad"
    property color wallTint: "#141b28"
    property color endTint: "#192131"
    property color roofTint: "#1e2839"
    property color leafTint: "#123026"
    property color pageTint: "#0d1119"

    // The camera's height, its field of view and how far it looks down.
    property real eye: 3.4
    property real fov: 30
    property real pitch: 8
    property var meshes: ({ asphalt: chase.none, paint: chase.none, walls: chase.none, ends: chase.none,
                            roofs: chase.none,
                            leaves: chase.none, side: [], sideFar: [], held: [], water: [], faces: [],
                            housings: [], red: [], amber: [], green: [] })
    readonly property var none: ({ near: [], mid: [], far: [] })
    property var frame: ({ eyeX: 0, eyeY: 0, eyeTurn: 0, bank: 0, carX: 0, carY: 0, carTurn: 0,
                           roll: 0, cars: [], signLimit: 0, signX: 0, signY: 0, signTurn: 0 })
    property int slots: 10

    // Flat lists of x, y, z as the scene's points.
    function verts(a) {
        const out = []
        for (let i = 0; i + 2 < a.length; i += 3)
            out.push(Qt.vector3d(a[i], a[i + 1], a[i + 2]))
        return out
    }
    // Where the view draws each of a flat list of scene points: x, y and
    // the depth past the near plane, three numbers a point.
    function mapAll(a) {
        const out = []
        for (let i = 0; i + 2 < a.length; i += 3) {
            const p = chase.mapFrom3DScene(Qt.vector3d(a[i], a[i + 1], a[i + 2]))
            out.push(p.x, p.y, p.z)
        }
        return out
    }
    // `c` taken `k` of the way to the page, as far things fade into it.
    function fade(c, k) {
        const p = chase.pageTint
        return Qt.rgba(c.r + (p.r - c.r) * k, c.g + (p.g - c.g) * k, c.b + (p.b - c.b) * k, 1)
    }
    function glow(c, k) {
        return Qt.vector3d(c.r * k, c.g * k, c.b * k)
    }
    // A box's twelve edges, `w` wide, `h` high and `l` long, standing on
    // the ground, +z its front; and a cabin's on top, set back.
    function boxEdges(w, h, l, y0, z0) {
        const x = w / 2, z = l / 2
        const c = [[-x, y0, z0 - z], [x, y0, z0 - z], [x, y0, z0 + z], [-x, y0, z0 + z],
                   [-x, y0 + h, z0 - z], [x, y0 + h, z0 - z], [x, y0 + h, z0 + z], [-x, y0 + h, z0 + z]]
        const e = [[0, 1], [1, 2], [2, 3], [3, 0], [4, 5], [5, 6], [6, 7], [7, 4], [0, 4], [1, 5], [2, 6], [3, 7]]
        const out = []
        for (const [a, b] of e)
            out.push(Qt.vector3d(c[a][0], c[a][1], c[a][2]), Qt.vector3d(c[b][0], c[b][1], c[b][2]))
        return out
    }
    // The corners of a box across the view, `w` by `h`, centred at
    // (0, y) in the plane z, as the assist marks what it has recognised.
    function brackets(w, h, y, z) {
        const l = -w / 2, r = w / 2, b = y - h / 2, t = y + h / 2, k = Math.min(w, h) * 0.25
        const pts = [[l, t - k, l, t], [l, t, l + k, t], [r - k, t, r, t], [r, t, r, t - k],
                     [r, b + k, r, b], [r, b, r - k, b], [l + k, b, l, b], [l, b, l, b + k]]
        const out = []
        for (const p of pts)
            out.push(Qt.vector3d(p[0], p[1], z), Qt.vector3d(p[2], p[3], z))
        return out
    }

    environment: ExtendedSceneEnvironment {
        backgroundMode: SceneEnvironment.Transparent
        antialiasingMode: SceneEnvironment.MSAA
        antialiasingQuality: SceneEnvironment.High
        // Filmic over a see-through view fringes dark lines yellow on a
        // light page, so the light look draws its colours as they are.
        tonemapMode: chase.dark ? SceneEnvironment.TonemapModeFilmic : SceneEnvironment.TonemapModeNone
        glowEnabled: chase.bloom
        glowStrength: 1.1
        glowIntensity: chase.dark ? 0.9 : 0.5
        glowBloom: 0.25
        glowHDRMinimumValue: 1.8
        glowLevel: ExtendedSceneEnvironment.GlowLevel.Two
            | ExtendedSceneEnvironment.GlowLevel.Three
    }

    // The camera, on the road behind this car, turned toward it, leaning
    // with the corner and looking down at the road. The lights come with
    // it, so this car is lit the same whichever way the road runs.
    Node {
        position: Qt.vector3d(chase.frame.eyeX, chase.eye, chase.frame.eyeY)
        eulerRotation.y: chase.frame.eyeTurn
        Node {
            eulerRotation.z: chase.frame.bank
            PerspectiveCamera {
                eulerRotation.x: -chase.pitch
                fieldOfView: chase.fov
                clipNear: 0.5
                clipFar: 400
            }
        }
        DirectionalLight {
            eulerRotation.x: -50
            eulerRotation.y: 20
            brightness: chase.dark ? 2.2 : 1.5
        }
        DirectionalLight {
            eulerRotation.x: -20
            eulerRotation.y: 210
            color: chase.dark ? "#c04ab8" : "#ffffff"
            brightness: chase.dark ? 0.8 : 0.5
        }
        DirectionalLight {
            eulerRotation.x: -12
            color: chase.dark ? "#6fa8c8" : "#ffffff"
            brightness: chase.dark ? 1.4 : 0.8
        }
    }

    // Lines: what stands by the road as posts, rails and rings.
    component Lines: Model {
        id: lines
        property var points: []
        property color tint: chase.lineTint
        pickable: false
        castsShadows: false
        geometry: ProceduralMesh {
            primitiveMode: ProceduralMesh.Lines
            positions: chase.verts(lines.points)
        }
        materials: DefaultMaterial {
            lighting: DefaultMaterial.NoLighting
            diffuseColor: lines.tint
        }
    }
    // Filled, one colour, in three bands that fade into the page.
    component Fill: Model {
        id: fill
        property var points: []
        property color tint: chase.asphaltTint
        pickable: false
        castsShadows: false
        geometry: ProceduralMesh {
            primitiveMode: ProceduralMesh.Triangles
            positions: chase.verts(fill.points)
        }
        materials: DefaultMaterial {
            lighting: DefaultMaterial.NoLighting
            cullMode: Material.NoCulling
            diffuseColor: fill.tint
        }
    }
    component Banded: Node {
        id: banded
        property var bands: chase.none
        property color tint: chase.asphaltTint
        Fill { points: banded.bands.near; tint: banded.tint }
        Fill { points: banded.bands.mid; tint: chase.fade(banded.tint, 0.3) }
        Fill { points: banded.bands.far; tint: chase.fade(banded.tint, 0.6) }
    }
    component Lit: Model {
        id: lit
        property var points: []
        property color tint: chase.heldTint
        property real level: 1
        property int mode: ProceduralMesh.Lines
        pickable: false
        castsShadows: false
        geometry: ProceduralMesh {
            primitiveMode: lit.mode
            positions: chase.verts(lit.points)
        }
        materials: PrincipledMaterial {
            baseColor: "black"
            cullMode: Material.NoCulling
            emissiveFactor: chase.glow(lit.tint, lit.level)
        }
    }

    // The road, the paint on it, and the houses and trees by it.
    Banded { bands: chase.meshes.asphalt; tint: chase.asphaltTint }
    Banded { bands: chase.meshes.paint; tint: chase.paintTint }
    Banded { bands: chase.meshes.walls; tint: chase.wallTint }
    Banded { bands: chase.meshes.ends; tint: chase.endTint }
    Banded { bands: chase.meshes.roofs; tint: chase.roofTint }
    Banded { bands: chase.meshes.leaves; tint: chase.leafTint }
    // Lamp posts, trunks, rails and the water; far off, fainter.
    Lines { points: chase.meshes.sideFar; opacity: 0.3 }
    Lines { points: chase.meshes.side; opacity: 0.6 }
    Lines { points: chase.meshes.housings }
    Lines { points: chase.meshes.water; tint: chase.heldTint; opacity: 0.5 }
    Lines { points: chase.meshes.faces; tint: chase.signTint }
    // The lane the assist holds, lit while it holds it.
    Lit {
        points: chase.meshes.held
        tint: chase.assisting ? chase.heldTint : chase.lineTint
        level: chase.assisting ? 3 : 0.8
    }
    // Bright enough to glow, not so bright the lamp's colour burns white.
    Lit { points: chase.meshes.red; tint: chase.redTint; level: chase.dark ? 1.3 : 1; mode: ProceduralMesh.Triangles }
    Lit { points: chase.meshes.amber; tint: chase.amberTint; level: chase.dark ? 1.3 : 1; mode: ProceduralMesh.Triangles }
    Lit { points: chase.meshes.green; tint: chase.greenTint; level: chase.dark ? 1.3 : 1; mode: ProceduralMesh.Triangles }

    // The sign the assist is reading, in brackets.
    Node {
        visible: chase.assisting && chase.frame.signLimit > 0
        position: Qt.vector3d(chase.frame.signX, 0, chase.frame.signY)
        eulerRotation.y: chase.frame.signTurn
        Lit { points: chase.brackets(1.4, 1.4, 2.7, 0) }
    }

    // The other cars, nearest first. A slot holds whichever car is that
    // near this frame.
    Repeater3D {
        model: chase.slots
        delegate: Node {
            id: other
            required property int index
            readonly property var car: chase.frame.cars[other.index] ?? { shown: false }
            visible: other.car.shown === true
            opacity: other.car.opacity ?? 0
            position: Qt.vector3d(other.car.x ?? 0, 0, other.car.y ?? 0)
            eulerRotation.y: other.car.turn ?? 0
            // #Cube is 100 units across.
            Model {
                source: "#Cube"
                pickable: false
                y: 0.5
                scale: Qt.vector3d(0.019, 0.009, 0.044)
                materials: PrincipledMaterial { baseColor: chase.bodyTint; roughness: 0.6 }
            }
            Model {
                source: "#Cube"
                pickable: false
                y: 1.25
                z: -0.3
                scale: Qt.vector3d(0.016, 0.006, 0.022)
                materials: PrincipledMaterial { baseColor: chase.bodyTint; roughness: 0.4 }
            }
            Lines { points: chase.boxEdges(2, 0.95, 4.5, 0.05, 0) }
            Lines { points: chase.boxEdges(1.64, 0.6, 2.24, 1, -0.3) }
            Strip {
                position: Qt.vector3d(0, 0.72, -2.26)
                size: Qt.vector3d(1.7, 0.08, 0.02)
                tint: chase.redTint
            }
            Strip {
                position: Qt.vector3d(0, 0.62, 2.26)
                size: Qt.vector3d(1.6, 0.06, 0.02)
                tint: chase.headTint
                level: 0.6
            }
            // The car the assist follows, in brackets; those it has seen,
            // fainter.
            Lit {
                visible: chase.assisting && (other.car.lead === true || other.car.seen === true)
                points: chase.brackets(2.6, 2, 0.9, -2.4)
                tint: other.car.lead === true ? chase.heldTint : chase.lineTint
                level: other.car.lead === true ? 3 : 0.8
            }
        }
    }

    // This car.
    Node {
        position: Qt.vector3d(chase.frame.carX, 0, chase.frame.carY)
        eulerRotation.y: chase.frame.carTurn
        Node {
            eulerRotation.z: chase.frame.roll
            // CarModel's unit is the centimetre.
            scale: Qt.vector3d(0.01, 0.01, 0.01)
            CarModel {
                stripTint: chase.stripTint
                tailTint: chase.tailTint
            }
        }
    }
}
