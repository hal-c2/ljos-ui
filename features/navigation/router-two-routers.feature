# Sources:
#   docs/ARCHITECTURE.md (§10.4: routes and links)
# Qt has no router: these are Ljós's own.

@ljos-only @headless
Feature: A navigation of one router stops nothing of another's
  A route's script may send another router somewhere while its own
  router is on its way. That navigation is the other router's: the one
  the script ran in goes on to where it was going.

  Background:
    Given the file "aside.ts":
      """ts
      interface Navigates { navigate(to: string): void }
      let other: Navigates | undefined
      export function useOther(r: Navigates): void { other = r }
      export function aside(): void { if (other !== undefined) { other.navigate("/there") } }
      """
    And the QML:
      """qml
      import QtQuick
      import Ljos
      import "aside.ts" as A
      Router {
        id: router
        objectName: "router"
        initial: "/"
        property Router other: Router {
          objectName: "other"; initial: "/"
          Route { path: "/"; component: Item { objectName: "otherHome" } }
          Route { path: "/there"; component: Item { objectName: "there" } }
        }
        Component.onCompleted: A.useOther(other)
        Route { path: "/"; component: Item { objectName: "home" } }
        Route { path: "/aside"; beforeLoad: A.aside; component: Item { objectName: "aside" } }
      }
      """

  Scenario: A guard that sends another router somewhere does not stop its own
    When the method "navigate" of "router" is called with "/aside"
    Then the property "location" of "router" is "/aside"
    And the property "location" of "other" is "/there"
