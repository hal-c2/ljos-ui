# Sources:
#   docs/ARCHITECTURE.md (§10.4: routes and links)
#   https://tanstack.com/router/latest/docs/framework/react/guide/search-params (ideas only)
#   https://url.spec.whatwg.org/#urlsearchparams
#   docs/DIALECT.md (§4.4: TypeScript modules)
# Qt has no router: these are Ljós's own.

@ljos-only @headless
Feature: A route's parameters and search are made typed by its scripts
  A route may give a function that makes its parameters what the page
  wants (`parseParams`), and one that makes the search of a location, the
  part after `?`, into typed state (`validateSearch`). Both are plain
  TypeScript, checked as any module is. A page is given the search as its
  required property `search`. A function that throws refuses the
  location: the router stays where it was and says why in `error`.

  Background:
    Given the file "routes.ts":
      """ts
      export interface UserParams { id: number }
      export interface ListSearch { page: number; sort: "name" | "date" }
      export function userParams(raw: { id: string }): UserParams {
        const id = Number(raw.id)
        if (!Number.isInteger(id)) { throw new Error(`not a user: ${raw.id}`) }
        return { id }
      }
      export function listSearch(raw: Record<string, string>): ListSearch {
        const page = raw.page === undefined ? 1 : Number(raw.page)
        return { page, sort: raw.sort === "date" ? "date" : "name" }
      }
      """
    And the QML:
      """qml
      import QtQuick
      import Ljos
      import "routes.ts" as R
      Router {
        id: router; objectName: "router"; initial: "/list"
        function goSecond() { router.navigate("/list", { search: { page: 2, sort: "date" } }) }
        function goUser() { router.navigate("/users/:id", { params: { id: 9 } }) }
        function goRepeated() { router.navigate("/list?page=1&tag=a&page=3&tag=b", { search: { page: 2 } }) }
        Route {
          path: "/list"; validateSearch: R.listSearch
          component: Item {
            objectName: "list"; required property var search; property int page: search.page; property string sort: search.sort
            Link { objectName: "byName"; to: "/list"; search: ({ sort: "name" }) }
            Link { objectName: "byDate"; to: "/list"; search: ({ sort: "date" }) }
          }
        }
        Route {
          path: "/plain"; validateSearch: R.listSearch
          component: Item { objectName: "plain"; property int page: search.page }
        }
        Route {
          path: "/users/:id"; parseParams: R.userParams
          component: Item { objectName: "user"; required property int id; property int next: id + 1 }
        }
      }
      """

  Scenario: The search is given to the page as its scripts made it
    When the method "navigate" of "router" is called with "/list?page=3&sort=date"
    Then the property "page" of "list" is 3
    And the property "sort" of "list" is "date"

  Scenario: A search with nothing in it is made as the script says
    Then the property "page" of "list" is 1
    And the property "sort" of "list" is "name"

  Scenario: A link is active only where the router's search is the one it gives
    Then the property "active" of "byName" is true
    And the property "active" of "byDate" is false
    When the method "goSecond" of "router" is called
    Then the property "active" of "byName" is false
    And the property "active" of "byDate" is true

  Scenario: A search given as an object is written into the location
    When the method "goSecond" of "router" is called
    Then the property "location" of "router" is "/list?page=2&sort=date"
    And the property "page" of "list" is 2

  Scenario: A search given as an object takes the place of every pair of a name it gives
    When the method "goRepeated" of "router" is called
    Then the property "location" of "router" is "/list?page=2&tag=a&tag=b"
    And the property "page" of "list" is 2

  Scenario: A page that finds the search in its context is given the new one
    When the method "navigate" of "router" is called with "/plain?page=2"
    And the property "objectName" of "plain" is set to "keptPlain"
    And the method "navigate" of "router" is called with "/plain?page=5"
    Then the property "page" of "keptPlain" is 5

  Scenario: Parsed parameters reach the page typed
    When the method "navigate" of "router" is called with "/users/41"
    Then the property "next" of "user" is 42

  Scenario: A path with parameters is filled from the ones given
    When the method "goUser" of "router" is called
    Then the property "location" of "router" is "/users/9"

  Scenario: Parameters the script refuses keep the router where it was
    When the method "navigate" of "router" is called with "/users/ada"
    Then the property "location" of "router" is "/list"
    And the object "list" exists
    And the property "error" of "router" is "not a user: ada"
    And the log has a warning matching "not a user: ada"
