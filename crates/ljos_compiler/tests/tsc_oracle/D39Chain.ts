// A module the cases beside it import: a generic call whose second function is given what the first returns.
export function chain<T, U, V>(x: T, first: (x: T) => U, next: (x: U) => V): V { return next(first(x)) }
