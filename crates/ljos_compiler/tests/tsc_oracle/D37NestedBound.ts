// A module the cases beside it import: a generic function that returns one whose type parameter extends the outer one.
export function factory<T>(x: T): { id<U extends T>(y: U): U } { return { id: (y) => x === undefined ? y : y } }
