# Sources:
#   docs/ARCHITECTURE.md (§10.3: the `Ljos.Back` router; §10.4: routes and links)
#   https://developer.android.com/training/app-links/deep-linking
#   https://developer.apple.com/documentation/xcode/supporting-universal-links-in-your-app
#   https://specifications.freedesktop.org/desktop-entry-spec/latest/ (x-scheme-handler)
#   https://developer.mozilla.org/en-US/docs/Web/API/History_API
#   features/mobile/back.feature
# Qt has no router: these are Ljós's own.

@ljos-only @headless
Feature: Links, the system's Back and links from outside reach the router
  Every navigation goes the same way: a `Link` the user clicks, a call of
  `navigate`, a link the system opens the application at, an agent's
  `app_navigate`. The router keeps the locations it went through, and the
  system's Back goes back through them, a swipe (predictive back) telling
  the router how far it has come. At the first location Back is the
  system's. A link from outside is the router's when it has the router's
  `scheme`, or is `https` on one of its `hosts`.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Router {
        id: router; objectName: "router"; initial: "/"
        width: 200; height: 200
        scheme: "demo"; hosts: ["example.org"]
        function replaceWithAbout() { router.navigate("/about", { replace: true }) }
        Route {
          path: "/"
          component: Item {
            objectName: "home"
            Link { objectName: "toUser"; to: "/users/:id"; params: ({ id: 5 }); width: 50; height: 20; Accessible.name: "User 5" }
            Link { objectName: "toHome"; to: "/"; y: 20; width: 50; height: 20 }
            Link { objectName: "unset"; y: 40; width: 50; height: 20 }
          }
        }
        Route {
          path: "/about"
          component: Item {
            objectName: "about"
            Link { objectName: "nowhere"; width: 50; height: 20; Accessible.name: "Nowhere" }
          }
        }
        Route { path: "/users/:id"; component: Item { objectName: "user"; required property string id } }
      }
      """

  Scenario: A clicked link goes where it says
    When the user clicks the "link" "User 5"
    Then the property "location" of "router" is "/users/5"

  Scenario: A link knows whether the router is where it goes
    Then the property "active" of "toHome" is true
    And the property "active" of "toUser" is false
    And the property "active" of "unset" is false

  Scenario: A link that goes nowhere stays where it is
    When the method "navigate" of "router" is called with "/about"
    And the user clicks the "link" "Nowhere"
    Then the property "location" of "router" is "/about"
    And the log has a warning matching "Link: no `to`"

  Scenario: Back goes to the location before
    When the method "navigate" of "router" is called with "/about"
    And the user presses the system's Back
    Then the application took Back
    And the property "location" of "router" is "/"
    And the object "home" exists

  Scenario: At the first location Back is the system's
    When the user presses the system's Back
    Then the application left Back to the system

  Scenario: A replacing navigation leaves nothing to go back to
    When the method "replaceWithAbout" of "router" is called
    And the user presses the system's Back
    Then the application left Back to the system
    And the property "location" of "router" is "/about"

  Scenario: A back swipe shows how far it has come and goes back once done
    When the method "navigate" of "router" is called with "/about"
    And the user starts the back swipe
    And the user's back swipe has come 0.5 of the way
    Then the property "backProgress" of "router" is 0.5
    And the property "location" of "router" is "/about"
    When the user completes the back swipe
    Then the property "location" of "router" is "/"
    And the property "backProgress" of "router" is 0

  Scenario: A cancelled back swipe stays
    When the method "navigate" of "router" is called with "/about"
    And the user starts the back swipe
    And the user cancels the back swipe
    Then the property "location" of "router" is "/about"

  Scenario Outline: A link from outside opens <location>
    When the application is opened at the link "<link>"
    Then the application took the link
    And the property "location" of "router" is "<location>"

    Examples:
      | link                             | location      |
      | demo://users/42                  | /users/42     |
      | demo:///about                    | /about        |
      | https://example.org/users/7?x=1  | /users/7?x=1  |

  Scenario: A link that is not the router's is left to the system
    When the application is opened at the link "https://elsewhere.org/users/7"
    Then the application left the link to the system
    And the property "location" of "router" is "/"

  Scenario: A link from outside can be gone back from
    When the application is opened at the link "demo://about"
    And the user presses the system's Back
    Then the property "location" of "router" is "/"
