// A module the cases beside it import: a type parameter that extends another.
export function pair<T, U extends T>(a: T, b: U): void { if (a === b) { return } }
