// A module the cases beside it import: a generic function given a function of its own type parameter.
export function project<T, U>(x: T, f: (x: T) => U): U { return f(x) }
