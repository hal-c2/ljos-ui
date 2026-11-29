// The map: a made-up city drawn in code, on a 1000 by 640 plane, and the
// corners of the route the drive follows across it. Nothing here is a
// real place. The road itself, with its rounded corners, junctions and
// traffic, is logic/road.ts.

export interface Spot {
    readonly x: number
    readonly y: number
}

export interface Turn {
    // "left", "right" or "straight": the arrow the panel draws.
    readonly kind: "left" | "right" | "straight"
    readonly street: string
    // How far along the route the turn is, 0 to 1.
    readonly at: number
}

// The river: one wide curve across the plane, as the cubic pieces it is
// drawn with, so the road knows where it crosses it.
export interface Curve {
    readonly from: Spot
    readonly c1: Spot
    readonly c2: Spot
    readonly to: Spot
}

export const riverCurves: readonly Curve[] = [
    { from: { x: -20, y: 420 }, c1: { x: 180, y: 380 }, c2: { x: 260, y: 520 }, to: { x: 420, y: 470 } },
    { from: { x: 420, y: 470 }, c1: { x: 580, y: 420 }, c2: { x: 700, y: 330 }, to: { x: 860, y: 380 } },
    { from: { x: 860, y: 380 }, c1: { x: 1020, y: 430 }, c2: { x: 1000, y: 470 }, to: { x: 1040, y: 440 } },
]

// How wide the river is drawn, in units of the plane.
export const riverWidth = 46

export const river = riverCurves
    .map((c, i) => `${i === 0 ? `M ${c.from.x} ${c.from.y} ` : ""}C ${c.c1.x} ${c.c1.y} ${c.c2.x} ${c.c2.y} ${c.to.x} ${c.to.y}`)
    .join(" ")

// The parks, as closed shapes.
export const parks: readonly string[] = [
    "M 90 90 L 250 70 L 280 190 L 120 220 Z",
    "M 640 470 L 820 450 L 860 560 L 690 600 Z",
    "M 430 120 L 520 110 L 540 200 L 445 210 Z",
]

// A straight street, from one end to the other.
export interface Street {
    readonly a: Spot
    readonly b: Spot
}

function street(a: Spot, b: Spot): Street {
    return { a, b }
}

function svg(s: Street): string {
    return `M ${s.a.x} ${s.a.y} L ${s.b.x} ${s.b.y}`
}

// The streets, each straight: avenues run long, lanes fill between.
export const avenueLines: readonly Street[] = [
    street({ x: -20, y: 300 }, { x: 1040, y: 260 }),
    street({ x: 340, y: -20 }, { x: 300, y: 660 }),
    street({ x: 720, y: -20 }, { x: 760, y: 660 }),
    street({ x: -20, y: 560 }, { x: 1040, y: 600 }),
    street({ x: -20, y: 40 }, { x: 1040, y: 120 }),
]

export const laneLines: readonly Street[] = [
    street({ x: 60, y: -20 }, { x: 40, y: 660 }),
    street({ x: 190, y: -20 }, { x: 170, y: 660 }),
    street({ x: 470, y: -20 }, { x: 450, y: 660 }),
    street({ x: 590, y: -20 }, { x: 600, y: 660 }),
    street({ x: 860, y: -20 }, { x: 900, y: 660 }),
    street({ x: 960, y: -20 }, { x: 1000, y: 660 }),
    street({ x: -20, y: 170 }, { x: 1040, y: 190 }),
    street({ x: -20, y: 430 }, { x: 1040, y: 410 }),
    street({ x: -20, y: 360 }, { x: 1040, y: 330 }),
]

export const avenues: readonly string[] = avenueLines.map(svg)
export const lanes: readonly string[] = laneLines.map(svg)

// Where two streets, taken as endless lines, cross.
export function crossing(p: Street, q: Street): Spot {
    const rx = p.b.x - p.a.x
    const ry = p.b.y - p.a.y
    const sx = q.b.x - q.a.x
    const sy = q.b.y - q.a.y
    const den = rx * sy - ry * sx
    const t = den === 0 ? 0 : ((q.a.x - p.a.x) * sy - (q.a.y - p.a.y) * sx) / den
    return { x: p.a.x + rx * t, y: p.a.y + ry * t }
}

// Where along a street `x` is, for the streets that run across the plane.
function across(s: Street, x: number): Spot {
    const f = (x - s.a.x) / (s.b.x - s.a.x)
    return { x, y: s.a.y + (s.b.y - s.a.y) * f }
}

const kiln = avenueLines[3] ?? street({ x: 0, y: 0 }, { x: 1, y: 0 })
const ember = avenueLines[1] ?? kiln
const copper = avenueLines[0] ?? kiln
const harbour = avenueLines[2] ?? kiln
const lantern = avenueLines[4] ?? kiln

// The route, as the points it turns at: it keeps to the avenues, from
// Kiln Street up Ember Avenue, along Copper Line, up Harbour Rise and
// along Lantern Quay, so the map and the road agree on every street.
export const route: readonly Spot[] = [
    across(kiln, 80),
    crossing(kiln, ember),
    crossing(ember, copper),
    crossing(copper, harbour),
    crossing(harbour, lantern),
    across(lantern, 930),
]

// The streets the route drives, in order: the one it starts on, then
// each it turns onto. The last is where it ends.
export const routeStreets: readonly string[] = ["Kiln Street", "Ember Avenue", "Copper Line", "Harbour Rise", "Lantern Quay"]
// Their speed limits, km/h.
export const routeLimits: readonly number[] = [50, 60, 70, 50, 30]
export const destination = "Lantern Quay 9"

// The map's scale: metres to one unit of the plane.
export const metresPerUnit = 4.2

// A short way, as the driver's units count it: metres, or feet up to a
// tenth of a mile and tenths of a mile beyond.
export interface Short {
    readonly amount: number
    readonly unit: "m" | "ft" | "mi"
}

export function shortDistance(metres: number, miles: boolean): Short {
    if (!miles) {
        return { amount: metres, unit: "m" }
    }
    const feet = metres * 3.28084
    return feet < 528
        ? { amount: Math.round(feet / 10) * 10, unit: "ft" }
        : { amount: Math.round((metres / 1609.344) * 10) / 10, unit: "mi" }
}
