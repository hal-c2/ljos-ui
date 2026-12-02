# Sources:
#   docs/ARCHITECTURE.md (§10.4: routes and links; §19.4 and §19.7: the live inspector)
#   docs/research/10-mcp.md
#   https://doc.qt.io/qt-6/qml-qtquick-textinput.html#echoMode-prop
# The inspector and the router are Ljós's own: Qt has nothing to compare them with.

@ljos-only @headless
Feature: Where a router is never tells an agent a secret
  An application may write what a field that hides its text holds into a
  location: a token in the search, say. `app_routes` masks it there as
  every other tool of the inspector does, in the location, the search,
  the history Back goes through and the text summing them up.

  Scenario: A secret written into a location is masked in what the agent reads
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Item {
        objectName: "root"; width: 300; height: 200
        TextInput {
          id: pw; objectName: "pw"; width: 120; height: 20
          echoMode: TextInput.Password; text: "swordfish"
        }
        Router {
          id: router; objectName: "router"; y: 30; width: 300; height: 170
          initial: "/sign-in?token=" + pw.text
          Route { path: "/sign-in"; component: Item { objectName: "signIn" } }
        }
      }
      """
    And the inspector is connected
    When the agent calls the tool "app_routes"
    Then the answer's "/routers/0/search/token" is "<redacted>"
    And the answer's "/routers/0/location" is "/sign-in?token=<redacted>"
    And the answer's text contains "router at /sign-in?token=<redacted>"
    And the answer does not contain "swordfish"

  Scenario: A secret written as a location writes it is masked too
    A location writes its search the way `URLSearchParams` does: a space
    is `+`. What a field holds is masked however the location wrote it.
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Item {
        objectName: "root"; width: 300; height: 200
        TextInput {
          objectName: "pw"; width: 120; height: 20
          echoMode: TextInput.Password; text: "blue bird"
        }
        Router {
          objectName: "router"; y: 30; width: 300; height: 170
          initial: "/sign-in?token=" + encodeURIComponent("blue bird")
          Route { path: "/sign-in"; component: Item { objectName: "signIn" } }
        }
      }
      """
    And the inspector is connected
    When the agent calls the tool "app_routes"
    Then the answer's "/routers/0/search/token" is "<redacted>"
    And the answer's "/routers/0/location" is "/sign-in?token=<redacted>"
    And the answer's "/routers/0/history/0" is "/sign-in?token=<redacted>"
    And the answer does not contain "blue+bird"
    And the answer does not contain "blue%20bird"
    And the answer does not contain "blue bird"

  Scenario: The history keeps a secret masked after the inspector forgets it
    The inspector keeps a bounded book of the secrets it has seen and
    forgets the oldest once a field holds more than it keeps. The router
    keeps its history longer: a location Back goes through stays masked.
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Item {
        objectName: "root"; width: 300; height: 200
        TextInput {
          objectName: "pw"; width: 120; height: 20
          echoMode: TextInput.Password; text: "swordfish"
        }
        Router {
          objectName: "router"; y: 30; width: 300; height: 170
          initial: "/sign-in?token=swordfish"
          Route { path: "/sign-in"; component: Item { objectName: "signIn" } }
          Route { path: "/home"; component: Item { objectName: "home" } }
        }
      }
      """
    And the inspector is connected with the capabilities "inspect, input, eval"
    And the agent has requested a snapshot
    When the agent calls the tool "app_navigate" with:
      """json
      {"to": "/home"}
      """
    And the agent calls the tool "app_eval" with:
      """json
      {"target": "#pw", "source": "text = 'x'.repeat(1100000), 0"}
      """
    And the agent calls the tool "app_routes"
    Then the answer's "/routers/0/history/0" is "/sign-in?token=<redacted>"
    And the answer does not contain "swordfish"
