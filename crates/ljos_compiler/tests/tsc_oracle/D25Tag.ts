// A module the cases beside it import: a type parameter in each arm of a tagged union.
export interface Right { kind: "b"; b: number }
export function unwrap<T>(v: { kind: "a"; a: T } | { kind: "b"; b: T }): T { return v.kind === "a" ? v.a : v.b }
