# Sources:
#   docs/ARCHITECTURE.md (section 19.5, `ljos observe`)
# The observer is a Ljós tool: Qt has nothing to compare it with.

@ljos-only @desktop
Feature: The observer shows what an application did in a frame that drew nothing
  An application works in frames that change no pixel: a timer counts, an
  object is made, a router goes to a page that looks as the last did.
  `ljos observe` follows the application by its frames, drawn or not and
  in any of its windows, so the page shown tells of such work when it is
  done, and not when something else happens to draw.

  # Each page is shown and the application at rest before it is told to
  # work, so nothing but that work can bring the page up to date: a
  # change of a second ago is still on its way to the observer (the watch
  # settles for one).
  Scenario Outline: The <page> page shows what a frame that drew nothing changed
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Item {
        id: root
        objectName: "root"
        width: 200; height: 100
        property var made: []
        function make() { for (var i = 0; i < 300; ++i) made.push(mark.createObject(root)) }
        function go() { router.navigate("/second") }
        Component { id: mark; Timer {} }
        Router {
          id: router
          initial: "/"
          Route { path: "/"; component: Item {} }
          Route { path: "/second"; component: Item {} }
        }
      }
      """
    When the application is observed
    And the observer's "role=tab[name=\"<page>\"]" is clicked
    Then the observer has "<before>"
    When 2000 milliseconds pass
    And the agent calls the tool "app_invoke" with:
      """json
      {"target": "#root", "name": "<does>"}
      """
    Then the observer has "<after>"

    Examples:
      | page       | before                                     | does | after                                        |
      | Objects    | role=listitem[name*=\\"Router\\"]          | make | role=listitem[name~=\\"^Timer\\"]            |
      | Memory     | role=row[name~=\\"^Item, \\"]              | make | role=row[name~=\\"^Timer, 300 objects, \\"]  |
      | Components | role=listitem[name*=\\", 0 instances, \\"] | make | role=listitem[name*=\\", 300 instances, \\"] |
      | Routes     | text=Router at /                           | go   | text=Router at /second                       |

  Rule: The Frames page lists every frame recorded

    Scenario: A frame that drew nothing is listed
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 200; height: 100
          property int ticks: 0
          function tick() { ticks += 1 }
        }
        """
      When the application is observed
      And the observer's "role=tab[name=\"Frames\"]" is clicked
      And the observer's "role=button[name=\"Record\"]" is clicked
      Then the observer shows "No frame since recording began"
      When 2000 milliseconds pass
      And the agent calls the tool "app_invoke" with:
        """json
        {"target": "#root", "name": "tick"}
        """
      Then the observer has "name~=\"^frame [0-9]+ of the main window\""

    # The main window draws nothing, so only its frames tell that the
    # second one changed. That window is told by its handle, where the main
    # one is "the main window".
    Scenario: A frame of a second window is listed
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Window
        Item {
          id: root
          objectName: "root"
          width: 200; height: 100
          function arm() { later.start() }
          Window {
            id: second
            visible: true
            width: 100; height: 100
            Timer { id: later; interval: 300; onTriggered: second.color = "red" }
          }
        }
        """
      When the application is observed
      And the observer's "role=tab[name=\"Frames\"]" is clicked
      And the observer's "role=button[name=\"Record\"]" is clicked
      Then the observer shows "No frame since recording began"
      When 2000 milliseconds pass
      And the agent calls the tool "app_invoke" with:
        """json
        {"target": "#root", "name": "arm"}
        """
      Then the observer has "name~=\"^frame [0-9]+ of [^t]\""
