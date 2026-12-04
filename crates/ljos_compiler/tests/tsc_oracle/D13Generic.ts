// A module the cases beside it import: a guard of a type parameter, and a function whose return is one.
export interface Box { readonly size: number }
export type MaybeBox = Box | undefined
export function given<T extends object>(value: T | undefined): value is T {
    return typeof value === "object" && value !== null
}
export function first<T>(rows: readonly T[]): T | undefined { return rows[0] }
