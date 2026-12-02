# Sources:
#   docs/ARCHITECTURE.md (§10.4: routes and links)
#   https://specifications.freedesktop.org/desktop-entry-spec/latest/ (x-scheme-handler)
# Qt has no router: these are Ljós's own.

@ljos-only @headless
Feature: Links from outside wait for a router made later
  The system may open the application at links before it has made its
  router: a router in a `Loader`, say. Those links wait, in the order
  they came, and the first router made takes the ones that are its: it
  starts at the first and goes on through the rest, so Back goes back
  through them. One it does not take is no router's, and the log says so.
  Until then a link is neither taken nor the system's: it waits.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Item {
        id: root; objectName: "root"
        property bool ready: false
        Loader {
          active: root.ready
          sourceComponent: Router {
            objectName: "router"; initial: "/"; scheme: "demo"
            Route { path: "/"; component: Item { objectName: "home" } }
            Route { path: "/about"; component: Item { objectName: "about" } }
            Route { path: "/users/:id"; component: Item { objectName: "user"; required property string id } }
          }
        }
      }
      """

  Scenario: Links given before there is a router reach it in order
    When the application is opened at the link "demo://users/3"
    And the application is opened at the link "demo://about"
    And the property "ready" of "root" is set to true
    Then the property "location" of "router" is "/about"
    And the log has an info matching "demo://users/3 waits for a router"
    And the log has no warning matching "no router takes"
    When the user presses the system's Back
    Then the property "location" of "router" is "/users/3"

  Scenario: A waiting link the router does not take is said to be no router's
    When the application is opened at the link "https://elsewhere.org/users/7"
    And the property "ready" of "root" is set to true
    Then the property "location" of "router" is "/"
    And the log has a warning matching "no router takes https://elsewhere.org/users/7"

  Scenario: A link given before there is a router waits, taken by neither
    When the application is opened at the link "demo://about"
    Then the application left the link waiting for a router
    When the property "ready" of "root" is set to true
    Then the property "location" of "router" is "/about"
