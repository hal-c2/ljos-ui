# Sources:
#   docs/ARCHITECTURE.md §9.4 (Supervisor: UI boundaries, ErrorBoundary)
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#destruction-signal

@ljos-only
Feature: An ErrorBoundary given new content by the content it is making
  The new content is shown at once. Nothing more of the old completes, and
  of its objects those that heard that they are complete, and no others,
  hear that they go, as with a Loader turned off by what it is making.

  Scenario Outline: Given by <where> as the scene starts, "<log>" is all that is heard
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Item {
        id: root; objectName: "root"
        property string log: ""; property string on: "<where>"
        function say(what) { log += (log ? " " : "") + what }
        function at(where) { if (on === where) { on = ""; boundary.content = next } }
        Component { id: next; Item { objectName: "next"
          Component.onCompleted: root.say("+n"); Component.onDestruction: root.say("-n") } }
        ErrorBoundary { id: boundary; objectName: "boundary"; onChildrenChanged: root.at("placement")
          Item { objectName: "old"
            property int n: { root.at("binding"); return 1 }
            Component.onCompleted: { root.say("+a"); root.at("root") }
            Component.onDestruction: root.say("-a")
            Item { Component.onCompleted: root.say("+b"); Component.onDestruction: root.say("-b") }
            Item { Component.onCompleted: { root.say("+c"); root.at("child") }
              Component.onDestruction: root.say("-c") } } }
      }
      """
    Then the property "log" of "root" is "<log>"
    And the object "boundary/next" exists
    And the object "old" does not exist
    And the property "failed" of "boundary" is false

    Examples:
      | where     | log            |
      | placement | +n             |
      | binding   | +n             |
      | root      | +a +n -a       |
      | child     | +a +c +n -c -a |
