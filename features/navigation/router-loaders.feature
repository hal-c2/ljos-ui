# Sources:
#   docs/ARCHITECTURE.md (§10.4: routes and links)
#   https://tanstack.com/router/latest/docs/framework/react/guide/data-loading (ideas only)
#   https://tanstack.com/router/latest/docs/framework/react/guide/authenticated-routes (ideas only)
#   https://tc39.es/ecma262/#sec-promise-objects
# Qt has no router: these are Ljós's own.

@ljos-only @headless
Feature: A route's loader and guard run before it shows
  A route may give a `load` function, which gets the route's parameters,
  search and location and gives the route's data or a promise of it. The
  route shows once the data is there, and its page is given it as its
  required property `loaderData`; until then the router shows where it was, and
  `loading` is true. A `beforeLoad` function runs first and may send the
  router somewhere else by giving a location. A newer navigation wins
  over one still loading. Nothing waits on a timer: a pending loader
  costs nothing until its promise settles.

  Background:
    Given the file "routes.ts":
      """ts
      export interface User { name: string }
      let finish: ((user: User) => void) | undefined
      let fail: ((why: unknown) => void) | undefined
      let signedIn = false
      export function loadUser(ctx: { params: { id: string } }): Promise<User> {
        return new Promise<User>((resolve, reject) => { finish = resolve; fail = reject })
      }
      export function arrive(name: string): void { if (finish !== undefined) { finish({ name }) } }
      export function refuse(why: string): void { if (fail !== undefined) { fail(new Error(why)) } }
      export function signIn(): void { signedIn = true }
      export function mustSignIn(ctx: { location: string }): string | undefined {
        return signedIn ? undefined : `/login?next=${encodeURIComponent(ctx.location)}`
      }
      export function loop(ctx: { location: string }): string { return ctx.location }
      """
    And the QML:
      """qml
      import QtQuick
      import Ljos
      import "routes.ts" as R
      Router {
        id: router; objectName: "router"; initial: "/"
        function arrive(name: string) { R.arrive(name) }
        function refuse(why: string) { R.refuse(why) }
        function signIn() { R.signIn() }
        Route { path: "/"; component: Item { objectName: "home" } }
        Route { path: "/about"; component: Item { objectName: "about" } }
        Route { path: "/login"; component: Item { objectName: "login" } }
        Route { path: "/settings"; beforeLoad: R.mustSignIn; component: Item { objectName: "settings" } }
        Route { path: "/loop"; beforeLoad: R.loop; component: Item { objectName: "loop" } }
        Route {
          path: "/users/:id"; load: R.loadUser
          component: Item { objectName: "user"; required property var loaderData; property string name: loaderData.name }
        }
      }
      """

  Scenario: A route waits for its data before it shows
    When the method "navigate" of "router" is called with "/users/1"
    Then the property "loading" of "router" is true
    And the object "home" exists
    And the object "user" does not exist
    And the property "location" of "router" is "/"

  Scenario: The page is given the data its loader gave
    When the method "navigate" of "router" is called with "/users/1"
    And the method "arrive" of "router" is called with "Ada"
    Then the property "loading" of "router" is false
    And the property "name" of "user" is "Ada"
    And the property "location" of "router" is "/users/1"

  Scenario: A newer navigation wins over one still loading
    When the method "navigate" of "router" is called with "/users/1"
    And the method "navigate" of "router" is called with "/about"
    And the method "arrive" of "router" is called with "Ada"
    Then the object "about" exists
    And the object "user" does not exist
    And the property "loading" of "router" is false

  Scenario: A loader that fails keeps the router where it was
    When the method "navigate" of "router" is called with "/users/1"
    And the method "refuse" of "router" is called with "offline"
    Then the property "location" of "router" is "/"
    And the property "loading" of "router" is false
    And the property "error" of "router" is "offline"

  Scenario: A guard sends the router somewhere else
    When the method "navigate" of "router" is called with "/settings"
    Then the property "location" of "router" is "/login?next=%2Fsettings"
    And the object "login" exists

  Scenario: A guard that lets the location through shows it
    When the method "signIn" of "router" is called
    And the method "navigate" of "router" is called with "/settings"
    Then the object "settings" exists

  Scenario: Redirects that never end are stopped
    When the method "navigate" of "router" is called with "/loop"
    Then the property "location" of "router" is "/"
    And the property "error" of "router" is "too many redirects from /loop"
