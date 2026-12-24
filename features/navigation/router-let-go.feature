# Sources:
#   docs/ARCHITECTURE.md (§6.1: Destruction; §9.4: ErrorBoundary; §10.4: routes and links)
#   docs/adr/0003-blocks-and-shells.md (section 4: ShellLoader)
# Qt has none of the three: these are Ljós's own.

@ljos-only
Feature: A router, an error boundary or a shell loader that was let go shows nothing new
  A Loader that is turned off tells its item that it goes, and deletes it a little later. A router
  asked to navigate in between makes no page and stays where it was, an error boundary given other
  content makes none of it, and a shell loader given another shell does not load it.

  Background:
    Given the file "Shell.qml":
      """qml
      import QtQuick
      Item { Component.onCompleted: root.made++; Component.onDestruction: root.told++ }
      """
    And the file "Other.qml":
      """qml
      import QtQuick
      Item { Component.onCompleted: root.made++; Component.onDestruction: root.told++ }
      """
    And the QML:
      """qml
      import QtQuick
      import Ljos
      import Ljos.Blocks
      Item {
        id: root; objectName: "root"
        property int made: 0; property int told: 0; property int went: 0; property string at: ""
        component Leaf: Item { Component.onCompleted: root.made++; Component.onDestruction: root.told++ }
        Component { id: router; Router {
            initial: "/"
            onNavigated: root.went++; onLocationChanged: if (location === "/next") l.active = false
            Route { path: "/"; component: Leaf {} }
            Route { path: "/next"; component: Leaf {} } } }
        Component { id: boundary; ErrorBoundary { Leaf {} } }
        Component { id: shell; ShellLoader { source: "Shell.qml" } }
        Component { id: fragile; ErrorBoundary { catchExceptions: true; fallback: Leaf {}
            Item { property int n: 0; onNChanged: { throw new Error("no more") } } } }
        Component { id: other; Leaf {} }
        Loader { id: l }
        function letGo(c) { l.sourceComponent = c; const it = l.item; l.active = false; return it }
        function navigate() { const r = letGo(router); went = 0; r.navigate("/next"); at = r.location }
        function leave() { l.sourceComponent = router; const r = l.item; went = 0; r.navigate("/next"); at = r.location }
        function replace() { letGo(boundary).content = other }
        function fault() { letGo(fragile).item.n = 1 }
        function reload() { letGo(shell).source = "Other.qml" }
      }
      """

  Scenario Outline: The <what> that was let go makes no object
    When the method "<way>" of "root" is called
    And 100 milliseconds pass
    Then the property "made" of "root" is 1
    And the property "told" of "root" is 1

    Examples:
      | what           | way      |
      | router         | navigate |
      | error boundary | replace  |
      | shell loader   | reload   |

  Scenario: An error boundary that was let go makes no fallback
    When the method "fault" of "root" is called
    And 100 milliseconds pass
    Then the property "made" of "root" is 0
    And the log has a warning matching "no more"

  Scenario: A router that was let go does not say that it went
    When the method "navigate" of "root" is called
    And 100 milliseconds pass
    Then the property "went" of "root" is 0
    And the property "at" of "root" is "/"
    And the log has a warning matching "Router: it was let go"

  Scenario: A router let go by what hears of its new location does not say that it went
    When the method "leave" of "root" is called
    And 100 milliseconds pass
    Then the property "made" of "root" is 1
    And the property "told" of "root" is 1
    And the property "went" of "root" is 0
    And the property "at" of "root" is "/"
    And the log has a warning matching "Router: it was let go"
