// A module the cases beside it import: an interface that extends one declared after it.
export interface Child extends Base { readonly size: number }
export interface Base { readonly title: string }
