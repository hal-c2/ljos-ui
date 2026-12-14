# Sources:
#   docs/DIALECT.md (§4.1 the modules, §4.3 globals, §6 the compat pass)
#   https://doc.qt.io/qt-6/qtqml-index.html
#   https://doc.qt.io/qt-6/qml-qtqml-timer.html
#   https://doc.qt.io/qt-6/qml-qtqml-connections.html
#   https://doc.qt.io/qt-6/qml-qtqml-binding.html
#   https://doc.qt.io/qt-6/qml-qtqml-component.html
#   https://doc.qt.io/qt-6/qml-qtqml-qtobject.html
# Verified on Qt 6.11.2 (qml6, offscreen).
# `Ljos.Core` is Ljós's own module: what a file says that is not an item. The file as written in
# Qt's QML is the oracle, and the same file in Ljós's API, and the file lowered, are held to its
# numbers. The timer fires once, 100 milliseconds after the root is complete; it adds 3 to the
# counter, which the binding doubles and the connection hears.

Feature: Ljos.Core: timers, connections, bindings and components
  What a file says that is not an item, a timer, a handler for another
  object's signals, a binding set from outside, a component and a plain
  object of properties, is `Ljos.Core`'s. A file in Ljós's API imports it
  beside `Ljos.Ui`, and `Ljos.Ui` alone does not have it. A file in Qt's
  QML has it from `QtQml`, which `QtQuick` brings, and is lowered to
  import `Ljos.Core` in its place.

  Rule: Ljos.Core does what QtQml does

    @qt-parity
    Scenario: A timer, a connection, a binding and a component, as written in Qt's QML
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int ticks: 0
          property int heard: 0
          property int doubled: -1
          property bool ready: false
          QtObject { id: counter; objectName: "counter"; property int count: 0; signal bumped() }
          Timer {
            interval: 100; running: root.ready
            onTriggered: { root.ticks += 1; counter.count += 3; counter.bumped() }
          }
          Connections { target: counter; function onBumped() { root.heard += 1 } }
          Binding { target: root; property: "doubled"; value: counter.count * 2; when: root.ready }
          Component { id: dot; Item { objectName: "dot"; width: 7 } }
          Component.onCompleted: { ready = true; dot.createObject(root) }
        }
        """
      Then the property "doubled" of "root" is 0
      And the property "width" of "dot" is 7
      When 150 milliseconds pass
      Then the property "ticks" of "root" is 1
      And the property "heard" of "root" is 1
      And the property "count" of "counter" is 3
      And the property "doubled" of "root" is 6
      When 200 milliseconds pass
      Then the property "ticks" of "root" is 1

    @ljos-only
    Scenario: The same file in Ljós's API imports Ljos.Core beside Ljos.Ui
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          id: root; objectName: "root"
          property int ticks: 0
          property int heard: 0
          property int doubled: -1
          property bool ready: false
          Object { id: counter; objectName: "counter"; property int count: 0; signal bumped() }
          Timer {
            interval: 100; running: root.ready
            onTriggered: { root.ticks += 1; counter.count += 3; counter.bumped() }
          }
          Connections { target: counter; function onBumped() { root.heard += 1 } }
          Binding { target: root; property: "doubled"; value: counter.count * 2; when: root.ready }
          Component { id: dot; Item { objectName: "dot"; width: 7 } }
          Component.onCompleted: { ready = true; dot.createObject(root) }
        }
        """
      Then the property "doubled" of "root" is 0
      And the property "width" of "dot" is 7
      When 150 milliseconds pass
      Then the property "ticks" of "root" is 1
      And the property "heard" of "root" is 1
      And the property "count" of "counter" is 3
      And the property "doubled" of "root" is 6
      When 200 milliseconds pass
      Then the property "ticks" of "root" is 1

    @ljos-only @headless
    Scenario: A file in Ljós's API that does not import Ljos.Core has no Timer
      Given the file "Pulse.ljos":
        """ljos
        pragma Prelude: none
        import Ljos.Ui
        Item {
          Timer { interval: 100 }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Pulse.ljos:4:11: error: `Timer` is not a type of anything the file imports [unknown-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

  Rule: An Object property holds any object, as a QtObject property does

    @qt-parity
    Scenario: A QtObject property holds an item, a timer and a plain object, as written in Qt's QML
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property QtObject bound: inner
          property QtObject held
          property string kept: ""
          readonly property string boundName: bound ? bound.objectName : ""
          Item { id: inner; objectName: "inner" }
          Timer { id: tick }
          QtObject { id: plain }
          function hold(o) { held = o; return held === o }
          Component.onCompleted: kept = [hold(tick), hold(plain), hold(root)].join(",")
        }
        """
      Then the property "boundName" of "root" is "inner"
      And the property "kept" of "root" is "true,true,true"

    @ljos-only
    Scenario: An Object property holds an item, a timer and a plain object
      Given the QML:
        """ljos
        pragma Scripts: JavaScript
        import Ljos.Ui
        import Ljos.Core
        Item {
          id: root; objectName: "root"
          property Object bound: inner
          property Object held
          property list<Object> all
          property string kept: ""
          readonly property string boundName: bound ? bound.objectName : ""
          Item { id: inner; objectName: "inner" }
          Timer { id: tick }
          Object { id: plain }
          function hold(o) { held = o; return held === o }
          Component.onCompleted: {
            kept = [hold(tick), hold(plain), hold(root)].join(",")
            all = [tick, plain, root]
          }
        }
        """
      Then the property "boundName" of "root" is "inner"
      And the property "kept" of "root" is "true,true,true"
      And the property "all.length" of "root" is 3

  Rule: Qt's QtQml is lowered to Ljos.Core

    @ljos-only
    Scenario: The file as written in Qt's QML, lowered, holds the same numbers
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int ticks: 0
          property int heard: 0
          property int doubled: -1
          property bool ready: false
          QtObject { id: counter; objectName: "counter"; property int count: 0; signal bumped() }
          Timer {
            interval: 100; running: root.ready
            onTriggered: { root.ticks += 1; counter.count += 3; counter.bumped() }
          }
          Connections { target: counter; function onBumped() { root.heard += 1 } }
          Binding { target: root; property: "doubled"; value: counter.count * 2; when: root.ready }
          Component { id: dot; Item { objectName: "dot"; width: 7 } }
          Component.onCompleted: { ready = true; dot.createObject(root) }
        }
        """
      Then the property "doubled" of "root" is 0
      And the property "width" of "dot" is 7
      When 150 milliseconds pass
      Then the property "ticks" of "root" is 1
      And the property "heard" of "root" is 1
      And the property "count" of "counter" is 3
      And the property "doubled" of "root" is 6
      When 200 milliseconds pass
      Then the property "ticks" of "root" is 1

    @ljos-only @headless
    Scenario: A file that names what QtQml has imports Ljos.Core when it is migrated
      Given the file "Pulse.qml":
        """qml
        import QtQuick
        Item {
          property int ticks: 0
          Timer { interval: 100; running: true; onTriggered: parent.ticks += 1 }
        }
        """
      And the file "Clock.qml":
        """qml
        import QtQml
        QtObject {
          property int hours: 0
        }
        """
      And the file "Dial.qml":
        """qml
        import QtQuick
        import QtQml
        Rectangle {
          color: "#336699"
          Component.onCompleted: color = "#993366"
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        lowered ./Clock.qml (2 edits)
        renamed ./Clock.qml to Clock.ljos; files outside . were not looked in
        lowered ./Dial.qml (4 edits)
        renamed ./Dial.qml to Dial.ljos; files outside . were not looked in
        lowered ./Pulse.qml (1 edits)
        renamed ./Pulse.qml to Pulse.ljos; files outside . were not looked in
        3 files, 3 lowered, 0 kept
        """
      And the file "Pulse.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          property int ticks: 0
          Timer { interval: 100; running: true; onTriggered: parent.ticks += 1 }
        }
        """
      And the file "Clock.ljos" is:
        """ljos
        import Ljos.Core
        Object {
          property int hours: 0
        }
        """
      And the file "Dial.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Rectangle {
          fill: "#336699"
          Component.onCompleted: fill = "#993366"
        }
        """

    @ljos-only @headless
    Scenario: A file that writes a type of QtQml's imports Ljos.Core when it is migrated
      Given the file "Holder.qml":
        """qml
        import QtQuick
        Item {
          property QtObject o
          property Component c
          property list<QtObject> xs
          signal picked(QtObject o)
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """
      When the author runs "ljos migrate --write ."
      Then the file "Holder.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          property Object o
          property Component c
          property list<Object> xs
          signal picked(Object o)
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    @ljos-only @headless
    Scenario: A file that names a model of QtQml's has it from Ljos.Models, not Ljos.Core
      Given the file "Names.qml":
        """qml
        import QtQuick
        Item {
          ListModel { id: names; ListElement { name: "a" } }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        lowered ./Names.qml (1 edits)
        renamed ./Names.qml to Names.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "Names.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Models
        Item {
          ListModel { id: names; ListElement { name: "a" } }
        }
        """

    @ljos-only @headless
    Scenario: A file that names nothing of QtQml's is lowered without Ljos.Core
      Given the file "Swatch.qml":
        """qml
        import QtQuick
        Rectangle { width: 40; height: 40; color: "#336699" }
        """
      When the author runs "ljos migrate --write ."
      Then the file "Swatch.ljos" is:
        """ljos
        import Ljos.Ui
        Rectangle { width: 40; height: 40; fill: "#336699" }
        """

    @ljos-only @headless
    Scenario: A script that names QtObject keeps its file, as Object there is JavaScript's
      Given the file "Kinds.qml":
        """qml
        import QtQuick
        Item {
          property QtObject o
          function plain(v) { return v instanceof QtObject }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        kept ./Kinds.qml:4:43: `QtObject` is `Object` in Ljós's API, which a script reads as JavaScript's
        1 files, 0 lowered, 1 kept
        """

  # Ljos.Core's `Object` is a type, and JavaScript's `Object` is a global of every script. A script
  # that calls `Object.assign` or `Object.keys` means JavaScript's in Qt's QML, where no type is
  # called `Object`, and in Ljós's API too, where a script's globals come before the types the file
  # imports. So such a file is lowered: the lowered file imports Ljos.Core and still calls
  # JavaScript's. The same holds for every global of JavaScript's (`Math`, `JSON`, `Array`, …) that a
  # module of Ljós's may one day have a type of.
  Rule: A script's globals are JavaScript's beside the types of Ljos.Core

    @qt-parity
    Scenario: A script calls JavaScript's Object beside a QtObject, as written in Qt's QML
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property QtObject holder: QtObject { property int n: 2 }
          readonly property var merged: Object.assign({ a: 1 }, { b: holder.n })
          readonly property string keys: Object.keys(merged).join(",")
          readonly property int entries: Object.entries(merged).length
          readonly property string text: JSON.stringify(merged)
          readonly property bool listed: Array.isArray(Object.values(merged))
          readonly property int most: Math.max(merged.a, merged.b)
        }
        """
      Then the property "keys" of "root" is "a,b"
      And the property "entries" of "root" is 2
      And the property "listed" of "root" is true
      And the property "most" of "root" is 2

    @ljos-only
    Scenario: A script calls JavaScript's Object beside Ljos.Core's Object in Ljós's API
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          id: root; objectName: "root"
          Object { id: holder; property int n: 2 }
          readonly property string keys: Object.keys(Object.assign({ a: 1 }, { b: holder.n })).join(",")
          readonly property int entries: Object.entries({ a: 1, b: holder.n }).length
          readonly property string text: JSON.stringify(Object.assign({}, { a: 1 }))
          readonly property bool listed: Array.isArray(Object.values({ a: 1, b: holder.n }))
          readonly property int most: Math.max(1, holder.n)
        }
        """
      Then the property "keys" of "root" is "a,b"
      And the property "entries" of "root" is 2
      And the property "listed" of "root" is true
      And the property "most" of "root" is 2

    @ljos-only @headless
    Scenario: A file whose script calls JavaScript's Object is lowered to import Ljos.Core
      Given the file "Merge.qml":
        """qml
        import QtQuick
        Item {
          property QtObject holder: QtObject { property int n: 2 }
          readonly property var merged: Object.assign({ a: 1 }, { b: holder.n })
          readonly property string keys: Object.keys(merged).join(",")
          function plain(v) { return typeof v === "object" && Object.getPrototypeOf(v) === Object.prototype }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        lowered ./Merge.qml (4 edits)
        scripts of ./Merge.qml stay JavaScript: typed, ljos check finds 5
        renamed ./Merge.qml to Merge.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "Merge.ljos" is:
        """ljos
        pragma Scripts: JavaScript
        import Ljos.Ui
        import Ljos.Core
        Item {
          property Object holder: Object { property int n: 2 }
          readonly property unknown merged: Object.assign({ a: 1 }, { b: holder.n })
          readonly property string keys: Object.keys(merged).join(",")
          function plain(v) { return typeof v === "object" && Object.getPrototypeOf(v) === Object.prototype }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    # A file of the project called `Object` is the type Qt's file names, not JavaScript's global:
    # the lowered file would read another `Object`, so the file stays as written.
    @ljos-only @headless
    Scenario: A script that names a file of the project called Object keeps its file
      Given the file "objects/Object.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "objects/Main.qml":
        """qml
        import QtQuick
        Item {
          Timer { }
          readonly property var made: Object
        }
        """
      When the author runs "ljos migrate objects"
      Then the command prints:
        """
        kept objects/Main.qml:4:31: `Object` is a file of the project, and Ljos.Core, which the lowered file imports, has a `Object` that would be found first
        kept objects/Object.qml:1:1: it is used by `Main.qml`, which is kept: `Object` is a file of the project, and Ljos.Core, which the lowered file imports, has a `Object` that would be found first
        2 files, 0 lowered, 2 kept
        """
