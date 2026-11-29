import Ljos.Ui
import Ljos.Core
import "logic/drive.ts" as Drive
import "logic/car.ts" as Car
import "logic/media.ts" as Media
import "logic/climate.ts" as Climate
import "logic/road.ts" as Road

// Everything the car is: what the cluster shows, what the touchscreen
// changes. The views only read it and call its functions, so a test (or
// an agent) drives the car through the same doors a finger does.
Object {
    id: car

    // ----- Driving ------------------------------------------------------

    property Drive.Gear gear: "P"
    // When off, the car stays where it is: no tick runs, no timer fires.
    property bool simulate: true
    // km/h, as the drive sets it each second; the dials spring after it.
    property real speed: 0
    // kW: positive draws, negative recovers.
    property real power: 0
    // State of charge, 0 to 1, and what it is worth in kilometres.
    property real charge: 0.78
    readonly property real range: car.charge * 520
    property real odometer: 18234.6
    // How far along the map's route the car is, 0 to 1.
    property real travelled: 0.08
    // Metres along the route: where the road, the map and the assist all
    // put the car.
    readonly property real metres: car.travelled * Road.length
    // The other cars, the lights' clock and this car's lane: one world
    // that the cluster, the assist and the map all read.
    property Road.World world: Road.start(0.08 * Road.length, 1)
    // The fastest the road lets the car go this second, km/h.
    property real target: 0
    readonly property string street: Road.streetAt(car.metres)
    readonly property real limit: Road.signedLimit(car.metres)
    // The indicator the driver has on: for a turn or a lane change, while
    // driving forward.
    readonly property Drive.Signal signal: car.gear === "D" ? Road.signalAt(car.world, car.metres) : "none"
    property bool hazard: false
    readonly property bool moving: car.speed > 0.5
    // The drive's clock runs while the car moves or is in gear to move.
    readonly property bool driving: car.simulate
        && (car.gear === "D" || car.gear === "R" || car.moving)

    // One second of the drive: the road and the traffic say how fast the
    // car may go; it picks up toward that and brakes to it, uses or wins
    // back charge and moves along the route. At the end of the route it
    // waits a few seconds and sets off from the start again.
    function tick() {
        const forward = car.gear === "D"
        const plan = Road.step(car.world, car.metres, car.speed, forward)
        // Backing up, the car keeps to the road behind it: a second's worth
        // of it, no more, and none at the start of the route.
        const back = Math.min(6, Road.reverseRoom(plan.world, car.metres), car.metres * 3.6)
        car.target = forward ? plan.target : car.gear === "R" ? back : 0
        // A car picks up gently but brakes as hard as it must, and one too
        // slow to count as moving has stopped: the clock stops with it.
        const up = Math.min(car.target, car.speed + 8.6)
        const eased = car.target < car.speed ? car.target : up
        const next = eased <= 0.5 ? 0 : eased
        // A car that has come to rest draws nothing, whatever the last
        // second's braking won back: the clock may stop on this tick.
        car.power = car.gear === "P" || next === 0 ? 0 : Drive.power(car.speed, next)
        const km = Drive.distance(next, 1)
        car.charge = Math.max(0.05, car.charge - (km * Drive.rangeCost(next)) / 520)
        car.speed = next
        const arrived = forward && next === 0 && car.metres > Road.length - 12
        const dwell = arrived ? plan.world.dwell + 1 : 0
        car.world = { ...plan.world, dwell }
        if (dwell >= 5) {
            car.goTo(0)
        } else {
            car.advance(car.gear === "R" ? -km : km)
        }
    }

    // Moves the car `km` along the road: along the map's route, and on the
    // odometer by as far as it got. Moved while the drive stands still,
    // the road is drawn where the car now is, not slid to from where it was.
    function advance(km: real) {
        const was = car.travelled
        const at = car.travelled + (km * 1000) / Road.length
        car.travelled = Math.max(0, Math.min(1, at))
        car.odometer = car.odometer + (Math.abs(car.travelled - was) * Road.length) / 1000
        if (!car.driving) {
            car.world = { ...car.world, lastS: car.metres, lastLateral: car.world.lateral }
        }
    }

    // Puts the car `metres` along the route with the traffic set out
    // around it afresh, as at the start of a trip.
    function goTo(metres: real) {
        car.travelled = Math.max(0, Math.min(1, metres / Road.length))
        car.world = Road.start(car.metres, car.world.seed + 1)
    }

    // Leaving park closes what is open, so the car never drives off with
    // a door, the frunk or the trunk up.
    function shift(to: Drive.Gear) {
        if (to !== "P") {
            car.closeAll()
        }
        car.gear = to
        if (to === "P") {
            car.power = 0
        }
    }

    // ----- The body -------------------------------------------------------

    property bool doorLeft: false
    property bool doorRight: false
    property bool frunk: false
    property bool trunk: false
    property bool chargePort: false
    property bool locked: false
    readonly property int openCount: (car.doorLeft ? 1 : 0) + (car.doorRight ? 1 : 0)
        + (car.frunk ? 1 : 0) + (car.trunk ? 1 : 0) + (car.chargePort ? 1 : 0)

    function isOpen(part: Car.Part): bool {
        switch (part) {
            case "doorLeft": return car.doorLeft
            case "doorRight": return car.doorRight
            case "frunk": return car.frunk
            case "trunk": return car.trunk
            case "chargePort": return car.chargePort
        }
    }

    // Opens or closes a part. A locked car, one out of park or one that
    // is moving keeps its doors shut: the panel says why instead.
    function toggle(part: Car.Part): bool {
        if (!car.isOpen(part) && (car.locked || car.moving || car.gear !== "P")) {
            return false
        }
        switch (part) {
            case "doorLeft":
                car.doorLeft = !car.doorLeft
                break
            case "doorRight":
                car.doorRight = !car.doorRight
                break
            case "frunk":
                car.frunk = !car.frunk
                break
            case "trunk":
                car.trunk = !car.trunk
                break
            case "chargePort":
                car.chargePort = !car.chargePort
                break
        }
        return true
    }

    function closeAll() {
        car.doorLeft = false
        car.doorRight = false
        car.frunk = false
        car.trunk = false
        car.chargePort = false
    }

    // ----- Climate --------------------------------------------------------

    property real driverTemp: 21
    property real passengerTemp: 21
    property bool linked: true
    property int fan: 3
    property bool climateOn: true
    property bool cooling: true
    property bool defrost: false
    property int seatLeft: 0
    property int seatRight: 0

    function warmer(driver: bool, step: real) {
        if (driver || car.linked) {
            car.driverTemp = Climate.stepped(car.driverTemp, step)
        }
        if (!driver || car.linked) {
            car.passengerTemp = Climate.stepped(car.passengerTemp, step)
        }
    }

    // ----- Media ----------------------------------------------------------

    property bool playing: false
    property int track: 0
    // Seconds into the track.
    property int position: 0
    property int volume: 6
    readonly property Media.Track nowPlaying: Media.trackAt(car.track)

    function skip(step: int) {
        car.track = Media.next(car.track, step)
        car.position = 0
    }

    // One second of playback.
    function play() {
        if (car.position + 1 >= car.nowPlaying.seconds) {
            car.skip(1)
        } else {
            car.position = car.position + 1
        }
    }

    // ----- Settings ---------------------------------------------------------

    property bool miles: false
    property bool fahrenheit: false
    property Car.Page page: "nav"

    // What a page is called on its tile and to a screen reader.
    function pageTitle(page: Car.Page): string {
        switch (page) {
            case "nav": return t`Navigation`
            case "media": return t`Media`
            case "climate": return t`Climate`
            case "car": return t`Car`
            case "settings": return t`Settings`
        }
    }
}
