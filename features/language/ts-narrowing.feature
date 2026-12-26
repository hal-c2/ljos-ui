# Sources:
#   docs/DIALECT.md (§4.4: TypeScript modules)
#   https://www.typescriptlang.org/docs/handbook/2/narrowing.html
#   https://www.typescriptlang.org/docs/handbook/2/narrowing.html#control-flow-analysis
#   https://www.typescriptlang.org/docs/handbook/2/narrowing.html#discriminated-unions
#   https://www.typescriptlang.org/docs/handbook/release-notes/typescript-5-4.html
# Qt imports only JavaScript: a `.ts` module is Ljós's own, so there is nothing to compare it with.
# Each verdict was checked against TypeScript 7.0.2 with Ljós's options (`--strict
# --noUncheckedIndexedAccess --exactOptionalPropertyTypes`); the comment above a scenario gives
# TypeScript's codes by line. The lines not named there are accepted.

@ljos-only @headless
Feature: What a test or an assignment tells of a value in a TypeScript module
  `if (o.k === "a")` tells what `o.k` is in the branch, and `s = "x"` what
  `s` is from there on. The checker keeps it until something may change the
  value, and where two ways meet it keeps what both of them say, as
  TypeScript does.

  Background:
    Given the file "Use.ljos":
      """ljos
      import Ljos.Ui
      import "objects.ts" as Objects
      Item {
        property int count: Objects.count
      }
      """

  Rule: What is known of a name or a member goes with its value

    # TypeScript: TS2322 at 3:53, 7:85, 11:66, 13:50 and 16:128.
    Scenario: A boolean given `true` is `true` until another is given it
      Given the file "objects.ts" without its indentation:
        """ts
        export const a = (): true => { let b: boolean; b = true; return b }
        export const b = (b: boolean): true => { b = true; return b }
        export const c = (b: boolean): true => { b = false; return b }
        export const d = (b: boolean): true => { if (b) { return b } return true }
        export const e = (b: boolean): true => { if (b === true) { return b } return true }
        export const f = (b: boolean): false => { if (b) { return false } return b }
        export const g = (b: boolean, c: boolean): true => { b = true; if (c) { b = false } return b }
        export const h = (b: boolean, c: boolean): true => { b = true; if (c) { b = true } return b }
        export const i = (b: boolean): true => { let x = b; x = true; return x }
        export const j = (s: "a" | "b"): "a" => { s = "a"; return s }
        export const k = (b: boolean | undefined): true => { b ??= true; return b }
        export const l = (b: boolean): boolean => { b = true; b = !b; return b }
        export const m = (b: boolean): true => { b = !b; return b }
        export const n = (): boolean => { let b = false; const go = (): void => { b = true }; go(); return b }
        export const o = (list: readonly number[]): boolean => { let found = false; for (const n of list) { if (n > 1) { found = true } } return found }
        export const p = (list: readonly number[]): true => { let found = false; for (const n of list) { if (n > 1) { found = true } } return found }
        export const q = (list: readonly number[]): false => { let found = false; for (const n of list) { if (n > 1) { return found } } return found }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:53: error: this function returns `true`; this gives it `false` [ts-assign-type]
        objects.ts:7:85: error: this function returns `true`; this gives it `boolean` [ts-assign-type]
        objects.ts:11:66: error: this function returns `true`; this gives it `boolean` [ts-assign-type]
        objects.ts:13:50: error: this function returns `true`; this gives it `boolean` [ts-assign-type]
        objects.ts:16:128: error: this function returns `true`; this gives it `boolean` [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2322 at 8:67 and 9:54.
    Scenario: A test of a member tells what the member is, however it is written
      Given the file "objects.ts" without its indentation:
        """ts
        interface O { k: K; v: string | number; n?: number; b: boolean; in: { k: K } }
        type K = "a" | "b"
        export const a = (o: O): "a" => { if (o.k === "a") { return o.k } return "a" }
        export const b = (o: O): "b" => { if (o.k === "a") { return "b" } return o.k }
        export const c = (o: O): string => { if (typeof o.v === "string") { return o.v } return "" }
        export const d = (o: O): number => { if (o.n !== undefined) { return o.n } return 0 }
        export const e = (o: O): "a" => o.k === "a" ? o.k : "a"
        export const f = (o: O): "a" => { if (o.k === "a") { const p = o; return p.k } return "a" }
        export const g = (o: O): "b" => { if (o.k === "a") { return o.k } return "b" }
        export const h = (o: O): "a" => { if (o["k"] === "a") { return o.k } return "a" }
        export const i = (o: O): "a" => { if (o.k === "a") { return o["k"] } return "a" }
        export const j = (o: O): "a" => { switch (o.k) { case "a": return o.k; default: return "a" } }
        export const k = (o: O): "b" => { switch (o.k) { case "a": return "b"; default: return o.k } }
        export const l = (o: O): "a" => { o.k = "a"; return o.k }
        export const m = (o: O): string => { if (typeof o.v !== "string") { return "" } return o.v }
        export const n = (o: { k: "a" | "b" } | undefined): "a" => { if (o?.k === "a") { return o.k } return "a" }
        export const o = (l: ("a" | "b")[]): "a" => { if (l[0] === "a") { return l[0] } return "a" }
        export const p = (o: O): "a" => { if (o.k === "a" && o.b) { return o.k } return "a" }
        export const q = (o: O): "a" => { if (o.k === "b" || o.b) { return "a" } return o.k }
        export const r = (o: { k: 1 | 2 | 3 }): 1 | 2 => { if (o.k === 1 || o.k === 2) { return o.k } return 1 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:8:67: error: this function returns `"a"`; this gives it `"a" | "b"` [ts-assign-type]
        objects.ts:9:54: error: this function returns `"b"`; this gives it `"a"` [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2322 at 3:68, 5:76, 6:73, 7:64, 8:73, 11:66 and 13:82.
    Scenario: What is known of a member lasts until it, or what holds it, is given another
      Given the file "objects.ts" without its indentation:
        """ts
        interface O { k: K; v: string | number; n?: number; b: boolean; in: { k: K } }
        type K = "a" | "b"
        export const a = (o: O): "a" => { if (o.k === "a") { o = { ...o }; return o.k } return "a" }
        export const b = (o: O): "a" => { if (o.k === "a") { o.in.k = "b"; return o.k } return "a" }
        export const c = (o: O): "a" => { if (o.in.k === "a") { o.in = { k: "b" }; return o.in.k } return "a" }
        export function d(o: O, p: O): number { if (o.n !== undefined) { o = p; return o.n } return 0 }
        export function e(o: O, p: O): "a" { if (o.k === "a") { o = p; return o.k } return "a" }
        export function f(o: O, p: O): "a" { if (o.in.k === "a") { o.in = p.in; return o.in.k } return "a" }
        export function g(o: O, g: () => void): "a" { if (o.k === "a") { g(); return o.k } return "a" }
        export function h(o: O): "a" { if (o.k === "a") { o.b = true; return o.k } return "a" }
        export function i(o: O): "a" { while (o.k === "a") { o.k = "b" } return o.k }
        export function j(o: O): "a" { if (o.k !== "a") { o.k = "a" } return o.k }
        export function k(l: ("a" | "b")[], i: number): "a" { if (l[i] === "a") { i = 2; return l[i] } return "a" }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:68: error: this function returns `"a"`; this gives it `"a" | "b"` [ts-assign-type]
        objects.ts:5:76: error: this function returns `"a"`; this gives it `"a" | "b"` [ts-assign-type]
        objects.ts:6:73: error: this function returns a number; this gives it a number or undefined [ts-assign-type]
        objects.ts:7:64: error: this function returns `"a"`; this gives it `"a" | "b"` [ts-assign-type]
        objects.ts:8:73: error: this function returns `"a"`; this gives it `"a" | "b"` [ts-assign-type]
        objects.ts:11:66: error: this function returns `"a"`; this gives it `"b"` [ts-assign-type]
        objects.ts:13:82: error: this function returns `"a"`; this gives it `"a" | "b" | undefined` [ts-assign-type]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    # TypeScript: TS18048 at 6:69; TS2322 at 8:66.
    Scenario: A test through `?.` tells of the object too
      Given the file "objects.ts" without its indentation:
        """ts
        interface O { k: K; v: string | number; n?: number; b: boolean; in: { k: K } }
        type K = "a" | "b"
        export function a(o: O | undefined): "a" { if (o?.in.k === "a") return o.in.k; return "a" }
        export function b(o: O | undefined): "a" { if (o?.in?.k === "a") return o.in.k; return "a" }
        export function c(o: O | undefined): "a" { if (o?.in.k !== "a") return "a"; return o.in.k }
        export function d(o: O | undefined): "b" { if (o?.k !== "a") return o.k; return "b" }
        export function e(o: O | undefined): number { if (o?.n !== undefined) return o.n; return 0 }
        export function f(o: O | undefined): O { if (o?.n === undefined) return o; return o }
        export function g(o: { a?: string }): string { return o.a === undefined ? "" : o.a }
        export function h(o: { a?: { b: string } }): string { return o.a !== undefined && o.a.b !== "" ? o.a.b : "" }
        export function i(o: { a?: { b?: string } } | undefined): string { return o?.a?.b === undefined ? "" : o.a.b }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:6:69: error: `o` may be undefined: compare it with `undefined` first [ts-assign-type]
        objects.ts:8:66: error: this function returns `O`; this gives it `O` or undefined [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # TypeScript: TS2322 at 4:72 and 11:103; TS2532 at 12:90.
    Scenario: An element or a value at a key is known as long as the key cannot change
      Given the file "objects.ts" without its indentation:
        """ts
        type K = "a" | "b"
        const A = "a"
        export function a(l: K[], i: number): "a" { if (l[i] === "a") return l[i]; return "a" }
        export function b(l: K[], i: number): "a" { if (l[i] === "a") { i = 2; return l[i] } return "a" }
        export function c(l: K[]): "a" { let i = 0; if (l[i] === "a") { return l[i] } return "a" }
        export function d(l: K[], n: number): "a" { const i = n; if (l[i] === "a") { return l[i] } return "a" }
        export function e(l: string[], i: number): number { l[i] = "a"; return l[i].length }
        export function f(l: string[]): number { l[0] = "a"; return l[0].length }
        export function g(l: string[]): number { if (l[0] === undefined) return 0; return l[0].length }
        export function h(m: { [k: string]: string }, k: string): string { if (m[k] !== undefined) return m[k]; return "" }
        export function i(m: { [k: string]: string }, k: string): string { if (m[k] !== undefined) { k = "z"; return m[k] } return "" }
        export function j(l: string[], i: number): number { if (l[i + 1] !== undefined) { return l[i + 1].length } return 0 }
        export function k(l: string[]): number { if (l[0] !== undefined) { l.push("a"); return l[0].length } return 0 }
        export function l(l: string[][], i: number, j: number): number { if (l[i] !== undefined && l[i][j] !== undefined) { return l[i][j].length } return 0 }
        export function m(k: K): "a" { if (k === A) return k; return "a" }
        export function n(k: K): "b" { if (k === A) return "b"; return k }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:72: error: this function returns `"a"`; this gives it `"a" | "b" | undefined` [ts-assign-type]
        objects.ts:11:103: error: this function returns a string; this gives it a string or undefined [ts-assign-type]
        objects.ts:12:90: error: `l[i + 1]` may be undefined, as an index may be past the end: check it first [ts-index-undefined]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2322 at 5:67, 10:72, 14:95 and 16:84.
    Scenario: A test of a member that tells a union apart tells which of them the object is
      Given the file "objects.ts" without its indentation:
        """ts
        type A = { kind: "a"; v: number }
        type B = { kind: "b"; v: string }
        interface W { s: A | B; t?: A | B }
        export function a(w: W): number { if (w.s.kind === "a") return w.s.v; return 0 }
        export function b(w: W): number { if (w.s.kind === "a") return 0; return w.s.v }
        export function c(w: W): number { if (w.t?.kind === "a") return w.t.v; return 0 }
        export function d(w: W): number { if (w.t?.kind !== "a") return 0; return w.t.v }
        export function e(s: A | B): "b" { if (s.kind === "a") return "b"; return s.kind }
        export function f(s: A): "b" { if (s.kind === "a") return "b"; return s.kind }
        export function g(s: A | B, t: A | B): number { if (s.kind === t.kind) return s.v; return 0 }
        export function h(s: A | B): number { const kind = s.kind; if (kind === "a") return s.v; return 0 }
        export function i(s: A | B): number { const { kind } = s; if (kind === "a") return s.v; return 0 }
        export function j(s: { ok: true, v: number } | { ok: false, e: string }): number { if (s.ok) return s.v; return 0 }
        export function k(s: { ok: true, v: number } | { ok: false, e: string }): number { if (!s.ok) return s.e; return s.v }
        export function l(s: { v: number } | { v: string }): number { if (typeof s.v === "number") return s.v; return 0 }
        export function m(s: { v?: number }): number { const v = s.v; if (v !== undefined) return s.v; return 0 }
        export function n(t: ["a", number] | ["b", string]): number { if (t[0] === "a") return t[1]; return 0 }
        export function o(t: ["a", number] | ["b", string]): number { if (t[0] === "b") return 0; return t[1] }
        export function p(o: { a: string } | { b: number }): string { if ("a" in o) return o.a; return "" }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:67: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:10:72: error: this function returns a number; this gives it a string or a number [ts-assign-type]
        objects.ts:14:95: error: this function returns a number; this gives it a string [ts-assign-type]
        objects.ts:16:84: error: this function returns a number; this gives it a number or undefined [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2322 at 3:46, 5:47 and 8:75.
    Scenario: A test of a boolean or numeric member leaves what it does not rule out
      Given the file "objects.ts" without its indentation:
        """ts
        export function a(s: { t: 0 | 1 | 2 }): 1 | 2 { if (s.t !== 0) return s.t; return 1 }
        export function b(s: { t: boolean }): false { return s.t ? false : s.t }
        export function c(s: { t: boolean }): true { return s.t && s.t }
        export function d(s: { t: boolean }): true { return !s.t || s.t }
        export function e(s: { t: boolean }): false { return s.t || s.t }
        export function f(s: { t: boolean, u: boolean }): true { if (s.t && s.u) return s.u; return true }
        export function g(s: { t: boolean, u: boolean }): true { if (!s.t || !s.u) return true; return s.u }
        export function h(s: { t: boolean, u: boolean }): false { if (s.t || s.u) return s.u; return s.u }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:46: error: this function returns `true`; this gives it `boolean` [ts-assign-type]
        objects.ts:5:47: error: this function returns `false`; this gives it `boolean` [ts-assign-type]
        objects.ts:8:75: error: this function returns `false`; this gives it `boolean` [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript: TS2322 at 2:61, 3:56, 5:59, 6:68, 8:72, 9:70, 10:65, 12:65, 13:67 and 14:62;
    # TS2345 at 12:100 and 13:100.
    Scenario: A new name takes any value of the type, unless a test narrowed what it is given
      Given the file "objects.ts" without its indentation:
        """ts
        type K = "a" | "b"
        export function a(k: K): void { if (k === "a") { let u = k; u = "b" } }
        export function b(): void { let x: K = "a"; let y = x; y = "b" }
        export function c(): void { let b: boolean = true; let z = b; z = false }
        export function d(b: boolean): void { if (b) { let z = b; z = false } }
        export function e(b: boolean): void { if (b === true) { let z = b; z = false } }
        export function f(s: string): void { if (s === "a") { let z = s; z = "c" } }
        export function g(o: { k: K }): void { if (o.k === "a") { let z = o.k; z = "b" } }
        export function h(o: { b: boolean }): void { if (o.b) { let z = o.b; z = false } }
        export function i(b: boolean): { b: false } { if (b) { return { b } } return { b } }
        export function j(): void { let b = true; const o = { b }; o.b = false }
        export function k(b: boolean): void { if (b) { const o = { b }; o.b = false; const l = [b]; l.push(false) } }
        export function l(k: K): void { if (k === "a") { const o = { k }; o.k = "b"; const l = [k]; l.push("b") } }
        export function m(): void { let k: K = "a"; const o = { k }; o.k = "b" }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:61: error: `u` is `"a"`; this gives it `"b"` [ts-assign-type]
        objects.ts:3:56: error: `y` is `"a"`; this gives it `"b"` [ts-assign-type]
        objects.ts:5:59: error: `z` is `true`; this gives it `false` [ts-assign-type]
        objects.ts:6:68: error: `z` is `true`; this gives it `false` [ts-assign-type]
        objects.ts:8:72: error: `z` is `"a"`; this gives it `"b"` [ts-assign-type]
        objects.ts:9:70: error: `z` is `true`; this gives it `false` [ts-assign-type]
        objects.ts:10:65: error: `b` is `false`; this gives it `true` [ts-assign-type]
        objects.ts:12:65: error: `b` is `true`; this gives it `false` [ts-assign-type]
        objects.ts:12:100: error: `rest` is `true`; this gives it `false` [ts-assign-type]
        objects.ts:13:67: error: `k` is `"a"`; this gives it `"b"` [ts-assign-type]
        objects.ts:13:100: error: `rest` is `"a"`; this gives it `"b"` [ts-assign-type]
        objects.ts:14:62: error: `k` is `"a"`; this gives it `"b"` [ts-assign-type]
        2 files, 12 errors, 0 warnings
        ljos: 12 errors
        """

    # TypeScript: TS18048 at 2:85 and 4:95.
    Scenario: A destructuring assignment gives each name the type of what it takes
      Given the file "objects.ts" without its indentation:
        """ts
        export function a(a: [number, string | undefined]): number { let s: string | undefined; let n: number | undefined; [n, s] = a; return n }
        export function b(a: string[]): number { let s: string | undefined; [s] = a; return s.length }
        export function c(s: string | undefined, t: string | undefined): number { if (s === undefined || t === undefined) return 0; [s, t] = [t, s]; return s.length }
        export function d(o: { k?: string }): number { let k: string | undefined; ({ k } = o); return k.length }
        export function e(o: { k: string }): number { let k: string | undefined; ({ k } = o); return k.length }
        export function f(n: number | undefined): string { if (n !== undefined) { n++; return n.toFixed() } return "" }
        export function g(o: { n?: number }): string { if (o.n !== undefined) { o.n++; return o.n.toFixed() } return "" }
        export function h(): string { let s: string | undefined; for (;;) { s = "a"; break } return s }
        export function i(a: string | undefined, b: string): string { if (a === b) return a; return b }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:85: error: `s` may be undefined: compare it with `undefined` first [ts-assign-type]
        objects.ts:4:95: error: `k` may be undefined: compare it with `undefined` first [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

  Rule: What is known where ways meet is what each of them says

    # TypeScript: TS18048 at 4:90, 7:122, 9:118 and 11:65.
    Scenario: After a branch, a `switch` or a `try` a value is any of what the ways to there give it
      Given the file "objects.ts" without its indentation:
        """ts
        type K = "a" | "b"
        declare function maybe(): string | undefined
        export function a(c: boolean, s: string | undefined): number { if (c) { s = "a" } else { s = "b" } return s.length }
        export function b(c: boolean, s: string | undefined): number { if (c) { s = "a" } return s.length }
        export function c(c: boolean, s: string | undefined): number { if (s === undefined) { s = "a" } return s.length }
        export function d(k: K, s: string | undefined): number { switch (k) { case "a": s = "a"; break; case "b": s = "b"; break } return s.length }
        export function e(k: K, s: string | undefined): number { switch (k) { case "a": s = "a"; break; case "b": break } return s.length }
        export function f(s: string | undefined): number { try { s = "a" } catch { return 0 } return s.length }
        export function g(s: string | undefined): number { if (s === undefined) return 0; try { s = maybe() } catch { return s.length } return 1 }
        export function h(): number { let s: string | undefined = "a"; return s.length }
        export function i(): number { let s: string | undefined; return s.length }
        export function j(): "a" { let k: K = "a"; return k }
        export function k(s: string | undefined): string { try { if (s === undefined) throw new Error("x") } catch { return "" } return s }
        export function l(s: string | undefined): string { try { s = "a" } finally { s = "b" } return s }
        export function m(b: boolean): "x" | "y" { let r: "x" | "y"; if (b) { r = "x" } else { r = "y" } return r }
        export function n(): string { let s: string | undefined; l: { s = "a"; if (s.length > 1) break l; s = "b" } return s }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:90: error: `s` may be undefined: compare it with `undefined` first [ts-assign-type]
        objects.ts:7:122: error: `s` may be undefined: compare it with `undefined` first [ts-assign-type]
        objects.ts:9:118: error: `s` may be undefined: compare it with `undefined` first [ts-assign-type]
        objects.ts:11:65: error: `s` may be undefined: compare it with `undefined` first [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS18048 at 4:115, 6:145, 10:105, 13:152 and 15:106.
    Scenario: In and after a loop a value is what it came with or what a round leaves
      Given the file "objects.ts" without its indentation:
        """ts
        type K = "a" | "b"
        declare function maybe(): string | undefined
        export function a(c: () => boolean): number { let k: K = "a"; let n = 0; while (c()) { if (k === "b") n = 1; k = "b" } return n }
        export function b(c: () => boolean, s: string | undefined): number { if (s === undefined) return 0; while (c()) { s.length; s = undefined } return 0 }
        export function c(c: () => boolean, s: string | undefined): number { if (s === undefined) return 0; while (c()) { s = "x" } return s.length }
        export function d(c: () => boolean, s: string | undefined): number { if (s === undefined) return 0; while (c()) { s = undefined; break } return s.length }
        export function e(c: () => boolean, s: string | undefined): number { if (s === undefined) return 0; while (c()) { s = undefined; return 1 } return s.length }
        export function f(c: () => boolean, s: string | undefined): number { while (s === undefined) { s = maybe() } return s.length }
        export function g(c: () => boolean, s: string | undefined): number { do { s = maybe() } while (s === undefined); return s.length }
        export function h(l: string[]): number { let s: string | undefined; for (const x of l) { s = x } return s.length }
        export function i(l: string[]): number { let s: string | undefined; for (const x of l) { if (s !== undefined) s.length; s = x } if (s === undefined) return 0; return s.length }
        export function j(l: string[]): number { let first = true; let n = 0; for (const x of l) { if (first) { first = false } else { n = x.length } } return n }
        export function k(c: () => boolean, s: string | undefined): number { if (s === undefined) return 0; while (c()) { if (c()) { s = undefined; continue } s.length } return 0 }
        export function l(c: () => boolean, s: string | undefined): number { while (true) { s = maybe(); if (s !== undefined) break } return s.length }
        export function m(c: () => boolean, s: string | undefined): number { for (s = "a"; c(); s = undefined) { s.length } return 0 }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:4:115: error: `s` may be undefined: compare it with `undefined` first [ts-assign-type]
        objects.ts:6:145: error: `s` may be undefined: compare it with `undefined` first [ts-assign-type]
        objects.ts:10:105: error: `s` may be undefined: compare it with `undefined` first [ts-assign-type]
        objects.ts:13:152: error: `s` may be undefined: compare it with `undefined` first [ts-assign-type]
        objects.ts:15:106: error: `s` may be undefined: compare it with `undefined` first [ts-assign-type]
        2 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # TypeScript: TS2366 at 3:26, 4:22 and 9:26; TS2534 at 15:32.
    Scenario: A function that says what it returns does not come to its end without it
      Given the file "objects.ts" without its indentation:
        """ts
        type K = "a" | "b"
        declare function fail(m: string): never
        export function a(k: K): number { if (k === "a") return 1; if (k === "b") return 2 }
        export function b(): number { let b = true; if (b) return 1 }
        export function c(s: string | undefined): number { if (s === undefined) fail("x"); return s.length }
        export function d(s: string | undefined): number { if (s === undefined) { fail("x") } return s.length }
        export function e(k: K): number { switch (k) { case "a": return 1; case "b": return 2 } }
        export function f(k: K): number { switch (k) { case "a": return 1; case "b": return 2; default: { const x: never = k; return x } } }
        export function g(k: K): number { if (k === "a") { return 1 } else if (k === "b") { return 2 } }
        export function h(b: boolean): number { switch (b) { case true: return 1; case false: return 2 } }
        export function i(b: boolean): number { while (true) { if (b) { return 1 } } }
        export function j(b: boolean): number { if (b) { return 1 } fail("t") }
        export function k(b: boolean): number | undefined { if (b) { return 1 } }
        export function l(b: boolean): number { try { return 1 } finally { b = true } }
        export function m(b: boolean): never { if (b) { fail("w") } }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:3:26: error: this function returns a number, and its end is come to with no `return`: return a value there too [ts-assign-type]
        objects.ts:4:22: error: this function returns a number, and its end is come to with no `return`: return a value there too [ts-assign-type]
        objects.ts:9:26: error: this function returns a number, and its end is come to with no `return`: return a value there too [ts-assign-type]
        objects.ts:15:32: error: this function returns `never`, and its end is come to: end it with a `throw` [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # TypeScript: TS2355 at 2:22, 3:22, 6:22, 9:22, 13:28, 15:25, 16:22 and 17:22; TS2366 at 10:32.
    Scenario: The end of a function gives `undefined` only where its type is `undefined` or a `return` is come to
      Given the file "objects.ts" without its indentation:
        """ts
        declare function log(n: number): void
        export function a(): string | undefined {}
        export function b(): number | undefined { log(1) }
        export function c(x: boolean): number | undefined { if (x) return 1 }
        export function d(): undefined {}
        export function e(): unknown {}
        export function f(x: boolean): unknown { if (x) return 1 }
        export function g(): void | number {}
        export const h = (): string | undefined => { log(1) }
        export function i(x: boolean): string { if (x) return "a" }
        export function j(x: boolean): number | undefined { if (x) return; log(1) }
        export function k(x: boolean): number | undefined { if (x) return k(false) }
        export async function l(): Promise<unknown> { log(1) }
        export async function m(x: boolean): Promise<number | undefined> { if (x) return; log(1) }
        export const n = { o(): unknown { log(1) } }
        export function p(): unknown { const q = (): number => { return 1 }; log(q()) }
        export function r(): string | undefined { while (true) { break; return "a" } }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:2:22: error: this function returns a string or undefined, and its end is come to with no `return`: return a value there too [ts-assign-type]
        objects.ts:3:22: error: this function returns a number or undefined, and its end is come to with no `return`: return a value there too [ts-assign-type]
        objects.ts:6:22: error: this function returns an unknown value, and its end is come to with no `return`: return a value there too [ts-assign-type]
        objects.ts:9:22: error: this function returns a string or undefined, and its end is come to with no `return`: return a value there too [ts-assign-type]
        objects.ts:10:32: error: this function returns a string, and its end is come to with no `return`: return a value there too [ts-assign-type]
        objects.ts:13:28: error: this function returns an unknown value, and its end is come to with no `return`: return a value there too [ts-assign-type]
        objects.ts:15:25: error: this function returns an unknown value, and its end is come to with no `return`: return a value there too [ts-assign-type]
        objects.ts:16:22: error: this function returns an unknown value, and its end is come to with no `return`: return a value there too [ts-assign-type]
        objects.ts:17:22: error: this function returns a string or undefined, and its end is come to with no `return`: return a value there too [ts-assign-type]
        2 files, 9 errors, 0 warnings
        ljos: 9 errors
        """

    # `match` is Ljós's own. TypeScript gives the `if` chain of the same arms TS18048 at 11:10 alone.
    Scenario: What the arms of a `match` assign holds after it
      Given the file "Use.ljos":
        """ljos
        import Ljos.Ui
        import "arms.lts" as Arms
        Item {
          property int count: Arms.count
        }
        """
      And the file "arms.lts" without its indentation:
        """ts
        type K = "a" | "b"
        type S = { kind: "a"; x: number } | { kind: "b"; y: string }
        export function every(k: K): number {
          let s: string | undefined
          match (k) { when "a": s = "x"; when "b": s = "y"; }
          return s.length
        }
        export function some(k: K): number {
          let s: string | undefined
          match (k) { when "a": s = "x"; default: k = "a"; }
          return s.length
        }
        export function sure(s: S, y: string | undefined): number {
          y = match (s) { when { kind: "b", y: let own }: own; default: "none"; }
          return y.length
        }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        arms.lts:11:10: error: `s` may be undefined: compare it with `undefined` first [ts-assign-type]
        arms.lts:1:1: warning: no `tsconfig.json` extends `.ljos/tsconfig.base.json`, so stock TypeScript cannot resolve an import of `arms.lts`; `ljos migrate` writes one [tsconfig-lts]
        2 files, 1 errors, 1 warnings
        ljos: 1 errors
        """

  Rule: A function made where something is known knows it of what does not change

    # TypeScript: TS2322 at 5:79, 6:92 and 13:77; TS18048 at 9:83.
    Scenario: An arrow function knows of a name nothing assigns after it, and not of a member
      Given the file "objects.ts" without its indentation:
        """ts
        interface O { k: K; v: string | number; n?: number; b: boolean; in: { k: K } }
        type K = "a" | "b"
        declare function call(f: () => void): void
        export const a = (o: O): number => { if (o.k === "a") { return (() => { const k: "a" = o.k; return k.length })() } return 0 }
        export function b(o: O): () => number { if (o.n !== undefined) { return () => o.n } return () => 0 }
        export function c(p: O): () => number { const o = p; if (o.n !== undefined) { return () => o.n } return () => 0 }
        export function d(s: string | undefined): () => number { if (s === undefined) return () => 0; return () => s.length }
        export function e(s: string | undefined): () => number { s = "a"; const f = () => s.length; return f }
        export function f(s: string | undefined): () => number { s = "a"; const f = () => s.length; s = undefined; return f }
        export function g(): () => number { let s: string | undefined = "a"; return () => s.length }
        export function h(s: string | undefined): number { if (s === undefined) return 0; return (() => { return s.length })() }
        export function i(): string { let s: string | undefined; (() => { s = "a" })(); return s }
        export function j(s: string | undefined): string { call(() => { s = "a" }); return s }
        export function k(s: string | undefined): () => number { if (s === undefined) { return () => 0 } s = "b"; return () => s.length }
        export const count: number = 0
        """
      When the files are checked
      Then the check reports:
        """
        objects.ts:5:79: error: this function returns a number; this gives it a number or undefined [ts-assign-type]
        objects.ts:6:92: error: this function returns a number; this gives it a number or undefined [ts-assign-type]
        objects.ts:9:83: error: `s` may be undefined: compare it with `undefined` first [ts-assign-type]
        objects.ts:13:77: error: this function returns a string; this gives it a string or undefined [ts-assign-type]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """
