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
  the history Back goes through and the text summing them up, and
  `app_navigate` masks where it sent the router, and why the router
  refused to go, the same way, in a batch too.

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
    forgets the oldest once the fields hold more than it keeps: forty
    long ones fill it after the field lets the secret go, and a line
    saying the secret is no longer masked. The router keeps its history
    longer: a location Back goes through stays masked.
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Item {
        objectName: "root"; width: 300; height: 200
        property bool long: false
        TextInput {
          objectName: "pw"; width: 120; height: 20; echoMode: TextInput.Password
          text: parent.long ? "" : "swordfish"
        }
        Repeater {
          model: parent.long ? 40 : 0
          TextInput { echoMode: TextInput.Password; visible: false; text: index + "x".repeat(30000) }
        }
        Router {
          objectName: "router"; y: 30; width: 300; height: 170
          initial: "/sign-in?token=swordfish"
          Route { path: "/sign-in"; component: Item { objectName: "signIn" } }
          Route { path: "/home"; component: Item { objectName: "home" } }
        }
      }
      """
    And the inspector is connected with the capabilities "inspect, input, mutate, eval"
    And the agent has requested a snapshot
    When the agent calls the tool "app_navigate" with:
      """json
      {"to": "/home"}
      """
    And the agent calls the tool "app_set_property" with:
      """json
      {"target": "#root", "property": "long", "value": true}
      """
    And the agent calls the tool "app_eval" with:
      """json
      {"target": "#root", "source": "console.log('forgotten: ' + 'sword' + 'fish'), 0"}
      """
    And the agent calls the tool "app_logs"
    Then the answer's text contains "forgotten: swordfish"
    When the agent calls the tool "app_routes"
    Then the answer's "/routers/0/history/0" is "/sign-in?token=<redacted>"
    And the answer does not contain "swordfish"

  Scenario: Two secret names in a search are both kept, masked
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Item {
        objectName: "root"; width: 300; height: 200
        TextInput {
          objectName: "a"; width: 120; height: 20
          echoMode: TextInput.Password; text: "swordfish"
        }
        TextInput {
          objectName: "b"; y: 20; width: 120; height: 20
          echoMode: TextInput.Password; text: "marlin"
        }
        Router {
          objectName: "router"; y: 40; width: 300; height: 160
          initial: "/sign-in?swordfish=1&marlin=2"
          Route { path: "/sign-in"; component: Item { objectName: "signIn" } }
        }
      }
      """
    And the inspector is connected
    When the agent calls the tool "app_routes"
    Then the answer's "/routers/0/search" has 2 entries
    And the answer does not contain "swordfish"
    And the answer does not contain "marlin"

  Scenario: Where the agent sent the router is masked after the field lets the secret go
    Given the file "guard.ts":
      """ts
      export function toSignIn(): string { return "/sign-in?token=swordfish" }
      """
    And the QML:
      """qml
      import QtQuick
      import Ljos
      import "guard.ts" as G
      Item {
        objectName: "root"; width: 300; height: 200
        TextInput {
          objectName: "pw"; width: 120; height: 20
          echoMode: TextInput.Password; text: "swordfish"
        }
        Router {
          objectName: "router"; y: 30; width: 300; height: 170
          initial: "/"
          Route { path: "/"; component: Item { objectName: "home" } }
          Route { path: "/go"; beforeLoad: G.toSignIn; component: Item { objectName: "go" } }
          Route { path: "/sign-in"; component: Item { objectName: "signIn" } }
        }
      }
      """
    And the inspector is connected with the capabilities "inspect, input, mutate"
    And the agent has requested a snapshot
    When the agent calls the tool "app_set_property" with:
      """json
      {"target": "#pw", "property": "text", "value": ""}
      """
    And the agent calls the tool "app_navigate" with:
      """json
      {"to": "/go"}
      """
    Then the answer's "/location" is "/sign-in?token=<redacted>"
    And the answer does not contain "swordfish"

  Scenario: Why the router refused where the agent sent it is masked after the field lets the secret go
    A guard's throw is what the agent is told when the router refuses,
    and it may say what no field holds any more.
    Given the file "guard.ts":
      """ts
      export function refuse(): void { throw new Error("token swordfish has run out") }
      """
    And the QML:
      """qml
      import QtQuick
      import Ljos
      import "guard.ts" as G
      Item {
        objectName: "root"; width: 300; height: 200
        TextInput {
          objectName: "pw"; width: 120; height: 20
          echoMode: TextInput.Password; text: "swordfish"
        }
        Router {
          objectName: "router"; y: 30; width: 300; height: 170
          initial: "/"
          Route { path: "/"; component: Item { objectName: "home" } }
          Route { path: "/go"; beforeLoad: G.refuse; component: Item { objectName: "go" } }
        }
      }
      """
    And the inspector is connected with the capabilities "inspect, input, mutate"
    And the agent has requested a snapshot
    When the agent calls the tool "app_set_property" with:
      """json
      {"target": "#pw", "property": "text", "value": ""}
      """
    And the agent calls the tool "app_navigate" with:
      """json
      {"to": "/go"}
      """
    Then the agent is refused with "not_actionable"
    And the refusal mentions "token <redacted> has run out"
    And the answer does not contain "swordfish"

  Scenario: A refusal quoting a location Back goes through keeps it masked after the inspector forgets the secret
    The field lets the secret go and forty long fields fill the
    inspector's book, so it forgets it, and a line saying it is no longer
    masked: only what the router's strings were masked as is left.
    Given the file "guard.ts":
      """ts
      export function refuse(): void { throw new Error("start again from /sign-in?token=swordfish") }
      """
    And the QML:
      """qml
      import QtQuick
      import Ljos
      import "guard.ts" as G
      Item {
        objectName: "root"; width: 300; height: 200
        property bool long: false
        TextInput {
          objectName: "pw"; width: 120; height: 20; echoMode: TextInput.Password
          text: parent.long ? "" : "swordfish"
        }
        Repeater {
          model: parent.long ? 40 : 0
          TextInput { echoMode: TextInput.Password; visible: false; text: index + "x".repeat(30000) }
        }
        Router {
          objectName: "router"; y: 30; width: 300; height: 170
          initial: "/sign-in?token=swordfish"
          Route { path: "/sign-in"; component: Item { objectName: "signIn" } }
          Route { path: "/go"; beforeLoad: G.refuse; component: Item { objectName: "go" } }
        }
      }
      """
    And the inspector is connected with the capabilities "inspect, input, mutate, eval"
    And the agent has requested a snapshot
    When the agent calls the tool "app_set_property" with:
      """json
      {"target": "#root", "property": "long", "value": true}
      """
    And the agent calls the tool "app_eval" with:
      """json
      {"target": "#root", "source": "console.log('forgotten: ' + 'sword' + 'fish'), 0"}
      """
    And the agent calls the tool "app_logs"
    Then the answer's text contains "forgotten: swordfish"
    When the agent calls the tool "app_navigate" with:
      """json
      {"to": "/go"}
      """
    Then the agent is refused with "not_actionable"
    And the refusal mentions "start again from /sign-in?token=<redacted>"
    And the answer does not contain "swordfish"

  Scenario: A refusal quoting a location Back goes through stays masked after a later secret is learned
    Forty long fields fill the inspector's book, so it forgets the first
    secret. The router keeps why it refused; a field then holds another
    secret the refusal says, and both stay masked in it.
    Given the file "guard.ts":
      """ts
      export function refuse(): void { throw new Error("start again from /sign-in?token=swordfish, ask marlin") }
      """
    And the QML:
      """qml
      import QtQuick
      import Ljos
      import "guard.ts" as G
      Item {
        objectName: "root"; width: 300; height: 200
        property bool long: false
        TextInput {
          objectName: "pw"; width: 120; height: 20; echoMode: TextInput.Password
          text: parent.long ? "" : "swordfish"
        }
        Repeater {
          model: parent.long ? 40 : 0
          TextInput { echoMode: TextInput.Password; visible: false; text: index + "x".repeat(30000) }
        }
        TextInput { objectName: "pin"; y: 20; width: 120; height: 20; echoMode: TextInput.Password }
        Router {
          objectName: "router"; y: 40; width: 300; height: 160
          initial: "/sign-in?token=swordfish"
          Route { path: "/sign-in"; component: Item { objectName: "signIn" } }
          Route { path: "/go"; beforeLoad: G.refuse; component: Item { objectName: "go" } }
        }
      }
      """
    And the inspector is connected with the capabilities "inspect, input, mutate"
    And the agent has requested a snapshot
    When the agent calls the tool "app_set_property" with:
      """json
      {"target": "#root", "property": "long", "value": true}
      """
    And the agent calls the tool "app_navigate" with:
      """json
      {"to": "/go"}
      """
    And the agent calls the tool "app_set_property" with:
      """json
      {"target": "#pin", "property": "text", "value": "marlin"}
      """
    And the agent calls the tool "app_routes"
    Then the answer's text contains "start again from /sign-in?token=<redacted>, ask <redacted>"
    And the answer does not contain "swordfish"
    And the answer does not contain "marlin"

  Scenario: A secret a field held only between the steps of a batch is masked in where the router went
    A step of a batch fills the field, the next sends the router where it
    writes the secret, and a last one clears the field: the field held it
    neither before the batch nor after it.
    Given the file "guard.ts":
      """ts
      export function toSignIn(): string { return "/sign-in?token=swordfish" }
      """
    And the QML:
      """qml
      import QtQuick
      import Ljos
      import "guard.ts" as G
      Item {
        objectName: "root"; width: 300; height: 200
        TextInput {
          objectName: "pw"; width: 120; height: 20
          echoMode: TextInput.Password
        }
        Router {
          objectName: "router"; y: 30; width: 300; height: 170
          initial: "/"
          Route { path: "/"; component: Item { objectName: "home" } }
          Route { path: "/go"; beforeLoad: G.toSignIn; component: Item { objectName: "go" } }
          Route { path: "/sign-in"; component: Item { objectName: "signIn" } }
        }
      }
      """
    And the inspector is connected with the capabilities "inspect, input, mutate"
    And the agent has requested a snapshot
    When the agent calls the tool "app_batch" with:
      """json
      {"steps": [
        {"tool": "app_set_property", "args": {"target": "#pw", "property": "text", "value": "swordfish"}},
        {"tool": "app_navigate", "args": {"to": "/go"}},
        {"tool": "app_set_property", "args": {"target": "#pw", "property": "text", "value": ""}}
      ]}
      """
    Then the answer's "/completed" is 3
    And the answer's "/steps/1/result/location" is "/sign-in?token=<redacted>"
    And the answer does not contain "swordfish"

  Scenario: A secret a field held only during a batch stays masked in the router's history
    Given the file "guard.ts":
      """ts
      export function toSignIn(): string { return "/sign-in?token=swordfish" }
      """
    And the QML:
      """qml
      import QtQuick
      import Ljos
      import "guard.ts" as G
      Item {
        objectName: "root"; width: 300; height: 200
        TextInput {
          objectName: "pw"; width: 120; height: 20
          echoMode: TextInput.Password
        }
        Router {
          objectName: "router"; y: 30; width: 300; height: 170
          initial: "/"
          Route { path: "/"; component: Item { objectName: "home" } }
          Route { path: "/go"; beforeLoad: G.toSignIn; component: Item { objectName: "go" } }
          Route { path: "/sign-in"; component: Item { objectName: "signIn" } }
        }
      }
      """
    And the inspector is connected with the capabilities "inspect, input, mutate"
    And the agent has requested a snapshot
    When the agent calls the tool "app_batch" with:
      """json
      {"steps": [
        {"tool": "app_set_property", "args": {"target": "#pw", "property": "text", "value": "swordfish"}},
        {"tool": "app_navigate", "args": {"to": "/go"}},
        {"tool": "app_set_property", "args": {"target": "#pw", "property": "text", "value": ""}}
      ]}
      """
    And the agent calls the tool "app_routes"
    Then the answer's "/routers/0/location" is "/sign-in?token=<redacted>"
    And the answer does not contain "swordfish"
