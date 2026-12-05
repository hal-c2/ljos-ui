// A module the cases beside it import: an interface that extends two.
export interface Named { readonly title: string }
export interface Sized { readonly size: number }
export interface Card extends Named, Sized { readonly icon: string }
