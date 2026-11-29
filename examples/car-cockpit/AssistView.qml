import Ljos.Ui
import Ljos.Core
import Ljos.Design
import "logic/drive.ts" as Drive
import "logic/nav.ts" as Nav
import "logic/road.ts" as Road

// What the driving assist sees: the road ahead in perspective, bending
// into the turns, with its junctions, lights, signs and what stands by it;
// the other cars, the one it follows in brackets; the lane it holds lit;
// the limit it has read; and this car in 3D, seen from behind.
//
// The drive steps once a second. Between steps, while the car moves and
// the view shows, a frame clock carries everything on from its last step
// to this one, so nothing jumps; parked or hidden, no frame runs.
Item {
    id: view

    required property Theme theme
    required property Cockpit car

    readonly property bool assisting: view.car.gear === "D"
    readonly property real horizon: view.height * Road.horizonShare
    readonly property real cx: view.width / 2

    // Seconds since the drive last stepped, which the frame clock counts.
    property real since: 0
    readonly property real stamp: view.car.world.time
    onStampChanged: view.since = 0
    readonly property real frac: Math.min(1, view.since)

    FrameAnimation {
        id: frames
        objectName: "assistFrames"
        running: view.car.driving && view.visible && view.since < 1
        onTriggered: view.since = view.since + frames.frameTime
    }

    // Once a step: the road near the car, on the plane. Each frame: that
    // road seen from where the car is at that moment.
    readonly property Road.Layout laid: Road.layout(view.car.world, view.car.metres)
    // The view leans about the point the road runs to.
    readonly property Road.Scene scene: Road.scene(view.car.world, view.laid, view.car.metres, view.frac,
        view.width, view.horizon, view.horizon, Motion.reduced)
    readonly property Road.Chase chase: Road.chase(view.width, view.height, view.horizon)

    // What the assist tells a driver, a test or an agent about the road.
    readonly property string street: view.car.street
    readonly property real bend: view.scene.bend
    readonly property string light: view.scene.light
    readonly property real bank: view.scene.bank
    // That everything is drawn at one scale, for a test or an agent: the
    // cars against their lanes, on the road, and this car among them.
    readonly property Road.Fit fit: Road.fit(view.scene, view.width, view.height, view.horizon,
        chaseCar.y, chaseCar.height, chaseCar.fov, chaseCar.eye, chaseCar.back)

    Item {
        anchors.fill: parent

        // Far off and by the road, faint.
        Shape {
            anchors.fill: parent
            opacity: 0.35
            ShapePath {
                strokeColor: view.theme.muted
                strokeWidth: 1
                fillColor: "transparent"
                PathSvg {
                    path: view.scene.sideFar
                }
            }
            ShapePath {
                strokeColor: view.theme.muted
                strokeWidth: 1.2
                fillColor: "transparent"
                PathSvg {
                    path: view.scene.far
                }
            }
        }
        Shape {
            anchors.fill: parent
            opacity: 0.6
            ShapePath {
                strokeColor: view.theme.cyan
                strokeWidth: 1
                fillColor: "transparent"
                strokeStyle: ShapePath.DashLine
                dashPattern: [3, 4]
                PathSvg {
                    path: view.scene.water
                }
            }
            ShapePath {
                strokeColor: view.theme.muted
                strokeWidth: 1
                fillColor: "transparent"
                PathSvg {
                    path: view.scene.side
                }
            }
        }

        // The road: its edges, the middle line, the lanes and the
        // junctions' kerbs and crossings.
        Shape {
            anchors.fill: parent
            opacity: 0.85
            ShapePath {
                strokeColor: view.theme.muted
                strokeWidth: 1.4
                fillColor: "transparent"
                capStyle: ShapePath.RoundCap
                PathSvg {
                    path: view.scene.edges
                }
            }
        }

        // The lane the assist holds, lit while it holds it.
        Neon {
            anchors.fill: parent
            theme: view.theme
            tint: view.theme.cyan
            spread: 0.7
            lit: view.assisting
            Shape {
                anchors.fill: parent
                opacity: view.assisting ? 1 : 0.4
                ShapePath {
                    strokeColor: view.assisting ? view.theme.cyan : view.theme.muted
                    strokeWidth: 2.4
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathSvg {
                        path: view.scene.held
                    }
                }
            }
        }

        // Traffic lights and signs.
        Shape {
            anchors.fill: parent
            ShapePath {
                strokeColor: view.theme.muted
                strokeWidth: 1
                fillColor: view.theme.canvas
                PathSvg {
                    path: view.scene.housings
                }
            }
            ShapePath {
                strokeColor: view.theme.red
                strokeWidth: 1.4
                fillColor: view.theme.signFace
                PathSvg {
                    path: view.scene.faces
                }
            }
        }
        Neon {
            anchors.fill: parent
            theme: view.theme
            tint: view.theme.amber
            spread: 0.5
            Shape {
                anchors.fill: parent
                ShapePath {
                    strokeColor: "transparent"
                    fillColor: view.theme.red
                    PathSvg {
                        path: view.scene.red
                    }
                }
                ShapePath {
                    strokeColor: "transparent"
                    fillColor: view.theme.amber
                    PathSvg {
                        path: view.scene.amber
                    }
                }
                ShapePath {
                    strokeColor: "transparent"
                    fillColor: view.theme.green
                    PathSvg {
                        path: view.scene.green
                    }
                }
            }
        }

        // The other cars, far ones first. A slot holds whichever car is
        // that far back in the order this frame.
        Repeater {
            model: Road.slots
            delegate: Item {
                id: slot
                required property int index
                readonly property Road.Shot shot: Road.shotAt(view.scene, slot.index)
                anchors.fill: parent
                visible: slot.shot.shown
                opacity: slot.shot.opacity

                Shape {
                    anchors.fill: parent
                    ShapePath {
                        strokeColor: view.theme.muted
                        strokeWidth: 1.2
                        fillColor: view.theme.raised
                        joinStyle: ShapePath.RoundJoin
                        PathSvg {
                            path: slot.shot.body
                        }
                    }
                    ShapePath {
                        strokeColor: view.theme.muted
                        strokeWidth: 0.8
                        fillColor: "transparent"
                        PathSvg {
                            path: slot.shot.face
                        }
                    }
                }
                Neon {
                    anchors.fill: parent
                    theme: view.theme
                    tint: slot.shot.tail ? view.theme.red : view.theme.text
                    spread: 0.4
                    Shape {
                        anchors.fill: parent
                        ShapePath {
                            strokeColor: slot.shot.tail ? view.theme.red : view.theme.text
                            strokeWidth: 2
                            fillColor: "transparent"
                            capStyle: ShapePath.RoundCap
                            PathSvg {
                                path: slot.shot.lamps
                            }
                        }
                    }
                }
                // What the assist has recognised: the car it follows
                // bright, with the gap, the others faint.
                Shape {
                    x: slot.shot.left
                    y: slot.shot.top
                    width: slot.shot.right - slot.shot.left
                    height: slot.shot.bottom - slot.shot.top
                    visible: view.assisting && (slot.shot.lead || slot.shot.seen)
                    opacity: slot.shot.lead ? 1 : 0.45
                    ShapePath {
                        strokeColor: slot.shot.lead ? view.theme.cyan : view.theme.muted
                        strokeWidth: slot.shot.lead ? 1.6 : 1
                        fillColor: "transparent"
                        PathSvg {
                            path: Road.brackets(slot.shot)
                        }
                    }
                }
                Text {
                    x: slot.shot.left
                    y: slot.shot.top - 18
                    visible: view.assisting && slot.shot.lead
                    text: view.car.miles ? t`${Math.round(slot.shot.gap * 3.28084)} ft` : t`${slot.shot.gap} m`
                    color: view.theme.cyan
                    font.size: 11
                    font.weight: Font.DemiBold
                }
            }
        }

        // The sign the assist is reading.
        Shape {
            anchors.fill: parent
            visible: view.assisting
            ShapePath {
                strokeColor: view.theme.cyan
                strokeWidth: 1.4
                fillColor: "transparent"
                PathSvg {
                    path: view.scene.brackets
                }
            }
        }
    }

    // This car, from behind: the same model the car panel shows, through
    // the assist's camera. Its view is taller than the assist and centred
    // on the horizon (see Road.chase); the assist clips what is above.
    ChaseView {
        id: chaseCar
        objectName: "chaseCar"
        x: 0
        y: view.chase.y
        width: view.width
        height: view.chase.height
        eye: Road.cameraHeight
        back: Road.cameraBack
        fov: view.chase.fov
        // It leans with the road, about the same point: the horizon's middle.
        rotation: view.scene.bank
        bloom: view.theme.bloom
        dark: view.theme.dark
        // The car page's tints: the light theme's cyan is too dark to clear
        // the glow threshold.
        stripTint: view.theme.dark ? "#00e5ff" : "#00b8cc"
        tailTint: view.theme.magenta
        sway: -view.scene.yaw
        bank: view.scene.roll
        Accessible.role: Accessible.Graphic
        Accessible.name: t`Your car`
    }

    // The limit the car keeps to: the last sign it passed.
    Rectangle {
        x: 12
        y: 8
        width: 50
        height: 50
        radius: 25
        fill: view.theme.signFace
        border.color: view.theme.red
        border.width: 5
        Accessible.role: Accessible.StaticText
        Accessible.name: t`Speed limit ${Drive.toUnit(view.car.limit, view.car.miles)}`
        Text {
            anchors.centerIn: parent
            text: `${Drive.toUnit(view.car.limit, view.car.miles)}`
            color: view.theme.signInk
            font.size: 18
            font.weight: Font.Bold
        }
    }

    // The next turn of the route.
    Item {
        id: hint
        readonly property Nav.Turn turn: Road.nextTurn(view.car.travelled)
        readonly property Nav.Short ahead: Nav.shortDistance(Road.metresTo(hint.turn, view.car.travelled), view.car.miles)
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.topMargin: 8
        width: 170
        height: 50
        Icon {
            id: turnIcon
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            width: 28
            height: 28
            glyph: hint.turn.kind
            color: view.theme.cyan
        }
        Text {
            anchors.left: turnIcon.right
            anchors.leftMargin: 10
            anchors.right: parent.right
            y: 4
            text: t`${hint.ahead.amount} ${hint.ahead.unit}`
            color: view.theme.text
            font.size: 17
            font.weight: Font.DemiBold
            elide: Text.ElideRight
        }
        Text {
            anchors.left: turnIcon.right
            anchors.leftMargin: 10
            anchors.right: parent.right
            y: 27
            text: hint.turn.street
            color: view.theme.muted
            font.size: 13
            elide: Text.ElideRight
        }
    }
}
