# Sources:
#   https://doc.qt.io/qt-6/qtqml-javascript-hostenvironment.html
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html#isQtObject-method
#   https://developer.mozilla.org/en-US/docs/Web/JavaScript/Guide/Enumerability_and_ownership_of_properties
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1702
# https://github.com/hal-c2/ljos-ui/issues/1923

@qt-parity
Feature: An object's members are its own
  A script that lists an object's members, or asks whether it has one, gets
  the same answer whichever way it asks: the properties, signals and methods
  of the object's type, base types first, are the object's own.

  Rule: Every way to list an object gives the same names

    Scenario Outline: <way> lists what for…in lists, for each kind of object
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int own: 1
          Rectangle { id: box }
          ListModel { id: rows; ListElement { n: 1; name: "a" } }
          function each(o) { const k = []; for (const n in o) k.push(n); return k.join() }
          function way(o) { return (<names>).join() }
          function same(o) { return each(o) !== "" && way(o) === each(o) }
          property string got: [root, rows, root.anchors, box.border, root.Keys,
            Qt.application, rows.get(0)].map(same).join(" ")
        }
        """
      Then the property "got" of "root" is "true true true true true true true"

      Examples:
        | way                        | names                                |
        | Object.keys                | Object.keys(o)                       |
        | Object.entries             | Object.entries(o).map(e => e[0])     |
        | Object.getOwnPropertyNames | Object.getOwnPropertyNames(o)        |
        | Reflect.ownKeys            | Reflect.ownKeys(o)                   |
        | Object.assign              | Object.keys(Object.assign({}, o))    |

    Scenario: The names come a base type's first, the properties before the rest
      Given the QML:
        """qml
        import QtQuick
        QtObject {
          objectName: "root"
          property int a: 1
          signal s()
          function f() { }
          property string got: Object.keys(this_()).join(" ")
          function this_() { return held }
          property QtObject held: QtObject { property int a: 1; signal s(); function f() { } }
        }
        """
      Then the property "got" of "root" is "objectName a objectNameChanged aChanged s f"

    Scenario: The values are what each name reads
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property QtObject held: QtObject { objectName: "kid"; property int a: 7; function f() { } }
          property var values: Object.values(held)
          property string got: values[0] + " " + values[1] + " " + typeof values[2] + " " + typeof values[values.length - 1]
          property string entry: Object.entries(held)[1].join("=")
          property string copied: "" + Object.assign({}, held).a
        }
        """
      Then the property "got" of "root" is "kid 7 function function"
      And the property "entry" of "root" is "a=7"
      And the property "copied" of "root" is "7"

    # Qt reads every property it lists, so there the binding runs again.
    @qt-diverges
    Scenario: Listing an object reads none of its properties
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int runs: 0
          property QtObject held: QtObject { property int a: 1 }
          property int count: { runs++; return Object.keys(held).length }
          function change() { held.a = 2 }
        }
        """
      When the method "change" of "root" is called
      Then the property "runs" of "root" is 1

    Scenario: Reading a method leaves the list as it was
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property bool same: false
          Component.onCompleted: {
            const before = Object.keys(this_()).join()
            this_().forceActiveFocus(); this_().toString(); this_().widthChanged
            same = before === Object.keys(this_()).join() && before === Object.getOwnPropertyNames(this_()).join()
          }
          Item { id: kid }
          function this_() { return kid }
        }
        """
      Then the property "same" of "root" is true

    Scenario: A group is listed by its own members
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          id: root
          objectName: "root"
          property var names: Object.keys(root.border)
          property bool has: ["width", "color"].every(n => names.includes(n))
          property bool dotted: Object.keys(root).some(n => n.includes("."))
          property bool listed: ["border", "anchors", "gradient"].every(n => Object.keys(root).includes(n))
        }
        """
      Then the property "has" of "root" is true
      And the property "dotted" of "root" is false
      And the property "listed" of "root" is true

    Scenario: A group lists its change signals
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          id: root
          objectName: "root"
          property bool border_: ["objectNameChanged", "widthChanged", "colorChanged", "pixelAlignedChanged"]
            .every(n => Object.keys(root.border).includes(n))
          property string anchors_: Object.keys(root.anchors).filter(n => n.endsWith("Changed")).sort()
            .map(n => n.slice(0, -7)).join()
          property bool after: Object.keys(root.anchors).slice(0, 19).every(n => !n.endsWith("Changed"))
        }
        """
      Then the property "border_" of "root" is true
      And the property "anchors_" of "root" is "baseline,baselineOffset,bottom,bottomMargin,centerAligned,centerIn,fill,horizontalCenter,horizontalCenterOffset,left,leftMargin,margins,objectName,right,rightMargin,top,topMargin,verticalCenter,verticalCenterOffset"
      And the property "after" of "root" is true

    # Pinch is a type of its own too, whose name is one of its members.
    Scenario: A group whose type a file can name has one name
      Given the QML:
        """qml
        import QtQuick
        PinchArea {
          id: root
          objectName: "root"
          property string names: Object.keys(root.pinch).filter(n => n.startsWith("objectName")).join()
          property string called: {
            const group = root.pinch;
            const before = JSON.stringify(group.objectName);
            group.objectName = "two fingers";
            return before + " " + group.objectName;
          }
          property bool hears: typeof root.pinch.targetChanged === "function"
        }
        """
      Then the property "names" of "root" is "objectName,objectNameChanged"
      And the property "called" of "root" is "\"\" two fingers"
      And the property "hears" of "root" is true

    Scenario: A value type has fields and no change signals
      Given the QML:
        """qml
        import QtQuick
        Text {
          id: root
          objectName: "root"
          property bool listed: Object.keys(root.font).some(n => n.endsWith("Changed"))
          property string kind: typeof root.font.pixelSizeChanged
        }
        """
      Then the property "listed" of "root" is false
      And the property "kind" of "root" is "undefined"

    # Qt's JavaScript has no spread in an object.
    @ljos-only
    Scenario: Spread copies an object's members
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property QtObject held: QtObject { property int a: 7; signal s() }
          property var copy: ({ ...held, b: 2 })
          property string got: copy.a + " " + copy.b + " " + typeof copy.s + " " + Object.keys(copy).length
        }
        """
      Then the property "got" of "root" is "7 2 function 6"

    Scenario: What a script makes over an object owns nothing of it
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int a: 1
          property var over: Object.create(root)
          property string got: [over.a, over.hasOwnProperty("a"), "a" in over, Object.keys(over).length].join(" ")
        }
        """
      Then the property "got" of "root" is "1 false true 0"

    Scenario: A method read through what a script makes over an object is the object's
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int a: 1
          signal rang()
          function twice() { return 2 * root.a }
          property var over: Object.create(root)
          property string got: [over.twice(), typeof over.rang, typeof over.contains, over.objectName].join(" ")
        }
        """
      Then the property "got" of "root" is "2 function function root"

    Scenario: A write to what a script makes over an object
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int a: 1
          property string got: "none"
          Component.onCompleted: {
            const over = Object.create(root)
            let error = "none"
            try { over.a = 5 } catch (e) { error = e.name }
            got = [root.a, over.a, over.hasOwnProperty("a"), error].join(" ")
          }
        }
        """
      Then the property "got" of "root" is "5 5 false none"

  Rule: Every way to ask for a member agrees

    Scenario Outline: "<name>" is <result> for every way to ask
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int own: 1
          signal rang()
          function text() { }
          function ways(o, n) {
            return [n in o, Reflect.has(o, n), o.hasOwnProperty(n), Object.prototype.hasOwnProperty.call(o, n),
              Object.getOwnPropertyDescriptor(o, n) !== undefined]
          }
          property string got: ways(root, "<name>").join(" ")
        }
        """
      Then the property "got" of "root" is "<result> <result> <result> <result> <result>"

      Examples:
        | name        | result |
        | own         | true   |
        | ownChanged  | true   |
        | rang        | true   |
        | text        | true   |
        | width       | true   |
        | anchors     | true   |
        | toString    | true   |
        | destroy     | true   |
        | nope        | false  |

    # Qt's JavaScript has no Object.hasOwn.
    @ljos-only
    Scenario Outline: Object.hasOwn(item, "<name>") is <result>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int own: 1
          property bool got: Object.hasOwn(root, "<name>")
        }
        """
      Then the property "got" of "root" is <result>

      Examples:
        | name         | result |
        | own          | true   |
        | width        | true   |
        | contains     | true   |
        | destroy      | true   |
        | onOwnChanged | true   |
        | valueOf      | false  |
        | nope         | false  |

    Scenario Outline: propertyIsEnumerable("<name>") is <result>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string got: [root, root.anchors].map(o => o.propertyIsEnumerable("<name>")).join(" ")
        }
        """
      Then the property "got" of "root" is "<result> <result>"

      Examples:
        | name       | result |
        | objectName | true   |
        | nope       | false  |

    # What is read by a name the object does not list: a key of the type it
    # is named by, and the handler of a signal.
    Scenario Outline: <expr> is asked for as "<name>" and is not listed
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          signal rang()
          function asked(o, n) {
            return [n in o, Reflect.has(o, n), o.hasOwnProperty(n), Object.prototype.hasOwnProperty.call(o, n),
              Object.getOwnPropertyDescriptor(o, n) !== undefined, o.propertyIsEnumerable(n)]
          }
          function listed(o, n) {
            return [Object.keys(o), Object.getOwnPropertyNames(o), Reflect.ownKeys(o)].map(l => l.includes(n))
          }
          property string got: asked(<expr>, "<name>").join(" ")
          property string all: listed(<expr>, "<name>").join(" ")
        }
        """
      Then the property "got" of "root" is "<asked>"
      And the property "all" of "root" is "false false false"

      Examples:
        | expr        | name        | asked                               |
        | ListView    | Contain     | true true true true true true       |
        | Component   | Ready       | true true true true true true       |
        | Component   | onCompleted | true true true true true true       |
        | root        | onRang      | true true true true true true       |
        | root        | onNowhere   | false false false false false false |
        | Application | Nowhere     | false false false false false false |

    Scenario: The constants of Qt are its own and in no listing
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property bool own: Qt.hasOwnProperty("AlignRight")
          property bool listed: Object.keys(Qt).includes("AlignRight")
        }
        """
      Then the property "own" of "root" is true
      And the property "listed" of "root" is false

    # The second file calls what finds a file beside it, which makes it a
    # `Qt` of its own.
    Scenario Outline: Every way to list Qt gives its functions and properties, <where>
      Given the file "Beside.qml":
        """qml
        import QtQuick
        Item {
          function lists() {
            const each = []
            for (const n in Qt) each.push(n)
            return [Object.keys(Qt), Object.getOwnPropertyNames(Qt), Reflect.ownKeys(Qt), each,
              Object.keys(Object.assign({}, Qt))].map(l => l.sort().join())
          }
          function beside() { return Qt.resolvedUrl("Beside.qml") }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          Beside { id: beside }
          function lists() {
            const each = []
            for (const n in Qt) each.push(n)
            return [Object.keys(Qt), Object.getOwnPropertyNames(Qt), Reflect.ownKeys(Qt), each,
              Object.keys(Object.assign({}, Qt))].map(l => l.sort().join())
          }
          property var got: <who>.lists()
          property string names: got[0]
          property bool same: got.every(l => l === got[0])
        }
        """
      Then the property "same" of "root" is true
      And the property "names" of "root" is "alpha,application,atob,binding,btoa,callLater,color,colorEqual,createComponent,createQmlObject,darker,enumStringToValue,enumValueToString,enumValueToStrings,escapeHtml,exit,font,fontFamilies,formatDate,formatDateTime,formatTime,hsla,hsva,include,inputMethod,isQtObject,lighter,locale,matrix4x4,md5,objectName,objectNameChanged,openUrlExternally,platform,point,quaternion,quit,rect,resolvedUrl,rgba,size,styleHints,tint,uiLanguage,uiLanguageChanged,url,vector2d,vector3d,vector4d"

      Examples:
        | where                          | who    |
        | in a file that only reads it   | root   |
        | in a file that finds one by it | beside |

    Scenario: A constant of Qt is there for every way to ask
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          function asked(n) {
            return [n in Qt, Reflect.has(Qt, n), Qt.hasOwnProperty(n), Qt.propertyIsEnumerable(n), Qt[n]].join(" ")
          }
          property string there: asked("AlignRight")
          property string not: asked("AlignNowhere")
          property string kinds: ["ColorScheme", "PermissionStatus"].map(n => typeof Qt[n]).join(" ")
        }
        """
      Then the property "there" of "root" is "true true true true 2"
      And the property "not" of "root" is "false false false false "
      And the property "kinds" of "root" is "object object"

  Rule: A member's place is not taken by an assignment

    Scenario Outline: Assigning to <what> throws
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          signal rang()
          function text() { return "mine" }
          property string error: "none"
          function put() { try { root.<name> = 5 } catch (e) { error = ("" + e).replace(/"/g, "'") } }
        }
        """
      When the method "put" of "root" is called
      Then the property "error" of "root" is "<error>"

      Examples:
        | what                      | name           | error                                                         |
        | a method of the type      | contains       | TypeError: Cannot assign to read-only property 'contains'     |
        | a declared function       | text           | TypeError: Cannot assign to read-only property 'text'         |
        | a signal                  | rang           | TypeError: Cannot assign to read-only property 'rang'         |
        | the handler of a signal   | onRang         | TypeError: Cannot assign to read-only property 'rang'         |
        | a change signal's handler | onWidthChanged | TypeError: Cannot assign to read-only property 'widthChanged' |
        | a group's change signal   | anchors.topChanged | TypeError: Cannot assign to read-only property 'topChanged' |
        | a key of the type         | TopLeft        | Error: Cannot assign to non-existent property 'TopLeft'       |
        | toString                  | toString       | Error: Cannot assign to non-existent property 'toString'      |
        | destroy                   | destroy        | Error: Cannot assign to non-existent property 'destroy'       |
        | a method JavaScript gives | valueOf        | Error: Cannot assign to non-existent property 'valueOf'       |

    Scenario: Assigning to a method that was read throws too
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          function text() { return "mine" }
          property bool threw: false
          property string got
          Component.onCompleted: {
            const kept = root.text
            try { root.text = 5 } catch (e) { threw = e instanceof TypeError }
            got = root.text() + " " + (kept === root.text)
          }
        }
        """
      Then the property "threw" of "root" is true
      And the property "got" of "root" is "mine true"

    Scenario: Object.defineProperty leaves a property as it is
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int a: 1
          property int follows: a * 2
          function put() { Object.defineProperty(root, "a", { value: 7 }); root.a += 1 }
        }
        """
      When the method "put" of "root" is called
      Then the property "a" of "root" is 2
      And the property "follows" of "root" is 4

    Scenario: A constant of Qt keeps its value, whatever is done to it
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got: "nothing"
          function put() {
            Qt.AlignRight = 5
            Object.defineProperty(Qt, "AlignLeft", { value: 9 })
            const gone = delete Qt.AlignTop
            got = [Qt.AlignRight, Qt.AlignLeft, gone, Qt.AlignTop, Object.keys(Qt).includes("AlignRight")].join(" ")
          }
        }
        """
      When the method "put" of "root" is called
      Then the property "got" of "root" is "2 1 true 32 false"

    # Qt refuses to assign to any member of `Qt`. Ljós lets a script put its
    # own function in the place of one, and that is then as any property of
    # any object. A file that finds one beside it has a `Qt` of its own, over
    # the one the others share, whose members are back when its own go.
    @ljos-only
    Scenario Outline: A script's own member of Qt is an ordinary property, <where>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          <beside>
          property string got: "nothing"
          function put() {
            const at = []
            let heard = 0
            Object.defineProperty(Qt, "hsla", { get() { return "kept" }, set(v) { heard = v }, configurable: true })
            Qt.hsla = 9
            at.push(heard, Qt.hsla)
            Qt.tint = () => "mine"
            at.push(Qt.tint(), delete Qt.tint, typeof Qt.tint)
            Qt.rgb = () => "mine"
            at.push(Qt.rgb(), Object.keys(Qt).includes("rgb"), delete Qt.rgb, typeof Qt.rgb)
            got = at.join(" ")
          }
        }
        """
      When the method "put" of "root" is called
      Then the property "got" of "root" is "9 kept mine true <after> mine false true <after>"

      Examples:
        | where                          | beside                                        | after     |
        | in a file that only reads it   |                                               | undefined |
        | in a file that finds one by it | property url at: Qt.resolvedUrl("Beside.qml") | function  |

    @ljos-only
    Scenario Outline: Object.freeze(Qt) keeps what Qt has, <where>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          <beside>
          property string got: "nothing"
          function put() {
            Object.freeze(Qt)
            const threw = ["tint", "mine"].map(n => { try { Qt[n] = 5; return false } catch (e) { return true } })
            got = [Object.isFrozen(Qt), threw, typeof Qt.tint, typeof Qt.mine, Qt.AlignRight].join(" ")
          }
        }
        """
      When the method "put" of "root" is called
      Then the property "got" of "root" is "true true,true function undefined 2"

      Examples:
        | where                          | beside                                        |
        | in a file that only reads it   |                                               |
        | in a file that finds one by it | property url at: Qt.resolvedUrl("Beside.qml") |

  Rule: A group's change signals are heard as an object's are

    Scenario: A script connects to a group's change signal
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          id: root
          objectName: "root"
          property int heard: 0
          function hear() { heard += 1 }
          function listen() { border.widthChanged.connect(hear) }
          function leave() { border.widthChanged.disconnect(hear) }
          property string kinds: typeof border.widthChanged + " " + typeof anchors.topMarginChanged + " " + typeof border.nopeChanged
        }
        """
      Then the property "kinds" of "root" is "function function undefined"
      When the method "listen" of "root" is called
      And the property "border.width" of "root" is set to 3
      And the property "border.width" of "root" is set to 3
      And the property "border.width" of "root" is set to 4
      Then the property "heard" of "root" is 2
      When the method "leave" of "root" is called
      And the property "border.width" of "root" is set to 5
      Then the property "heard" of "root" is 2

    Scenario: A handler in the group hears it
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          id: root
          objectName: "root"
          property string log
          property real wide: 1
          border.width: wide
          border.onWidthChanged: log += "width " + root.border.width + ";"
          border { onColorChanged: root.log += "color " + root.border.color + ";" }
          anchors.onTopMarginChanged: log += "top " + anchors.topMargin + ";"
          layer.onEnabledChanged: log += "layer;"
          function change() { log = ""; wide = 2; wide = 2; border.color = "#ff0000"; anchors.topMargin = 7; layer.enabled = true }
        }
        """
      When the method "change" of "root" is called
      Then the property "log" of "root" is "width 2;color #ff0000;top 7;layer;"

    Scenario: A handler in the group of an object that an alias or a property holds hears it
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string log
          component Panel: Item {
            property alias box: inner
            property Rectangle held: Rectangle { }
            Rectangle { id: inner }
          }
          Panel {
            id: panel
            box.border.onWidthChanged: root.log += "box " + box.border.width + ";"
            box { anchors.onTopMarginChanged: root.log += "top;" }
            held.border.onColorChanged: root.log += "held " + held.border.color + ";"
          }
          function change() {
            panel.box.border.width = 4
            panel.box.anchors.topMargin = 7
            panel.held.border.color = "#ff0000"
          }
        }
        """
      When the method "change" of "root" is called
      Then the property "log" of "root" is "box 4;top;held #ff0000;"

    Scenario: A handler in a group that an alias stands for hears it
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string log
          component Panel: Item {
            property alias frame: inner.border
            Rectangle { id: inner }
          }
          Panel {
            id: panel
            frame.onWidthChanged: root.log += "width " + frame.width + ";"
            frame { onColorChanged: root.log += "color " + panel.frame.color + ";" }
          }
          function change() {
            panel.frame.widthChanged.connect(() => root.log += "script;")
            panel.frame.width = 4
            panel.frame.color = "#ff0000"
          }
        }
        """
      When the method "change" of "root" is called
      Then the property "log" of "root" is "width 4;script;color #ff0000;"

    Scenario: Handlers in groups hear it where an alias goes through an object a property holds
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string log
          component Panel: Rectangle {
            id: own
            property Rectangle sub: Rectangle { }
            property alias frame: own.sub.border
          }
          Panel {
            id: panel
            border.onWidthChanged: root.log += "own " + border.width + ";"
            sub.border.onWidthChanged: root.log += "held " + sub.border.width + ";"
            frame.onColorChanged: root.log += "alias " + frame.color + ";"
          }
          function change() {
            panel.border.width = 6
            panel.sub.border.width = 7
            panel.sub.border.color = "#ff0000"
          }
        }
        """
      When the method "change" of "root" is called
      Then the property "log" of "root" is "own 6;held 7;alias #ff0000;"

    # A group is no object of its own on Ljós (docs/ARCHITECTURE.md), so
    # nothing that takes an object takes one: a `property QtObject` refuses
    # it as this target does.
    @backlog
    Scenario: A Connections with a group for its target hears it
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          id: root
          objectName: "root"
          property string log
          Connections {
            target: root.border
            function onWidthChanged() { root.log += "width " + root.border.width + ";" }
          }
          function change() { border.width = 2; border.color = "#ff0000"; border.width = 3 }
        }
        """
      When the method "change" of "root" is called
      Then the property "log" of "root" is "width 2;width 3;"
