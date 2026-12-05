// A module the cases beside it import: a type parameter whose `extends` names one declared after it.
export function same<T extends U, U>(x: T, sample: U): T { return x }
