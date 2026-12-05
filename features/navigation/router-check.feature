# Sources:
#   docs/ARCHITECTURE.md (§10.4: routes and links; §19.3: `ljos check`)
#   docs/DIALECT.md (§5: the checker)
#   https://tanstack.com/router/latest/docs/framework/react/guide/type-safety (ideas only)
# A reported column counts the characters of the line as it is in the file, and a file given here is
# written with the eight spaces it is indented by: the first visible column is 9.
# Qt has no router: these are Ljós's own.

@ljos-only @headless
Feature: The checker holds links to the routes there are
  `ljos check` reads every `Route` the checked files declare and knows the
  locations they match. A `Link`'s `to` or a `navigate` call's location
  written as a string that no route matches is an error, and so is a path
  with parameters given other parameters than it names. Such a file does
  not load. What is computed while the application runs is left to the
  router, which shows its catch-all route or refuses the location.

  Background:
    Given the file "Routes.qml":
      """qml
      import QtQuick
      import Ljos
      Router {
        id: router
        Route { path: "/"; component: Item {} }
        Route {
          path: "/users"; component: Item { Outlet {} }
          Route { path: ":id"; component: Item {} }
        }
      }
      """

  Scenario: Links to routes there are pass
    Given the file "Main.qml":
      """qml
      import QtQuick
      import Ljos
      Item {
        Link { to: "/users/7" }
        Link { to: "/users/:id"; params: ({ id: 7 }) }
        Link { to: "/users?page=2" }
        function go(r: Router) { r.navigate("/users/:id", { params: { id: 1 } }) }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Routes.qml: hint: nothing reaches this file from Main [unreached-file]
      2 files, 0 errors, 0 warnings
      """

  Scenario: A link to a route there is not is an error
    Given the file "Main.qml":
      """qml
      import QtQuick
      import Ljos
      Item {
        Link { to: "/user/7" }
        function go(r: Router) { r.navigate("/setings") }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:4:20: error: No route matches "/user/7"; the routes are /, /users, /users/:id [unknown-route]
      Main.qml:5:45: error: No route matches "/setings"; the routes are /, /users, /users/:id [unknown-route]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  Scenario: A path given other parameters than it names is an error
    Given the file "Main.qml":
      """qml
      import QtQuick
      import Ljos
      Item {
        Link { to: "/users/:id" }
        Link { to: "/users/:id"; params: ({ name: "ada" }) }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:4:20: error: "/users/:id" needs the parameter id [route-params]
      Main.qml:5:42: error: "/users/:id" needs the parameter id and has no parameter name [route-params]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  Scenario: Options held in a variable are the router's to check
    Given the file "Main.qml":
      """qml
      import QtQuick
      import Ljos
      Item {
        function go(r: Router) {
          const options = { params: { id: "7" } }
          r.navigate("/users/:id", options)
          r.navigate("/users/:id", { replace: true, ...options })
          r.navigate("/users/:id", { replace: true })
        }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:8:22: error: "/users/:id" needs the parameter id [route-params]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: A name is a router only where it means one
    Given the file "Main.qml":
      """qml
      import QtQuick
      import Ljos
      Item {
        Router { id: nav }
        function go(r: Router) { r.navigate("/setings"); nav.navigate("/user") }
        function share(r: { navigate: (to: string) => void }) { r.navigate("/external") }
        function away() {
          nav.navigate("/elsewhere")
          const nav = { navigate: (to: string) => to }
        }
        function later() { if (true) { var nav = { navigate: (to: string) => to } } nav.navigate("/later") }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:5:45: error: No route matches "/setings"; the routes are /, /users, /users/:id [unknown-route]
      Main.qml:5:71: error: No route matches "/user"; the routes are /, /users, /users/:id [unknown-route]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  Scenario: The rest a `*` matches may be given as splat, or left out
    Given the file "Files.qml":
      """qml
      import QtQuick
      import Ljos
      Router {
        Route { path: "/files/:root/*"; component: Item {} }
      }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      import Ljos
      Item {
        Link { to: "/files/:root/*"; params: ({ root: "home", splat: "a/b.txt" }) }
        Link { to: "/files/:root/*"; params: ({ root: "home" }) }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Files.qml: hint: nothing reaches this file from Main [unreached-file]
      Routes.qml: hint: nothing reaches this file from Main [unreached-file]
      3 files, 0 errors, 0 warnings
      """

  Scenario: A location computed while the application runs is not checked
    Given the file "Main.qml":
      """qml
      import QtQuick
      import Ljos
      Item {
        property string where: "/nowhere"
        property string key: "id"
        Link { to: where }
        Link { to: "/users/:id"; params: ({ [key]: 7 }) }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Routes.qml: hint: nothing reaches this file from Main [unreached-file]
      2 files, 0 errors, 0 warnings
      """
