# Sources:
#   docs/ARCHITECTURE.md (§6.1: Destruction; §9.4: ErrorBoundary; §10.4: routes and links)
# Qt has neither a router nor an error boundary: these are Ljós's own.

@ljos-only
Feature: A router or an error boundary that was let go shows nothing new
  A Loader that is turned off tells its item that it goes, and deletes it a little later. A router
  asked to navigate in between makes no page, and an error boundary given other content none of it.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Item {
        id: root; objectName: "root"
        property int made: 0; property int told: 0
        component Leaf: Item { Component.onCompleted: root.made++; Component.onDestruction: root.told++ }
        Component { id: router; Router {
            initial: "/"
            Route { path: "/"; component: Leaf {} }
            Route { path: "/next"; component: Leaf {} } } }
        Component { id: boundary; ErrorBoundary { Leaf {} } }
        Component { id: other; Leaf {} }
        Loader { id: l }
        function letGo(c) { l.sourceComponent = c; const it = l.item; l.active = false; return it }
        function navigate() { letGo(router).navigate("/next") }
        function replace() { letGo(boundary).content = other }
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
