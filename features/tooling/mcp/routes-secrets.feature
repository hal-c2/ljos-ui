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
