// The road: the one world every view of the drive reads. It is the map's
// route laid out in metres, with rounded corners, the junctions where it
// crosses the map's other streets, their lights and crossings, the signs,
// what stands by the road, and the traffic on it. Everything here is
// pure and seeded: the same drive gives the same world, so a test or a
// picture sees what a driver sees, every time.
//
// The cockpit steps the world once a second (`step`); the views draw it
// at any moment between two steps (`scene`, `fix`), so the road moves
// smoothly while nothing runs when the car is parked.

import {
    avenueLines,
    crossing,
    destination,
    laneLines,
    metresPerUnit,
    riverCurves,
    riverWidth,
    route,
    routeLimits,
    routeStreets,
} from "./nav.ts"
import type { Spot, Street, Turn } from "./nav.ts"

// ----- The route in metres ----------------------------------------------

// How tight the route's corners are, in metres: a town junction's kerb.
const cornerRadius = 18
// Half the width of the route's avenues: two lanes each way.
export const halfWidth = 7
export const laneWidth = 3.5
// The car's own length, and the gap a car keeps to the one ahead when
// both stand still, bumper to bumper.
export const carLength = 4.5
export const standGap = 5
// How hard a car turns a corner, m/s²: a calm driver's sideways pull.
const cornerPull = 2
// How hard a car brakes for what is ahead, m/s².
const braking = 1.8
// How much speed a car gains in a second, m/s.
const pickUp = 2.4

// One piece of the route: a straight or an arc, from a place and a
// heading, `curve` being 1 / radius (positive bends right: y grows down).
interface Piece {
    readonly from: number
    readonly length: number
    readonly x: number
    readonly y: number
    readonly heading: number
    readonly curve: number
}

// A corner of the route: where its arc starts, its middle and its end,
// along the route in metres, and which way it bends.
export interface Corner {
    readonly start: number
    readonly middle: number
    readonly end: number
    readonly kind: "left" | "right"
    // The junction's centre on the plane, in metres: where the two
    // avenues cross.
    readonly x: number
    readonly y: number
    // The way the street the car leaves runs, and the way the one it
    // takes runs, in radians.
    readonly inHeading: number
    readonly outHeading: number
}

const spots: readonly Spot[] = route.map((p) => ({ x: p.x * metresPerUnit, y: p.y * metresPerUnit }))
const origin: Spot = { x: 0, y: 0 }

function at(i: number): Spot {
    return spots[i] ?? origin
}

function lay(): { pieces: Piece[]; corners: Corner[]; length: number } {
    const pieces: Piece[] = []
    const corners: Corner[] = []
    let s = 0
    let here = at(0)
    for (let i = 1; i < spots.length; i += 1) {
        const a = at(i - 1)
        const b = at(i)
        const h1 = Math.atan2(b.y - a.y, b.x - a.x)
        if (i === spots.length - 1) {
            const len = Math.hypot(b.x - here.x, b.y - here.y)
            pieces.push({ from: s, length: len, x: here.x, y: here.y, heading: h1, curve: 0 })
            s += len
            break
        }
        const c = at(i + 1)
        const h2 = Math.atan2(c.y - b.y, c.x - b.x)
        let turn = h2 - h1
        while (turn > Math.PI) turn -= 2 * Math.PI
        while (turn < -Math.PI) turn += 2 * Math.PI
        const tangent = cornerRadius * Math.tan(Math.abs(turn) / 2)
        const sx = b.x - Math.cos(h1) * tangent
        const sy = b.y - Math.sin(h1) * tangent
        const straight = Math.hypot(sx - here.x, sy - here.y)
        pieces.push({ from: s, length: straight, x: here.x, y: here.y, heading: h1, curve: 0 })
        s += straight
        const arc = cornerRadius * Math.abs(turn)
        const curve = Math.sign(turn) / cornerRadius
        pieces.push({ from: s, length: arc, x: sx, y: sy, heading: h1, curve })
        corners.push({
            start: s,
            middle: s + arc / 2,
            end: s + arc,
            kind: turn > 0 ? "right" : "left",
            x: b.x,
            y: b.y,
            inHeading: h1,
            outHeading: h2,
        })
        s += arc
        here = { x: b.x + Math.cos(h2) * tangent, y: b.y + Math.sin(h2) * tangent }
    }
    return { pieces, corners, length: s }
}

const laid = lay()
const pieces: readonly Piece[] = laid.pieces
export const corners: readonly Corner[] = laid.corners
// The route's length on the road, in metres: the one length that moves
// the car along it and counts what is left.
export const length = laid.length

const firstPiece: Piece = pieces[0] ?? { from: 0, length: 1, x: 0, y: 0, heading: 0, curve: 0 }
const lastPiece: Piece = pieces[pieces.length - 1] ?? firstPiece

// A place on the road: where, which way it runs (radians, clockwise from
// +x on the plane) and how it bends there.
export interface Pose {
    readonly x: number
    readonly y: number
    readonly heading: number
    readonly curve: number
}

function along(p: Piece, d: number): Pose {
    if (p.curve === 0) {
        return { x: p.x + Math.cos(p.heading) * d, y: p.y + Math.sin(p.heading) * d, heading: p.heading, curve: 0 }
    }
    const h = p.heading + p.curve * d
    return {
        x: p.x + (Math.sin(h) - Math.sin(p.heading)) / p.curve,
        y: p.y - (Math.cos(h) - Math.cos(p.heading)) / p.curve,
        heading: h,
        curve: p.curve,
    }
}

// The road at `s` metres along the route. Before its start and past its
// end it runs on straight: the streets go on beyond the route.
export function pose(s: number): Pose {
    if (s <= 0) {
        return along(firstPiece, s)
    }
    for (const p of pieces) {
        if (s <= p.from + p.length) {
            return along(p, s - p.from)
        }
    }
    const end = along(lastPiece, lastPiece.length)
    const d = s - length
    return { x: end.x + Math.cos(end.heading) * d, y: end.y + Math.sin(end.heading) * d, heading: end.heading, curve: 0 }
}

// `lateral` metres right of the road's middle at `s`.
function beside(s: number, lateral: number): Spot {
    const p = pose(s)
    return { x: p.x - Math.sin(p.heading) * lateral, y: p.y + Math.cos(p.heading) * lateral }
}

// ----- Streets, junctions, the bridge and the signs -------------------------

// Which of the route's streets the car is on at `s`: it changes in the
// middle of each corner.
export function streetIndex(s: number): number {
    let i = 0
    for (const c of corners) {
        if (s >= c.middle) {
            i += 1
        }
    }
    return i
}

export function streetAt(s: number): string {
    return routeStreets[streetIndex(s)] ?? destination
}

export function limitAt(s: number): number {
    return routeLimits[streetIndex(s)] ?? 50
}

// Where the route meets one of the map's other streets: a crossing with
// lights or a zebra, or one of the route's own corners.
export interface Junction {
    readonly s: number
    // The cross street's way on the plane, radians.
    readonly heading: number
    // Half the cross street's width, metres.
    readonly half: number
    readonly light: boolean
    readonly zebra: boolean
    readonly corner: boolean
    // Where traffic going the route's way stops, and traffic coming the
    // other way.
    readonly stop: number
    readonly stopBack: number
    // The light's place in its cycle at time 0.
    readonly offset: number
}

function metres(s: Street): Street {
    return {
        a: { x: s.a.x * metresPerUnit, y: s.a.y * metresPerUnit },
        b: { x: s.b.x * metresPerUnit, y: s.b.y * metresPerUnit },
    }
}

function nearestS(p: Spot): number {
    let best = 0
    let bestD = Number.POSITIVE_INFINITY
    for (let s = 0; s <= length; s += 2) {
        const q = pose(s)
        const d = Math.hypot(q.x - p.x, q.y - p.y)
        if (d < bestD) {
            bestD = d
            best = s
        }
    }
    return best
}

function junctions(): Junction[] {
    const out: Junction[] = []
    for (let i = 0; i < corners.length; i += 1) {
        const c = corners[i]
        if (c === undefined) {
            continue
        }
        out.push({
            s: c.middle,
            heading: c.outHeading,
            half: halfWidth,
            light: true,
            zebra: false,
            corner: true,
            stop: c.start - 3,
            stopBack: c.end + 3,
            offset: (i * 7 + 30) % 40,
        })
    }
    // The route's straight stretches against every street it is not on.
    const streets: Street[] = [...avenueLines.map(metres), ...laneLines.map(metres)]
    let n = 0
    for (let i = 1; i < spots.length; i += 1) {
        const a = at(i - 1)
        const b = at(i)
        const leg: Street = { a, b }
        const legH = Math.atan2(b.y - a.y, b.x - a.x)
        for (let k = 0; k < streets.length; k += 1) {
            const st = streets[k]
            if (st === undefined) {
                continue
            }
            const stH = Math.atan2(st.b.y - st.a.y, st.b.x - st.a.x)
            if (Math.abs(Math.sin(stH - legH)) < 0.5) {
                continue
            }
            const p = crossing(leg, st)
            const f = Math.abs(b.x - a.x) > Math.abs(b.y - a.y) ? (p.x - a.x) / (b.x - a.x) : (p.y - a.y) / (b.y - a.y)
            if (f <= 0 || f >= 1) {
                continue
            }
            const s = nearestS(p)
            if (corners.some((c) => Math.abs(c.middle - s) < 40) || s < 10 || s > length - 10) {
                continue
            }
            const avenue = k < avenueLines.length
            const half = avenue ? halfWidth : 4.5
            const light = n % 2 === 0
            out.push({
                s,
                heading: stH,
                half,
                light,
                zebra: !light,
                corner: false,
                stop: s - half - 4,
                stopBack: s + half + 4,
                offset: (n * 19 + 27) % 40,
            })
            n += 1
        }
    }
    return out.sort((p, q) => p.s - q.s)
}

export const crossings: readonly Junction[] = junctions()

// A light's colour at `time` seconds into the drive: a 40-second cycle,
// green for 24, amber for 3 and red for 13, for the route's way.
export type Lamp = "green" | "amber" | "red"

export function lampAt(j: Junction, time: number): Lamp {
    const p = (((time + j.offset) % 40) + 40) % 40
    return p < 24 ? "green" : p < 27 ? "amber" : "red"
}

function cubic(a: number, b: number, c: number, d: number, t: number): number {
    const u = 1 - t
    return a * u * u * u + 3 * b * u * u * t + 3 * c * u * t * t + d * t * t * t
}

// Where the route runs over the river: the bridge, from and to, metres.
export interface Span {
    readonly from: number
    readonly to: number
}

function bridges(): Span[] {
    const water: Spot[] = []
    for (const c of riverCurves) {
        for (let t = 0; t < 1; t += 0.02) {
            water.push({
                x: cubic(c.from.x, c.c1.x, c.c2.x, c.to.x, t) * metresPerUnit,
                y: cubic(c.from.y, c.c1.y, c.c2.y, c.to.y, t) * metresPerUnit,
            })
        }
    }
    const half = (riverWidth / 2) * metresPerUnit
    const out: Span[] = []
    let open = -1
    for (let s = 0; s <= length; s += 4) {
        const p = pose(s)
        const wet = water.some((w) => Math.hypot(w.x - p.x, w.y - p.y) < half)
        if (wet && open < 0) {
            open = s
        } else if (!wet && open >= 0) {
            out.push({ from: open - 6, to: s + 6 })
            open = -1
        }
    }
    return out
}

export const bridgeSpans: readonly Span[] = bridges()

function onBridge(s: number): boolean {
    return bridgeSpans.some((b) => s >= b.from && s <= b.to)
}

// A speed-limit sign, at the start of each street of the route.
export interface Sign {
    readonly s: number
    readonly limit: number
}

export const signs: readonly Sign[] = [
    { s: 25, limit: routeLimits[0] ?? 50 },
    ...corners.map((c, i) => ({ s: c.end + 22, limit: routeLimits[i + 1] ?? 50 })),
]

// The limit the assist has read: that of the last sign the car passed.
export function signedLimit(s: number): number {
    let limit = routeLimits[0] ?? 50
    for (const g of signs) {
        if (g.s <= s) {
            limit = g.limit
        }
    }
    return limit
}

// ----- The route's turns, as the map and the cluster tell them ---------------

function turnsOf(): Turn[] {
    const out: Turn[] = []
    for (let i = 0; i < corners.length; i += 1) {
        const c = corners[i]
        if (c !== undefined) {
            const kind: "left" | "right" = c.kind
            out.push({ kind, street: routeStreets[i + 1] ?? destination, at: c.middle / length })
        }
    }
    return out
}

export const turns: readonly Turn[] = turnsOf()

const arrival: Turn = { kind: "straight", street: destination, at: 1 }

// The next turn after `fraction` of the route.
export function nextTurn(fraction: number): Turn {
    return turns.find((t) => t.at > fraction) ?? arrival
}

// Metres to the next turn, to the nearest ten.
export function metresTo(turn: Turn, fraction: number): number {
    return Math.max(0, Math.round(((turn.at - fraction) * length) / 10) * 10)
}

// ----- The map's view of the road -----------------------------------------

// The route as an SVG path on the map's plane, its corners rounded as the
// road's are (each arc as the cubic that draws it).
export function routePath(): string {
    const u = metresPerUnit
    const parts: string[] = []
    const f = (n: number): string => (n / u).toFixed(2)
    for (const p of pieces) {
        const a = along(p, 0)
        if (parts.length === 0) {
            parts.push(`M ${f(a.x)} ${f(a.y)}`)
        }
        const b = along(p, p.length)
        if (p.curve === 0) {
            parts.push(`L ${f(b.x)} ${f(b.y)}`)
        } else {
            const k = (4 / 3) * Math.tan((p.length * Math.abs(p.curve)) / 4) / Math.abs(p.curve)
            parts.push(
                `C ${f(a.x + Math.cos(a.heading) * k)} ${f(a.y + Math.sin(a.heading) * k)} ` +
                    `${f(b.x - Math.cos(b.heading) * k)} ${f(b.y - Math.sin(b.heading) * k)} ${f(b.x)} ${f(b.y)}`,
            )
        }
    }
    return parts.join(" ")
}

// Where the car is when it has gone `fraction` of the route, and which
// way it faces there, on the map's plane (degrees clockwise from +x).
export interface Fix {
    readonly x: number
    readonly y: number
    readonly heading: number
}

export function fixAt(fraction: number): Fix {
    const s = Math.max(0, Math.min(1, fraction)) * length
    const p = pose(s)
    return { x: p.x / metresPerUnit, y: p.y / metresPerUnit, heading: (p.heading * 180) / Math.PI }
}

// ----- Traffic ----------------------------------------------------------------

// A car on the road. Lanes are counted from the middle: 0 and 1 go the
// route's way (0 nearer the middle), -1 and -2 come the other way.
export interface Car {
    readonly id: number
    // Metres along the route, and metres right of its middle.
    readonly s: number
    readonly lateral: number
    readonly lane: number
    // m/s, along the car's own way.
    readonly speed: number
    // How fast this driver likes to go, as a share of the limit.
    readonly keen: number
    // Where it was a step ago, so a view can draw it between steps.
    readonly lastS: number
    readonly lastLateral: number
}

// Everything that moves, as one step of the drive leaves it.
export interface World {
    // Seconds of the drive, which the lights count.
    readonly time: number
    readonly seed: number
    readonly cars: readonly Car[]
    // This car's lane and where it sits across the road, now and a step
    // ago; its place along the route is the cockpit's `travelled`.
    readonly lane: number
    readonly lateral: number
    readonly lastLateral: number
    readonly lastS: number
    // The nearest the car has come to the one ahead (metres, bumper to
    // bumper) and how many times two cars overlapped: what the drive is
    // held to.
    readonly closest: number
    readonly overlaps: number
    // Seconds the car has stood at the end of the route.
    readonly dwell: number
}

function centre(lane: number): number {
    return (lane + 0.5) * laneWidth
}

// A seeded number in [0, 1): the same seed gives the same drive.
function rand(seed: number): number {
    let t = (seed + 0x6d2b79f5) | 0
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}

function hash(a: number, b: number): number {
    return rand(Math.imul(a | 0, 73856093) ^ Math.imul(b | 0, 19349663))
}

// The world at the start of a trip with this car at `s`.
export function start(s: number, seed: number): World {
    const place = (id: number, ds: number, lane: number, keen: number): Car => {
        // The seed shuffles where each starts, a few metres either way.
        const at = s + ds + (rand(seed * 31 + id) - 0.5) * 8
        const lateral = centre(lane)
        const way = lane >= 0 ? 1 : -1
        const speed = allowed(at, way, keen, 0, false) * 0.8
        return { id, s: at, lateral, lane, speed, keen, lastS: at, lastLateral: lateral }
    }
    return {
        time: 0,
        seed,
        cars: [
            place(1, 34, 1, 0.92),
            place(2, 96, 0, 1.05),
            place(3, 170, 1, 0.97),
            place(4, -30, 0, 1.18),
            place(5, 40, -1, 0.95),
            place(6, 115, -2, 0.9),
            place(7, 190, -1, 1.02),
            place(8, 250, -2, 0.96),
        ],
        lane: 1,
        lateral: centre(1),
        lastLateral: centre(1),
        lastS: s,
        closest: 999,
        overlaps: 0,
        dwell: 0,
    }
}

function lanesOf(lateral: number): number[] {
    const out: number[] = []
    for (const lane of [-2, -1, 0, 1]) {
        if (Math.abs(lateral - centre(lane)) < laneWidth * 0.75) {
            out.push(lane)
        }
    }
    return out
}

function shares(a: number, b: number): boolean {
    const la = lanesOf(a)
    return lanesOf(b).some((l) => la.includes(l))
}

// The fastest a car may go at `s` going `way` (+1 the route's way, -1 the
// other), m/s: the limit a driver the route's way has read from the
// last sign (the one the assist shows), the street's own for the other
// way, as this driver likes it, slower for a
// corner or a red light ahead, and stopped at the route's end.
function allowed(s: number, way: number, keen: number, time: number, stopAtEnd: boolean): number {
    let v = ((way > 0 ? signedLimit(s) : limitAt(s)) / 3.6) * keen
    const reach = (d: number, end: number): number => Math.sqrt(end * end + 2 * braking * Math.max(0, d))
    for (const c of corners) {
        const corner = Math.sqrt(cornerPull * cornerRadius)
        const d = way > 0 ? c.start - s : s - c.end
        const inside = s >= c.start && s <= c.end
        if (inside) {
            v = Math.min(v, corner)
        } else if (d > 0 && d < 200) {
            v = Math.min(v, reach(d, corner))
        }
    }
    for (const j of crossings) {
        if (!j.light) {
            continue
        }
        const d = way > 0 ? j.stop - s : s - j.stopBack
        if (d < 0 || d > 150) {
            continue
        }
        const lamp = lampAt(j, time)
        // On amber a car that can no longer stop goes on.
        const canStop = d > (v * v) / (2 * 3.5)
        if (lamp === "red" || (lamp === "amber" && canStop)) {
            v = Math.min(v, reach(d - 1, 0), Math.max(0, d - 1))
        }
    }
    if (stopAtEnd && way > 0) {
        const d = length - 2 - s
        v = Math.min(v, reach(d, 0), Math.max(0, d))
    }
    return Math.max(0, v)
}

// How fast a car may go behind one `gap` metres ahead (bumper to
// bumper) that goes `ahead` m/s: it keeps a second and a half, never
// closer than standing distance, and never closes it in one step. Within
// a metre and a half of it, behind one that stands, it stops rather than
// creep.
function following(gap: number, ahead: number): number {
    const room = gap - standGap
    if (room < 1.5 && ahead < 0.5) {
        return 0
    }
    return Math.max(0, Math.min(room, ahead + 0.45 * (room - 1.5 * ahead)))
}

// One second of the drive for the other cars, then what this car may do:
// the speed it may go (km/h), the lane it holds, and the world after.
export interface Plan {
    readonly world: World
    // The fastest this car may go this second, km/h.
    readonly target: number
}

function gapAhead(cars: readonly Car[], s: number, lateral: number, way: number, self: number): { gap: number; speed: number } {
    let gap = 999
    let speed = 0
    for (const c of cars) {
        if (c.id === self || !shares(c.lateral, lateral)) {
            continue
        }
        const d = way > 0 ? c.s - s : s - c.s
        if (d > 0 && d - carLength < gap) {
            gap = d - carLength
            speed = c.speed
        }
    }
    return { gap, speed }
}

function gapBehind(cars: readonly Car[], s: number, lateral: number, way: number, self: number): number {
    let gap = 999
    for (const c of cars) {
        if (c.id === self || !shares(c.lateral, lateral)) {
            continue
        }
        const d = way > 0 ? s - c.s : c.s - s
        if (d >= 0 && d - carLength < gap) {
            gap = d - carLength
        }
    }
    return gap
}

// The room behind `s` in the lane at `lateral` for a car going `speed`
// m/s to move into: the gap to each car behind, less what that car
// closes of it in the few seconds a lane change takes.
function roomBehind(cars: readonly Car[], s: number, lateral: number, way: number, self: number, speed: number): number {
    let room = 999
    for (const c of cars) {
        if (c.id === self || !shares(c.lateral, lateral)) {
            continue
        }
        const d = way > 0 ? s - c.s : c.s - s
        if (d >= 0) {
            room = Math.min(room, d - carLength - 3 * Math.max(0, c.speed - speed))
        }
    }
    return room
}

// How fast this car, at `s`, may back up, km/h: never into a car behind
// it in its lane, which keeps standing distance as one ahead does.
export function reverseRoom(world: World, s: number): number {
    return following(gapBehind(world.cars, s, world.lateral, 1, -1), 0) * 3.6
}

// Whether a car on `s` going `way` is turning a corner: nobody changes
// lanes there.
function cornering(s: number): boolean {
    return corners.some((c) => s > c.start - 15 && s < c.end + 10)
}

// The corner the car comes to next, and how far it is to where it starts.
export function cornerAhead(s: number): { corner?: Corner; distance: number } {
    for (const c of corners) {
        if (c.end > s) {
            return { corner: c, distance: c.start - s }
        }
    }
    return { distance: 999 }
}

// One second of the drive: the other cars move, each holding its lane
// and its distance; then this car, at `s` going `kmh`, is given the speed
// it may go and the lane it wants.
export function step(world: World, s: number, kmh: number, forward: boolean): Plan {
    const time = world.time + 1
    const me = -1
    // The room this car has, measured where it now is against where the
    // others now are: the last step moved them all, this car included.
    const now = gapAhead(world.cars, s, world.lateral, 1, me)
    const mine: Car = {
        id: me,
        s,
        lateral: world.lateral,
        lane: world.lane,
        speed: kmh / 3.6,
        keen: 1,
        lastS: s,
        lastLateral: world.lateral,
    }
    const all: Car[] = [...world.cars, mine]
    // Lane changes are decided on where everyone was, then everyone moves,
    // the front of each way first, so each knows where the one ahead went.
    const decided: readonly Car[] = world.cars.map((c): Car => {
        const way = c.lane >= 0 ? 1 : -1
        if (cornering(c.s) || Math.abs(c.lateral - centre(c.lane)) > 0.2) {
            return c
        }
        const want = allowed(c.s, way, c.keen, time, false)
        const ahead = gapAhead(all, c.s, c.lateral, way, c.id)
        const other = way > 0 ? 1 - c.lane : -3 - c.lane
        const there = gapAhead(all, c.s, centre(other), way, c.id)
        const behind = roomBehind(all, c.s, centre(other), way, c.id, c.speed)
        const blocked = ahead.gap < 45 && ahead.speed < want - 2
        const outer = way > 0 ? 1 : -2
        const goOut = c.lane !== outer && there.gap > 60 && ahead.gap > 25
        const pass = blocked && there.gap > ahead.gap + 15 && there.gap > 25
        if ((pass || goOut) && behind > 14) {
            return { ...c, lane: other }
        }
        return c
    })
    const order = [...decided].sort((p, q) => {
        const wp = p.lane >= 0 ? 1 : -1
        const wq = q.lane >= 0 ? 1 : -1
        return wp !== wq ? wq - wp : wp > 0 ? q.s - p.s : p.s - q.s
    })
    const moved: Car[] = []
    for (const c of order) {
        const way = c.lane >= 0 ? 1 : -1
        const sway = drift(c.speed)
        const lateral = c.lateral + Math.max(-sway, Math.min(sway, centre(c.lane) - c.lateral))
        const seen: Car[] = [...moved, ...order.filter((o) => o.id !== c.id && !moved.some((m) => m.id === o.id)), mine]
        let v = Math.min(c.speed + pickUp, allowed(c.s, way, c.keen, time, false))
        for (const lat of [c.lateral, lateral]) {
            const ahead = gapAhead(seen, c.s, lat, way, c.id)
            v = Math.min(v, following(ahead.gap, ahead.speed))
        }
        const s2 = c.s + way * v
        moved.push({ ...c, s: s2, lateral, speed: v, lastS: c.s, lastLateral: c.lateral })
    }
    // Cars far behind come back far ahead, faint at first, and cars far
    // ahead come back behind, out of sight, so the road stays busy.
    let seed = world.seed
    const placed: Car[] = []
    for (const c of moved) {
        const way = c.lane >= 0 ? 1 : -1
        const rel = c.s - s
        // Behind the camera a car our way is out of sight; one faster than
        // this car is kept a while, so it can come by and overtake.
        const passing = c.speed > kmh / 3.6 + 1
        const gone = way > 0 ? rel < (passing ? -70 : -25) || rel > 300 : rel < -30
        if (!gone) {
            placed.push(c)
            continue
        }
        seed += 1
        const r = rand(seed)
        const lane = way > 0 ? (r < 0.5 ? 0 : 1) : r < 0.5 ? -1 : -2
        // Ahead they come in past where the haze hides them.
        const at = way > 0 ? (rel < 0 ? s + 235 + r * 25 : s - 60 - r * 20) : s + 250 + r * 30
        const lateral = centre(lane)
        const others = [...placed, ...moved.filter((m) => m.id !== c.id), mine]
        const free = others.every((o) => !shares(o.lateral, lateral) || Math.abs(o.s - at) > 25)
        if (!free) {
            placed.push(c)
            continue
        }
        // One that comes in ahead is a calmer driver, so this car catches
        // it up; one that comes from behind is in more of a hurry.
        const keen = way > 0 && at > s ? 0.74 + r * 0.18 : way > 0 ? 1.08 + r * 0.1 : 0.85 + r * 0.25
        // It comes in at its own pace, which already holds its keenness.
        const speed = allowed(at, way, keen, time, false)
        placed.push({ ...c, s: at, lane, lateral, speed, keen, lastS: at, lastLateral: lateral })
    }

    // This car: the lane it wants, then the speed it may go.
    let lane = world.lane
    const near = cornerAhead(s)
    const turning = near.corner !== undefined && near.distance < 250 ? near.corner.kind : "none"
    const wantLane = turning === "left" ? 0 : turning === "right" ? 1 : world.lane
    const ahead = gapAhead(placed, s, world.lateral, 1, me)
    const want = allowed(s, 1, 1, time, true)
    let goal = wantLane
    if (turning === "none") {
        const slow = ahead.gap < 50 && ahead.speed < want - 2.5
        const other = 1 - world.lane
        const there = gapAhead(placed, s, centre(other), 1, me)
        if (world.lane === 1 && slow && there.gap > ahead.gap + 20) {
            goal = 0
        } else if (world.lane === 0 && there.gap > 70 && ahead.gap > 30) {
            goal = 1
        }
    }
    if (forward && goal !== lane && !cornering(s) && Math.abs(world.lateral - centre(lane)) < 0.2) {
        const there = gapAhead(placed, s, centre(goal), 1, me)
        const behind = roomBehind(placed, s, centre(goal), 1, me, kmh / 3.6)
        if (there.gap > 20 && behind > 12) {
            lane = goal
        }
    }
    const sway = drift(kmh / 3.6)
    const lateral = forward ? world.lateral + Math.max(-sway, Math.min(sway, centre(lane) - world.lateral)) : world.lateral
    let v = want
    for (const lat of [world.lateral, lateral]) {
        const g = gapAhead(placed, s, lat, 1, me)
        v = Math.min(v, following(g.gap, g.speed))
    }
    return {
        target: v * 3.6,
        world: {
            time,
            seed,
            cars: placed,
            lane,
            lateral,
            lastLateral: world.lateral,
            lastS: s,
            closest: Math.min(world.closest, now.gap),
            overlaps: world.overlaps + overlapsIn(world.cars, s, world.lateral),
            dwell: world.dwell,
        },
    }
}

// How many pairs of cars, this one among them, overlap on the road.
function overlapsIn(cars: readonly Car[], s: number, lateral: number): number {
    const every: { s: number; lateral: number }[] = [...cars.map((c) => ({ s: c.s, lateral: c.lateral })), { s, lateral }]
    let n = 0
    for (let i = 0; i < every.length; i += 1) {
        for (let k = i + 1; k < every.length; k += 1) {
            const a = every[i] ?? { s: 0, lateral: 0 }
            const b = every[k] ?? { s: 0, lateral: 0 }
            if (Math.abs(a.s - b.s) < carLength && Math.abs(a.lateral - b.lateral) < 2) {
                n += 1
            }
        }
    }
    return n
}

// What this car does with its signal: on for a lane change, and from
// 120 m before a corner until it is round it.
export type Signal = "none" | "left" | "right"

export function signalAt(world: World, s: number): Signal {
    const drift = centre(world.lane) - world.lateral
    if (Math.abs(drift) > 0.2) {
        return drift < 0 ? "left" : "right"
    }
    const near = cornerAhead(s)
    if (near.corner !== undefined && near.distance < 120) {
        return near.corner.kind
    }
    return "none"
}

// ----- What the assist sees, in perspective -----------------------------------
//
// Drawn in two halves. Once a step, `layout` lays out everything near the
// car on the plane, in metres: the road's lines, the junctions, what stands
// by the road. Each frame, `scene` only looks at that from where the car
// is at that moment and projects it, so a frame costs a few hundred
// points, not the whole road worked out again.

const near = 2.5
const far = 250
// One camera for everything the assist shows, the chase car's 3D view
// too: a chase camera's, well behind the car and a little above it, on a
// long lens. From that far back the road from this car to the cars it
// follows takes most of the picture (how far down the screen a point of
// the road is goes with the camera's distance from this car over its
// distance from that point), and the long lens keeps this car on its
// lane at the bottom, as large as a car beside it would be.
export const cameraBack = 20
export const cameraHeight = 2.5
// The focal length, as a share of the view's width.
export const focalShare = 1.35
// Where the horizon is, as a share of the view's height: high, so the
// road gets most of it.
export const horizonShare = 0.16
// A car is 2 m wide: a little over half its lane, as on a real road.
export const carHalfWidth = 1

// How far a car may move across the road in a second going `v` m/s: a
// lane change takes about three seconds at speed and longer slowly, so a
// car points only a few degrees off its lane, and one that stands still
// does not slide.
function drift(v: number): number {
    return v > 0.1 ? Math.min(1.2, 0.4 + 0.12 * v) : 0
}
// Beyond this far the road is drawn fainter.
const split = 90
const reach = 240
// How far ahead the assist lights the lane it holds.
const heldReach = 75
export const slots = 10

// Lines on the plane, flat: x, y and height for each point, and a point
// whose x is NaN between one line and the next.
type Lines = number[]
// Round things and boxes that face the camera: x, y, height, half width
// and half height, in metres, five numbers each.
type Marks = number[]

// A car crossing the route at a junction, where it was a step ago and
// where it is now.
interface Crosser {
    readonly x0: number
    readonly y0: number
    readonly x1: number
    readonly y1: number
    readonly heading: number
    readonly fade0: number
    readonly fade1: number
}

export interface Layout {
    readonly road: Lines
    readonly held: Lines
    readonly side: Lines
    readonly water: Lines
    readonly crowns: Marks
    readonly faces: Marks
    readonly housings: Marks
    readonly red: Marks
    readonly amber: Marks
    readonly green: Marks
    readonly crossers: readonly Crosser[]
    // The lamp of the next light ahead, or "none".
    readonly light: string
}

// Where samples of a line along the road fall: on a grid fixed to the
// road, fine near the car and coarse far off, so they stay put from one
// step to the next.
function grid(from: number, to: number, s: number): number[] {
    const out: number[] = []
    let at = Math.ceil(from / 1.5) * 1.5
    while (at < to) {
        out.push(at)
        const d = at - s
        const stepAt = d < 25 ? 1.5 : d < 70 ? 3 : d < 140 ? 6 : 12
        at = Math.floor(at / stepAt) * stepAt + stepAt
    }
    out.push(to)
    return out
}

function put(out: Lines, s: number, lateral: number, h: number): void {
    const p = beside(s, lateral)
    out.push(p.x, p.y, h)
}

function cut(out: Lines): void {
    if (out.length > 0 && !Number.isNaN(out[out.length - 3] ?? Number.NaN)) {
        out.push(Number.NaN, 0, 0)
    }
}

function mark(out: Marks, s: number, lateral: number, h: number, w: number, tall: number): void {
    const p = beside(s, lateral)
    out.push(p.x, p.y, h, w, tall)
}

// Whether the edge on `side` (+1 right, -1 left) is open at `s`: a street
// joins there.
function open(s: number, side: number): boolean {
    for (const j of crossings) {
        if (j.corner) {
            const c = corners.find((k) => k.middle === j.s)
            if (c === undefined) {
                continue
            }
            const outer = c.kind === "right" ? -1 : 1
            if (side === outer && s > c.start - halfWidth - 2 && s < c.end + halfWidth + 2) {
                return true
            }
        } else if (Math.abs(s - j.s) < j.half + 2.5) {
            return true
        }
    }
    return false
}

// Everything by the road near this car, from a step ago to as far as the
// assist sees, laid out on the plane.
export function layout(world: World, s: number): Layout {
    const from = Math.min(world.lastS, s) - cameraBack - 4
    const to = s + reach + 10
    const time = world.time
    const road: Lines = []
    const held: Lines = []
    const side: Lines = []
    const water: Lines = []
    const crowns: Marks = []
    const faces: Marks = []
    const housings: Marks = []
    const lamps: { red: Marks; amber: Marks; green: Marks } = { red: [], amber: [], green: [] }
    const crossers: Crosser[] = []
    const samples = grid(from, to, s)

    // The edges and the middle line, broken where streets join.
    for (const lateral of [-halfWidth, halfWidth, -0.15, 0.15]) {
        const edge = Math.abs(lateral) > 1
        for (const at of samples) {
            if (edge ? open(at, Math.sign(lateral)) : open(at, 1) && open(at, -1)) {
                cut(road)
                continue
            }
            put(road, at, lateral, 0)
        }
        cut(road)
    }
    // The lane lines, dashed on the road itself, so they stream past.
    for (let k = Math.ceil(from / 12) * 12; k < to; k += 12) {
        if (open(k, 1) && open(k, -1)) {
            continue
        }
        for (const lateral of [-laneWidth, laneWidth]) {
            put(road, k, lateral, 0)
            put(road, k + 1.5, lateral, 0)
            put(road, k + 3, lateral, 0)
            cut(road)
        }
    }
    // The lane the assist holds.
    const lane = world.lane
    for (const lateral of [centre(lane) - laneWidth / 2, centre(lane) + laneWidth / 2]) {
        for (const at of samples) {
            if (at > s + heldReach + 5) {
                break
            }
            put(held, at, lateral, 0)
        }
        cut(held)
    }

    // Junctions: the cross street's kerbs, stop lines, zebras and lights.
    let light = "none"
    for (let i = 0; i < crossings.length; i += 1) {
        const j = crossings[i]
        if (j === undefined) {
            continue
        }
        if (j.s < from - 40 || j.s > to) {
            continue
        }
        if (j.corner) {
            const c = corners.find((k) => k.middle === j.s)
            if (c !== undefined) {
                for (const h of [c.inHeading, c.outHeading + Math.PI]) {
                    const ax = Math.cos(h)
                    const ay = Math.sin(h)
                    for (const off of [-halfWidth, halfWidth]) {
                        for (const t of [halfWidth, 20, 40, 70]) {
                            road.push(c.x + ax * t - ay * off, c.y + ay * t + ax * off, 0)
                        }
                        cut(road)
                    }
                }
            }
        } else {
            const ax = Math.cos(j.heading)
            const ay = Math.sin(j.heading)
            const mid = pose(j.s)
            for (const dir of [-1, 1]) {
                for (const off of [-j.half, j.half]) {
                    for (const t of [halfWidth, 25, 50, 80]) {
                        road.push(mid.x + ax * t * dir - ay * off, mid.y + ay * t * dir + ax * off, 0)
                    }
                    cut(road)
                }
            }
        }
        if (j.light) {
            put(road, j.stop, 0.2, 0)
            put(road, j.stop, halfWidth, 0)
            cut(road)
        }
        if (j.zebra) {
            for (const at of [j.s - j.half - 4.5, j.s + j.half + 1.5]) {
                for (let lateral = -halfWidth + 0.6; lateral < halfWidth; lateral += 1.3) {
                    put(road, at, lateral, 0)
                    put(road, at + 3, lateral, 0)
                    cut(road)
                }
            }
        }
        if (j.light) {
            const lamp = lampAt(j, time)
            if (j.stop > s && light === "none") {
                light = lamp
            }
            put(side, j.stop, halfWidth + 1, 0)
            put(side, j.stop, halfWidth + 1, 3.6)
            cut(side)
            mark(housings, j.stop, halfWidth + 1, 4.15, 0.32, 0.55)
            const slot = lamp === "red" ? 0 : lamp === "amber" ? 1 : 2
            mark(lamps[lamp], j.stop, halfWidth + 1, 4.52 - slot * 0.36, 0.13, 0.13)
            if (!j.corner) {
                // While the route's way waits at red, a car crosses.
                const mid = pose(j.s)
                const ax = Math.cos(j.heading)
                const ay = Math.sin(j.heading)
                // Where the crossing car is at `t`; `fade` is below 0 while
                // it waits out of sight.
                const at = (t: number): { x: number; y: number; fade: number } => {
                    const phase = (((t + j.offset) % 40) + 40) % 40
                    if (phase < 27.5 || phase > 39.5) {
                        return { x: 0, y: 0, fade: -1 }
                    }
                    const dir = i % 2 === 0 ? 1 : -1
                    const u = (-45 + ((phase - 27.5) / 12) * 90) * dir
                    const off = dir * 1.75
                    return {
                        x: mid.x + ax * u - ay * off,
                        y: mid.y + ay * u + ax * off,
                        fade: Math.max(0, Math.min(1, (45 - Math.abs(u)) / 12)),
                    }
                }
                const a = at(time - 1)
                const b = at(time)
                if (a.fade >= 0 && b.fade >= 0) {
                    crossers.push({
                        x0: a.x,
                        y0: a.y,
                        x1: b.x,
                        y1: b.y,
                        heading: j.heading + (i % 2 === 0 ? 0 : Math.PI),
                        fade0: a.fade,
                        fade1: b.fade,
                    })
                }
            }
        }
    }

    // What stands by the road: lamp posts, trees and houses, every 16 m,
    // the same at each place on every drive.
    for (let k = Math.ceil(from / 16); k * 16 < to; k += 1) {
        const at = k * 16
        if (onBridge(at) || cornering(at)) {
            continue
        }
        for (const sideOf of [-1, 1]) {
            if (open(at, sideOf) || open(at + 12, sideOf) || open(at - 4, sideOf)) {
                continue
            }
            const r = hash(k, sideOf)
            if (k % 4 === 0) {
                // A street lamp leaning over the road.
                put(side, at, sideOf * (halfWidth + 1.2), 0)
                put(side, at, sideOf * (halfWidth + 1.2), 6.5)
                put(side, at, sideOf * (halfWidth - 0.6), 6.7)
                cut(side)
            } else if (r < 0.55) {
                // A house front along the street, with its floors.
                const depth = 11 + hash(k, 7) * 4
                const rise = 6 + Math.floor(hash(k, sideOf * 3) * 5) * 3.2
                const lateral = sideOf * depth
                put(side, at, lateral, 0)
                put(side, at, lateral, rise)
                put(side, at + 12, lateral, rise)
                put(side, at + 12, lateral, 0)
                cut(side)
                put(side, at, lateral, rise)
                put(side, at, sideOf * (depth + 8), rise)
                cut(side)
                for (let h = 3.2; h < rise - 1; h += 3.2) {
                    put(side, at + 1.5, lateral, h)
                    put(side, at + 10.5, lateral, h)
                    cut(side)
                }
            } else if (r < 0.85) {
                // A street tree: a trunk and a round crown.
                put(side, at + 4, sideOf * (halfWidth + 2.4), 0)
                put(side, at + 4, sideOf * (halfWidth + 2.4), 2.6)
                cut(side)
                mark(crowns, at + 4, sideOf * (halfWidth + 2.4), 4, 1.7, 1.5)
            }
        }
    }
    // The bridge: railings on posts, the water below either side.
    for (const b of bridgeSpans) {
        if (b.to < from || b.from > to) {
            continue
        }
        const a0 = Math.max(b.from, from)
        const a1 = Math.min(b.to, to)
        for (const sideOf of [-1, 1]) {
            for (const h of [0, 1.1]) {
                for (let at = a0; at <= a1; at += 4) {
                    put(side, at, sideOf * (halfWidth + 0.8), h)
                }
                cut(side)
            }
            for (let at = Math.ceil(a0 / 8) * 8; at <= a1; at += 8) {
                put(side, at, sideOf * (halfWidth + 0.8), 0)
                put(side, at, sideOf * (halfWidth + 0.8), 1.1)
                cut(side)
            }
            for (const off of [14, 26, 42]) {
                for (let at = Math.ceil(a0 / 18) * 18; at < a1; at += 18) {
                    const wobble = hash(Math.round(at), off) * 6
                    put(water, at + wobble, sideOf * off, -4)
                    put(water, at + wobble + 6, sideOf * off, -4)
                    cut(water)
                }
            }
        }
    }
    // Speed-limit signs.
    for (const g of signs) {
        if (g.s < from || g.s > to) {
            continue
        }
        put(side, g.s, halfWidth + 1.6, 0)
        put(side, g.s, halfWidth + 1.6, 2.2)
        cut(side)
        mark(faces, g.s, halfWidth + 1.6, 2.7, 0.45, 0.45)
    }
    return {
        road,
        held,
        side,
        water,
        crowns,
        faces,
        housings,
        red: lamps.red,
        amber: lamps.amber,
        green: lamps.green,
        crossers,
        light,
    }
}

// One car as the assist draws it: its outline, the face toward the
// camera and its lamps, in the view's pixels.
export interface Shot {
    readonly shown: boolean
    readonly opacity: number
    readonly body: string
    readonly face: string
    readonly lamps: string
    // Tail lights (red) or headlights.
    readonly tail: boolean
    // The box around it, for the assist's brackets and its label.
    readonly left: number
    readonly top: number
    readonly right: number
    readonly bottom: number
    // Metres ahead of the camera, for drawing the far ones first.
    readonly depth: number
    // Metres to its nearest tyre, and the width and row on the screen of
    // the end it shows the camera, where that end meets the road.
    readonly nearest: number
    readonly faceWidth: number
    readonly faceBottom: number
    // Where the middle of that end meets the road, across the screen.
    readonly faceX: number
    // Where that point of the road is, from the car's place on the route
    // and not from its drawing: metres right of the camera and ahead of it.
    readonly roadX: number
    readonly roadZ: number
    // How square its end is to the camera: the cosine of the car's
    // heading against the camera's. A turned car's end shows narrower.
    readonly roadSquare: number
    // It drives along the route (not across it at a junction).
    readonly along: boolean
    readonly lead: boolean
    readonly seen: boolean
    readonly gap: number
}

export interface Scene {
    readonly edges: string
    readonly far: string
    readonly held: string
    readonly side: string
    readonly sideFar: string
    readonly water: string
    readonly faces: string
    readonly housings: string
    readonly red: string
    readonly amber: string
    readonly green: string
    readonly brackets: string
    readonly cars: readonly Shot[]
    // The sign the assist has read and is passing, or 0.
    readonly signLimit: number
    // Degrees the view leans through a corner, and the car's own turn
    // (yaw) and lean for the chase view, in degrees.
    readonly bank: number
    readonly yaw: number
    readonly roll: number
    // The road's own way under this car, as the camera sees it, degrees:
    // what the car's yaw is to keep to.
    readonly roadYaw: number
    // How far the road's middle 60 m ahead is right (+) or left (-) of
    // where it is beside the car, metres: the bend the driver sees coming.
    readonly bend: number
    readonly light: string
}

interface Eye {
    readonly x: number
    readonly y: number
    readonly cos: number
    readonly sin: number
    readonly focal: number
    readonly cx: number
    readonly horizon: number
    // The view's lean, as a turn of the picture about its middle.
    readonly lc: number
    readonly ls: number
    readonly cy: number
}

function r1(v: number): number {
    return Math.round(v * 10) / 10
}

// The projected point, leaned with the view, written as "x y".
function xy(e: Eye, x: number, z: number, h: number): string {
    const px = (e.focal * x) / z
    const py = e.horizon - e.cy + (e.focal * (cameraHeight - h)) / z
    return `${r1(e.cx + px * e.lc - py * e.ls)} ${r1(e.cy + px * e.ls + py * e.lc)}`
}

// Projects lines on the plane, cut where they pass behind the camera or
// beyond `reachZ`; parts nearer than `splitZ` go to `nearOut`, the rest
// to `farOut`.
function project(e: Eye, pts: Lines, nearOut: string[], farOut: string[], splitZ: number, reachZ: number): void {
    // Which output the line is drawing into: 0 none, 1 near, 2 far.
    let pen = 0
    let px = 0
    let pz = 0
    let ph = 0
    let have = false
    for (let i = 0; i + 2 < pts.length; i += 3) {
        const wx = pts[i] ?? Number.NaN
        if (Number.isNaN(wx)) {
            have = false
            pen = 0
            continue
        }
        const dx = wx - e.x
        const dy = (pts[i + 1] ?? 0) - e.y
        const z = dx * e.cos + dy * e.sin
        const x = -dx * e.sin + dy * e.cos
        const h = pts[i + 2] ?? 0
        if (have) {
            let ax = px
            let az = pz
            let ah = ph
            let bx = x
            let bz = z
            let bh = h
            const lo = near
            if ((az < lo && bz < lo) || (az > reachZ && bz > reachZ)) {
                pen = 0
            } else {
                let clipped = false
                if (az < lo || az > reachZ) {
                    const edge = az < lo ? lo : reachZ
                    const t = (edge - az) / (bz - az)
                    ax += (bx - ax) * t
                    ah += (bh - ah) * t
                    az = edge
                    clipped = true
                }
                let cutEnd = false
                if (bz < lo || bz > reachZ) {
                    const edge = bz < lo ? lo : reachZ
                    const t = (edge - pz) / (bz - pz)
                    bx = px + (bx - px) * t
                    bh = ph + (bh - ph) * t
                    bz = edge
                    cutEnd = true
                }
                const which = (az + bz) / 2 > splitZ ? 2 : 1
                const out = which === 2 ? farOut : nearOut
                if (pen !== which || clipped) {
                    out.push(`M ${xy(e, ax, az, ah)}`)
                }
                out.push(`L ${xy(e, bx, bz, bh)}`)
                pen = cutEnd ? 0 : which
            }
        }
        px = x
        pz = z
        ph = h
        have = true
    }
}

// Round marks as ellipses and others as boxes, facing the camera.
function marks(e: Eye, ms: Marks, nearOut: string[], farOut: string[], splitZ: number, round: boolean): void {
    for (let i = 0; i + 4 < ms.length; i += 5) {
        const dx = (ms[i] ?? 0) - e.x
        const dy = (ms[i + 1] ?? 0) - e.y
        const z = dx * e.cos + dy * e.sin
        if (z < near + 1 || z > far) {
            continue
        }
        const x = -dx * e.sin + dy * e.cos
        const h = ms[i + 2] ?? 0
        const k = e.focal / z
        const w = r1(Math.max(0.6, (ms[i + 3] ?? 0) * k))
        const t = r1(Math.max(0.6, (ms[i + 4] ?? 0) * k))
        const c = xy(e, x, z, h).split(" ")
        const cx = Number(c[0] ?? 0)
        const cy = Number(c[1] ?? 0)
        const out = z > splitZ ? farOut : nearOut
        if (round) {
            out.push(
                `M ${r1(cx - w)} ${cy} A ${w} ${t} 0 1 0 ${r1(cx + w)} ${cy} A ${w} ${t} 0 1 0 ${r1(cx - w)} ${cy} Z`,
            )
        } else {
            out.push(
                `M ${r1(cx - w)} ${r1(cy - t)} L ${r1(cx + w)} ${r1(cy - t)} L ${r1(cx + w)} ${r1(cy + t)} L ${r1(cx - w)} ${r1(cy + t)} Z`,
            )
        }
    }
}

function blank(): Shot {
    return {
        shown: false,
        opacity: 0,
        body: "",
        face: "",
        lamps: "",
        tail: true,
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
        depth: 0,
        nearest: 0,
        faceWidth: 0,
        faceBottom: 0,
        faceX: 0,
        roadX: 0,
        roadZ: 0,
        roadSquare: 1,
        along: false,
        lead: false,
        seen: false,
        gap: 0,
    }
}

interface Flat {
    readonly x: number
    readonly y: number
}

// The outline around points on the screen (Andrew's monotone chain).
function hull(points: readonly Flat[]): Flat[] {
    const ps = [...points].sort((a, b) => a.x - b.x || a.y - b.y)
    const cross = (o: Flat, a: Flat, b: Flat): number => (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
    const half = (list: readonly Flat[]): Flat[] => {
        const out: Flat[] = []
        for (const p of list) {
            while (out.length >= 2 && cross(out[out.length - 2] ?? p, out[out.length - 1] ?? p, p) <= 0) {
                out.pop()
            }
            out.push(p)
        }
        return out
    }
    const lower = half(ps)
    const upper = half([...ps].reverse())
    return [...lower.slice(0, -1), ...upper.slice(0, -1)]
}

// A car's box on the plane at (x, y) facing `heading`, as the camera
// sees it, or not shown when part of it is behind the camera.
function shoot(e: Eye, x: number, y: number, heading: number): Shot {
    const c = Math.cos(heading)
    const s = Math.sin(heading)
    const at = (along: number, across: number, h: number): { x: number; z: number; h: number } => {
        const dx = x + c * along - s * across - e.x
        const dy = y + s * along + c * across - e.y
        return { z: dx * e.cos + dy * e.sin, x: -dx * e.sin + dy * e.cos, h }
    }
    const w = carHalfWidth
    const r = w * 0.8
    // Its tyres on the road, the body above them, the cabin on top.
    const pts = [
        at(-2.25, -w, 0),
        at(-2.25, w, 0),
        at(2.25, -w, 0),
        at(2.25, w, 0),
        at(-2.25, -w, 0.85),
        at(-2.25, w, 0.85),
        at(2.25, -w, 0.85),
        at(2.25, w, 0.85),
        at(-1.4, -r, 1.4),
        at(-1.4, r, 1.4),
        at(0.9, -r, 1.4),
        at(0.9, r, 1.4),
    ]
    if (pts.some((p) => p.z < near + 0.5)) {
        return blank()
    }
    const screen = (p: { x: number; z: number; h: number }): Flat => {
        const v = xy(e, p.x, p.z, p.h).split(" ")
        return { x: Number(v[0] ?? 0), y: Number(v[1] ?? 0) }
    }
    const flat = pts.map(screen)
    const pf = (along: number, across: number, h: number): string => {
        const p = at(along, across, h)
        return xy(e, p.x, p.z, p.h)
    }
    // The end of the car that faces the camera.
    const backFirst = at(-2.25, 0, 0).z < at(2.25, 0, 0).z
    const end = backFirst ? -2.25 : 2.25
    const roof = backFirst ? -1.4 : 0.9
    // The end toward the camera: its bumper, the glass above it, and the
    // tyres under it.
    const face =
        `M ${pf(end, -w, 0.3)} L ${pf(end, w, 0.3)} L ${pf(end, w, 0.85)} L ${pf(end, -w, 0.85)} Z ` +
        `M ${pf(end, -w, 0.85)} L ${pf(roof, -r, 1.4)} L ${pf(roof, r, 1.4)} L ${pf(end, w, 0.85)} ` +
        `M ${pf(end, -w * 0.85, 0)} L ${pf(end, -w * 0.85, 0.3)} M ${pf(end, w * 0.85, 0)} L ${pf(end, w * 0.85, 0.3)}`
    const lamps =
        `M ${pf(end, -w * 0.9, 0.66)} L ${pf(end, -w * 0.5, 0.66)} ` +
        `M ${pf(end, w * 0.5, 0.66)} L ${pf(end, w * 0.9, 0.66)}`
    const ground = (across: number): Flat => {
        const p = at(end, across, 0)
        const v = xy(e, p.x, p.z, 0).split(" ")
        return { x: Number(v[0] ?? 0), y: Number(v[1] ?? 0) }
    }
    const fl = ground(-w)
    const fr = ground(w)
    // Where the middle of that end meets the road: a turned car's corners
    // are at two depths, so their midpoint on screen is not this point.
    const foot = ground(0)
    let nearest = Number.POSITIVE_INFINITY
    for (const p of pts) {
        if (p.h === 0) {
            nearest = Math.min(nearest, p.z)
        }
    }
    const outline = hull(flat)
    const xs = flat.map((p) => p.x)
    const ys = flat.map((p) => p.y)
    return {
        shown: true,
        opacity: 1,
        body: outline.map((p, i) => `${i === 0 ? "M" : "L"} ${p.x} ${p.y}`).join(" ") + " Z",
        face,
        lamps,
        tail: backFirst,
        left: Math.min(...xs),
        top: Math.min(...ys),
        right: Math.max(...xs),
        bottom: Math.max(...ys),
        depth: at(0, 0, 0).z,
        nearest,
        faceWidth: Math.hypot(fr.x - fl.x, fr.y - fl.y),
        faceBottom: foot.y,
        faceX: foot.x,
        roadX: 0,
        roadZ: 0,
        roadSquare: 1,
        along: true,
        lead: false,
        seen: false,
        gap: 0,
    }
}

function ramp(v: number, from: number, to: number): number {
    return Math.max(0, Math.min(1, (v - from) / (to - from)))
}

// The corners of a box, as the assist marks what it has recognised.
export function bracket(out: string[], l: number, t: number, r: number, b: number): void {
    const k = Math.max(3, Math.min(10, (r - l) * 0.25))
    out.push(
        `M ${r1(l)} ${r1(t + k)} L ${r1(l)} ${r1(t)} L ${r1(l + k)} ${r1(t)} ` +
            `M ${r1(r - k)} ${r1(t)} L ${r1(r)} ${r1(t)} L ${r1(r)} ${r1(t + k)} ` +
            `M ${r1(r)} ${r1(b - k)} L ${r1(r)} ${r1(b)} L ${r1(r - k)} ${r1(b)} ` +
            `M ${r1(l + k)} ${r1(b)} L ${r1(l)} ${r1(b)} L ${r1(l)} ${r1(b - k)}`,
    )
}

// What the assist draws: the road ahead of this car `frac` of the way
// from its last step to this one, in a view `width` wide whose horizon is
// at `horizon` and whose middle is `middle` down. `calm` is reduced
// motion: the view leans less, and what passes close by is drawn faint.
export function scene(
    world: World,
    laid: Layout,
    s: number,
    frac: number,
    width: number,
    middle: number,
    horizon: number,
    calm: boolean,
): Scene {
    const f = Math.max(0, Math.min(1, frac))
    const here = world.lastS + (s - world.lastS) * f
    const lateral = world.lastLateral + (world.lateral - world.lastLateral) * f
    const car = pose(here)
    const spot = beside(here, lateral)
    const moved = Math.max(0, s - world.lastS)
    const swerve = Math.atan2(world.lateral - world.lastLateral, Math.max(4, moved))
    // The camera follows on the road behind, `cameraBack` from the car in
    // a straight line, and looks at it: in a corner it stays over the road
    // the car has just driven, and sees the car turn with the road.
    const from = (back: number): Spot => beside(here - back, lateral)
    const off = (back: number): number => {
        const b = from(back)
        return Math.hypot(spot.x - b.x, spot.y - b.y)
    }
    let shortBack = cameraBack
    let longBack = cameraBack * 1.6
    for (let i = 0; i < 14 && off(longBack) >= cameraBack; i += 1) {
        const mid = (shortBack + longBack) / 2
        if (off(mid) < cameraBack) {
            shortBack = mid
        } else {
            longBack = mid
        }
    }
    const behind = from(longBack)
    const toward = Math.atan2(spot.y - behind.y, spot.x - behind.x) - car.heading
    const heading = car.heading + Math.atan2(Math.sin(toward), Math.cos(toward))
    // The lean: into the corner the view banks, by how hard the car turns.
    const pull = car.curve * moved * moved
    const lean = Math.max(-5, Math.min(5, -pull * 1.6)) * (calm ? 0.25 : 1)
    const radians = (lean * Math.PI) / 180
    const eye: Eye = {
        x: spot.x - Math.cos(heading) * cameraBack,
        y: spot.y - Math.sin(heading) * cameraBack,
        cos: Math.cos(heading),
        sin: Math.sin(heading),
        focal: width * focalShare,
        cx: width / 2,
        horizon,
        lc: Math.cos(radians),
        ls: Math.sin(radians),
        cy: middle,
    }
    const edges: string[] = []
    const farLines: string[] = []
    const held: string[] = []
    const side: string[] = []
    const sideFar: string[] = []
    const water: string[] = []
    const faces: string[] = []
    const housings: string[] = []
    const red: string[] = []
    const amber: string[] = []
    const green: string[] = []
    const brackets: string[] = []
    const splitZ = split + cameraBack
    project(eye, laid.road, edges, farLines, splitZ, far)
    project(eye, laid.held, held, held, far, heldReach + cameraBack)
    // Under reduced motion what passes close by is drawn faint, so less
    // sweeps across the view: the close band joins the far one.
    if (calm) {
        const close = cameraBack + 22
        project(eye, laid.side, sideFar, side, close, splitZ)
        project(eye, laid.side, [], sideFar, splitZ, far)
        marks(eye, laid.crowns, sideFar, side, close, true)
    } else {
        project(eye, laid.side, side, sideFar, splitZ, far)
        marks(eye, laid.crowns, side, sideFar, splitZ, true)
    }
    project(eye, laid.water, water, water, far, far)
    marks(eye, laid.faces, faces, faces, far, true)
    marks(eye, laid.housings, housings, housings, far, false)
    marks(eye, laid.red, red, red, far, true)
    marks(eye, laid.amber, amber, amber, far, true)
    marks(eye, laid.green, green, green, far, true)

    // The sign the assist reads: the next one within 110 m.
    let signLimit = 0
    for (const g of signs) {
        const d = g.s - here
        if (d < 4 || d > 110 || signLimit !== 0) {
            continue
        }
        const p = beside(g.s, halfWidth + 1.6)
        const dx = p.x - eye.x
        const dy = p.y - eye.y
        const z = dx * eye.cos + dy * eye.sin
        const x = -dx * eye.sin + dy * eye.cos
        const v = xy(eye, x, z, 2.7).split(" ")
        const cx = Number(v[0] ?? 0)
        const cy = Number(v[1] ?? 0)
        const r = (eye.focal * 0.45) / z
        signLimit = g.limit
        bracket(brackets, cx - r - 3, cy - r - 3, cx + r + 3, cy + r + 3)
    }

    // The traffic, drawn between its last step and this one; the car it
    // follows, and the gap to it, are those drawn.
    const shots: Shot[] = []
    const drawn: Car[] = []
    for (const c of world.cars) {
        drawn.push({ ...c, s: c.lastS + (c.s - c.lastS) * f, lateral: c.lastLateral + (c.lateral - c.lastLateral) * f })
    }
    const lead = gapAhead(drawn, here, lateral, 1, -1)
    for (const c of world.cars) {
        const cs = c.lastS + (c.s - c.lastS) * f
        const cl = c.lastLateral + (c.lateral - c.lastLateral) * f
        const way = c.lane >= 0 ? 1 : -1
        const cp = pose(cs)
        const at = beside(cs, cl)
        const turn = Math.atan2((c.lateral - c.lastLateral) * way, Math.max(4, Math.abs(c.s - c.lastS)))
        const shot = shoot(eye, at.x, at.y, cp.heading + (way > 0 ? 0 : Math.PI) + turn * 0.6)
        if (!shot.shown || shot.depth > far - 10) {
            continue
        }
        // The middle of its end toward the camera, where it meets the road,
        // worked out from where it is on the route.
        const ch = cp.heading + (way > 0 ? 0 : Math.PI) + turn * 0.6
        let roadX = 0
        let roadZ = Number.POSITIVE_INFINITY
        for (const end of [-carLength / 2, carLength / 2]) {
            const ex = at.x + Math.cos(ch) * end - eye.x
            const ey = at.y + Math.sin(ch) * end - eye.y
            const ez = ex * eye.cos + ey * eye.sin
            if (ez < roadZ) {
                roadZ = ez
                roadX = -ex * eye.sin + ey * eye.cos
            }
        }
        const gap = way > 0 ? cs - here - carLength : 0
        const isLead = way > 0 && shares(cl, lateral) && Math.abs(gap - lead.gap) < 0.01 && gap < 120
        shots.push({
            ...shot,
            // Far away a car comes out of the haze; one that comes from
            // behind fades in as it clears the camera.
            opacity: Math.min(ramp(far - 10 - shot.depth, 0, 60), ramp(shot.depth, near + 3, near + 6)),
            lead: isLead,
            seen: shot.depth < 140,
            gap: Math.max(0, Math.round(gap)),
            roadX,
            roadZ,
            roadSquare: Math.abs(Math.cos(ch) * eye.cos + Math.sin(ch) * eye.sin),
        })
    }
    for (const x of laid.crossers) {
        const shot = shoot(eye, x.x0 + (x.x1 - x.x0) * f, x.y0 + (x.y1 - x.y0) * f, x.heading)
        if (shot.shown && shot.depth < far - 10) {
            shots.push({ ...shot, opacity: x.fade0 + (x.fade1 - x.fade0) * f, seen: shot.depth < 140, along: false })
        }
    }
    shots.sort((a, b) => b.depth - a.depth)
    const cars: Shot[] = []
    for (let i = 0; i < slots; i += 1) {
        cars.push(shots[i] ?? blank())
    }

    const ahead = pose(here + 60)
    const dx = ahead.x - eye.x
    const dy = ahead.y - eye.y
    return {
        edges: edges.join(" "),
        far: farLines.join(" "),
        held: held.join(" "),
        side: side.join(" "),
        sideFar: sideFar.join(" "),
        water: water.join(" "),
        faces: faces.join(" "),
        housings: housings.join(" "),
        red: red.join(" "),
        amber: amber.join(" "),
        green: green.join(" "),
        brackets: brackets.join(" "),
        cars,
        signLimit,
        bank: lean,
        // The car points where it goes: along the road, and off it by the
        // angle it drifts across, against the camera that turns 0.6 of
        // that with it. It leans a little on its springs in a corner.
        yaw: ((swerve - (heading - car.heading)) * 180) / Math.PI,
        roll: Math.max(-1.5, Math.min(1.5, pull * 0.6)) * (calm ? 0.4 : 1),
        roadYaw: ((car.heading - heading) * 180) / Math.PI,
        bend: -dx * eye.sin + dy * eye.cos + lateral,
        light: laid.light,
    }
}

// A car's brackets, in its own item's pixels.
export function brackets(shot: Shot): string {
    const out: string[] = []
    bracket(out, -3, -3, shot.right - shot.left + 3, shot.bottom - shot.top + 3)
    return out.join(" ")
}

export function shotAt(scene: Scene, index: number): Shot {
    return scene.cars[index] ?? blank()
}

// Where the chase car's 3D view stands in the assist so that its camera
// is the assist's: as wide as the view, its middle on the horizon (a 3D
// camera looks through the middle of its picture, and this one looks
// level, at the horizon), and a field of view that makes its focal length
// the assist's. The camera itself stands `cameraBack` behind the car and
// `cameraHeight` above the road, as the assist's eye does.
export interface Chase {
    readonly y: number
    readonly height: number
    readonly fov: number
}

export function chase(width: number, height: number, horizon: number): Chase {
    const focal = width * focalShare
    const tall = 2 * Math.max(1, height - horizon)
    return {
        y: horizon - tall / 2,
        height: tall,
        fov: (2 * Math.atan(tall / 2 / focal) * 180) / Math.PI,
    }
}

// How well what the assist draws keeps to one scale, measured on the
// screen: for each car driving along the road whose foot is in the view,
// the width of the end it
// shows over the lane's width on the row where that end meets the road
// (a lane is `laneWidth` across, and on a level road its width on the
// screen grows with the row's distance below the horizon), and how far
// its outline's bottom is from the road under its nearest tyre. Then
// each car against a pinhole camera worked out here on its own: the
// middle of the end it shows, where it meets the road, against the point
// of the road the car stands on (`contact`, pixels), and that end's width
// against a car's width at that distance (`widthError`, a share), for a
// car square to the camera, within about six degrees: in perspective a
// turned car's end is not as wide as a square one's. The
// chase car is measured the same way, from its 3D view's own camera, and
// its yaw and lean against the road under it, degrees. `roadShare` is how
// much of the view's height is below the horizon.
export interface Fit {
    readonly cars: number
    readonly ratioLow: number
    readonly ratioHigh: number
    readonly baseline: number
    readonly contact: number
    readonly widthError: number
    readonly roadShare: number
    readonly chaseRatio: number
    readonly chaseBottom: number
    readonly chaseYaw: number
    readonly chaseRoll: number
}

export function fit(
    scene: Scene,
    width: number,
    height: number,
    horizon: number,
    chaseY: number,
    chaseHeight: number,
    chaseFov: number,
    chaseEye: number,
    chaseBack: number,
): Fit {
    const focal = width * focalShare
    const lane = (row: number): number => (laneWidth * (row - horizon)) / cameraHeight
    let cars = 0
    let low = Number.POSITIVE_INFINITY
    let high = 0
    let baseline = 0
    let contact = 0
    let widthError = 0
    // The view leans about the horizon's middle.
    const turn = (scene.bank * Math.PI) / 180
    const cx = width / 2
    for (const shot of scene.cars) {
        if (!shot.shown || !shot.along || shot.nearest < near + 3 || shot.nearest > 80) {
            continue
        }
        // Only what is drawn: a car whose foot is out of the view is not seen.
        if (shot.faceX < 0 || shot.faceX > width || shot.faceBottom > height) {
            continue
        }
        const ratio = shot.faceWidth / Math.max(1e-6, lane(shot.faceBottom))
        cars += 1
        low = Math.min(low, ratio)
        high = Math.max(high, ratio)
        baseline = Math.max(baseline, Math.abs(shot.bottom - (horizon + (focal * cameraHeight) / shot.nearest)))
        const px = (focal * shot.roadX) / shot.roadZ
        const py = (focal * cameraHeight) / shot.roadZ
        const sx = cx + px * Math.cos(turn) - py * Math.sin(turn)
        const sy = horizon + px * Math.sin(turn) + py * Math.cos(turn)
        contact = Math.max(contact, Math.hypot(shot.faceX - sx, shot.faceBottom - sy))
        if (shot.roadSquare > 0.995) {
            const wide = (focal * 2 * carHalfWidth) / shot.roadZ
            widthError = Math.max(widthError, Math.abs(shot.faceWidth / wide - 1))
        }
    }
    const f3 = chaseHeight / 2 / Math.tan((chaseFov * Math.PI) / 360)
    const rear = Math.max(0.5, chaseBack - 2.3)
    const bottom = chaseY + chaseHeight / 2 + (f3 * chaseEye) / rear
    return {
        cars,
        ratioLow: cars > 0 ? low : 0,
        ratioHigh: high,
        baseline,
        contact,
        widthError,
        roadShare: (height - horizon) / height,
        chaseRatio: (2 * carHalfWidth * f3) / rear / Math.max(1e-6, lane(bottom)),
        chaseBottom: bottom / height,
        chaseYaw: Math.abs(scene.yaw - scene.roadYaw),
        chaseRoll: Math.abs(scene.roll),
    }
}
