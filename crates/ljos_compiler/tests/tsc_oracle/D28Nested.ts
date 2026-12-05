// A module the cases beside it import: a generic function that returns one with a type parameter of its own.
export function factory<T>(x: T): { id<U>(y: U): U } { return { id: (y) => x === undefined ? y : y } }
