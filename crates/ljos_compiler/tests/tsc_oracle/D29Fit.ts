// A module the cases beside it import: a generic function whose type parameter extends a number.
export function id<T extends number>(x: T): T { return x }
