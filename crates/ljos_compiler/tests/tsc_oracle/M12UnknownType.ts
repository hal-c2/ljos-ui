// A module the case beside it imports: a name written before its declaration, a generic alias and a library type.
export function area(box: Later, scale: Record<string, number>): number { return box.w * (scale["x"] ?? 1) }
export interface Later { w: number; next?: Later }
export type Box<T> = { item: T }
export const boxed: Box<Partial<Later>> = { item: {} }
