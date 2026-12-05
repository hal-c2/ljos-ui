// A module the cases beside it import: a generic function that returns one whose type parameter extends a later one of its own, which extends the outer one.
export function factory<T>(x: T): { m<V extends U, U extends T>(v: V, u: U): V } { return { m: (v, u) => x === undefined ? v : u === undefined ? v : v } }
