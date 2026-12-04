// A module the cases beside it import: a guard whose type parameter a function given to it says.
export function probe<T>(v: unknown, get: (s: string) => T): v is T { return get("") !== undefined && v !== undefined }
