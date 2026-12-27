# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#property-aliases
# Verified on Qt 6.12.1 (qml6, offscreen); what an alias tells, on 6.11.2 too.

@qt-parity
Feature: An alias through an object that a property holds
  An alias can go through a property that holds an object, `panel.sub.open`. It stands for
  `open` of whatever object `sub` holds: the one the file that declares `sub` gives it, the one
  the file that uses the component gives it, or the one a binding or a script gives it later.

  Background:
    Given the file "Sub.qml":
      """qml
      import QtQuick
      Item { property real open: 1 }
      """
    And the file "Has.qml":
      """qml
      import QtQuick
      Item { property Sub sub; property Text t }
      """
    And the file "Mine.qml":
      """qml
      import QtQuick
      Item {
        id: own
        property Sub sub: Sub { open: 2 }
        property alias toOpen: own.sub.open
        property alias toSub: own.sub
      }
      """

  Rule: The alias reaches the object, whoever gives it

    Scenario Outline: The object is <what>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property alias a: has.sub.open
          property string shown: a + " " + has.sub.open
          Has { id: has; <given> }
          Sub { id: one; open: 6 }
        }
        """
      Then the property "shown" of "root" is "6 6"
      And the log has no warnings

      Examples:
        | what                   | given                                          |
        | written in place       | sub: Sub { open: 6 }                           |
        | named by its id        | sub: one                                       |
        | the value of a binding | property bool yes: true; sub: yes ? one : null |

    Scenario: The alias is given a value where it is declared
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property alias a: has.sub.open
          a: 12
          property string shown: a + " " + has.sub.open
          Has { id: has; sub: Sub { open: 6 } }
        }
        """
      Then the property "shown" of "root" is "12 12"
      And the log has no warnings

    Scenario Outline: A file that uses the component gives the alias <given>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "root"
          property real k: 4
          property string shown: m.toOpen + " " + m.sub.open
          Mine { id: m; <written> }
        }
        """
      Then the property "shown" of "root" is "<shown>"
      And the log has no warnings

      Examples:
        | given                              | written                           | shown |
        | a value                            | toOpen: 9                         | 9 9   |
        | a value, then the object it is for | toOpen: 31; sub: Sub { open: 30 } | 31 31 |
        | the object, then its value         | sub: Sub { open: 30 } toOpen: 32  | 32 32 |
        | a binding                          | toOpen: r.k                       | 4 4   |

    Scenario: A binding given to the alias goes on being followed
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "root"
          property real k: 4
          property string shown: m.toOpen + " " + m.sub.open
          Mine { id: m; toOpen: r.k }
        }
        """
      When the property "k" of "root" is set to 8
      Then the property "shown" of "root" is "8 8"

    Scenario: An alias of such an alias, and one through an alias of the object
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "root"
          property alias a: has.sub.open
          property alias b: r.a
          property alias viaSub: mine.toSub.open
          property string shown: b + " " + viaSub
          function go() { b = 8; viaSub = 9; shown = has.sub.open + " " + mine.sub.open }
          Has { id: has; sub: Sub { open: 6 } }
          Mine { id: mine }
        }
        """
      Then the property "shown" of "root" is "6 2"
      When the method "go" of "root" is called
      Then the property "shown" of "root" is "8 9"
      And the log has no warnings

    Scenario: An alias of a font, some of whose members the file gives
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property alias g: has.t.font
          g.pixelSize: 30
          g.italic: true
          property string shown
          function go() { shown = [has.t.font.pixelSize, g.bold, g.italic].join(" ") }
          function shrink() { g.pixelSize = 12; go() }
          Has { id: has; t: Text { font.pixelSize: 21; font.bold: true } }
        }
        """
      When the method "go" of "root" is called
      Then the property "shown" of "root" is "30 true true"
      When the method "shrink" of "root" is called
      Then the property "shown" of "root" is "12 true true"
      And the log has no warnings

    Scenario: A default property that is such an alias takes the children, in their order
      Given the file "Pane.qml":
        """qml
        import QtQuick
        Item {
          default property alias content: flick.contentItem.data
          Flickable { id: flick; objectName: "flick"; anchors.fill: parent }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string shown
          function go() {
            const held = one.parent.children
            shown = [one.parent === two.parent, one.parent === pane, held[0] === one].join(" ")
          }
          Pane {
            id: pane
            Item { id: one }
            Item { id: two }
          }
        }
        """
      When the method "go" of "root" is called
      Then the property "shown" of "root" is "true false true"
      And the log has no warnings

  Rule: The alias goes with the object that is there

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "root"
          property alias a: has.sub.open
          property real bound: a
          property string shown
          function show() { shown = [one.open, two.open, a].join(" ") }
          function swap() { has.sub = two; show() }
          function write() { a = 9; show() }
          function none() { has.sub = null; shown = String(a) }
          Has { id: has; sub: one }
          Sub { id: one; open: 6 }
          Sub { id: two; open: 7 }
          states: State { name: "on"; PropertyChanges { r.a: 20 } }
        }
        """

    Scenario: Another object is read and written once it takes the first one's place
      When "Main.qml" is loaded
      And the method "swap" of "root" is called
      Then the property "shown" of "root" is "6 7 7"
      When the method "write" of "root" is called
      Then the property "shown" of "root" is "6 9 9"
      And the log has no warnings

    Scenario: A state changes the object
      When "Main.qml" is loaded
      And the property "state" of "root" is set to "on"
      And the method "show" of "root" is called
      Then the property "shown" of "root" is "20 7 20"
      And the log has no warnings

    # Qt 6.12.1 restores nothing through such an alias, though it does through
    # one of `one.open`: 20 stays.
    @qt-diverges
    Scenario: The end of the state gives the object its own value back
      When "Main.qml" is loaded
      And the property "state" of "root" is set to "on"
      And the property "state" of "root" is set to ""
      And the method "show" of "root" is called
      Then the property "shown" of "root" is "6 7 6"
      And the log has no warnings

    # Qt tells a binding that reads the alias of no other object: it stays at 6
    # through every later change of the new one, and of the old one where the
    # file that uses the component gave it.
    @qt-diverges
    Scenario: A binding that reads the alias follows it to another object
      When "Main.qml" is loaded
      And the method "swap" of "root" is called
      Then the property "bound" of "root" is 7

    # Qt 6.12.1 leaves 20 in the object the state changed.
    @qt-diverges
    Scenario: The end of the state restores the object it changed, though another is there
      When "Main.qml" is loaded
      And the property "state" of "root" is set to "on"
      And the method "swap" of "root" is called
      Then the property "shown" of "root" is "20 7 7"
      When the property "state" of "root" is set to ""
      And the method "show" of "root" is called
      Then the property "shown" of "root" is "6 7 7"

    # Qt 6.12.1 restores no member through such an alias either: `one` stays
    # slanted.
    @qt-diverges
    Scenario: A state changes a member through the alias, and it goes back to the object that had it
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "root"
          property alias face: holder.sub.font
          property int size: 12
          property string shown
          function show() { shown = [one.font.pixelSize, one.font.italic, two.font.italic].join(" ") }
          function swap() { holder.sub = two }
          QtObject { id: holder; property Text sub: one }
          Text { id: one; font.pixelSize: r.size }
          Text { id: two }
          states: State { name: "on"; PropertyChanges { r.face.italic: true } }
        }
        """
      When the property "state" of "root" is set to "on"
      And the method "swap" of "root" is called
      And the property "size" of "root" is set to 14
      And the method "show" of "root" is called
      Then the property "shown" of "root" is "14 true false"
      When the property "state" of "root" is set to ""
      And the property "size" of "root" is set to 16
      And the method "show" of "root" is called
      Then the property "shown" of "root" is "16 false false"
      And the log has no warnings

    # Qt 6.12.1 crashes where the alias is read or written.
    @qt-diverges
    Scenario: While there is no object the alias is undefined, and a write is refused
      When "Main.qml" is loaded
      And the method "none" of "root" is called
      Then the property "shown" of "root" is "undefined"
      When the method "write" of "root" is called
      Then the log has a warning matching "holds no object"
      When the method "swap" of "root" is called
      Then the property "shown" of "root" is "6 7 7"

  Rule: What changes the property is told through the alias

    Scenario: A handler of the alias hears what the file gives it and each change after
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "root"
          property real k: 4
          property string heard: ""
          function change() { heard = ""; m.sub.open = 6; r.k = 8 }
          function write() { heard = ""; m.toOpen = 6; m.toOpen = 9 }
          Mine { id: m; toOpen: 5; onToOpenChanged: r.heard += "lit" + toOpen + " " }
          Mine { toOpen: r.k; onToOpenChanged: r.heard += "bound" + toOpen + " " }
          Mine { sub: Sub { open: 30 } onToOpenChanged: r.heard += "sub" + toOpen + " " }
        }
        """
      Then the property "heard" of "root" is "lit5 bound4 "
      When the method "change" of "root" is called
      Then the property "heard" of "root" is "lit6 bound8 "
      When the method "write" of "root" is called
      Then the property "heard" of "root" is "lit9 "

    Scenario: The first value of a binding on the object's property is told
      Given the file "First.qml":
        """qml
        import QtQuick
        Item {
          id: own
          property string log: ""
          property real five: 5
          property Item held: Item { z: own.five }
          property alias heldZ: own.held.z
          onHeldZChanged: log += "own " + heldZ + ";"
        }
        """
      And the QML:
        """qml
        import QtQuick
        First {
          objectName: "root"
          onHeldZChanged: log += "outside " + heldZ + ";"
          Component.onCompleted: log += "made;"
        }
        """
      Then the property "log" of "root" is "own 5;outside 5;made;"
      When the property "five" of "root" is set to 8
      Then the property "log" of "root" is "own 5;outside 5;made;own 8;outside 8;"

    Scenario: The first value of a member is told through an alias of the alias of the member
      Given the file "Leaf.qml":
        """qml
        import QtQuick
        Item {
          id: leaf
          property point p
          property alias px: leaf.p.x
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: own
          objectName: "root"
          property string log: ""
          property real five: 5
          property Leaf held: Leaf { p: Qt.point(own.five, 1) }
          property alias heldX: own.held.px
          onHeldXChanged: log += heldX + ";"
        }
        """
      Then the property "log" of "root" is "5;"
      When the property "five" of "root" is set to 8
      Then the property "log" of "root" is "5;8;"

    # Qt 6.11.2 and 6.12.1 tell the alias of `x` of each change of the point,
    # so also that it is 0 still: "x0;y5;", and "x0;y8;" for the change. Ljós
    # tells it when what it reads changes.
    @qt-diverges
    Scenario: A member that stays as it is when the rest of its value changes
      Given the file "Leaf.qml":
        """qml
        import QtQuick
        Item {
          id: leaf
          property point p
          property alias px: leaf.p.x
          property alias py: leaf.p.y
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: own
          objectName: "root"
          property string log: ""
          property real five: 5
          property Leaf held: Leaf { p: Qt.point(0, own.five) }
          property alias heldX: own.held.px
          property alias heldY: own.held.py
          onHeldXChanged: log += "x" + heldX + ";"
          onHeldYChanged: log += "y" + heldY + ";"
          function move() { held.p = Qt.point(3, five) }
        }
        """
      Then the property "log" of "root" is "y5;"
      When the property "five" of "root" is set to 8
      Then the property "log" of "root" is "y5;y8;"
      When the method "move" of "root" is called
      Then the property "log" of "root" is "y5;y8;x3;"

    # Whom Qt tells of a change through such an alias depends on the property
    # (of x, y, width and height no handler ever hears), on which file gave the
    # object, and on what listens: nobody hears of another object in its place,
    # nor of what that one changes, and some still hear of the one that is
    # gone. Ljós tells everybody of what changes the alias's value (#2064).
    @qt-diverges
    Scenario Outline: Whatever listens is told of each change of the value: <target>, given by the <giver>
      Given the file "Held.qml":
        """qml
        import QtQuick
        Item {
          id: own
          property string log: ""
          property Item held: Item { width: 5; z: 5 }
          property alias seen: own.held.<target>
          property real bound: seen
          onSeenChanged: log += "own" + seen + " "
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "root"
          property string log: ""
          property real bound: held.seen
          property Item before
          Item { id: first; width: 5; z: 5 }
          Item { id: second; width: 20; z: 20 }
          Held { id: held; <given> onSeenChanged: log += "outside" + seen + " " }
          Connections { target: held; function onSeenChanged() { held.log += "Connections" + held.seen + " " } }
          function show() { log = held.log + "| " + bound + " " + held.bound; held.log = "" }
          function change() { before = held.held; before.<target> = 7; show() }
          function replace() { held.held = second; show() }
          function changeNew() { second.<target> = 21; show() }
          function changeOld() { before.<target> = 30; show() }
          Component.onCompleted: show()
        }
        """
      Then the property "log" of "root" is "| 5 5"
      When the method "change" of "root" is called
      Then the property "log" of "root" is "own7 outside7 Connections7 | 7 7"
      When the method "replace" of "root" is called
      Then the property "log" of "root" is "own20 outside20 Connections20 | 20 20"
      When the method "changeNew" of "root" is called
      Then the property "log" of "root" is "own21 outside21 Connections21 | 21 21"
      When the method "changeOld" of "root" is called
      Then the property "log" of "root" is "| 21 21"

      Examples:
        | target | giver                    | given        |
        | z      | file that declares it    |              |
        | width  | file that declares it    |              |
        | z      | file that uses the other | held: first; |
        | width  | file that uses the other | held: first; |

    # As for a change: Qt tells no handler of x, y, width or height.
    @qt-diverges
    Scenario: The first value of the object's own geometry is told too
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: own
          objectName: "root"
          property string log: ""
          property real five: 5
          property Item held: Item { y: own.five }
          property alias heldY: own.held.y
          onHeldYChanged: log += heldY + ";"
        }
        """
      Then the property "log" of "root" is "5;"

    Scenario: A Binding on the alias sets the property of the object
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: r
          objectName: "root"
          property alias a: has.sub.open
          property string shown: a + " " + s.open
          Has { id: has; sub: Sub { id: s; open: 6 } }
          Binding { target: r; property: "a"; value: 14 }
        }
        """
      Then the property "shown" of "root" is "14 14"
      And the log has no warnings
