# Sources:
#   https://doc.qt.io/qt-6/qtqml-typesystem-enumerations.html
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#attached-properties-and-attached-signal-handlers
#   https://doc.qt.io/qt-6/qtqml-syntax-imports.html#importing-into-a-qualified-local-namespace
#   https://doc.qt.io/qt-6/qtqml-javascript-resources.html
#   https://tc39.es/ecma262/2024/#sec-property-accessors (`a.b` and `a["b"]` are one read)
# Verified on Qt 6.12.1 (qmltestrunner, offscreen).

@qt-parity
Feature: A member of a type is the same however it is named
  In JavaScript `a.b` and `a["b"]` are one read. A type a script names is a
  value like any other: its enumerations, what it attached and what a
  singleton has are read by a name in brackets, by a name worked out while
  the script runs, by a destructuring, and off a variable the type was put
  in, with the value the dotted member has.

  Rule: A native type has its keys by name

    Background:
      Given the file "Direct.qml":
        """qml
        import QtQuick
        Item {
          property string key: "Contain"
          property string scope: "PositionMode"
          property string unknown: "Nowhere"
          property var held: ListView
          property var list: [ListView, Text]
          property var boxed: ({ type: ListView })
          function read(type, name) { return type[name] }

          property var constant: ListView["Contain"]
          property var template: ListView[`Contain`]
          property var computed: ListView[key]
          property var joined: ListView["Con" + "tain"]
          property var optional: ListView?.["Contain"]
          property var optionalComputed: ListView?.[key]
          property var inherited: ListView["BottomRight"]
        }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Direct {
          objectName: "root"
          property var destructured: { const { Contain } = ListView; return Contain }
          property var renamed: { const { "Contain": c, Nowhere = 12 } = ListView; return [c, Nowhere] }
          property var variable: { const t = ListView; return [t.Contain, t["Contain"], t[key]] }
          property var argument: read(ListView, "Contain")
          property var ofHeld: [held.Contain, held["Contain"], held[key]]
          property var ofList: [list[0][key], list[1]["AlignRight"]]
          property var ofBoxed: boxed.type[key]
          property var chosen: (ListView ?? Text)[key]
          property var reflected: Reflect.get(ListView, key)
          property var scoped: [ListView["PositionMode"]["Contain"], ListView[scope][key],
                                ListView.PositionMode["Contain"], ListView["PositionMode"].Contain]
          property var others: [Text["AlignRight"], Font["Bold"], ScrollBar["AlwaysOn"], Component["Ready"]]
          property var ofQt: [Qt["AlignRight"], Qt[["Align", "Right"].join("")]]
          property var nowhere: [typeof ListView["Nowhere"], typeof ListView[unknown], typeof ListView["nowhere"],
                                 typeof ListView[scope][unknown], typeof Text[unknown], typeof ListView[4]]
          property var has: ["Contain" in ListView, key in held, "Nowhere" in ListView]
          property var picked: { switch (4) { case ListView[key]: return "the key"; default: return "no key" } }
        }
        """

    Scenario Outline: The key read into <property>
      Then the property "<property>" of "root" is <value>
      And the log has no warnings

      Examples:
        | property         | value            |
        | constant         | 4                |
        | template         | 4                |
        | computed         | 4                |
        | joined           | 4                |
        | optional         | 4                |
        | optionalComputed | 4                |
        | inherited        | 8                |
        | destructured     | 4                |
        | renamed          | [4, 12]          |
        | variable         | [4, 4, 4]        |
        | argument         | 4                |
        | ofHeld           | [4, 4, 4]        |
        | ofList           | [4, 2]           |
        | ofBoxed          | 4                |
        | chosen           | 4                |
        | reflected        | 4                |
        | scoped           | [4, 4, 4, 4]     |
        | others           | [2, 700, 2, 1]   |
        | ofQt             | [2, 2]           |
        | picked           | "the key"        |

    Scenario: A name the type does not have is undefined, and reading it does not throw
      Then the property "nowhere" of "root" is ["undefined", "undefined", "undefined", "undefined", "undefined", "undefined"]
      And the property "has" of "root" is [true, true, false]
      And the log has no warnings

  Rule: A type a file declares has its keys by name

    Background:
      Given the file "Badge.qml":
        """qml
        import QtQuick
        Item {
          enum Tone { Calm, Loud = 5 }
          enum Shape { Round = 11, Square }
        }
        """
      And the file "Alarm.qml":
        """qml
        Badge { enum Level { Red = 9 } }
        """
      And the file "Rows.qml":
        """qml
        import QtQuick
        ListView { enum Side { Near = 9 } }
        """
      And the QML:
        """qml
        import QtQuick
        import "." as Here
        Item {
          id: root
          objectName: "root"
          property string key: "Loud"
          property string scope: "Tone"
          property string near: "Near"
          property string contain: "Contain"
          property string typeName: "Badge"
          property var held: Badge
          property var heldRows: Rows

          property var named: [Badge["Loud"], Badge[key], held[key], Badge["Tone"]["Loud"], Badge[scope][key]]
          property var taken: { const { Square, Shape } = Badge; return [Square, Shape["Round"]] }
          property var derived: [Alarm["Red"], Alarm[key], Alarm["Level"]["Red"], Alarm["Tone"][key]]
          property var rows: [Rows["Near"], Rows[near], Rows["Side"][near]]
          property var rowsNative: [Rows["Contain"], Rows[contain], Rows["PositionMode"][contain]]
          property var rowsHeld: [heldRows["Near"], heldRows[near], heldRows[contain]]
          property var rowsTaken: { const { Near, Contain } = Rows; return [Near, Contain] }
          property var behind: [Here["Badge"]["Loud"], Here.Badge[key], Here[typeName][key], Here["Rows"][near]]
          property var nowhere: [typeof Badge["Nowhere"], typeof Alarm["Nowhere"], typeof Rows["Nowhere"]]
        }
        """

    Scenario Outline: The keys read into <property>
      Then the property "<property>" of "root" is <value>
      And the log has no warnings

      Examples:
        | property   | value                                   |
        | named      | [5, 5, 5, 5, 5]                         |
        | taken      | [12, 11]                                |
        | derived    | [9, 5, 9, 5]                            |
        | rows       | [9, 9, 9]                               |
        | rowsNative | [4, 4, 4]                               |
        | rowsHeld   | [9, 9, 4]                               |
        | rowsTaken  | [9, 4]                                  |
        | behind     | [5, 5, 5, 9]                            |
        | nowhere    | ["undefined", "undefined", "undefined"] |

  Rule: A type behind the name of an import has its keys by name

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick as Q
        import QtQuick.Controls as C
        Item {
          objectName: "root"
          property string type: "ListView"
          property string key: "Contain"
          property string unknown: "Nowhere"
          property var held: Q
          property var named: [Q.ListView["Contain"], Q["ListView"].Contain, Q["ListView"]["Contain"], Q.ListView[key]]
          property var computed: [Q[type][key], Q?.[type]?.[key], C["ScrollBar"]["AlwaysOn"]]
          property var ofHeld: [held.ListView.Contain, held[type][key]]
          property var taken: { const { ListView: L, Text: T } = Q; return [L[key], T.AlignRight] }
          property var nowhere: [typeof Q["Nowhere"], typeof Q[unknown], typeof Q["nowhere"]]
          property var has: ["ListView" in Q, "Nowhere" in Q]
          property var made: { const { Item: Kind, Text: Other } = Q; return [this instanceof Kind, this instanceof Other] }
        }
        """

    Scenario Outline: The keys read into <property>
      Then the property "<property>" of "root" is <value>
      And the log has no warnings

      Examples:
        | property | value                                   |
        | named    | [4, 4, 4, 4]                            |
        | computed | [4, 4, 2]                               |
        | ofHeld   | [4, 4]                                  |
        | taken    | [4, 2]                                  |
        | nowhere  | ["undefined", "undefined", "undefined"] |
        | has      | [true, false]                           |

  Rule: A singleton has its keys and its members by name

    Background:
      Given the file "qmldir":
        """
        singleton Theme Theme.qml
        """
      And the file "Theme.qml":
        """qml
        pragma Singleton
        import QtQuick
        QtObject {
          enum Mode { Light = 2, Dark }
          property int base: 4
          function twice() { return base * 2 }
        }
        """
      And the QML:
        """qml
        import QtQuick
        import "."
        import "." as Here
        Item {
          objectName: "root"
          property string key: "Dark"
          property string scope: "Mode"
          property string member: "base"
          property string type: "Theme"
          property var held: Theme
          property var keys: [Theme["Dark"], Theme[key], held[key], Theme["Mode"]["Dark"], Theme[scope][key]]
          property var taken: { const { Light, base } = Theme; return [Light, base] }
          property var members: [Theme["base"], Theme[member], Theme["twice"]()]
          property var behind: [Here["Theme"]["Dark"], Here.Theme[key], Here[type][key], Here[type][member]]
          property var nowhere: [typeof Theme["Nowhere"], typeof Theme["nowhere"]]
          property var has: ["Dark" in Theme, "base" in Theme, "Nowhere" in Theme]
          function grow() { Theme["base"] = 7 }
        }
        """

    Scenario Outline: What is read into <property>
      Then the property "<property>" of "root" is <value>
      And the log has no warnings

      Examples:
        | property | value                      |
        | keys     | [3, 3, 3, 3, 3]            |
        | taken    | [2, 4]                     |
        | members  | [4, 4, 8]                  |
        | behind   | [3, 3, 3, 4]               |
        | nowhere  | ["undefined", "undefined"] |
        | has      | [true, true, false]        |

    Scenario: A member written by name is the singleton's, and what reads it by name follows
      When the method "grow" of "root" is called
      Then the property "members" of "root" is [7, 7, 14]

  Rule: What a type attached is read and written by name

    Background:
      Given the file "Rows.qml":
        """qml
        import QtQuick
        ListView { enum Side { Near = 9 } }
        """
      And the QML:
        """qml
        import QtQuick
        ListView {
          id: root
          objectName: "root"
          width: 50; height: 50
          model: 1
          property string outside: String(ListView["view"])
          property var kinds: [typeof Component["onCompleted"], typeof Component["completed"]]
          delegate: Item {
            id: row
            objectName: "row"
            width: 5; height: 5
            property string member: "view"
            property var type: ListView
            property var rows: Rows
            property var views: [ListView["view"] === root, ListView[member] === root, type[member] === root]
            property var fromDerived: [Rows["view"] === root, Rows[member] === root, rows[member] === root]
            property var together: { const { view, Contain } = ListView; return [view === root, Contain] }
            property bool current: ListView["isCurrentItem"]
            property var enabledKeys: [Keys["enabled"]]
            function stop() { Keys["enabled"] = false }
          }
        }
        """

    Scenario: The attached object's own members are read by name, and the type's keys beside them
      Then the property "outside" of "root" is "null"
      And the property "kinds" of "root" is ["object", "function"]
      And the property "views" of "row" is [true, true, true]
      And the property "fromDerived" of "row" is [true, true, true]
      And the property "together" of "row" is [true, 4]
      And the property "current" of "row" is true
      And the log has no warnings

    Scenario: A member written by name is written to the attached object
      When the method "stop" of "row" is called
      Then the property "enabledKeys" of "row" is [false]

  Rule: What a type attached to another object is read off that object by name

    Scenario: The attached object of an item beside the script's
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        GridLayout {
          objectName: "root"
          property var rows: [first.Layout.row, first["Layout"].row, first["Layout"]["row"], first?.["Layout"].row]
          property int follows: first["Layout"].column
          function move() { first["Layout"]["column"] = 4 }
          Item { id: first; Layout.row: 3; Layout.column: 1 }
        }
        """
      Then the property "rows" of "root" is [3, 3, 3, 3]
      And the property "follows" of "root" is 1
      When the method "move" of "root" is called
      Then the property "follows" of "root" is 4

    Scenario: The attached object of an item by a name worked out as it runs
      Given the file "read.js":
        """js
        function row(item, name) { return item[name].row; }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        import QtQuick.Controls as C
        import "read.js" as Read
        GridLayout {
          objectName: "root"
          property string key: "Layout"
          property var rows: [first[key].row, first?.[key].row, Reflect.get(first, key).row, Read.row(first, key)]
          property bool same: first[key] === first.Layout
          property var none: ["Nowhere", "ToolTip", "layout"].map(name => typeof first[name])
          property bool asked: key in first
          Item { id: first; Layout.row: 3 }
        }
        """
      Then the property "rows" of "root" is [3, 3, 3, 3]
      And the property "same" of "root" is true
      And the property "none" of "root" is ["undefined", "undefined", "undefined"]
      And the property "asked" of "root" is false
      And the log has no warnings

  # A name an object has no member of is looked up among what the file of the
  # script imports, as Qt's engine does it. No member starts with a capital, so
  # none competes with a type's name.
  Rule: A type in scope is read off an object by its name

    Background:
      Given the file "MyList.qml":
        """qml
        import QtQuick
        ListView { enum Mode { Slow, Fast } }
        """
      And the file "Plain.qml":
        """qml
        import QtQuick
        Item { enum Kind { Calm, Loud = 5 } }
        """

    Scenario: A type of a module is the one its bare name is
      Given the QML:
        """qml
        import QtQuick
        import QtQml
        Item {
          objectName: "root"
          property string key: "Text"
          property var same: [first["Text"] === Text, first.Text === Text, first[key] === Text, first?.[key] === Text, plain[key] === Text]
          property var keys: [first["Text"].AlignRight, first.Easing.InQuad, first["Font"].Bold]
          property bool made: first instanceof first["Item"]
          property var qt: [first["Qt"] === Qt, first.Qt === Qt]
          property string attached: typeof first["Component"].completed
          property bool taken: { const { Text: it } = first; return it === Text }
          Item { id: first }
          QtObject { id: plain }
        }
        """
      Then the property "same" of "root" is [true, true, true, true, true]
      And the property "keys" of "root" is [2, 1, 700]
      And the property "made" of "root" is true
      And the property "qt" of "root" is [true, true]
      And the property "attached" of "root" is "function"
      And the property "taken" of "root" is true
      And the log has no warnings

    # A file of the project's comes before JavaScript's own name.
    Scenario: A component of the project's that is named as JavaScript's Map is
      Given the file "Map.qml":
        """qml
        import QtQuick
        Item { enum Scale { Small, Large = 3 } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string key: "Map"
          property var same: [first.Map === Map, first["Map"] === Map, first[key] === Map]
          property var keys: [Map.Large, first.Map.Large, first[key].Large]
          Item { id: first }
        }
        """
      Then the property "same" of "root" is [true, true, true]
      And the property "keys" of "root" is [3, 3, 3]
      And the log has no warnings

    Scenario: A component of the project's is the one its bare name is
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          component Part: Item {}
          property string key: "Plain"
          property var same: [first.Plain === Plain, first["Plain"] === Plain, first[key] === Plain, first.Part === Part]
          property var keys: [first["Plain"].Loud, first.Plain.Kind.Loud]
          property var list: [first.MyList === first["MyList"], first["MyList"].view === null, first["MyList"].Fast]
          Item { id: first }
        }
        """
      Then the property "same" of "root" is [true, true, true, true]
      And the property "keys" of "root" is [5, 5]
      And the property "list" of "root" is [true, true, 1]
      And the log has no warnings

    Scenario: A singleton is its object
      Given the file "Theme.qml":
        """qml
        pragma Singleton
        import QtQuick
        QtObject { property int base: 12 }
        """
      And the file "qmldir":
        """
        singleton Theme 1.0 Theme.qml
        """
      And the QML:
        """qml
        import QtQuick
        import "."
        Item {
          objectName: "root"
          property string key: "Application"
          property var same: [first["Theme"] === Theme, first[key] === Application]
          property int base: first.Theme.base
          Item { id: first }
        }
        """
      Then the property "same" of "root" is [true, true]
      And the property "base" of "root" is 12
      And the log has no warnings

    Scenario: A singleton gives them in its own file, and by its type's name it does not
      Given the file "qmldir":
        """
        singleton Theme 1.0 Theme.qml
        singleton Inner 1.0 Inner.qml
        """
      And the file "Inner.qml":
        """qml
        pragma Singleton
        import QtQuick
        QtObject { property string title: "inner" }
        """
      And the file "Theme.qml":
        """qml
        pragma Singleton
        import QtQuick
        QtObject {
          id: theme
          property string key: "Inner"
          property string byId: theme[key].title
          property string byThis: this[key].title
        }
        """
      And the QML:
        """qml
        import QtQuick
        import "."
        Item {
          objectName: "root"
          property string key: "Inner"
          property var inside: [Theme.byId, Theme.byThis]
          property var outside: [typeof Theme[key], typeof Theme["Text"]]
        }
        """
      Then the property "inside" of "root" is ["inner", "inner"]
      And the property "outside" of "root" is ["undefined", "undefined"]

    Scenario: The name of an import has its types behind it, attached to the object read
      Given the file "parts/Inner.qml":
        """qml
        import QtQuick
        Item { enum Depth { Shallow, Deep = 5 } }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls as C
        import "parts" as D
        Item {
          objectName: "root"
          C.ToolTip.text: "of the root"
          property string key: "C"
          property var text: [first.C.ToolTip.text, first["C"]["ToolTip"].text, first[key].ToolTip.text]
          property var keys: [first[key].AbstractButton.TextOnly, first["D"].Inner.Deep]
          property var has: ["ToolTip" in first[key], "Nowhere" in first[key]]
          property string bare: typeof first["ToolTip"]
          Item { id: first; C.ToolTip.text: "of the first" }
        }
        """
      Then the property "text" of "root" is ["of the first", "of the first", "of the first"]
      And the property "keys" of "root" is [1, 5]
      And the property "has" of "root" is [true, false]
      And the property "bare" of "root" is "undefined"
      And the log has no warnings

    Scenario: The file the script is written in says what is in scope
      Given the file "Bare.qml":
        """qml
        import QtQml
        QtObject { function has(object, name) { return object[name] !== undefined } }
        """
      And the file "read.js":
        """js
        function same(object, name, type) { return object[name] === type; }
        """
      And the file "library.js":
        """js
        .pragma library
        function read(object, name) { return typeof object[name]; }
        """
      And the QML:
        """qml
        import QtQuick
        import "read.js" as Read
        import "library.js" as Library
        Item {
          objectName: "root"
          property var bare: ["Text", "QtObject"].map(name => reader.has(first, name))
          property var script: [Read.same(first, "Text", Text), Read.same(first, "Plain", Plain)]
          property string library: Library.read(first, "Text")
          property Bare reader: Bare {}
          Item { id: first }
        }
        """
      Then the property "bare" of "root" is [false, true]
      And the property "script" of "root" is [true, true]
      And the property "library" of "root" is "undefined"
      And the log has no warnings

    Scenario: It is no member of the object, and only an object of the file's has it
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string key: "Text"
          property var none: ["Nowhere", "Math", "text"].map(name => typeof first[name])
          property var listed: []
          property var others: [first.Keys, Application, Qt, Text, first.childrenRect].map(other => typeof other[key])
          property string written
          function ask() {
            listed = [key in first, Object.keys(first).includes(key)]
            try { first[key] = 1 } catch (error) { written = error.message }
          }
          Item { id: first }
        }
        """
      When the method "ask" of "root" is called
      Then the property "none" of "root" is ["undefined", "undefined", "undefined"]
      And the property "listed" of "root" is [false, false]
      And the property "others" of "root" is ["undefined", "undefined", "undefined", "undefined", "undefined"]
      And the property "written" of "root" is "Cannot assign to non-existent property \"Text\""
      And the log has no warnings

  # No text of these files spells the name the script reads.
  Rule: The name may be put together as the script runs

    Scenario: A component of the file's directory
      Given the file "Plain.qml":
        """qml
        import QtQuick
        Item { enum Kind { Calm, Loud = 5 } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property Item kept: first
          property var read: []
          property string missing
          function name(parts) { return parts.join("") }
          function look() {
            const { [name(["Pl", "ain"])]: taken } = first
            read = [first[name(["Pl", "ain"])], first?.[name(["Pl", "ain"])], kept[name(["Pl", "ain"])],
                    this[name(["Pl", "ain"])], Reflect.get(first, name(["Pl", "ain"])), taken].map(type => type.Loud)
            missing = typeof first[name(["Pl", "ane"])]
          }
          Item { id: first }
        }
        """
      When the method "look" of "root" is called
      Then the property "read" of "root" is [5, 5, 5, 5, 5, 5]
      And the property "missing" of "root" is "undefined"
      And the log has no warnings

    Scenario: A component of a directory the file imports, and one behind the import's name
      Given the file "parts/Inner.qml":
        """qml
        import QtQuick
        Item { enum Depth { Shallow, Deep = 5 } }
        """
      And the file "more/Outer.qml":
        """qml
        import QtQuick
        Item { enum Reach { Near, Far = 8 } }
        """
      And the QML:
        """qml
        import QtQuick
        import "parts"
        import "more" as M
        Item {
          objectName: "root"
          property var read: []
          property string bare
          function name(parts) { return parts.join("") }
          function look() {
            read = [first[name(["In", "ner"])].Deep, first.M[name(["Out", "er"])].Far,
                    first["M"][name(["Out", "er"])].Far, first[name(["", "M"])][name(["Out", "er"])].Far]
            bare = typeof first[name(["Out", "er"])]
          }
          Item { id: first }
        }
        """
      When the method "look" of "root" is called
      Then the property "read" of "root" is [5, 8, 8, 8]
      And the property "bare" of "root" is "undefined"
      And the log has no warnings

    Scenario: A type and a singleton of a module, by the names its qmldir gives them
      Given the file "Kit/qmldir":
        """
        module Kit
        singleton Look 1.0 Style.qml
        Badge 1.0 Shield.qml
        """
      And the file "Kit/Style.qml":
        """qml
        pragma Singleton
        import QtQuick
        QtObject { property int base: 7 }
        """
      And the file "Kit/Shield.qml":
        """qml
        import QtQuick
        Item { enum Tone { Calm, Loud = 5 } }
        """
      And the QML:
        """qml
        import QtQuick
        import Kit
        import Kit as K
        Item {
          objectName: "root"
          property var read: []
          function name(parts) { return parts.join("") }
          function look() {
            read = [first[name(["Lo", "ok"])].base, first[name(["Bad", "ge"])].Loud,
                    first.K[name(["Lo", "ok"])].base, first.K[name(["Bad", "ge"])].Loud]
          }
          Item { id: first }
        }
        """
      When the method "look" of "root" is called
      Then the property "read" of "root" is [7, 5, 7, 5]
      And the log has no warnings

    Scenario: An inline component, and not the file itself
      Given the file "Own.qml":
        """qml
        import QtQuick
        Item {
          id: own
          enum Kind { Calm, Loud = 5 }
          component Part: Item {}
          function name(parts) { return parts.join("") }
          function part() { return own[name(["Pa", "rt"])] === Part }
          function itself() { return typeof own[name(["Ow", "n"])] }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Own {
          objectName: "root"
          property var read: [part(), itself()]
        }
        """
      Then the property "read" of "root" is [true, "undefined"]
      And the log has no warnings

  Rule: Qt is behind the name of an import of QtQuick and of QtQml

    Scenario: It is the one Qt the file has
      Given the QML:
        """qml
        import QtQuick
        import QtQuick as Q
        import QtQml as M
        import QtQuick.Controls as C
        Item {
          objectName: "root"
          property string key: "Qt"
          property var same: [Q.Qt === Qt, Q["Qt"] === Qt, Q[key] === Qt, M.Qt === Qt, M[key] === Qt]
          property var members: [Q.Qt.AlignRight, Q[key].AlignRight]
          property bool has: key in Q
          property string controls: typeof C[key]
        }
        """
      Then the property "same" of "root" is [true, true, true, true, true]
      And the property "members" of "root" is [2, 2]
      And the property "has" of "root" is true
      And the property "controls" of "root" is "undefined"
      And the log has no warnings

  Rule: Easing is of QtQml as well as of QtQuick

    Scenario: A file that imports QtQml alone has its keys
      Given the QML:
        """qml
        import QtQml
        import QtQml as M
        QtObject {
          objectName: "root"
          property string key: "OutCubic"
          property var keys: [Easing.OutCubic, Easing[key], M.Easing.OutCubic, M["Easing"][key]]
        }
        """
      Then the property "keys" of "root" is [6, 6, 6, 6]
      And the log has no warnings

  Rule: A type prints its module and name, and lists nothing

    Scenario: Its keys are read by name, and no listing has them
      Given the file "Badge.qml":
        """qml
        import QtQuick
        Item { enum Tone { Calm, Loud = 5 } }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Item {
          objectName: "root"
          property string key: "AlignRight"
          property var text: ["" + Text, String(Text), `${Text}`, String(Shape), String(Badge)]
          property var listed: [Text, Badge, Text.HAlignment, Badge.Tone].map(type => Object.keys(type).length)
          property string json: JSON.stringify(Text)
          property var read: [Text.AlignRight, Text[key], Text.HAlignment[key], Badge.Loud, key in Text]
        }
        """
      Then the property "text" of "root" is ["QtQuick/Text", "QtQuick/Text", "QtQuick/Text", "QtQuick.Shapes/Shape", "Badge"]
      And the property "listed" of "root" is [0, 0, 0, 0]
      And the property "json" of "root" is "{}"
      And the property "read" of "root" is [2, 2, 2, 5, true]
      And the log has no warnings

  # Reading `onPoke` gives an object a script connects through, of an attached
  # type's signal and of an item's own alike. It is no function to call.
  Rule: The handler of a signal is read by name as it is with a dot

    Scenario: Of what a type attached and of an item's own signals
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int hits: 0
          property var attached: [typeof Component.onCompleted, typeof Component["onCompleted"], typeof Keys["onPressed"]]
          property var own: [typeof other.onPoke, typeof other["onPoke"], typeof other["onTallyChanged"]]
          property var none: [typeof other["onNowhere"], typeof other["onpoke"], typeof other["on"], typeof Text["onLinkActivated"]]
          property var has: ["onPoke" in other, "onNowhere" in other]
          property string method: typeof other["onReal"]
          function hit() { hits++ }
          function listen() { other["onPoke"].connect(hit) }
          function leave() { other.onPoke.disconnect(hit) }
          function poke() { other.poke() }
          Item { id: other; property int tally: 0; signal poke(); function onReal() { } }
        }
        """
      Then the property "attached" of "root" is ["object", "object", "object"]
      And the property "own" of "root" is ["object", "object", "object"]
      And the property "none" of "root" is ["undefined", "undefined", "undefined", "undefined"]
      And the property "has" of "root" is [true, false]
      And the property "method" of "root" is "function"
      And the log has no warnings
      When the method "listen" of "root" is called
      And the method "poke" of "root" is called
      Then the property "hits" of "root" is 1
      When the method "leave" of "root" is called
      And the method "poke" of "root" is called
      Then the property "hits" of "root" is 1

  Rule: An imported script reads a type by name

    Scenario: A type it imports itself and one it is given
      Given the file "read.js":
        """js
        .import QtQuick as Quick
        function given(type, name) { return type[name]; }
        function own(name) { return Quick.ListView[name]; }
        function any(type, name) { return Quick[type][name]; }
        function named() { return [Quick.ListView["Contain"], Quick["ListView"]["Contain"], typeof Quick["Nowhere"]]; }
        """
      And the QML:
        """qml
        import QtQuick
        import "read.js" as Read
        Item {
          objectName: "root"
          property var given: [Read.given(ListView, "Contain"), Read["given"](Text, "AlignRight")]
          property var own: [Read.own("Contain"), Read.any("Text", "AlignRight")]
          property var named: Read.named()
        }
        """
      Then the property "given" of "root" is [4, 2]
      And the property "own" of "root" is [4, 2]
      And the property "named" of "root" is [4, 4, "undefined"]
      And the log has no warnings

  # Qt drops the write without a word. Ljós runs scripts strict, where a write
  # that cannot be made throws; either way the key keeps its value.
  Rule: A key keeps its value

    Scenario: A script that writes a key does not change it for the others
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
          property var after
          function attempt(write) { try { write() } catch (e) { } }
          function look() {
            attempt(() => { ListView["Contain"] = 9 })
            attempt(() => { ListView.Contain = 9 })
            attempt(() => { ListView.PositionMode.Contain = 9 })
            attempt(() => { Badge["Loud"] = 9 })
            attempt(() => { Badge.Loud = 9 })
            attempt(() => { Badge.Tone.Loud = 9 })
            attempt(() => { delete ListView["Contain"] })
            after = [ListView.Contain, ListView["Contain"], ListView.PositionMode.Contain,
                     Badge.Loud, Badge["Loud"], Badge.Tone.Loud]
          }
        }
        """
      When the method "look" of "root" is called
      Then the property "after" of "root" is [4, 4, 4, 5, 5, 5]
