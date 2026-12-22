# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/1622
#   https://github.com/hal-c2/ljos-ui/issues/1621
#   docs/ARCHITECTURE.md (§10.4: routes and links)
#   https://developer.apple.com/documentation/appkit/nsapplicationdelegate/application(_:open:)
# Qt has no router: these are Ljós's own.

@ljos-only @headless
Feature: A link from outside reaches the application's own code first
  An application whose links are handled outside QML (the code that
  starts it, say) gives the links it takes to a handler of its own. A
  link the system opens the application at goes to that handler first,
  on every platform alike: a link it takes stops there, and one it does
  not take goes on to the routers, as if there were no handler. Without
  a handler every link is the routers'.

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
          }
        }
      }
      """

  Scenario: A link the application's own code takes does not reach the router
    Given the application's own code takes the links of the scheme "notes"
    When the property "ready" of "root" is set to true
    And the application is opened at the link "notes://pages/3"
    Then the application took the link
    And the application's own code got the links "notes://pages/3"
    And the property "location" of "router" is "/"
    And the log has no warning matching "no router takes"

  Scenario: A link the application's own code does not take goes on to the router
    Given the application's own code takes the links of the scheme "notes"
    When the property "ready" of "root" is set to true
    And the application is opened at the link "demo://about"
    Then the property "location" of "router" is "/about"
    And the application's own code got no link

  Scenario: The application's own code takes a link before there is a router
    Given the application's own code takes the links of the scheme "notes"
    When the application is opened at the link "notes://pages/3"
    And the application is opened at the link "notes://pages/4"
    Then the application took the link
    And the application's own code got the links "notes://pages/3, notes://pages/4"
    And the log has no info matching "waits for a router"

  Scenario: A link the application's own code does not take still waits for a router
    Given the application's own code takes the links of the scheme "notes"
    When the application is opened at the link "demo://about"
    Then the application left the link waiting for a router
    When the property "ready" of "root" is set to true
    Then the property "location" of "router" is "/about"

  Scenario: A link no one takes is the system's
    Given the application's own code takes the links of the scheme "notes"
    When the property "ready" of "root" is set to true
    And the application is opened at the link "https://elsewhere.org/7"
    Then the application left the link to the system
    And the application's own code got no link
