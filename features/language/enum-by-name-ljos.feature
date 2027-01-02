# Sources:
#   docs/DIALECT.md (§4.3.1: enums; §4.4: typed modules)
#   docs/ARCHITECTURE.md (section 5.4: code compiled ahead of time)
#   docs/research/14-tree-shaking.md (what a shaken build leaves out)
#   features/language/enum-by-name.feature (what a name in brackets reads, on Qt too)
# What only Ljós has: its own files, typed modules, code compiled ahead of
# time, builds cut down to what they reach, and `ljos check`.

@ljos-only
Feature: A member of a type is the same however it is named, in everything Ljós makes of a file
  `ListView["Contain"]` is `ListView.Contain` in a `.ljos` file and in the
  TypeScript beside it, in code compiled ahead of time, in a build cut down
  to what the program reaches, and to `ljos check`.

  Rule: A .ljos file and a typed module read a type by name

    Scenario: Keys written out, worked out, and read in a module's function
      Given the file "keys.ts":
        """ts
        export function read<T, K extends keyof T>(type: T, name: K): T[K] {
            return type[name]
        }
        export function contain(type: unknown): unknown {
            return typeof type === "object" && type !== null && "Contain" in type ? type.Contain : undefined
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Ui as Ui
        import "keys.ts" as Keys
        Item {
          objectName: "root"
          property string key: "Contain"
          property int written: ListView["Contain"]
          property int scoped: ListView["PositionMode"]["Contain"]
          property int behind: Ui["ListView"]["Contain"]
          property unknown worked: ListView[key]
          property unknown workedBehind: Ui["ListView"][key]
          property int inModule: Keys.read(ListView, "Contain")
          property unknown unknownInModule: Keys.contain(ListView)
        }
        """
      When "Main.ljos" is loaded
      Then the property "written" of "root" is 4
      And the property "scoped" of "root" is 4
      And the property "behind" of "root" is 4
      And the property "worked" of "root" is 4
      And the property "workedBehind" of "root" is 4
      And the property "inModule" of "root" is 4
      And the property "unknownInModule" of "root" is 4
      When the property "key" of "root" is set to "End"
      Then the property "worked" of "root" is 2

  Rule: What else is behind a name is read by one worked out too

    Scenario: The members of Ljos.Core, a component's own, and what a type attaches
      Given the file "Main.ljos":
        """ljos
        import Ljos.Core as Core
        import Ljos.Ui
        import Ljos.Layout
        Item {
          objectName: "root"
          property string layout: "Layout"
          property string member: "url"
          property string load: "load"
          property bool sameMember: `${Core[member]("a.png")}` === `${Core.url("a.png")}`
          property bool sameLoad: Component[load] === Component.load
          property bool sameAttached: first[layout] === first.Layout
          property string noMember: typeof Core["No" + member]
          property string noAttached: typeof first["No" + layout]
          Item { id: first }
        }
        """
      When "Main.ljos" is loaded
      Then the property "sameMember" of "root" is true
      And the property "sameLoad" of "root" is true
      And the property "sameAttached" of "root" is true
      And the property "noMember" of "root" is "undefined"
      And the property "noAttached" of "root" is "undefined"
      And the log has no warnings

  # Qt drops the write without a word. That the key keeps its value on both is
  # in enum-by-name.feature.
  Rule: Writing a key throws, as every script is strict

    Scenario: A write to an enum key is a TypeError however the key is named
      Given the file "Badge.qml":
        """qml
        import QtQuick
        Item { enum Tone { Calm, Loud = 5 } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string key: "Contain"
          property var thrown: []
          function attempt(write) {
            try { write(); return "nothing" } catch (e) { return e instanceof TypeError ? "TypeError" : `${e}` }
          }
          function look() {
            thrown = [
              attempt(() => { ListView.Contain = 9 }), attempt(() => { ListView["Contain"] = 9 }),
              attempt(() => { ListView[key] = 9 }), attempt(() => { ListView.PositionMode.Contain = 9 }),
              attempt(() => { Badge.Loud = 9 }), attempt(() => { Badge["Loud"] = 9 }),
              attempt(() => { Badge.Tone.Loud = 9 })
            ]
          }
        }
        """
      When the method "look" of "root" is called
      Then the property "thrown" of "root" is ["TypeError", "TypeError", "TypeError", "TypeError", "TypeError", "TypeError", "TypeError"]

  Rule: Code compiled ahead of time reads a type by name

    Scenario: Keys written out need no JavaScript engine
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          objectName: "root"
          property int written: ListView["Contain"]
          property int scoped: ListView["PositionMode"]["End"]
          property int sum: ListView["Contain"] + Text["AlignRight"]
        }
        """
      And the files are compiled ahead of time
      And the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      Then the program carries no JavaScript engine
      And the property "written" of "root" is 4
      And the property "scoped" of "root" is 2
      And the property "sum" of "root" is 6

    Scenario: Compiled code and the script agree on every way to name a key
      Given the files are compiled ahead of time
      And the compiled code cross-check is on
      And the QML:
        """qml
        import QtQuick
        import QtQuick as Q
        Item {
          id: root
          objectName: "root"
          property string key: "Contain"
          property string type: "ListView"
          property int written: ListView["Contain"]
          property int worked: ListView[root.key]
          property int behind: Q.ListView["Contain"]
          property int workedBehind: Q[root.type][root.key]
          property int next: ListView["Contain"] + 1
          property bool missing: ListView["Nowhere"] === undefined
        }
        """
      Then the property "written" of "root" is 4
      And the property "worked" of "root" is 4
      And the property "behind" of "root" is 4
      And the property "workedBehind" of "root" is 4
      And the property "next" of "root" is 5
      And the property "missing" of "root" is true
      When the property "key" of "root" is set to "End"
      Then the property "worked" of "root" is 2
      And the property "workedBehind" of "root" is 2
      And the file "Scenario.qml" ran compiled code
      And the log has no warning matching "compiled code and the dynamic tiers differ"

  # Which of an import's types such a script reads is known only as it runs,
  # so a build cut down to what it reaches keeps each of them.
  Rule: A shaken build keeps the types a script reads by a name it works out

    Scenario: A type reached through an import's name keeps its enums
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick as Q
        Item {
          id: root
          property string type: "List" + "View"
          property string key: "Contain"
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("read", Q[root.type][root.key], Text[root.key.length === 7 ? "AlignRight" : ""])
              Qt.quit()
            }
          }
        }
        """
      When the project is packed shaken
      And the packed application runs
      Then the packed application's errors mention "debug: read 4 2"

    Scenario: A type a qmldir lists under another name than its file's is kept
      Given the file "kit/qmldir":
        """
        Badge 1.0 Tag.qml
        """
      And the file "kit/Tag.qml":
        """qml
        import QtQuick
        Item { enum Kind { Calm, Loud = 5 } }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "kit"
        Item {
          id: root
          property string part: "Ba"
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("read", root[root.part + "dge"].Loud)
              Qt.quit()
            }
          }
        }
        """
      When the project is packed shaken
      And the packed application runs
      Then the packed application's errors mention "debug: read 5"

    Scenario: A type that attaches is kept where a string names it and a key reads it
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          id: root
          property string key: "Layout"
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("read", typeof root[root.key], root[root.key].fillWidth)
              Qt.quit()
            }
          }
        }
        """
      When the project is packed shaken
      And the packed application runs
      Then the packed application's errors mention "debug: read object false"

    Scenario: A type an imported script reaches through its import's name keeps its enums
      Given the file "read.js":
        """js
        .import QtQuick as Quick
        function own(type, name) { return Quick[type][name]; }
        function written(name) { return Quick["Flickable"][name]; }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "read.js" as Read
        Item {
          id: root
          property string type: "List" + "View"
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("read", Read.own(root.type, "Contain"), Read.written("StopAtBounds"))
              Qt.quit()
            }
          }
        }
        """
      When the project is packed shaken
      And the packed application runs
      Then the packed application's errors mention "debug: read 4 0"

    Scenario: A component no text of the program names is kept where a key reads an object
      Given the file "Plain.qml":
        """qml
        import QtQuick
        Item { enum Kind { Calm, Loud = 5 } }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Item {
          id: root
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("read", root[["Pl", "ain"].join("")].Loud)
              Qt.quit()
            }
          }
        }
        """
      When the project is packed shaken
      And the packed application runs
      Then the packed application's errors mention "debug: read 5"

  # Qt gives the component here. Keeping every one a file can name for each
  # `map[key]` of a script would undo what shaking a build does.
  @qt-diverges
  Rule: A component read by a name worked out, off what is not known to be an object, is told of
    Qt gives the component here too. Keeping every component a file can name
    for each `map[key]` of a script would undo what shaking a build does, so
    the program is told instead, in every build that has the component. Writing
    the name out anywhere in the file, or reading it off an `id`, gives it.

    What is read is undefined with no warning in these cases, on purpose:
    - the name is one only a `qmldir` lists (a type of a module, or
      `Badge 1.0 Tag.qml` of a directory), as the run looks for the file
      `Badge.qml` and not for a line;
    - the key stands in a pattern that assigns: `({ [key]: found } = item)`;
    - the object is worked out itself: `(a ?? b)[key]`, `a.b[key]`;
    - the object is a property that is an alias of an `id`.
    And a name an `internal` line keeps to its own directory is told of
    though writing it out would not give it.

    Background:
      Given the file "Plain.qml":
        """qml
        import QtQuick
        Item { enum Kind { Calm, Loud = 5 } }
        """

    Scenario Outline: Off <what>
      Given the file "parts/Inner.qml":
        """qml
        import QtQuick
        Item {}
        """
      And the QML:
        """qml
        import QtQuick
        import "parts" as P
        Item {
          objectName: "root"
          property var held: first
          property var found: []
          function name(parts) { return parts.join("") }
          function off(object) { return object[name([<parts>])] }
          function look() { found = [typeof <read>, typeof <read>] }
          Item { id: first }
        }
        """
      When the method "look" of "root" is called
      Then the property "found" of "root" is ["undefined", "undefined"]
      And the log has 1 warning matching ".<name>. is read by a name worked out as the program runs"

      Examples:
        | what                         | parts        | read                         | name  |
        | a var                        | "Pl", "ain"  | held[name(["Pl", "ain"])]    | Plain |
        | a parameter                  | "Pl", "ain"  | off(first)                   | Plain |
        | an import's name in a var    | "In", "ner"  | off(first.P)                 | Inner |

    # Qt has no name for a file's own component in it either.
    Scenario: A form's own name is not told of
      Given the file "Own.ui.qml":
        """qml
        import QtQuick
        Item {
          objectName: "own"
          property var held: first
          property string found: ""
          function look() { found = typeof held[["Ow", "n"].join("")] }
          Item { id: first }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Own { }
        """
      When the method "look" of "own" is called
      Then the property "found" of "own" is "undefined"
      And the log has no warnings

    Scenario: A name written out somewhere in the file is read, and data is not told of
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property var names: ["Plain"]
          property var map: ({ Rows: 3 })
          property var held: first
          property var read: []
          function look() {
            read = [held[names[0]].Loud, map[["Ro", "ws"].join("")], typeof map[["Pl", "ain"].join("")],
                    typeof held[["No", "where"].join("")]]
          }
          Item { id: first }
        }
        """
      When the method "look" of "root" is called
      Then the property "read" of "root" is [5, 3, "undefined", "undefined"]
      And the log has no warnings

  Rule: ljos check reads a name written out in brackets as the dotted member

    Scenario: A key a type has is the type its dotted member is
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Ui as Ui
        import Ljos.Platform
        Item {
          property int place: StandardPaths["DesktopLocation"]
          property int mode: ListView["Contain"]
          property int scoped: ListView["PositionMode"]["Contain"]
          property int behind: Ui["ListView"]["Contain"]
          function centre(): Text.HAlignment { return Text["AlignHCenter"] }
          function named(): int { const key = "Contain"; return ListView[key] }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A key written in brackets is checked against where it goes
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property string wrong: ListView["Contain"]
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:3:34: error: `wrong` is a string; this gives it `ListView.Contain` [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A key a type does not have is refused as its dotted member is
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Platform
        Item {
          function dotted() { console.log(ListView.Nowhere, StandardPaths.Nowhere) }
          function named() { console.log(ListView["Nowhere"], StandardPaths["Nowhere"]) }
          function kept() { const key = "Nowhere"; console.log(ListView[key]) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:52: error: `Nowhere` has no type: the type ListView has no member of that name [ts-no-any]
        Gauge.ljos:4:75: error: `Nowhere` has no type: a StandardPaths has no member of that name [ts-no-any]
        Gauge.ljos:5:51: error: `Nowhere` has no type: the type ListView has no member of that name [ts-no-any]
        Gauge.ljos:5:77: error: `Nowhere` has no type: a StandardPaths has no member of that name [ts-no-any]
        Gauge.ljos:6:73: error: `Nowhere` has no type: the type ListView has no member of that name [ts-no-any]
        1 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    Scenario: A key an enum does not have is refused, however it is read
      Given the file "Badge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          enum Tone { Quiet, Loud }
        }
        """
      And the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Ui as Ui
        Item {
          function had(): int { return ListView.PositionMode.Contain + Ui.ListView["PositionMode"]["Contain"] + Badge.Tone.Loud }
          function dotted() { console.log(ListView.PositionMode.Nowhere) }
          function named() { console.log(ListView["PositionMode"]["Nowhere"]) }
          function behind() { console.log(Ui.ListView.PositionMode.Nowhere) }
          function own() { console.log(Badge.Tone.Nowhere) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:65: error: `Nowhere` has no type: the enum ListView.PositionMode has no key of that name [ts-no-any]
        Gauge.ljos:6:67: error: `Nowhere` has no type: the enum ListView.PositionMode has no key of that name [ts-no-any]
        Gauge.ljos:7:68: error: `Nowhere` has no type: the enum ListView.PositionMode has no key of that name [ts-no-any]
        Gauge.ljos:8:51: error: `Nowhere` has no type: the enum Badge.Tone has no key of that name [ts-no-any]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """
