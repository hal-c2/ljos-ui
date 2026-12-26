# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#grouped-properties
#   https://doc.qt.io/qt-6/qml-qtqml-connections.html#target-prop
#   https://doc.qt.io/qt-6/qml-qtqml-qtobject.html
#   https://doc.qt.io/qt-6/qml-qtquick-propertyanimation.html#target-prop
#   https://github.com/hal-c2/ljos-ui/issues/2066
# Verified on Qt 6.11.2 (qml6, offscreen).
# The same on Qt 6.12.1, but where a comment says otherwise.

Feature: A grouped property is an object where an object is asked for
  `rect.border`, `item.anchors` and `item.Keys` are objects of a class of their own: a property
  of type QtObject holds one, a Connections listens to one and an animation, a Binding or a
  state writes the properties of one. A property of another class refuses it by the name of the
  group's class. A value's group (`button.icon`, `text.font`) is no object.

  Rule: What asks for a QtObject takes a group

    @qt-parity
    Scenario Outline: A Connections hears <group> <how>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int heard: 0
          property bool same
          Rectangle { id: rect; Item { id: item } }
          Connections {
            id: connections
            <bound>
            function <handler>() { root.heard += 1 }
          }
          function run() {
            <assigned>
            <write>
            same = connections.target === <group>
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "heard" of "root" is 1
      And the property "same" of "root" is true
      And the log has no warnings

      Examples:
        | group        | how              | bound                | assigned                          | handler            | write                      |
        | rect.border  | as a binding     | target: rect.border  |                                   | onWidthChanged     | rect.border.width = 4      |
        | rect.border  | given by a write | target: null         | connections.target = rect.border  | onWidthChanged     | rect.border.width = 4      |
        | item.anchors | as a binding     | target: item.anchors |                                   | onTopMarginChanged | item.anchors.topMargin = 4 |
        | item.anchors | given by a write | target: null         | connections.target = item.anchors | onTopMarginChanged | item.anchors.topMargin = 4 |
        | item.Keys    | as a binding     | target: item.Keys    |                                   | onEnabledChanged   | item.Keys.enabled = false  |
        | item.Keys    | given by a write | target: null         | connections.target = item.Keys    | onEnabledChanged   | item.Keys.enabled = false  |

    @qt-parity
    Scenario: A Connections goes from one group to another, to nothing and to the object
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string heard
          Rectangle { id: one }
          Rectangle { id: two }
          Connections {
            id: connections
            target: one.border
            function onWidthChanged() { root.heard += target.width + " " }
          }
          function run() {
            one.border.width = 2
            connections.target = two.border; one.border.width = 3; two.border.width = 4
            connections.enabled = false; two.border.width = 5; connections.enabled = true
            connections.target = null; two.border.width = 6
            connections.target = two; two.border.width = 7; two.width = 8
            connections.target = one.border; two.width = 9; one.border.width = 10
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "heard" of "root" is "2 4 8 10 "
      And the log has no warnings

    @qt-parity
    Scenario: An alias of a group leads to the group
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property alias edge: rect.border
          property QtObject held: edge
          property int heard: 0
          property bool same
          Rectangle { id: rect; objectName: "rect"; border.width: 3 }
          Connections { id: connections; target: root.edge; function onWidthChanged() { root.heard += 1 } }
          NumberAnimation { id: move; target: root.edge; property: "width"; to: 9; duration: 1 }
          function run() {
            rect.border.width = 4
            root.edge.width = 5
            move.start()
            move.complete()
            same = [held, connections.target, move.target].every((o) => o === rect.border)
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "heard" of "root" is 3
      And the property "border.width" of "rect" is 9
      And the property "same" of "root" is true
      And the log has no warnings

    @qt-parity
    Scenario Outline: A property of type QtObject holds the group <how>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var loose: rect.border
          property QtObject held
          property QtObject bound: rect.border
          property QtObject throughVar: loose
          property QtObject byBinding
          property alias other: root.held
          property bool same
          Rectangle { id: rect }
          Binding { target: root; property: "byBinding"; value: rect.border }
          function look() { same = <script> }
        }
        """
      When the method "look" of "root" is called
      Then the property "same" of "root" is true
      And the log has no warnings

      Examples:
        | how                         | script                                                                                       |
        | bound to it                 | bound === rect.border && bound === loose                                                     |
        | from a var                  | throughVar === rect.border                                                                   |
        | from a Binding              | byBinding === rect.border                                                                    |
        | given by a write            | (held = rect.border, held === rect.border)                                                   |
        | through an alias            | (other = rect.border, held === rect.border && other === held)                                |
        | attached, given by a write  | (held = rect.Keys, held === rect.Keys)                                                       |
        | after another object        | (held = rect.border, held = rect, held = rect.border, held === rect.border)                  |
        | as the key of a Map         | new Map([[bound, 1]]).get(rect.border) === 1                                                 |
        | as an object                | typeof bound === "object" && bound instanceof QtObject && Qt.isQtObject(bound)               |
        | with the names of the group | Object.keys(bound).join() === Object.keys(rect.border).join() && "width" in bound            |
        | as no child of its owner    | rect.data.length === 0 && rect.children.length === 0 && rect.resources.length === 0          |

    @qt-parity
    Scenario: A list of objects holds groups
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property list<QtObject> many: [rect.border, rect.anchors]
          property string seen
          Rectangle { id: rect }
          function run() {
            seen = [many.length, many[0] === rect.border, many[1] === rect.anchors].join(" ")
            many.push(rect.border)
            seen += " " + [many.length, many[2] === rect.border].join(" ")
            many = [rect, rect.border]
            seen += " " + [many.length, many[1] === rect.border, many.indexOf(rect.border)].join(" ")
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "2 true true 3 true 2 true 1"
      And the log has no warnings

    @qt-parity
    Scenario: What a held group is printed as names its class
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property QtObject held: rect.border
          readonly property string printed: String(held).replace(/0x[0-9a-f]+/, "0x")
          readonly property bool same: String(held) === String(rect.border)
          Rectangle { id: rect }
        }
        """
      Then the property "printed" of "root" is "QQuickPen(0x)"
      And the property "same" of "root" is true

    @qt-parity
    Scenario: A held group is read, written and heard as the group
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property QtObject held: rect.border
          property int follows: held.width
          property int heard: 0
          property int width7
          property string name
          Rectangle { id: rect; border.width: 1 }
          function tell() { heard += 1 }
          function run() {
            held.widthChanged.connect(tell)
            held.width = 5
            rect.border.width = 6
            held.widthChanged.disconnect(tell)
            held.width = 7
            width7 = rect.border.width
            held.objectName = "edge"
            name = rect.border.objectName
          }
        }
        """
      Then the property "follows" of "root" is 1
      When the method "run" of "root" is called
      Then the property "heard" of "root" is 2
      And the property "follows" of "root" is 7
      And the property "width7" of "root" is 7
      And the property "name" of "root" is "edge"
      And the log has no warnings

    @qt-parity
    Scenario: A property given a group twice changes once, and is null when the group's object goes
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property QtObject held
          property int changes: 0
          property var made
          onHeldChanged: changes += 1
          Component { id: component; Rectangle { } }
          function hold() {
            made = component.createObject(root)
            held = made.border
            held = made.border
          }
          function drop() { made.destroy() }
        }
        """
      When the method "hold" of "root" is called
      Then the property "changes" of "root" is 1
      When the method "drop" of "root" is called
      And 100 milliseconds pass
      Then the property "held" of "root" is null
      And the log has no warnings

    @qt-parity
    Scenario: A script does not destroy a group
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property QtObject held: rect.border
          property string said
          Rectangle { id: rect }
          function run() { try { held.destroy() } catch (e) { said = String(e) } }
        }
        """
      When the method "run" of "root" is called
      Then the property "said" of "root" is "Error: Invalid attempt to destroy() an indestructible object"

    @qt-parity
    Scenario: createObject, a function's parameter and a signal's pass the group on
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string seen
          Rectangle { id: rect }
          signal took(QtObject given)
          onTook: (given) => seen += (given === rect.border) + " "
          function pass(given: QtObject): QtObject { return given }
          Component { id: component; QtObject { property QtObject one; required property QtObject two } }
          function run() {
            took(rect.border)
            seen += (pass(rect.border) === rect.border) + " "
            const made = component.createObject(root, { one: rect.border, two: rect.border })
            seen += (made.one === rect.border) + " " + (made.two === rect.border)
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "true true true true"
      And the log has no warnings

    # One without a parent is the collector's to take once no script holds it.
    @qt-parity
    Scenario Outline: An object <how> makes with a group for its parent lives as long as the group
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var rect
          property int gone: 0
          Component { id: rectangle; Rectangle { } }
          Component { id: part; QtObject { Component.onDestruction: root.gone += 1 } }
          function make() {
            rect = rectangle.createObject(root)
            <made>
          }
          function collect() { gc() }
          function drop() { rect.destroy() }
        }
        """
      When the method "make" of "root" is called
      And the method "collect" of "root" is called
      And 100 milliseconds pass
      Then the property "gone" of "root" is 0
      When the method "drop" of "root" is called
      And 100 milliseconds pass
      Then the property "gone" of "root" is 1
      And the log has no warnings

      Examples:
        | how             | made                                                                                                  |
        | createObject    | part.createObject(rect.border)                                                                        |
        | incubateObject  | part.incubateObject(rect.border, {}, Qt.Synchronous)                                                  |
        | createQmlObject | Qt.createQmlObject("import QtQml; QtObject { Component.onDestruction: root.gone += 1 }", rect.border) |

  Rule: An animation, a Binding and a state write a group's properties

    @qt-parity
    Scenario: An animation's target and targets are groups
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          Rectangle { id: one; border.width: 1 }
          Rectangle { id: two; border.width: 1 }
          Rectangle { id: three; border.width: 1 }
          NumberAnimation { id: first; target: one.border; property: "width"; to: 8; duration: 30 }
          NumberAnimation { id: second; targets: [two.border]; property: "width"; to: 8; duration: 30 }
          PropertyAction { id: third; target: three.border; property: "color"; value: "blue" }
          readonly property string widths: one.border.width + " " + two.border.width
          readonly property string color: String(three.border.color)
          property bool same
          function run() {
            first.start(); second.start(); third.start()
            same = first.target === one.border && second.targets[0] === two.border
          }
        }
        """
      When the method "run" of "root" is called
      And 300 milliseconds pass
      Then the property "widths" of "root" is "8 8"
      And the property "color" of "root" is "#0000ff"
      And the property "same" of "root" is true
      And the log has no warnings

    @qt-parity
    Scenario: A Binding's target is a group
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property real wide: 3
          Rectangle { id: one; border.width: 1 }
          Item { id: outer; x: 20; width: 50; Item { id: inner; width: 5; x: 9 } }
          Binding { target: one.border; property: "width"; value: root.wide }
          Binding { target: inner.anchors; property: "right"; value: outer.right }
          readonly property real is: one.border.width
          readonly property real at: inner.x
        }
        """
      Then the property "is" of "root" is 3
      And the property "at" of "root" is 45
      When the property "wide" of "root" is set to 6
      Then the property "is" of "root" is 6
      And the log has no warnings

    @qt-parity
    Scenario: A state's PropertyChanges writes a group and gives back what it had
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          Rectangle { id: one; border.width: 1 }
          states: State {
            name: "wide"
            PropertyChanges { target: one.border; width: 9; color: "red" }
          }
          readonly property string is: one.border.width + " " + one.border.color
        }
        """
      When the property "state" of "root" is set to "wide"
      Then the property "is" of "root" is "9 #ff0000"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "1 #000000"
      And the log has no warnings

  Rule: A group has a class, and a property of another class refuses it

    # PinchArea's own `enabled` is warned about by Qt as the type is made, so the log is asked
    # for refusals only.
    @qt-parity
    Scenario: A property of the group's own type holds it
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property Pinch pinch: area.pinch
          property string seen
          PinchArea { id: area }
          Rectangle { id: rect }
          Component { id: component; Item { property Pinch pinch } }
          function look() {
            const made = component.createObject(this, { pinch: area.pinch })
            seen = [pinch === area.pinch, made.pinch === area.pinch, area.pinch instanceof Pinch,
                    (area.pinch as Pinch) === area.pinch, rect.border instanceof Pinch,
                    rect.border instanceof Rectangle].join(" ")
          }
        }
        """
      When the method "look" of "root" is called
      Then the property "seen" of "root" is "true true true true false false"
      And the log has no warning matching "assign"

    # Qt 6.11: a file's class is printed as `Mine_QMLTYPE_7*` until an object of it is made, so
    # the file makes one.
    @qt-parity
    Scenario Outline: A <type> bound to <group> is null and warned about
      Given the file "Mine.qml":
        """qml
        import QtQuick
        Item { property int own }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          component Inline: Item { property int own }
          property var loose: <group>
          property <type> held: loose
          readonly property bool empty: held === null
          Rectangle { id: rect }
          Button { id: button }
          Text { id: text }
          Mine { }
        }
        """
      Then the property "empty" of "root" is true
      And the log has a warning matching "Unable to assign <from> to <to>$"

      Examples:
        | type      | group        | from          | to                  |
        | Item      | rect.border  | QQuickPen     | QQuickItem          |
        | Rectangle | rect.anchors | QQuickAnchors | QQuickRectangle     |
        | Pinch     | rect.border  | QQuickPen     | QQuickPinch         |
        | Mine      | rect.border  | QQuickPen     | Mine_QMLTYPE_[0-9]+ |
        | Inline    | rect.border  | QQuickPen     | Inline              |
        | QtObject  | button.icon  | QQuickIcon    | QObject[*]          |
        | QtObject  | text.font    | QFont         | QObject[*]          |

    # What refuses an object that is no group is told by the same names.
    @qt-parity
    Scenario Outline: A <type> bound to <what> is null and warned about
      Given the file "Mine.qml":
        """qml
        import QtQuick
        Item { property int own }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          component Inline: Item { property int own }
          property var loose: <what>
          property <type> held: loose
          readonly property bool empty: held === null
          Timer { id: timer }
          Rectangle { id: rect }
          Text { id: text }
          Mine { id: mine }
        }
        """
      Then the property "empty" of "root" is true
      And the log has a warning matching "Unable to assign <from> to <to>$"

      Examples:
        | type      | what  | from                | to                  |
        | Item      | timer | QQmlTimer           | QQuickItem          |
        | Rectangle | text  | QQuickText          | QQuickRectangle     |
        | Mine      | rect  | QQuickRectangle     | Mine_QMLTYPE_[0-9]+ |
        | Inline    | text  | QQuickText          | Inline              |
        | Timer     | mine  | Mine_QMLTYPE_[0-9]+ | QQmlTimer           |
        | QtObject  | 1     | int                 | QObject[*]          |
        | QtObject  | "x"   | QString             | QObject[*]          |

    @qt-parity
    Scenario Outline: Writing <group> to a <type> throws and leaves it as it was
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          property <type> held: <first>
          property string said
          property bool same
          Item { id: item }
          Rectangle { id: rect }
          Button { id: button }
          Text { id: text }
          function pass(v) { return v }
          function run() {
            const before = held
            try { held = pass(<group>) } catch (e) { said = String(e) }
            same = held === before
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "said" of "root" is "Error: Cannot assign <from> to <to>"
      And the property "same" of "root" is true

      Examples:
        | type     | first | group       | from       | to          |
        | Item     | item  | rect.border | QObject*   | QQuickItem* |
        | QtObject | item  | button.icon | QQuickIcon | QObject*    |
        | QtObject | item  | text.font   | QFont      | QObject*    |
        | int      | 5     | rect.border | QObject*   | int         |
        | string   | "own" | rect.border | QObject*   | QString     |

    @qt-parity
    Scenario Outline: A <type> bound to a group is its empty value and warned about
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property var loose: rect.border
          property <type> held: loose
          readonly property string seen: String(held)
          Rectangle { id: rect }
        }
        """
      Then the property "seen" of "root" is "<seen>"
      And the log has a warning matching "Unable to assign QQuickPen to <to>$"

      Examples:
        | type   | seen | to      |
        | int    | 0    | int     |
        | string |      | QString |
        | url    |      | QUrl    |

    @qt-parity
    Scenario Outline: A <type> bound to a group is <seen>, without a word
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property var loose: rect.border
          property <type> held: loose
          readonly property string seen: String(held)
          Rectangle { id: rect }
        }
        """
      Then the property "seen" of "root" is "<seen>"
      And the log has no warnings

      Examples:
        | type  | seen          |
        | real  | NaN           |
        | bool  | true          |
        | color | #000000       |
        | point | QPointF(0, 0) |

    @qt-parity
    Scenario: A list of another class takes null for a group, and says so
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property list<Item> items
          property string seen
          Rectangle { id: rect }
          function run() {
            items.push(rect.border)
            seen = items.length + " " + items[0]
            items = [rect.border]
            seen += " " + items.length + " " + items[0]
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "1 null 1 null"
      And the log has 2 warnings matching "Cannot append QQuickPen\(0x[0-9a-f]+\) to a QML list of QQuickItem\*"

    @qt-parity
    Scenario: createObject gives a group to a QtObject property, and says which other it cannot set
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property bool same
          Rectangle { id: rect }
          Component { id: component; Item { property Item wants; property QtObject any } }
          function run() {
            same = component.createObject(root, { any: rect.border }).any === rect.border
            component.createObject(root, { wants: rect.border })
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "same" of "root" is true
      And the log has 1 warning matching "Could not set initial property wants"

    # Qt 6.11.2 makes the object with the property null; Qt 6.12.1 gives back null. Ljós
    # follows 6.12, as it does for every initial property it cannot set.
    @qt-diverges
    Scenario: A group given to an initial property of another class leaves no object
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string seen
          Rectangle { id: rect }
          Component { id: component; Item { property Item wants } }
          function run() { seen = String(component.createObject(root, { wants: rect.border })) }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "null"

  Rule: A group read whole is the group, by whichever name it is read

    @qt-parity
    Scenario Outline: `<value>` in a binding of a <type> is the group
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          id: root
          objectName: "root"
          property alias edge: rect.border
          property alias far: inner.edge
          property <type> got: <value>
          property bool same
          Rectangle { id: rect }
          Item { id: inner; property alias edge: deep.border; Rectangle { id: deep } }
          function give(o) { return o }
          function look() { same = got === <group> && got.width === 1 }
        }
        """
      When the method "look" of "root" is called
      Then the property "same" of "root" is true
      And the log has no warnings

      Examples: Of the object the binding is in, and through an alias
        | type     | value                       | group       |
        | QtObject | border                      | root.border |
        | var      | border                      | root.border |
        | QtObject | edge                        | rect.border |
        | var      | edge                        | rect.border |
        | QtObject | root.edge                   | rect.border |
        | var      | root.edge                   | rect.border |
        | QtObject | far                         | deep.border |
        | var      | root.far                    | deep.border |
        | var      | inner.edge                  | deep.border |
        | var      | width >= 0 ? edge : null    | rect.border |
        | var      | edge \|\| 5                 | rect.border |
        | var      | give(edge)                  | rect.border |
        | var      | { const e = edge; return e} | rect.border |

    @qt-parity
    Scenario: What is asked of an alias of a group is answered by the group
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property alias edge: rect.border
          property alias hold: rect.anchors
          property int wide: edge.width
          property int twice: root.edge.width * 2
          property int margin: hold.margins
          property bool there: edge ? true : false
          property bool same: edge === rect.border
          property bool some: edge !== null && edge !== undefined
          property string kind: typeof edge
          Rectangle { id: rect; objectName: "rect"; border.width: 3; anchors.margins: 4 }
        }
        """
      Then the property "wide" of "root" is 3
      And the property "twice" of "root" is 6
      And the property "margin" of "root" is 4
      And the property "there" of "root" is true
      And the property "same" of "root" is true
      And the property "some" of "root" is true
      And the property "kind" of "root" is "object"
      When the property "border.width" of "rect" is set to 5
      Then the property "wide" of "root" is 5
      And the property "twice" of "root" is 10
      And the log has no warnings

    @qt-parity
    Scenario Outline: An alias of `<group>` is read as the group is
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          property alias whole: <group>
          property var held: whole
          property var part: whole.<member>
          property string says: held.<member> + " " + part
          Item { id: item; anchors.margins: 4; layer.enabled: true }
          Button { id: button; icon.name: "go"; palette.button: "red" }
          MouseArea { id: area; drag.axis: Drag.XAxis }
        }
        """
      Then the property "says" of "root" is "<says>"
      And the log has no warnings

      Examples:
        | group          | member  | says            |
        | item.anchors   | margins | 4 4             |
        | item.layer     | enabled | true true       |
        | area.drag      | axis    | 1 1             |
        | button.icon    | name    | go go           |
        | button.palette | button  | #ff0000 #ff0000 |

    @qt-parity
    Scenario Outline: A delegate <over> reads the groups outside it
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          id: root
          objectName: "root"
          border.width: 2
          property alias edge: rect.border; property bool same
          function look() {
            const d = made.itemAt(0)
            same = d.edges === rect.border && d.borders === root.border && d.edgeObject === rect.border && d.borderObject === root.border
          }
          Rectangle { id: rect; objectName: "rect"; border.width: 3 }
          Repeater {
            id: made
            model: <model>
            delegate: Item {
              objectName: "item"
              <index>
              property var edges: edge; property var borders: border
              property QtObject edgeObject: edge; property QtObject borderObject: border
              property string wide: edge.width + " " + border.width
              property int edgeWide: edge.width
              property int borderWide: border.width
            }
          }
        }
        """
      When the method "look" of "root" is called
      Then the property "same" of "root" is true
      And the property "wide" of "item" is "3 2"
      And the property "edgeWide" of "item" is 3
      And the property "borderWide" of "item" is 2
      When the property "border.width" of "rect" is set to 5
      And the property "border.width" of "root" is set to 6
      Then the property "wide" of "item" is "5 6"
      And the property "edgeWide" of "item" is 5
      And the property "borderWide" of "item" is 6
      And the log has no warnings

      Examples:
        | over                            | model                                | index                       |
        | whose roles may have the names  | ListModel { ListElement { mark: 1 } } |                             |
        | that says which roles it takes  | 1                                    | required property int index |

    @qt-parity
    Scenario: A state's PropertyChanges writes a group by its bare name
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          id: root
          objectName: "root"
          border.width: 2
          property alias edge: rect.border
          property bool same
          Rectangle { id: rect; border.width: 3 }
          Item {
            id: aim
            objectName: "aim"
            property var one; property QtObject two
            property int three
            property var four; property QtObject five
          }
          states: State {
            name: "on"
            PropertyChanges { target: aim; one: edge; two: edge; three: edge.width; four: border; five: border }
          }
          function run() {
            state = "on"
            same = [aim.one, aim.two].every((o) => o === rect.border) && [aim.four, aim.five].every((o) => o === root.border)
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "same" of "root" is true
      And the property "three" of "aim" is 3
      And the log has no warnings
