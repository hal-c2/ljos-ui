# Sources:
#   https://doc.qt.io/qt-6/qtqml-javascript-hostenvironment.html
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html#isQtObject-method
#   https://developer.mozilla.org/en-US/docs/Web/JavaScript/Guide/Enumerability_and_ownership_of_properties
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1702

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

    # A group in Ljós has its properties and no change signals.
    @backlog
    Scenario: A group lists its change signals
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          id: root
          objectName: "root"
          property bool has: Object.keys(root.border).includes("widthChanged")
        }
        """
      Then the property "has" of "root" is true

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

    # Ljós's `Qt` is a plain object, so that reading a constant off it costs
    # what reading any object does, and a plain object lists what it has.
    @backlog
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
