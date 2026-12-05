// A module the cases beside it import: a type parameter in each arm of an untagged union.
export interface Right { b: number }
export function unwrap<T>(v: { a: T } | { b: T }): T { return "a" in v ? v.a : v.b }
