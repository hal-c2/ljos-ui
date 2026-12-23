# Sources:
#   https://doc.qt.io/qt-6/qtqml-documents-scope.html
#   https://doc.qt.io/qt-6/qml-qtquick-repeater.html
#   https://doc.qt.io/qt-6/qml-qtquick-loader.html
#   https://doc.qt.io/qt-6/qtqml-documents-definetypes.html#inline-components
#   https://doc.qt.io/qt-6/qtqml-documents-structure.html#componentbehavior
# Verified on Qt 6.11.2 (qml6, offscreen); the inline component rules on Qt 6.12.0, a behaviour
# written as a string or in a list on 6.12.1.

@qt-parity
Feature: Names of the component around
  A component written inside another sees the names of the one around it. Assigning to such a
  name changes the object that has it, as reading it reads that object.

  Rule: Assigning to a name of an outer component changes the outer object

    Scenario: Each delegate counts itself in properties of the root
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int created: 0
          property int total: 0
          Repeater {
            model: 3
            Item { Component.onCompleted: { created++; total += index } }
          }
        }
        """
      Then the property "created" of "root" is 3
      And the property "total" of "root" is 3

    Scenario: A method of a loaded component assigns to properties outside it
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string picked: "none"
          property int hits: 0
          property int doubled: hits * 2
          Loader {
            sourceComponent: Item {
              objectName: "inner"
              property int seen: hits
              function pick(name) { picked = name; hits += 1; return hits }
            }
          }
        }
        """
      When the method "pick" of "inner" is called with "b"
      Then the property "picked" of "root" is "b"
      And the property "hits" of "root" is 1
      And the property "doubled" of "root" is 2
      And the property "seen" of "inner" is 1

    Scenario: A delegate inside a delegate assigns through both
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int created: 0
          Repeater {
            model: 2
            Item {
              objectName: "outer" + index
              property int mine: 0
              Repeater {
                model: 3
                Item { Component.onCompleted: { mine += index; created++ } }
              }
            }
          }
        }
        """
      Then the property "created" of "root" is 6
      And the property "mine" of "outer1" is 3

    Scenario: The nearest object that has the name is the one assigned
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int count: 0
          Repeater {
            model: 1
            Item {
              objectName: "near"
              property int count: 10
              function bump() { count++ }
            }
          }
        }
        """
      When the method "bump" of "near" is called
      Then the property "count" of "near" is 11
      And the property "count" of "root" is 0

  Rule: A function of an outer component is called by its name

    Scenario: Each delegate calls a function of the root
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int total: 0
          function add(n) { total += n; return total }
          Repeater {
            model: 3
            Item { Component.onCompleted: add(index + 1) }
          }
        }
        """
      Then the property "total" of "root" is 6

    Scenario: A delegate's binding calls a function of the root
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string prefix: "row"
          function describe(i) { return prefix + " " + i }
          Repeater {
            model: 2
            Item { objectName: "row" + index; property string label: describe(index) }
          }
        }
        """
      Then the property "label" of "row1" is "row 1"
      When the property "prefix" of "root" is set to "line"
      Then the property "label" of "row1" is "line 1"

    Scenario: A loaded component calls a function of the root
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int total: 0
          function add(n) { total += n }
          Component { id: later; Item { Component.onCompleted: add(10) } }
          Loader { sourceComponent: later }
          Loader { sourceComponent: Item { Component.onCompleted: add(100) } }
        }
        """
      Then the property "total" of "root" is 110

    Scenario: A component file's delegate calls a function of that file's root
      Given the file "Panel.qml":
        """qml
        import QtQuick
        Item {
          objectName: "panel"
          property int total: 0
          function add(n) { total += n }
          Repeater {
            model: 2
            Item { Component.onCompleted: add(5) }
          }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item { Panel { } }
        """
      Then the property "total" of "panel" is 10

  Rule: A file's root finds what its own file does not have where it is made

    Scenario: A file whose root is not an item reads the members of the file it is made in
      Given the file "Look.qml":
        """qml
        import QtQuick
        QtObject {
          objectName: "look"
          property int seen: foo
          property bool sameParent: parent === outer.parent
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: outer
          objectName: "root"
          property int foo: 7
          Look { }
        }
        """
      Then the property "seen" of "look" is 7
      And the property "sameParent" of "look" is true
      When the property "foo" of "root" is set to 8
      Then the property "seen" of "look" is 8

    Scenario: A Binding in a file of its own finds its target where it is made
      Given the file "Hold.qml":
        """qml
        import QtQuick
        Binding { target: panel; property: "width"; value: 42 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          property Item panel: box
          Item { id: box; objectName: "panel" }
          Hold { }
        }
        """
      Then the property "width" of "panel" is 42

    Scenario: The nearest file that has the name is the one read
      Given the file "Look.qml":
        """qml
        import QtQuick
        QtObject { objectName: "look"; property int seen: foo }
        """
      And the file "Middle.qml":
        """qml
        import QtQuick
        Item { property int foo: 99; Look { } }
        """
      And the QML:
        """qml
        import QtQuick
        Item { property int foo: 7; Middle { } }
        """
      Then the property "seen" of "look" is 99

    Scenario: A delegate's own member comes before the row's
      Given the file "Look.qml":
        """qml
        import QtQuick
        QtObject { objectName: "look"; property string seen: modelData }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          Repeater { model: ["row"]; Item { property string modelData: "own"; Look { } } }
        }
        """
      Then the property "seen" of "look" is "own"

    Scenario: A Loader's item reads the Loader's members first
      Given the file "Look.qml":
        """qml
        import QtQuick
        QtObject { objectName: "look"; property string seen: foo + " " + bar }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int foo: 7
          property int bar: 1
          property string seen: loader.item ? loader.item.seen : ""
          Loader { id: loader; property int foo: 3; source: "Look.qml" }
        }
        """
      Then the property "seen" of "root" is "3 1"

  Rule: An inline component finds what it does not have where it is made

    Scenario: A delegate in an inline component reads an id of the file
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: settings
          objectName: "root"
          property string foreground: "red"
          component Choice: Row {
            Repeater { model: 1; Text { objectName: "choice"; text: settings.foreground } }
          }
          Choice { }
        }
        """
      Then the property "text" of "choice" is "red"
      When the property "foreground" of "root" is set to "blue"
      Then the property "text" of "choice" is "blue"

    Scenario: An inline component's own property comes before an id of the file
      Given the QML:
        """qml
        import QtQuick
        Item {
          component Probe: QtObject {
            objectName: "probe"
            property string label: "mine"
            property string seen: typeof label === "string" ? "property" : "id"
          }
          Probe { }
          Item { id: label }
        }
        """
      Then the property "seen" of "probe" is "property"

    Scenario: Under ComponentBehavior Bound an id of the file comes before the component's own property
      Given the QML:
        """qml
        pragma ComponentBehavior: Bound
        import QtQuick
        Item {
          component Probe: QtObject {
            objectName: "probe"
            property string label: "mine"
            property string seen: typeof label === "string" ? "property" : label.objectName
          }
          Probe { }
          Item { id: label; objectName: "the file's" }
        }
        """
      Then the property "seen" of "probe" is "the file's"

    Scenario Outline: ComponentBehavior <behavior> is the same as <same>
      Given the QML:
        """qml
        pragma ComponentBehavior: <behavior>
        import QtQuick
        Item {
          component Probe: QtObject {
            objectName: "probe"
            property string label: "mine"
            property string seen: typeof label === "string" ? "property" : "id"
          }
          Probe { }
          Item { id: label }
        }
        """
      Then the property "seen" of "probe" is "<seen>"

      Examples: The behaviour may be written as a string
        | behavior  | same    | seen     |
        | "Bound"   | Bound   | id       |
        | 'Bound'   | Bound   | id       |
        | "Unbound" | Unbound | property |

      Examples: The last of a list counts
        | behavior         | same    | seen     |
        | Unbound, Bound   | Bound   | id       |
        | Unbound, "Bound" | Bound   | id       |
        | Bound, "Unbound" | Unbound | property |

    Scenario: Under ComponentBehavior Bound the id is the one where the component is made
      Given the QML:
        """qml
        pragma ComponentBehavior: Bound
        import QtQuick
        Item {
          QtObject { id: source; property string name: "root" }
          component Probe: QtObject { property string seen: source.name }
          Probe { objectName: "top" }
          Repeater {
            model: 1
            Item {
              QtObject { id: source; property string name: "row" }
              Probe { objectName: "inner" }
            }
          }
        }
        """
      Then the property "seen" of "top" is "root"
      And the property "seen" of "inner" is "row"

    Scenario: Under ComponentBehavior Bound a function that assigns the name still reads the id
      Given the QML:
        """qml
        pragma ComponentBehavior: Bound
        import QtQuick
        Item {
          component Probe: QtObject {
            objectName: "probe"
            property string label: "mine"
            property string before: ""
            property string after: ""
            function go() {
              before = typeof label === "string" ? "property" : "id"
              label = "written"
              after = typeof label === "string" ? "property" : "id"
            }
          }
          Probe { }
          Item { id: label }
        }
        """
      When the method "go" of "probe" is called
      Then the property "before" of "probe" is "id"
      And the property "after" of "probe" is "id"
      And the property "label" of "probe" is "written"

    Scenario: Under ComponentBehavior Bound an id of the file that uses the component's file is not found
      Given the file "Panel.qml":
        """qml
        pragma ComponentBehavior: Bound
        import QtQuick
        Item {
          component Probe: QtObject {
            property string label: "mine"
            property string seen: typeof label === "string" ? "property" : "id"
          }
          Probe { objectName: "probe" }
          Repeater {
            model: 1
            Item { Item { id: label } }
          }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          Item { id: label }
          Panel { }
        }
        """
      Then the property "seen" of "probe" is "property"

    Scenario: Under ComponentBehavior Bound the id where the component is made comes before the target of a PropertyChanges
      Given the QML:
        """qml
        pragma ComponentBehavior: Bound
        import QtQuick
        Item {
          component Box: Item {
            objectName: "box"
            property string seed: "own"
            property alias seen: holder.seen
            property alias seen2: holder2.seen
            QtObject { id: holder; property string seed: "target"; property string seen: "none" }
            QtObject { id: holder2; property string seen: "none" }
            state: "on"
            states: State {
              name: "on"
              PropertyChanges { target: holder; seen: typeof seed === "string" ? seed : seed.objectName }
              PropertyChanges { target: holder2; seen: typeof seed === "string" ? seed : seed.objectName }
            }
          }
          Item { id: seed; objectName: "id" }
          Box { }
        }
        """
      Then the property "seen" of "box" is "id"
      And the property "seen2" of "box" is "id"

    Scenario: Under ComponentBehavior Bound the target of a PropertyChanges has the name when no id where the component is made does
      Given the QML:
        """qml
        pragma ComponentBehavior: Bound
        import QtQuick
        Item {
          component Box: Item {
            objectName: "box"
            property string seed: "own"
            property alias seen: holder.seen
            property alias seen2: holder2.seen
            QtObject { id: holder; property string seed: "target"; property string seen: "none" }
            QtObject { id: holder2; property string seen: "none" }
            state: "on"
            states: State {
              name: "on"
              PropertyChanges { target: holder; seen: typeof seed === "string" ? seed : seed.objectName }
              PropertyChanges { target: holder2; seen: typeof seed === "string" ? seed : seed.objectName }
            }
          }
          component Other: Item { Item { id: seed; objectName: "id" } }
          Other { }
          Box { }
        }
        """
      Then the property "seen" of "box" is "target"
      And the property "seen2" of "box" is "own"

    @ljos-only
    Scenario: Under ComponentBehavior Bound a name of Ljos.Core is Ljos.Core's where no id of the name is
      Given the QML:
        """ljos
        pragma ComponentBehavior: Bound
        import Ljos.Ui
        import Ljos.Core
        Item {
          component Box: Item {
            objectName: "box"
            property real seen: point(3, 4).x
          }
          component Other: Item { Item { id: point } }
          Other { }
          Box { }
        }
        """
      Then the property "seen" of "box" is 3

    Scenario: Under ComponentBehavior Bound a read after the function writes its own property sees the write
      Given the QML:
        """qml
        pragma ComponentBehavior: Bound
        import QtQuick
        Item {
          component Probe: QtObject {
            objectName: "probe"
            property string label: "mine"
            property string after: ""
            function go() {
              this.label = "written"
              after = label
            }
          }
          component Other: Item { Item { id: label } }
          Other { }
          Probe { }
        }
        """
      When the method "go" of "probe" is called
      Then the property "after" of "probe" is "written"

    Scenario: Under ComponentBehavior Bound a function's own formal does not stand in for the id it writes
      Given the QML:
        """qml
        pragma ComponentBehavior: Bound
        import QtQuick
        Item {
          component Probe: QtObject {
            objectName: "probe"
            property var label: null
            function go($m_label) { label = null; return label.objectName }
            property string seen: go({ label: { objectName: "argument" } })
          }
          Probe { }
          Item { id: label; objectName: "made" }
        }
        """
      Then the property "seen" of "probe" is "made"

    @ljos-only
    Scenario: Under ComponentBehavior Bound a binding that reads an id where the component is made reads again when the id goes
      Given the QML:
        """qml
        pragma ComponentBehavior: Bound
        import QtQuick
        Item {
          component Probe: QtObject {
            objectName: "probe"
            property string source: "mine"
            property bool present: source !== null
          }
          Probe { }
          Item { id: source; objectName: "source" }
        }
        """
      Then the property "present" of "probe" is true
      When the object "source" is destroyed
      Then the property "present" of "probe" is false

    Scenario: Under ComponentBehavior Bound a binding reads an id of the file that uses the file when the component has nothing of the name
      Given the file "Panel.qml":
        """qml
        pragma ComponentBehavior: Bound
        import QtQuick
        Item {
          component Box: Item {
            objectName: "box"
            property string seen: typeof seed === "object" && seed !== null ? seed.objectName : "nothing"
          }
          component Other: Item { Item { id: seed; objectName: "other" } }
          Other { }
          Box { }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          Item { id: seed; objectName: "outer" }
          Panel { }
        }
        """
      Then the property "seen" of "box" is "outer"

    Scenario: Under ComponentBehavior Bound a PropertyChanges reads an id of the file that uses the file where none is where the component is made
      Given the file "Panel.qml":
        """qml
        pragma ComponentBehavior: Bound
        import QtQuick
        Item {
          component Box: Item {
            objectName: "box"
            property alias seen: holder.seen
            QtObject { id: holder; property string seen: "none" }
            state: "on"
            states: State {
              name: "on"
              PropertyChanges { target: holder; seen: typeof seed === "object" && seed !== null ? seed.objectName : "nothing" }
            }
          }
          component Other: Item { Item { id: seed; objectName: "other" } }
          Other { }
          Box { }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          Item { id: seed; objectName: "outer" }
          Panel { }
        }
        """
      Then the property "seen" of "box" is "outer"

    @ljos-only
    Scenario: Under ComponentBehavior Bound a PropertyChanges reads Ljos.Core's name where no id of the name is around
      Given the file "Panel.ljos":
        """ljos
        pragma ComponentBehavior: Bound
        import Ljos.Ui
        import Ljos.Core
        Item {
          component Box: Item {
            objectName: "box"
            property alias seen: holder.seen
            Item { id: holder; property real seen: -1 }
            state: "on"
            states: State {
              name: "on"
              PropertyChanges { target: holder; seen: point(3, 4).x }
            }
          }
          component Other: Item { Item { id: point } }
          Other { }
          Box { }
        }
        """
      And the QML:
        """ljos
        import Ljos.Ui
        Item {
          Panel { }
        }
        """
      Then the property "seen" of "box" is 3
