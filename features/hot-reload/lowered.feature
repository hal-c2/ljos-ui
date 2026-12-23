# Sources:
#   docs/ARCHITECTURE.md (section 12.1)
#   docs/DIALECT.md §6.1 (what the lowering writes)
#   https://github.com/hal-c2/ljos-ui/issues/1728
# Hot reload and Ljós's API are Ljós's own: Qt has nothing to compare them with. The other features of
# this directory run a second time on lowered files (@also-lowered); this one is about the lowering
# itself. A Rectangle has a `fill` where its file was lowered and a `color` where it was kept.

@ljos-only
Feature: A saved file of a lowered project is lowered as it was at the start
  An application whose QML in Qt's API is lowered as it loads reloads the
  same way: the file saved is lowered too, and the application goes on.

  Rule: A save is lowered

    Background:
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Rectangle {
          objectName: "root"; color: "#204060"
          property int taps: 0
          function tap() { taps += 1 }
        }
        """

    Scenario: A value edited in Qt's name for it goes in place
      When the method "tap" of "root" is called
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Rectangle {
          objectName: "root"; color: "#806040"
          property int taps: 0
          function tap() { taps += 1 }
        }
        """
      And a reload happens
      Then the property "fill" of "root" is "#806040"
      And the property "taps" of "root" is 1
      And the log has no warnings

    Scenario: A binding, a handler and an object added are lowered with the rest
      When the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Rectangle {
          id: root; objectName: "root"; color: "#204060"
          property int taps: 0
          function tap() { color = "#806040" }
          onColorChanged: taps += 10
          Rectangle { objectName: "child"; color: root.color }
        }
        """
      And a reload happens
      And the method "tap" of "root" is called
      Then the property "fill" of "root" is "#806040"
      And the property "fill" of "child" is "#806040"
      And the property "taps" of "root" is 10
      And the log has no warnings

    Scenario: A value no longer given in Qt's name for it goes back to the type's own
      When the method "tap" of "root" is called
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Rectangle {
          objectName: "root"
          property int taps: 0
          function tap() { taps += 1 }
        }
        """
      And a reload happens
      Then the property "fill" of "root" is "#ffffff"
      And the property "taps" of "root" is 1

    Scenario: A save with nothing new in it causes no reload
      When the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Rectangle {
          objectName: "root"; color: "#204060"
          property int taps: 0
          function tap() { taps += 1 }
        }
        """
      And 1 second passes
      Then 0 reloads have happened

  Rule: A save can keep a file as it is written, and lower it again

    Background:
      Given Qt QML is lowered to the Ljós API
      And the file "Tile.qml":
        """qml
        import QtQuick
        Rectangle { color: "#204060" }
        """
      And the QML:
        """qml
        import QtQuick
        Item { Tile { objectName: "tile"; color: "#806040" } }
        """

    # Ljós's API has no name for a WorkerScript, so a file with one is kept.
    Scenario: The files that name a member of a kept file are kept with it
      Then the property "fill" of "tile" is "#806040"
      When the file "Tile.qml" is changed to:
        """qml
        import QtQuick
        Rectangle { color: "#204060"; WorkerScript { } }
        """
      And a reload happens
      Then the property "color" of "tile" is "#806040"
      When the file "Tile.qml" is changed to:
        """qml
        import QtQuick
        Rectangle { color: "#204060"; width: 7 }
        """
      And a reload happens
      Then the property "fill" of "tile" is "#806040"
      And the property "width" of "tile" is 7

  Rule: The rows written beside a lowered file follow its saves

    Scenario: A row edited in a table is shown
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Item {
          ListModel { id: zones; ListElement { city: "Oslo"; shift: 1 } }
          Repeater { model: zones; Text { objectName: "row"; text: model.city } }
        }
        """
      When the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          ListModel { id: zones; ListElement { city: "Bergen"; shift: 1 } }
          Repeater { model: zones; Text { objectName: "row"; text: model.city } }
        }
        """
      And a reload happens
      Then the property "text" of "row" is "Bergen"
      And the log has no warnings
