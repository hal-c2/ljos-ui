import Ljos.Ui
import Ljos.Core
import Ljos.Design
import "logic/drive.ts" as Drive
import "logic/nav.ts" as Nav
import "logic/road.ts" as Road

// What the driving assist sees: the road ahead in 3D, through a camera
// that chases this car, with its junctions, lights, signs and what stands
// by it; the other cars, the one it follows in brackets; the lane it holds
// lit; the limit it has read; and this car, seen from behind.
//
// The drive steps once a second. Between steps, while the car moves and
// the view shows, a frame clock carries everything on from its last step
// to this one, so nothing jumps; parked or hidden, no frame runs.
Item {
    id: view

    required property Theme theme
    required property Cockpit car

    readonly property bool assisting: view.car.gear === "D"

    // The band below the scene where the limit, the gap and the next turn
    // are read, so nothing in the scene is behind them.
    readonly property real band: 50
    readonly property bool overlayClear: limitSign.y >= chaseCar.height && gapText.y >= chaseCar.height
        && hint.y >= chaseCar.height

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

    // Once a step: the road near the car, as the scene's meshes. Each
    // frame: where the camera, this car and the others are at that moment.
    readonly property Road.Layout laid: Road.layout(view.car.world, view.car.metres)
    readonly property Road.Meshes meshes: Road.meshes(view.laid, view.car.metres, Motion.reduced)
    readonly property Road.Frame frame: Road.frame(view.car.world, view.laid, view.car.metres, view.frac,
        Motion.reduced)

    // What the assist tells a driver, a test or an agent about the road.
    readonly property string street: view.car.street
    readonly property real bend: view.frame.bend
    readonly property string light: view.laid.light
    readonly property real bank: view.frame.bank

    // What the camera shows, for a test or an agent: where the view draws
    // this car against its lane, and each other car against the road.
    property Road.Seen seen: Road.judge(view.frame, [], 1, 1)
    function measure(): void {
        view.seen = Road.judge(view.frame, Road.numbers(chaseCar.mapAll(Road.probes(view.frame))), chaseCar.width,
            chaseCar.height)
    }

    ChaseView {
        id: chaseCar
        objectName: "chaseCar"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: parent.height - view.band
        meshes: view.meshes
        frame: view.frame
        slots: Road.slots
        eye: Road.cameraHeight
        fov: Road.fieldOfView
        pitch: Road.pitch
        assisting: view.assisting
        bloom: view.theme.bloom
        dark: view.theme.dark
        // The car page's tints: the light theme's cyan is too dark to clear
        // the glow threshold.
        stripTint: view.theme.dark ? "#00e5ff" : "#00b8cc"
        tailTint: view.theme.magenta
        lineTint: view.theme.muted
        heldTint: view.theme.dark ? "#00e5ff" : "#00b8cc"
        // White cars vanish on the light look's page.
        bodyTint: view.theme.dark ? view.theme.raised : view.theme.stage
        redTint: view.theme.red
        amberTint: view.theme.amber
        greenTint: view.theme.green
        headTint: view.theme.text
        signTint: view.theme.red
        // A dark road in both looks, so it reads as a road.
        asphaltTint: view.theme.dark ? "#1d2536" : "#6b7586"
        paintTint: view.theme.dark ? "#8796ad" : "#f4f6fa"
        wallTint: view.theme.dark ? "#141b28" : "#cdd5e0"
        endTint: view.theme.dark ? "#1b2434" : "#dfe5ee"
        roofTint: view.theme.dark ? "#1e2839" : "#b6c0ce"
        leafTint: view.theme.dark ? "#12392c" : "#9cc8ad"
        pageTint: view.theme.surface
        Accessible.role: Accessible.Graphic
        Accessible.name: t`The road ahead, and your car on it`
    }

    // The gap to the car the assist follows.
    Text {
        id: gapText
        objectName: "assistGap"
        anchors.left: limitSign.right
        anchors.leftMargin: 10
        anchors.verticalCenter: limitSign.verticalCenter
        visible: view.assisting && view.frame.gap >= 0
        text: view.car.miles ? t`${Math.round(view.frame.gap * 3.28084)} ft` : t`${Math.round(view.frame.gap)} m`
        color: view.theme.cyan
        font.size: 13
        font.weight: Font.DemiBold
    }

    // The limit the car keeps to: the last sign it passed.
    Rectangle {
        id: limitSign
        objectName: "assistLimit"
        x: 12
        y: chaseCar.height + (view.band - limitSign.height) / 2
        width: 40
        height: 40
        radius: 20
        fill: view.theme.signFace
        border.color: view.theme.red
        border.width: 4
        Accessible.role: Accessible.StaticText
        Accessible.name: t`Speed limit ${Drive.toUnit(view.car.limit, view.car.miles)}`
        Text {
            anchors.centerIn: parent
            text: `${Drive.toUnit(view.car.limit, view.car.miles)}`
            color: view.theme.signInk
            font.size: 15
            font.weight: Font.Bold
        }
    }

    // The next turn of the route.
    Item {
        id: hint
        readonly property Nav.Turn turn: Road.nextTurn(view.car.travelled)
        readonly property Nav.Short ahead: Nav.shortDistance(Road.metresTo(hint.turn, view.car.travelled), view.car.miles)
        anchors.right: parent.right
        anchors.rightMargin: 8
        y: chaseCar.height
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
