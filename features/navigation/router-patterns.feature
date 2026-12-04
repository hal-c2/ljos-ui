# Sources:
#   docs/ARCHITECTURE.md (§10.4: routes and links)
#   https://urlpattern.spec.whatwg.org/ (the `:name` and `*` of a path)
# Qt has no router: these are Ljós's own.

@ljos-only @headless
Feature: A route's path names each parameter once and reads back as written
  A `*` gives the rest of the path to the page as its parameter `splat`,
  so a route whose path, or a path above it, already has a `:splat` would
  name one parameter twice: such a route is refused, as any path naming a
  parameter twice is. A segment that is a literal `:` or `*`, written
  escaped, is told back escaped in the router's `pattern`, so the text
  never reads as a parameter or a `*`.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Router {
        id: router; objectName: "router"; initial: "/"
        Route { path: "/"; component: Item { objectName: "home" } }
        Route { path: "/groups/:splat/*"; component: Item { objectName: "group" } }
        Route {
          path: "/teams/:splat"; component: Item { objectName: "team"; Outlet {} }
          Route { path: "*"; component: Item { objectName: "member" } }
        }
        Route { path: "/docs/%3Aid"; component: Item { objectName: "colon" } }
        Route { path: "/docs/%2A"; component: Item { objectName: "star" } }
        Route { path: "*"; component: Item { objectName: "notFound" } }
      }
      """

  Scenario: A star is refused in a path with a parameter named splat
    When the method "navigate" of "router" is called with "/groups/team/a/b"
    Then the object "notFound" exists
    And the object "group" does not exist
    And the log has a warning matching "/groups/:splat/\*.*the parameter splat is named twice"

  Scenario: A star is refused below a route with a parameter named splat
    When the method "navigate" of "router" is called with "/teams/blue/a/b"
    Then the object "notFound" exists
    And the object "member" does not exist
    And the log has a warning matching "the parameter splat is named twice"

  Scenario: A literal colon is told back escaped
    When the method "navigate" of "router" is called with "/docs/%3Aid"
    Then the object "colon" exists
    And the property "pattern" of "router" is "/docs/%3Aid"

  Scenario: A literal star is told back escaped
    When the method "navigate" of "router" is called with "/docs/%2A"
    Then the object "star" exists
    And the property "pattern" of "router" is "/docs/%2A"
