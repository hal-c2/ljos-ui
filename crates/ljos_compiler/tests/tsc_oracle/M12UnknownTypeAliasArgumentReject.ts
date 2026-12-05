// A module the case beside it imports: a type name it neither declares nor imports, as its own generic alias's argument.
export type Box<T> = { item: T }
export function wrap(box: Box<Wibble>): number { return 1 }
export const size: number = 1
