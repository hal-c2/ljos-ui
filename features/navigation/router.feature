# Sources:
#   docs/ARCHITECTURE.md (§10.4: routes and links)
#   https://tanstack.com/router/latest/docs/framework/react/routing/route-trees (ideas only)
#   https://urlpattern.spec.whatwg.org/ (the `:name` and `*` of a path)
#   https://url.spec.whatwg.org/#urlsearchparams
# Qt has no router: these are Ljós's own.

@ljos-only @headless
Feature: A router shows the route a location matches
  A `Router` holds a tree of `Route`s, each a part of a path and the
  component shown for it. The router shows the deepest route the location
  matches, inside the routes above it: a route with routes of its own is
  a layout, and its page shows the one below it where it has an `Outlet`.
  A part of a path written `:name` is a parameter, and the page is given
  it as its required property of that name. A route with an empty path is
  what its parent shows with nothing after it.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Router {
        id: router; objectName: "router"; initial: "/"
        property int arrived: 0
        onNavigated: arrived += 1
        Route { path: "/"; component: Item { objectName: "home" } }
        Route { path: "/broken" }
        Route { path: "/failing"; component: Item { objectName: "failing"; required property string missing } }
        Route {
          path: "/users"
          component: Item { objectName: "users"; Outlet { objectName: "usersOutlet" } }
          Route { path: ""; component: Item { objectName: "userList" } }
          Route {
            path: ":id"
            component: Item {
              objectName: "user"; required property string id; property string shown: id
              property string within: parent ? parent.objectName : ""
            }
          }
        }
        Route { path: "/files/*"; component: Item { objectName: "file"; required property string splat } }
        Route { path: "*"; component: Item { objectName: "notFound" } }
      }
      """

  Scenario: The router starts at its initial location
    Then the property "location" of "router" is "/"
    And the object "home" exists

  Scenario: A location shows the route it matches
    When the method "navigate" of "router" is called with "/users/42"
    Then the property "location" of "router" is "/users/42"
    And the object "home" does not exist
    And the property "shown" of "user" is "42"

  Scenario: A layout shows the route below it in its outlet
    When the method "navigate" of "router" is called with "/users/42"
    Then the object "users" exists
    And the object "user" exists
    And the property "within" of "user" is "usersOutlet"
    And the object "userList" does not exist

  Scenario: A route with an empty path is what its parent shows alone
    When the method "navigate" of "router" is called with "/users"
    Then the object "users" exists
    And the object "userList" exists

  Scenario: Going between two children of a layout keeps the layout
    When the method "navigate" of "router" is called with "/users/1"
    And the property "objectName" of "users" is set to "keptUsers"
    And the method "navigate" of "router" is called with "/users/2"
    Then the object "keptUsers" exists
    And the property "shown" of "user" is "2"

  Scenario: A star at the end of a path takes the rest of it
    When the method "navigate" of "router" is called with "/files/a/b.txt"
    Then the property "splat" of "file" is "a/b.txt"

  Scenario: A location no route matches shows the catch-all route
    When the method "navigate" of "router" is called with "/nowhere"
    Then the object "notFound" exists
    And the property "location" of "router" is "/nowhere"

  Scenario: An escaped parameter is given to the page as it was meant
    When the method "navigate" of "router" is called with "/users/ada%20lovelace"
    Then the property "shown" of "user" is "ada lovelace"

  Scenario: The router says which route it shows
    When the method "navigate" of "router" is called with "/users/7?tab=posts"
    Then the property "path" of "router" is "/users/7"
    And the property "pattern" of "router" is "/users/:id"

  Scenario: A route with nothing to show refuses the location
    When the method "navigate" of "router" is called with "/users/1"
    And the property "arrived" of "router" is set to 0
    And the method "navigate" of "router" is called with "/broken"
    Then the property "location" of "router" is "/users/1"
    And the property "shown" of "user" is "1"
    And the property "error" of "router" is "the route /broken has no component"
    And the property "arrived" of "router" is 0

  Scenario: A page that cannot be made leaves the router where it was
    When the method "navigate" of "router" is called with "/users/1"
    And the property "arrived" of "router" is set to 0
    And the method "navigate" of "router" is called with "/failing"
    Then the property "location" of "router" is "/users/1"
    And the object "user" exists
    And the object "failing" does not exist
    And the property "arrived" of "router" is 0
    And the property "canGoBack" of "router" is true
    When the method "back" of "router" is called
    Then the property "location" of "router" is "/"
