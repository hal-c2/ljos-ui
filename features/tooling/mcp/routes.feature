# Sources:
#   docs/ARCHITECTURE.md (§10.4: routes and links; §19.4: the live inspector)
#   docs/research/10-mcp.md
# The inspector and the router are Ljós's own: Qt has nothing to compare them with.

@ljos-only @headless
Feature: An agent reads where the router is and sends it somewhere
  `app_routes` tells an agent each router's location, the route it shows,
  its parameters and search, whether it is loading, its error, the
  locations Back goes through and the routes it has. `app_navigate` sends
  a router to a location the way a link does: through its guards and
  loaders, into its history, so the system's Back comes back from it.
  It needs the capability `input`, as a click does.

  Background:
    Given the file "slow.ts":
      """ts
      export function never(): Promise<string> { return new Promise<string>(() => {}) }
      """
    And the QML:
      """qml
      import QtQuick
      import Ljos
      import "slow.ts" as S
      Router {
        objectName: "router"; initial: "/"; scheme: "demo"
        Route { path: "/slow"; load: S.never; component: Item { objectName: "slow" } }
        Route { path: "/"; component: Item { objectName: "home" } }
        Route { path: "/users/:id"; component: Item { objectName: "user"; required property string id } }
      }
      """
    And the inspector is connected with the capabilities "inspect, input"
    And the agent has requested a snapshot

  Scenario: The agent reads where the router is
    When the agent calls the tool "app_routes"
    Then the answer's "/routers/0/location" is "/"
    And the answer's "/routers/0/pattern" is "/"
    And the answer's "/routers/0/routes" has 3 entries

  Scenario: The agent sends the router to a location
    When the agent calls the tool "app_navigate" with:
      """json
      {"to": "/users/3?tab=posts"}
      """
    Then the answer's "/location" is "/users/3?tab=posts"
    And the property "id" of "user" is "3"
    When the agent calls the tool "app_routes"
    Then the answer's "/routers/0/params/id" is "3"
    And the answer's "/routers/0/search/tab" is "posts"
    And the answer's "/routers/0/history" has 2 entries

  Scenario: The agent may give a link from outside
    When the agent calls the tool "app_navigate" with:
      """json
      {"to": "demo://users/8"}
      """
    Then the answer's "/location" is "/users/8"

  Scenario: The system's Back comes back from where the agent sent it
    When the agent calls the tool "app_navigate" with:
      """json
      {"to": "/users/3"}
      """
    And the user presses the system's Back
    Then the property "location" of "router" is "/"

  Scenario: A link no router takes is an error the agent is told
    When the agent calls the tool "app_navigate" with:
      """json
      {"to": "https://elsewhere.org/"}
      """
    Then the agent is refused with "not_found"
    And the refusal mentions "no router takes"

  Scenario: A location the router refuses is told apart from one no router takes
    When the agent calls the tool "app_navigate" with:
      """json
      {"to": "/nowhere"}
      """
    Then the agent is refused with "not_actionable"
    And the refusal mentions "no route matches /nowhere"

  Scenario: A location that waits for its data is not refused for one refused before
    When the agent calls the tool "app_navigate" with:
      """json
      {"to": "/nowhere"}
      """
    And the agent calls the tool "app_navigate" with:
      """json
      {"to": "/slow"}
      """
    Then the answer's "/location" is "/"
    And the answer's "/loading" is true

  Scenario: An empty target is a malformed argument
    When the agent calls the tool "app_navigate" with:
      """json
      {"to": "  "}
      """
    Then the agent is refused with "invalid_argument"
    And the refusal mentions "`to` is a location or a link"
