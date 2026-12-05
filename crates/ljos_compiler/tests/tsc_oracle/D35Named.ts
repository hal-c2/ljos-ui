// A module the cases beside it import: a generic function given a function, and a generic function to give it.
export function project<T, U>(x: T, f: (x: T) => U): U { return f(x) }
export function id<T>(x: T): T { return x }
