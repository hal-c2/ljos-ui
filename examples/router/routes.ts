// The router's logic: typed parameters and search, a loader and a guard.
// The tree of routes is in main.qml.

export interface Person { id: number; name: string; role: string }
export interface PersonParams { id: number }
export interface ListSearch { sort: "name" | "role" }

const people: Person[] = [
  { id: 1, name: "Ada Lovelace", role: "Analyst" },
  { id: 2, name: "Grace Hopper", role: "Compiler writer" },
  { id: 3, name: "Katherine Johnson", role: "Navigator" },
]

let signedIn = false

export function personParams(raw: { id: string }): PersonParams {
  const id = Number(raw.id)
  if (!Number.isInteger(id)) {
    throw new Error(`not a person: ${raw.id}`)
  }
  return { id }
}

export function listSearch(raw: Record<string, string>): ListSearch {
  return { sort: raw.sort === "role" ? "role" : "name" }
}

export function sorted(search: ListSearch): Person[] {
  return people.slice().sort((a, b) => search.sort === "role"
    ? a.role.localeCompare(b.role)
    : a.name.localeCompare(b.name))
}

// Resolves at once: a real application would fetch here, and the router
// keeps showing the page it is on until the promise settles.
export function loadPerson(ctx: { params: { id: number } }): Promise<Person> {
  return new Promise<Person>((resolve, reject) => {
    const found = people.find(p => p.id === ctx.params.id)
    if (found === undefined) {
      reject(new Error(`nobody has the id ${ctx.params.id}`))
    } else {
      resolve(found)
    }
  })
}

export function mustSignIn(ctx: { location: string }): string | undefined {
  return signedIn ? undefined : `/sign-in?next=${encodeURIComponent(ctx.location)}`
}

export function signIn(): void {
  signedIn = true
}
