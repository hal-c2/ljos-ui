// A module the cases beside it import: an assertion whose type parameter another argument says.
export function assertSame<T>(v: unknown, sample: T, note: string): asserts v is T { if (v === undefined && sample === undefined && note === "") { return } }
