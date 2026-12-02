# Sources:
#   docs/ARCHITECTURE.md (§10.4: routes and links)
# Qt has no router: these are Ljós's own.

@ljos-only @headless
Feature: A router's pages and outlets keep what they had
  A page the router cannot make leaves the page it showed as it was, with
  whatever the user did on it. An outlet is as big as the page it shows,
  unless the layout gave it a size of its own.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Router {
        id: router; objectName: "router"; initial: "/"
        Route { path: "/"; component: Item { objectName: "home" } }
        Route { path: "/failing"; component: Item { objectName: "failing"; required property string missing } }
        Route { path: "/draft"; component: Item { objectName: "draft"; property string text: "" } }
        Route {
          path: "/users"
          component: Item { objectName: "users"; Outlet { objectName: "usersOutlet" } }
          Route { path: ""; component: Item { objectName: "userList"; implicitWidth: 200 } }
        }
        Route {
          path: "/sized"
          component: Item { objectName: "sized"; Outlet { objectName: "sizedOutlet"; implicitWidth: 320 } }
          Route { path: ""; component: Item { objectName: "sizedPage"; implicitWidth: 120; implicitHeight: 40 } }
        }
      }
      """

  Scenario: A page that cannot be made leaves the page shown as it was
    When the method "navigate" of "router" is called with "/draft"
    And the property "text" of "draft" is set to "unsaved"
    And the method "navigate" of "router" is called with "/failing"
    Then the property "location" of "router" is "/draft"
    And the property "text" of "draft" is "unsaved"
    And the object "failing" does not exist

  Scenario: An outlet is as big as its page unless it was given a size
    When the method "navigate" of "router" is called with "/users"
    Then the property "implicitWidth" of "usersOutlet" is 200
    When the method "navigate" of "router" is called with "/sized"
    Then the property "implicitWidth" of "sizedOutlet" is 320
    And the property "implicitHeight" of "sizedOutlet" is 40
