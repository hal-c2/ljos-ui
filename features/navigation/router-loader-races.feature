# Sources:
#   docs/ARCHITECTURE.md (§10.4: routes and links)
#   https://tanstack.com/router/latest/docs/framework/react/guide/data-loading (ideas only)
# Qt has no router: these are Ljós's own.

@ljos-only @headless
Feature: A router's newest navigation is the one that counts
  A navigation a route's own script starts, while the router waits for
  a loader or makes a page, is newer than the one it came from: what the
  older one settles is dropped, and a page that fails to be made does
  not drop the newer one. A navigation that waits forgets the error the
  one before it left. A page kept from one location to the next that
  refuses its new data keeps the router where it was.

  Background:
    Given the file "steps.ts":
      """ts
      interface Navigates { navigate(to: string): void }
      let stepper: Navigates | undefined
      const steps = new Map<string, (id: string) => void>()
      export function useRouter(r: Navigates): void { stepper = r }
      export function loadStep(ctx: { params: { id: string } }): Promise<string> {
        if (ctx.params.id === "a" && stepper !== undefined) { stepper.navigate("/steps/b") }
        return new Promise<string>((resolve) => { steps.set(ctx.params.id, resolve) })
      }
      export function finishStep(id: string): void {
        const f = steps.get(id)
        if (f !== undefined) { f(id) }
      }
      export function loop(ctx: { location: string }): string { return ctx.location }
      interface Things { box: unknown; note: unknown }
      let things: Things | undefined
      export function keep(t: Things): void { things = t }
      export function loadThing(ctx: { params: { kind: string } }): unknown {
        if (things === undefined) { return undefined }
        return ctx.params.kind === "box" ? things.box : things.note
      }
      """
    And the QML:
      """qml
      import QtQuick
      import Ljos
      import "steps.ts" as R
      Router {
        id: router; objectName: "router"; initial: "/"
        function finishStep(id: string) { R.finishStep(id) }
        property Item box: Item { objectName: "box" }
        property QtObject note: QtObject { objectName: "note" }
        Component.onCompleted: { R.useRouter(router); R.keep({ box: box, note: note }) }
        onLocationChanged: if (location === "/failing") router.navigate("/steps/c")
        Route { path: "/"; component: Item { objectName: "home" } }
        Route { path: "/loop"; beforeLoad: R.loop; component: Item { objectName: "loop" } }
        Route { path: "/failing"; component: Item { objectName: "failing"; required property string missing } }
        Route {
          path: "/steps/:id"; load: R.loadStep
          component: Item { objectName: "step"; required property var loaderData; property string shown: loaderData }
        }
        Route {
          path: "/things/:kind"; load: R.loadThing
          component: Item {
            objectName: "thing"; required property Item loaderData
            property string held: loaderData ? loaderData.objectName : ""
          }
        }
      }
      """

  Scenario: A navigation a loader starts wins over the loader's own
    When the method "navigate" of "router" is called with "/steps/a"
    And the method "finishStep" of "router" is called with "a"
    Then the property "location" of "router" is "/"
    And the property "loading" of "router" is true
    When the method "finishStep" of "router" is called with "b"
    Then the property "location" of "router" is "/steps/b"
    And the property "shown" of "step" is "b"

  Scenario: A page that cannot be made does not drop a navigation it started
    When the method "navigate" of "router" is called with "/failing"
    Then the property "location" of "router" is "/"
    And the property "loading" of "router" is true
    And the log has a warning matching "Router: the page of /failing could not be made"
    When the method "finishStep" of "router" is called with "c"
    Then the property "location" of "router" is "/steps/c"
    And the property "loading" of "router" is false

  Scenario: A navigation that waits is not refused for the one before it
    When the method "navigate" of "router" is called with "/loop"
    And the method "navigate" of "router" is called with "/steps/x"
    Then the property "loading" of "router" is true
    And the property "error" of "router" is ""

  Scenario: A kept page that refuses what it is given keeps the router where it was
    When the method "navigate" of "router" is called with "/things/box"
    And the method "navigate" of "router" is called with "/things/note"
    Then the property "location" of "router" is "/things/box"
    And the property "held" of "thing" is "box"
    And the log has a warning matching "Router: the page of /things/:kind could not be given loaderData"
