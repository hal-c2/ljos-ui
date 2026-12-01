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

// The route every `sampleStep` metres, laid once: where a spot lies along
// it and where it runs over the river are asked of these, so the module
// does not lay the road again for each question as it loads.
const sampleStep = 2

function sampleRoute(): Pose[] {
    const out: Pose[] = []
    for (let s = 0; s <= length; s += sampleStep) {
        out.push(pose(s))
    }
    return out
}

const samples: readonly Pose[] = sampleRoute()

// Squared distances: only which is nearest matters, and a square root
// for each of thousands of samples is most of what this would cost.
function nearestS(p: Spot): number {
    let best = 0
    let bestD = Number.POSITIVE_INFINITY
    for (let i = 0; i < samples.length; i += 1) {
        const q = samples[i]
        if (q === undefined) {
            continue
        }
        const dx = q.x - p.x
        const dy = q.y - p.y
        const d = dx * dx + dy * dy
        if (d < bestD) {
            bestD = d
            best = i * sampleStep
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
    const reach = half * half
    // The water's box, widened by the river's half width: the road away
    // from the river is told dry by four comparisons, not one for each
    // point of the water.
    let left = Number.POSITIVE_INFINITY
    let right = Number.NEGATIVE_INFINITY
    let top = Number.POSITIVE_INFINITY
    let bottom = Number.NEGATIVE_INFINITY
    for (const w of water) {
        left = Math.min(left, w.x - half)
        right = Math.max(right, w.x + half)
        top = Math.min(top, w.y - half)
        bottom = Math.max(bottom, w.y + half)
    }
    const out: Span[] = []
    let open = -1
    // Every 4 m: every other sample.
    for (let i = 0; i < samples.length; i += 2) {
        const s = i * sampleStep
        const p = samples[i]
        if (p === undefined) {
            continue
        }
        const near = p.x > left && p.x < right && p.y > top && p.y < bottom
        const wet =
            near &&
            water.some((w) => {
                const dx = w.x - p.x
                const dy = w.y - p.y
                return dx * dx + dy * dy < reach
            })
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

// The car nearest ahead in the lane at `lateral` (or both lanes, between
// them), the gap to it and its speed; `id` is -1 when there is none.
function gapAhead(cars: readonly Car[], s: number, lateral: number, way: number, self: number): { gap: number; speed: number; id: number } {
    let gap = 999
    let speed = 0
    let id = -1
    for (const c of cars) {
        if (c.id === self || !shares(c.lateral, lateral)) {
            continue
        }
        const d = way > 0 ? c.s - s : s - c.s
        if (d > 0 && d - carLength < gap) {
            gap = d - carLength
            speed = c.speed
            id = c.id
        }
    }
    return { gap, speed, id }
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

// ----- What the assist sees, in 3D ------------------------------------------
//
// The assist is a 3D scene (ChaseView.qml): a camera that chases this
// car, and the road, what stands by it and the traffic, placed in the
// scene from this world. The camera alone decides where each is drawn
// and how large. Once a step, `layout` lays out the lines near the car;
// each frame `frame` places the camera, this car and the others where
// they are at that moment, which is a few numbers, not the road again.
// The scene's x and z are the plane's x and y, its y the height, all in
// metres.

const far = 250
// The chase camera: on the road `cameraBack` behind this car, in a
// straight line, `cameraHeight` above it, looking at it.
export const cameraBack = 12
export const cameraHeight = 3.4
// It is pitched down so that the horizon is `horizonShare` of the view's
// height from its top and this car's rear meets the road `rearShare` of
// the way down: the road ahead fills most of the view, and this car sits
// low in it.
export const horizonShare = 0.2
export const rearShare = 0.88
// A car is 2 m wide: a little over half its lane, as on a real road.
const carHalfWidth = 1

// The lens those two make: its vertical field of view and how far the
// camera looks down, degrees. The rear of this car is `dip` below the
// level; the horizon is above the view's middle by `tan(pitch)`, the rear
// below it by `tan(dip - pitch)`, both in units of half the view's height
// over `tan(fov / 2)`.
function lens(): { fov: number; pitch: number } {
    const dip = Math.atan(cameraHeight / (cameraBack - carLength / 2))
    const above = 1 - 2 * horizonShare
    const below = 2 * rearShare - 1
    let lo = 0
    let hi = 2
    for (let i = 0; i < 40; i += 1) {
        const t = (lo + hi) / 2
        if (Math.atan(above * t) + Math.atan(below * t) < dip) {
            lo = t
        } else {
            hi = t
        }
    }
    return { fov: (2 * Math.atan(lo) * 180) / Math.PI, pitch: (Math.atan(above * lo) * 180) / Math.PI }
}
const theLens = lens()
export const fieldOfView = theLens.fov
export const pitch = theLens.pitch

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
// Filled things on the plane, as triangles: x, y and height for each of
// a triangle's three corners.
type Tris = number[]
// Round things and boxes standing across the road: x, y, height, half
// width, half height, in metres, and the road's heading there, six
// numbers each.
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
    // The road's surface and the cross streets', and what is painted on
    // them.
    readonly asphalt: Tris
    readonly paint: Tris
    // The houses: their fronts, their ends and their roofs.
    readonly walls: Tris
    readonly ends: Tris
    readonly roofs: Tris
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

// A four-cornered piece of the plane, a b c d in order round it, as two
// triangles.
function quad(out: Tris, a: Pt, b: Pt, c: Pt, d: Pt): void {
    out.push(a.x, a.y, a.h, b.x, b.y, b.h, c.x, c.y, c.h)
    out.push(a.x, a.y, a.h, c.x, c.y, c.h, d.x, d.y, d.h)
}

interface Pt {
    readonly x: number
    readonly y: number
    readonly h: number
}

function by(s: number, lateral: number, h: number): Pt {
    const p = beside(s, lateral)
    return { x: p.x, y: p.y, h }
}

// A band `width` wide along the road at `lateral`, over the samples
// `at`, left out between two samples where `gap` says so.
function ribbon(out: Tris, at: readonly number[], lateral: number, width: number, h: number, gap: (s: number) => boolean): void {
    for (let i = 1; i < at.length; i += 1) {
        const a = at[i - 1] ?? 0
        const b = at[i] ?? 0
        if (gap(a) || gap(b)) {
            continue
        }
        const l = lateral - width / 2
        const r = lateral + width / 2
        quad(out, by(a, l, h), by(a, r, h), by(b, r, h), by(b, l, h))
    }
}

// A piece of a street off the route: from `t0` to `t1` metres from
// (`x`, `y`) along `heading`, `half` wide each side of it.
function street(out: Tris, x: number, y: number, heading: number, t0: number, t1: number, half: number, h: number): void {
    const ax = Math.cos(heading)
    const ay = Math.sin(heading)
    const at = (t: number, off: number): Pt => ({ x: x + ax * t - ay * off, y: y + ay * t + ax * off, h })
    quad(out, at(t0, -half), at(t1, -half), at(t1, half), at(t0, half))
}

// Heights that keep what lies on the road from flickering into it: the
// cross streets under the route, the paint and the lit lane over it.
const underRoad = -0.02
const onRoad = 0.02
const overRoad = 0.04

function mark(out: Marks, s: number, lateral: number, h: number, w: number, tall: number): void {
    const p = beside(s, lateral)
    out.push(p.x, p.y, h, w, tall, pose(s).heading)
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
    const asphalt: Tris = []
    const paint: Tris = []
    const walls: Tris = []
    const ends: Tris = []
    const roofs: Tris = []
    const held: Lines = []
    const side: Lines = []
    const water: Lines = []
    const crowns: Marks = []
    const faces: Marks = []
    const housings: Marks = []
    const lamps: { red: Marks; amber: Marks; green: Marks } = { red: [], amber: [], green: [] }
    const crossers: Crosser[] = []
    const samples = grid(from, to, s)

    // The road itself, and on it its edge lines and the double middle
    // line, broken where streets join.
    ribbon(asphalt, samples, 0, 2 * halfWidth, 0, () => false)
    for (const lateral of [-halfWidth + 0.3, halfWidth - 0.3]) {
        ribbon(paint, samples, lateral, 0.2, onRoad, (at) => open(at, Math.sign(lateral)))
    }
    for (const lateral of [-0.15, 0.15]) {
        ribbon(paint, samples, lateral, 0.12, onRoad, (at) => open(at, 1) && open(at, -1))
    }
    // The lane lines, dashed on the road itself, so they stream past.
    for (let k = Math.ceil(from / 12) * 12; k < to; k += 12) {
        if (open(k, 1) && open(k, -1)) {
            continue
        }
        for (const lateral of [-laneWidth, laneWidth]) {
            ribbon(paint, [k, k + 1.5, k + 3], lateral, 0.15, onRoad, () => false)
        }
    }
    // The lane the assist holds.
    const lane = world.lane
    for (const lateral of [centre(lane) - laneWidth / 2, centre(lane) + laneWidth / 2]) {
        for (const at of samples) {
            if (at > s + heldReach + 5) {
                break
            }
            put(held, at, lateral, overRoad)
        }
        cut(held)
    }

    // Junctions: the cross streets, stop lines, zebras and lights.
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
                // Where the two streets meet, and each one on past it.
                street(asphalt, c.x, c.y, c.inHeading, -halfWidth, halfWidth, halfWidth, underRoad)
                for (const h of [c.inHeading, c.outHeading + Math.PI]) {
                    street(asphalt, c.x, c.y, h, halfWidth, 60, halfWidth, underRoad)
                }
            }
        } else {
            const mid = pose(j.s)
            street(asphalt, mid.x, mid.y, j.heading, -60, 60, j.half, underRoad)
        }
        if (j.light) {
            quad(paint, by(j.stop - 0.25, 0.2, onRoad), by(j.stop - 0.25, halfWidth - 0.3, onRoad),
                by(j.stop + 0.25, halfWidth - 0.3, onRoad), by(j.stop + 0.25, 0.2, onRoad))
        }
        if (j.zebra) {
            for (const at of [j.s - j.half - 4.5, j.s + j.half + 1.5]) {
                for (let lateral = -halfWidth + 0.6; lateral < halfWidth; lateral += 1.3) {
                    ribbon(paint, [at, at + 1.5, at + 3], lateral, 0.6, onRoad, () => false)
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
            // Drawn twice a real head's size, so the lit lamp reads from
            // the junction before.
            mark(housings, j.stop, halfWidth + 1, 4.5, 0.5, 0.95)
            const slot = lamp === "red" ? 0 : lamp === "amber" ? 1 : 2
            mark(lamps[lamp], j.stop, halfWidth + 1, 5.1 - slot * 0.6, 0.26, 0.26)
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
                // A house along the street, a block: its front, its ends
                // and its roof; the back is never seen.
                const depth = 14 + hash(k, 7) * 5
                const rise = 5 + Math.floor(hash(k, sideOf * 3) * 4) * 2.8
                const near = sideOf * depth
                const back = sideOf * (depth + 8)
                quad(walls, by(at, near, 0), by(at + 12, near, 0), by(at + 12, near, rise), by(at, near, rise))
                for (const end of [at, at + 12]) {
                    quad(ends, by(end, near, 0), by(end, back, 0), by(end, back, rise), by(end, near, rise))
                }
                quad(roofs, by(at, near, rise), by(at + 12, near, rise), by(at + 12, back, rise), by(at, back, rise))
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
        asphalt,
        paint,
        walls,
        ends,
        roofs,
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

// ----- The scene's meshes, once a step ---------------------------------------
//
// What `layout` laid out, as the scene's meshes: triangles for the road,
// its paint, the houses, the tree crowns and the lit lamps; line
// segments (two points of x, height and plane y each) for the rest.

// Line segments in the scene.
type Segments = number[]

// Triangles in three bands by their distance from the car, so a view
// fades each band a little more into the page.
export interface Banded {
    readonly near: number[]
    readonly mid: number[]
    readonly far: number[]
}

export interface Meshes {
    // The road's surface, the paint on it, and the houses and tree crowns
    // by it, filled.
    readonly asphalt: Banded
    readonly paint: Banded
    readonly walls: Banded
    readonly ends: Banded
    readonly roofs: Banded
    readonly leaves: Banded
    // What stands by the road as lines, near the car and far off.
    readonly side: Segments
    readonly sideFar: Segments
    readonly held: Segments
    readonly water: Segments
    // Sign faces, as rings; light housings, as boxes.
    readonly faces: Segments
    readonly housings: Segments
    // The lamps that are lit, as discs of triangles.
    readonly red: number[]
    readonly amber: number[]
    readonly green: number[]
}

// The scene position of a point of the plane `h` above it.
function vertex(out: number[], x: number, y: number, h: number): void {
    out.push(x, h, y)
}

// Lines on the plane as segments: those whose middle is within `split`
// of (`cx`, `cy`) go to `nearOut`, the rest to `farOut`.
function segments(pts: Lines, nearOut: Segments, farOut: Segments, cx: number, cy: number, splitAt: number): void {
    for (let i = 3; i + 2 < pts.length; i += 3) {
        const ax = pts[i - 3] ?? Number.NaN
        const bx = pts[i] ?? Number.NaN
        if (Number.isNaN(ax) || Number.isNaN(bx)) {
            continue
        }
        const ay = pts[i - 2] ?? 0
        const by = pts[i + 1] ?? 0
        const out = Math.hypot((ax + bx) / 2 - cx, (ay + by) / 2 - cy) < splitAt ? nearOut : farOut
        vertex(out, ax, ay, pts[i - 1] ?? 0)
        vertex(out, bx, by, pts[i + 2] ?? 0)
    }
}

// Where the bands end, in metres from the car.
const nearBand = 50
const midBand = 120

// Triangles on the plane into their bands. What stands beside the
// camera, behind the car, goes in the middle one, and so does the near
// band's with `calm`: drawn fainter, so less fills and sweeps across the
// view. `heading` is the car's; standing things pass `fadeBehind`.
function banded(pts: Tris, cx: number, cy: number, heading: number, fadeBehind: boolean, calm: boolean): Banded {
    const out: Banded = { near: [], mid: [], far: [] }
    const ax = Math.cos(heading)
    const ay = Math.sin(heading)
    for (let i = 0; i + 8 < pts.length; i += 9) {
        const x = ((pts[i] ?? 0) + (pts[i + 3] ?? 0) + (pts[i + 6] ?? 0)) / 3
        const y = ((pts[i + 1] ?? 0) + (pts[i + 4] ?? 0) + (pts[i + 7] ?? 0)) / 3
        const d = Math.hypot(x - cx, y - cy)
        const behind = fadeBehind && (x - cx) * ax + (y - cy) * ay < 0
        const band = d < nearBand && !calm && !behind ? out.near : d < midBand ? out.mid : out.far
        for (let k = 0; k < 9; k += 3) {
            vertex(band, pts[i + k] ?? 0, pts[i + k + 1] ?? 0, pts[i + k + 2] ?? 0)
        }
    }
    return out
}

const sides = 12

// A point of a mark's outline: `u` across the road, `v` up from its middle.
function onMark(ms: Marks, i: number, u: number, v: number): { x: number; y: number; h: number } {
    const heading = ms[i + 5] ?? 0
    return {
        x: (ms[i] ?? 0) - Math.sin(heading) * u,
        y: (ms[i + 1] ?? 0) + Math.cos(heading) * u,
        h: (ms[i + 2] ?? 0) + v,
    }
}

// Marks as rings (round) or boxes, standing across the road.
function outlines(ms: Marks, out: Segments, round: boolean): void {
    for (let i = 0; i + 5 < ms.length; i += 6) {
        const w = ms[i + 3] ?? 0
        const t = ms[i + 4] ?? 0
        const n = round ? sides : 4
        for (let k = 0; k < n; k += 1) {
            const a0 = round ? (2 * Math.PI * k) / n : (Math.PI / 2) * k + Math.PI / 4
            const a1 = round ? (2 * Math.PI * (k + 1)) / n : (Math.PI / 2) * (k + 1) + Math.PI / 4
            const k0 = round ? 1 : Math.SQRT2
            const p = onMark(ms, i, Math.cos(a0) * w * k0, Math.sin(a0) * t * k0)
            const q = onMark(ms, i, Math.cos(a1) * w * k0, Math.sin(a1) * t * k0)
            vertex(out, p.x, p.y, p.h)
            vertex(out, q.x, q.y, q.h)
        }
    }
}

// Marks as filled discs, facing back down the road; on the plane when
// `plane`, else in the scene.
function discs(ms: Marks, out: number[], plane = false): void {
    const at = plane ? (o: number[], x: number, y: number, h: number) => o.push(x, y, h) : vertex
    for (let i = 0; i + 5 < ms.length; i += 6) {
        const w = ms[i + 3] ?? 0
        const t = ms[i + 4] ?? 0
        const c = onMark(ms, i, 0, 0)
        for (let k = 0; k < sides; k += 1) {
            const a0 = (2 * Math.PI * k) / sides
            const a1 = (2 * Math.PI * (k + 1)) / sides
            const p = onMark(ms, i, Math.cos(a0) * w, Math.sin(a0) * t)
            const q = onMark(ms, i, Math.cos(a1) * w, Math.sin(a1) * t)
            at(out, c.x, c.y, c.h)
            at(out, q.x, q.y, q.h)
            at(out, p.x, p.y, p.h)
        }
    }
}

// The meshes of what `layout` laid out about the car at `s`. `calm` is
// reduced motion: what passes close by is drawn faint, so less sweeps
// across the view.
export function meshes(laid: Layout, s: number, calm: boolean): Meshes {
    const at = pose(s)
    const side: Segments = []
    const sideFar: Segments = []
    const held: Segments = []
    const water: Segments = []
    const none: Segments = []
    if (calm) {
        segments(laid.side, none, sideFar, at.x, at.y, 0)
    } else {
        segments(laid.side, side, sideFar, at.x, at.y, split)
    }
    segments(laid.held, held, held, at.x, at.y, far)
    segments(laid.water, water, water, at.x, at.y, far)
    const crowns: Tris = []
    discs(laid.crowns, crowns, true)
    const faces: Segments = []
    const housings: Segments = []
    outlines(laid.faces, faces, true)
    outlines(laid.housings, housings, false)
    const red: number[] = []
    const amber: number[] = []
    const green: number[] = []
    discs(laid.red, red)
    discs(laid.amber, amber)
    discs(laid.green, green)
    return {
        asphalt: banded(laid.asphalt, at.x, at.y, at.heading, false, false),
        paint: banded(laid.paint, at.x, at.y, at.heading, false, false),
        walls: banded(laid.walls, at.x, at.y, at.heading, true, calm),
        ends: banded(laid.ends, at.x, at.y, at.heading, true, calm),
        roofs: banded(laid.roofs, at.x, at.y, at.heading, true, calm),
        leaves: banded(crowns, at.x, at.y, at.heading, true, calm),
        side,
        sideFar,
        held,
        water,
        faces,
        housings,
        red,
        amber,
        green,
    }
}

// ----- Where everything is, each frame ---------------------------------------

// A turn about the scene's up axis, in degrees, that points a model's +z
// (a car's nose) along `heading` on the plane. The camera looks down its
// own -z, so it is turned 180° more.
function turnOf(heading: number): number {
    return 90 - (heading * 180) / Math.PI
}

// One car in the scene: where it stands on the plane and which way it
// points, and what the assist has made of it.
export interface Placed {
    readonly shown: boolean
    readonly x: number
    readonly y: number
    readonly heading: number
    // `heading` as the model's turn, degrees.
    readonly turn: number
    readonly opacity: number
    // Along the route, and where on it; or crossing it at a junction.
    readonly along: boolean
    readonly s: number
    readonly lateral: number
    readonly lead: boolean
    readonly seen: boolean
    readonly gap: number
}

export interface Frame {
    // The camera: where it stands on the plane, its turn, and its lean
    // through a corner, degrees.
    readonly eyeX: number
    readonly eyeY: number
    readonly eyeHeading: number
    readonly eyeTurn: number
    readonly bank: number
    // This car: where it is on the route and on the plane, its turn and
    // its lean on its springs, degrees.
    readonly s: number
    readonly lateral: number
    readonly carX: number
    readonly carY: number
    readonly carHeading: number
    readonly carTurn: number
    readonly roll: number
    readonly cars: readonly Placed[]
    // The sign the assist has read and is passing, where it stands.
    readonly signLimit: number
    readonly signX: number
    readonly signY: number
    readonly signTurn: number
    // The gap to the car it follows, metres, or -1. Not rounded: a view
    // rounds it once, in the unit it shows.
    readonly gap: number
    // How many cars are marked as the one it follows: one, or none.
    readonly leads: number
    // How far the road's middle 60 m ahead is right (+) or left (-) of
    // where it is beside the car, metres: the bend the driver sees coming.
    readonly bend: number
}

function hidden(): Placed {
    return {
        shown: false,
        x: 0,
        y: 0,
        heading: 0,
        turn: 0,
        opacity: 0,
        along: false,
        s: 0,
        lateral: 0,
        lead: false,
        seen: false,
        gap: 0,
    }
}

function ramp(v: number, from: number, to: number): number {
    return Math.max(0, Math.min(1, (v - from) / (to - from)))
}

// Everything `frac` of the way from the drive's last step to this one.
// `calm` is reduced motion: the view leans a quarter as far.
export function frame(world: World, laid: Layout, s: number, frac: number, calm: boolean): Frame {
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
    // Along the road that point can be nearer than `cameraBack` (on the
    // outside of a bend the lane is longer than the route's middle) or
    // further (on the inside), so the search starts from the car and
    // reaches out until it is past the point.
    let shortBack = 0
    let longBack = cameraBack
    for (let i = 0; i < 4 && off(longBack) < cameraBack; i += 1) {
        shortBack = longBack
        longBack *= 2
    }
    for (let i = 0; i < 16; i += 1) {
        const mid = (shortBack + longBack) / 2
        if (off(mid) < cameraBack) {
            shortBack = mid
        } else {
            longBack = mid
        }
    }
    const behind = from(longBack)
    const heading = Math.atan2(spot.y - behind.y, spot.x - behind.x)
    const eyeX = spot.x - Math.cos(heading) * cameraBack
    const eyeY = spot.y - Math.sin(heading) * cameraBack
    // Ahead of the camera, and right of it, metres.
    const depth = (x: number, y: number): number => (x - eyeX) * Math.cos(heading) + (y - eyeY) * Math.sin(heading)
    // The lean: into the corner the view banks, by how hard the car turns.
    const pull = car.curve * moved * moved
    const bank = Math.max(-5, Math.min(5, -pull * 1.6)) * (calm ? 0.25 : 1)

    // The sign the assist reads: the next one within 110 m.
    let signLimit = 0
    let sign: Spot = { x: 0, y: 0 }
    let signHeading = 0
    for (const g of signs) {
        const d = g.s - here
        if (d < 4 || d > 110 || signLimit !== 0) {
            continue
        }
        signLimit = g.limit
        sign = beside(g.s, halfWidth + 1.6)
        signHeading = pose(g.s).heading
    }

    // The traffic, between its last step and this one; the car it
    // follows, and the gap to it, are those of where they are now.
    const drawn: Car[] = []
    for (const c of world.cars) {
        drawn.push({ ...c, s: c.lastS + (c.s - c.lastS) * f, lateral: c.lastLateral + (c.lateral - c.lastLateral) * f })
    }
    const ahead = gapAhead(drawn, here, lateral, 1, -1)
    const placed: Placed[] = []
    let gap = -1
    let leads = 0
    for (const c of world.cars) {
        const cs = c.lastS + (c.s - c.lastS) * f
        const cl = c.lastLateral + (c.lateral - c.lastLateral) * f
        const way = c.lane >= 0 ? 1 : -1
        const at = beside(cs, cl)
        const turn = Math.atan2((c.lateral - c.lastLateral) * way, Math.max(4, Math.abs(c.s - c.lastS)))
        const h = pose(cs).heading + (way > 0 ? 0 : Math.PI) + turn * 0.6
        const z = depth(at.x, at.y)
        if (z < 0 || z > far - 10) {
            continue
        }
        const toGo = way > 0 ? cs - here - carLength : 0
        // By its id: two cars side by side are as far ahead, and a car
        // between the lanes follows only one of them.
        const lead = c.id === ahead.id && toGo < 120
        if (lead) {
            gap = Math.max(0, toGo)
            leads += 1
        }
        placed.push({
            shown: true,
            x: at.x,
            y: at.y,
            heading: h,
            turn: turnOf(h),
            // Far away a car comes out of the haze; one that comes from
            // behind fades in as it clears the camera.
            opacity: Math.min(ramp(far - 10 - z, 0, 60), ramp(z, 3, 6)),
            along: true,
            s: cs,
            lateral: cl,
            lead,
            seen: z < 140,
            gap: Math.max(0, Math.round(toGo)),
        })
    }
    for (const x of laid.crossers) {
        const cx = x.x0 + (x.x1 - x.x0) * f
        const cy = x.y0 + (x.y1 - x.y0) * f
        const z = depth(cx, cy)
        if (z > 3 && z < far - 10) {
            placed.push({
                ...hidden(),
                shown: true,
                x: cx,
                y: cy,
                heading: x.heading,
                turn: turnOf(x.heading),
                opacity: x.fade0 + (x.fade1 - x.fade0) * f,
                seen: z < 140,
            })
        }
    }
    // Nearest first, so the cars the assist cares about always have a slot.
    placed.sort((a, b) => depth(a.x, a.y) - depth(b.x, b.y))
    const cars: Placed[] = []
    for (let i = 0; i < slots; i += 1) {
        cars.push(placed[i] ?? hidden())
    }

    const next = pose(here + 60)
    return {
        eyeX,
        eyeY,
        eyeHeading: heading,
        eyeTurn: turnOf(heading) + 180,
        bank,
        s: here,
        lateral,
        carX: spot.x,
        carY: spot.y,
        carHeading: car.heading + swerve,
        carTurn: turnOf(car.heading + swerve),
        roll: Math.max(-1.5, Math.min(1.5, pull * 0.6)) * (calm ? 0.4 : 1),
        cars,
        signLimit,
        signX: sign.x,
        signY: sign.y,
        signTurn: turnOf(signHeading),
        gap,
        leads,
        bend: -(next.x - eyeX) * Math.sin(heading) + (next.y - eyeY) * Math.cos(heading) + lateral,
    }
}

export function placedAt(f: Frame, index: number): Placed {
    return f.cars[index] ?? hidden()
}

// ----- What the camera shows, measured ---------------------------------------
//
// For a test or an agent: points of the scene, which the view maps to
// where it draws them (`View3D.mapFrom3DScene`), and what those say. Each
// group is: this car's rear wheels where they meet the road, then the
// lines of its lane beside them; then for each car along the route the
// middle of the end it shows the camera where it meets the road, that
// end's two corners, the lane's lines and the road's edges beside it.

interface Probe {
    // This car, or another along the route: they are read differently.
    readonly own: boolean
    readonly depth: number
    readonly seen: boolean
    readonly points: number[]
}

// The lane whose middle is nearest `lateral`: 0 and 1 this way, -1 and
// -2 the other.
function laneOf(lateral: number): number {
    let best = 0
    let bestOff = Number.POSITIVE_INFINITY
    for (const lane of [-2, -1, 0, 1]) {
        const d = Math.abs(centre(lane) - lateral)
        if (d < bestOff) {
            bestOff = d
            best = lane
        }
    }
    return best
}

function probesOf(f: Frame): Probe[] {
    const out: Probe[] = []
    const own: number[] = []
    const c = Math.cos(f.carHeading)
    const sn = Math.sin(f.carHeading)
    const rx = f.carX - c * (carLength / 2)
    const ry = f.carY - sn * (carLength / 2)
    for (const across of [-1, 1]) {
        vertex(own, rx - sn * across, ry + c * across, 0)
    }
    const mid = centre(laneOf(f.lateral))
    for (const lateral of [mid - laneWidth / 2, mid + laneWidth / 2]) {
        const p = beside(f.s - carLength / 2, lateral)
        vertex(own, p.x, p.y, 0)
    }
    out.push({ own: true, depth: 0, seen: true, points: own })
    for (const car of f.cars) {
        if (!car.shown || !car.along) {
            continue
        }
        const ch = Math.cos(car.heading)
        const sh = Math.sin(car.heading)
        // The end toward the camera.
        const ends = [-carLength / 2, carLength / 2]
        let end = ends[0] ?? 0
        let depth = Number.POSITIVE_INFINITY
        for (const e of ends) {
            const z = (car.x + ch * e - f.eyeX) * Math.cos(f.eyeHeading) + (car.y + sh * e - f.eyeY) * Math.sin(f.eyeHeading)
            if (z < depth) {
                depth = z
                end = e
            }
        }
        const ex = car.x + ch * end
        const ey = car.y + sh * end
        const pts: number[] = []
        vertex(pts, ex, ey, 0)
        for (const across of [-carHalfWidth, carHalfWidth]) {
            vertex(pts, ex - sh * across, ey + ch * across, 0)
        }
        // Where along the route that end is.
        const at = car.s + end * Math.cos(car.heading - pose(car.s).heading)
        const lane = centre(laneOf(car.lateral))
        for (const lateral of [lane - laneWidth / 2, lane + laneWidth / 2, -halfWidth, halfWidth]) {
            const p = beside(at, lateral)
            vertex(pts, p.x, p.y, 0)
        }
        out.push({ own: false, depth, seen: car.seen, points: pts })
    }
    return out
}

export function probes(f: Frame): number[] {
    const out: number[] = []
    for (const p of probesOf(f)) {
        out.push(...p.points)
    }
    return out
}

export interface Seen {
    // This car's rear wheels are between its lane's lines, and how far
    // down the view its rear is, as a share of the view's height.
    readonly ownInLane: boolean
    readonly ownLow: number
    // Cars along the route in front of the camera; those whose foot is
    // off the road as drawn; those the assist has seen, 15 m to 140 m off,
    // that are drawn outside the view.
    readonly cars: number
    readonly offRoad: number
    // Cars whose foot is drawn outside the lines of the lane they are in.
    readonly outOfLane: number
    readonly outOfView: number
    // Cars 6 m to 140 m off: how many, whether each further one is drawn
    // narrower than every nearer one, and the width of the end each shows
    // over its lane's width at that depth, least and most.
    readonly sized: number
    readonly shrinks: boolean
    readonly ratioLow: number
    readonly ratioHigh: number
}

// What a view gave back for the points, as numbers.
export function numbers(v: unknown): number[] {
    const out: number[] = []
    if (Array.isArray(v)) {
        for (const x of v) {
            out.push(typeof x === "number" ? x : Number.NaN)
        }
    }
    return out
}

// What the points `probes` gave say, `drawn` being where the view draws
// each (x, y and depth, three numbers a point) in a view `width` by
// `height`.
export function judge(f: Frame, drawn: readonly number[], width: number, height: number): Seen {
    let i = 0
    const next = (): { x: number; y: number; z: number } => {
        const p = { x: drawn[i] ?? Number.NaN, y: drawn[i + 1] ?? Number.NaN, z: drawn[i + 2] ?? Number.NaN }
        i += 3
        return p
    }
    let ownInLane = false
    let ownLow = 0
    let cars = 0
    let offRoad = 0
    let outOfLane = 0
    let outOfView = 0
    const sizes: { depth: number; width: number }[] = []
    let low = Number.POSITIVE_INFINITY
    let high = 0
    for (const probe of probesOf(f)) {
        if (probe.own) {
            const wl = next()
            const wr = next()
            const ll = next()
            const lr = next()
            ownInLane = wl.x > ll.x && wr.x < lr.x
            ownLow = Math.max(wl.y, wr.y) / height
            continue
        }
        const foot = next()
        const left = next()
        const right = next()
        const laneL = next()
        const laneR = next()
        const edgeL = next()
        const edgeR = next()
        if (probe.depth < 3) {
            continue
        }
        cars += 1
        if (foot.x < Math.min(edgeL.x, edgeR.x) || foot.x > Math.max(edgeL.x, edgeR.x)) {
            offRoad += 1
        }
        if (foot.x < Math.min(laneL.x, laneR.x) || foot.x > Math.max(laneL.x, laneR.x)) {
            outOfLane += 1
        }
        if (probe.seen && probe.depth > 15 && (foot.x < 0 || foot.x > width || foot.y < 0 || foot.y > height)) {
            outOfView += 1
        }
        if (probe.depth > 6 && probe.depth < 140) {
            const w = Math.hypot(right.x - left.x, right.y - left.y)
            const ratio = w / Math.max(1e-6, Math.hypot(laneR.x - laneL.x, laneR.y - laneL.y))
            low = Math.min(low, ratio)
            high = Math.max(high, ratio)
            sizes.push({ depth: probe.depth, width: w })
        }
    }
    sizes.sort((a, b) => a.depth - b.depth)
    let shrinks = true
    let widest = Number.POSITIVE_INFINITY
    for (const s of sizes) {
        if (s.width >= widest) {
            shrinks = false
        }
        widest = Math.min(widest, s.width)
    }
    return {
        ownInLane,
        ownLow,
        cars,
        offRoad,
        outOfLane,
        outOfView,
        sized: sizes.length,
        shrinks,
        ratioLow: sizes.length > 0 ? low : 0,
        ratioHigh: high,
    }
}
