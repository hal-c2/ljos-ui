// The car's own sums for the simulated drive: what speed costs in power and
// range, and the gears. The road and the traffic are `road.ts`. Everything
// here is pure: the QML holds the state and its timers, so a parked car runs
// no code at all.

export type Gear = "P" | "R" | "N" | "D"
export type Signal = "none" | "left" | "right"

// Kilowatts drawn (positive) or recovered (negative) as the car goes from
// `from` to `to` km/h over a second, plus what holding a speed costs.
export function power(from: number, to: number): number {
    const accel = (to - from) * 2.4
    const hold = to * to * 0.0045 + to * 0.06
    const kw = accel > 0 ? accel + hold : accel * 0.7 + hold
    return Math.round(Math.max(-60, Math.min(180, kw)))
}

// Kilometres covered in `seconds` at `kmh`.
export function distance(kmh: number, seconds: number): number {
    return (kmh * seconds) / 3600
}

// What a kilometre costs of the range at a speed: more above 90 km/h.
export function rangeCost(kmh: number): number {
    return kmh > 90 ? 1 + (kmh - 90) * 0.012 : 1
}

export function toUnit(kmh: number, miles: boolean): number {
    return Math.round(miles ? kmh * 0.621371 : kmh)
}

// The gears in the order the selector shows them.
export const gears: readonly Gear[] = ["P", "R", "N", "D"]

export function gearAfter(gear: Gear, step: number): Gear {
    const at = gears.indexOf(gear) + step
    return gears[Math.max(0, Math.min(gears.length - 1, at))] ?? gear
}
