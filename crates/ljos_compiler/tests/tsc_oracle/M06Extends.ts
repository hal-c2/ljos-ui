// A module the cases beside it import: an interface that extends another.
export interface Point { readonly title: string }
export interface Capability extends Point { readonly icon: string }
export const caps: readonly Capability[] = [{ title: "a", icon: "b" }]
