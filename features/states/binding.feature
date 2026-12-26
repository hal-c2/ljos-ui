# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-binding.html
# Verified on Qt 6.11.2 (qml6, offscreen).
# What is written to a property after the Binding last gave it a value: found by ljos-fuzz
# (connections), seed 303, bucket warning:assign(ljos-only):Unable_to_assign_QPointF_to_int, and
# seed 101, bucket warning:binding-loop(ljos-only):step-set.
# What outlives a Binding, or goes on when it lets go: verified on Qt 6.12.1.

@qt-parity
Feature: The Binding element
  A Binding gives a property of another object a value for as long as its
  condition holds, and says what the property is left with afterwards.

  Rule: A Binding holds its target's property at its value

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"; width: 200; height: 200
          property int src: 5
          property int base: 10
          property bool on: false
          Rectangle { id: bound; objectName: "bound"; width: root.base; border.width: 1 }
          Rectangle { id: plain; objectName: "plain"; width: 10 }
          Rectangle { id: always; objectName: "always"; width: 3 }
          Binding { target: bound; property: "width"; value: root.src; when: root.on }
          Binding { target: plain; property: "width"; value: root.src; when: root.on }
          Binding { target: always; property: "width"; value: root.src * 2 }
          Binding { target: bound; property: "border.width"; value: root.src }
          Binding { target: plain; property: "nosuch"; value: 1 }
        }
        """

    @api-QtQml.Binding.value
    Scenario: A Binding without a condition holds from the start
      Then the property "width" of "always" is 10

    @api-QtQml.Binding.when
    Scenario: A Binding whose condition does not hold leaves the property alone
      Then the property "width" of "bound" is 10

    @api-QtQml.Binding.when
    Scenario Outline: The "<object>" property takes the value when the condition holds
      When the property "on" of "root" is set to true
      Then the property "width" of "<object>" is 5

      Examples:
        | object |
        | bound  |
        | plain  |

    Scenario: The property follows the value
      When the property "on" of "root" is set to true
      And the property "src" of "root" is set to 7
      Then the property "width" of "bound" is 7

    @api-QtQml.Binding.property
    Scenario: The property may be one of a group
      Then the property "border.width" of "bound" is 5

    Scenario: A property the target does not have is reported
      Then the log has a warning matching "Binding: Property 'nosuch' does not exist on Rectangle"

    Scenario: A value written to the property shows until the Binding's value changes
      When the property "on" of "root" is set to true
      And the property "width" of "bound" is set to 99
      Then the property "width" of "bound" is 99

    Scenario: The Binding's next value replaces a value written to the property
      When the property "on" of "root" is set to true
      And the property "width" of "bound" is set to 99
      And the property "src" of "root" is set to 8
      Then the property "width" of "bound" is 8

    Scenario: What the property was bound to does not show while the condition holds
      When the property "on" of "root" is set to true
      And the property "base" of "root" is set to 20
      Then the property "width" of "bound" is 5

    Scenario Outline: When the condition no longer holds the "<object>" property has what it had
      When the property "on" of "root" is set to true
      And the property "base" of "root" is set to 20
      And the property "on" of "root" is set to false
      Then the property "width" of "<object>" is <width>

      Examples:
        | object | width |
        | bound  | 20    |
        | plain  | 10    |

    Scenario: The binding that comes back follows what it reads
      When the property "on" of "root" is set to true
      And the property "on" of "root" is set to false
      And the property "base" of "root" is set to 30
      Then the property "width" of "bound" is 30

  Rule: The restore mode says what comes back

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"; width: 200; height: 200
          property int base: 10
          property bool on: false
          component Held: Binding { property: "width"; value: 5; when: root.on }
          Rectangle { id: noneBound; objectName: "noneBound"; width: root.base }
          Rectangle { id: nonePlain; objectName: "nonePlain"; width: 10 }
          Rectangle { id: bindingBound; objectName: "bindingBound"; width: root.base }
          Rectangle { id: bindingPlain; objectName: "bindingPlain"; width: 10 }
          Rectangle { id: valueBound; objectName: "valueBound"; width: root.base }
          Rectangle { id: valuePlain; objectName: "valuePlain"; width: 10 }
          Held { target: noneBound; restoreMode: Binding.RestoreNone }
          Held { target: nonePlain; restoreMode: Binding.RestoreNone }
          Held { target: bindingBound; restoreMode: Binding.RestoreBinding }
          Held { target: bindingPlain; restoreMode: Binding.RestoreBinding }
          Held { target: valueBound; restoreMode: Binding.RestoreValue }
          Held { target: valuePlain; restoreMode: Binding.RestoreValue }
        }
        """

    @api-QtQml.Binding.restoreMode
    Scenario Outline: After the condition held, "<object>" is <width> wide
      When the property "on" of "root" is set to true
      And the property "on" of "root" is set to false
      Then the property "width" of "<object>" is <width>

      Examples: `Binding.RestoreNone` puts nothing back
        | object    | width |
        | noneBound | 5     |
        | nonePlain | 5     |

      Examples: `Binding.RestoreBinding` puts a binding back and leaves a plain value replaced
        | object       | width |
        | bindingBound | 10    |
        | bindingPlain | 5     |

      Examples: `Binding.RestoreValue` puts a plain value back and leaves a binding replaced
        | object     | width |
        | valueBound | 5     |
        | valuePlain | 10    |

    @api-QtQml.Binding.restoreMode
    Scenario Outline: Afterwards "<object>" <follows> what it was bound to
      When the property "on" of "root" is set to true
      And the property "on" of "root" is set to false
      And the property "base" of "root" is set to 30
      Then the property "width" of "<object>" is <width>

      Examples:
        | object       | follows         | width |
        | noneBound    | does not follow | 5     |
        | bindingBound | follows         | 30    |
        | valueBound   | does not follow | 5     |

  Rule: A delayed Binding passes its value on when everything else has been done

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"; width: 200; height: 200
          property int src: 5
          property string log: ""
          property int seen: 0
          function twice() {
            src = 11; src = 12; seen = late.width
            log += "now:" + late.width + " "
          }
          Rectangle {
            id: late; objectName: "late"; width: 1
            onWidthChanged: root.log += "width:" + width + " "
          }
          Binding { target: late; property: "width"; value: root.src; delayed: true }
        }
        """

    @api-QtQml.Binding.delayed
    Scenario: The property has the value from the start
      Then the property "width" of "late" is 5

    @api-QtQml.Binding.delayed
    Scenario: A new value is not passed on before the code that gave it has returned
      When the method "twice" of "root" is called
      Then the property "seen" of "root" is 5

    @api-QtQml.Binding.delayed
    Scenario: Of several new values in a row only the last is passed on
      When the method "twice" of "root" is called
      And 100 milliseconds pass
      Then the property "log" of "root" is "width:5 now:5 width:12 "

  Rule: A Binding may name the properties of other objects in its body

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int src: 5
          property bool on: true
          Item {
            id: box; objectName: "box"; width: 1
            property alias shown: inner.visible
            Item { id: inner; objectName: "inner" }
          }
          Binding { when: root.on; box.width: root.src; box.shown: root.src > 6 }
        }
        """

    Scenario: The properties named have the values from the start
      Then the property "width" of "box" is 5
      And the property "visible" of "inner" is false

    Scenario: The properties named follow the values while the condition holds
      When the property "src" of "root" is set to 7
      Then the property "width" of "box" is 7
      And the property "visible" of "inner" is true

    Scenario: When the condition no longer holds they have what they had
      When the property "on" of "root" is set to false
      Then the property "width" of "box" is 1
      And the property "visible" of "inner" is true
      And the log has no warnings

  Rule: A Binding takes no property until it is given a value

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property var a: 1
          property var b: 1
          property int n: 4
          property int w: width
          property string seen
          Binding { id: b1; target: root; property: "a" }
          Binding { id: b2; target: root; property: "b"; value: undefined }
          Binding { id: b3; target: root; property: "n" }
          Binding { id: b4; target: root; property: "w" }
          function look() { seen += [String(a), String(b), n, w].join("/") + ";" }
          function run() {
            look(); b1.value = 7; b3.value = 8
            look(); width = 50
            look(); b1.when = false; b2.when = false; b3.when = false; b4.when = false
            look()
          }
          function write() {
            a = 2; n = 3; b4.when = false; b1.when = false; b3.when = false
            look()
          }
        }
        """

    Scenario: A value given later takes the property, and an undefined one is a value
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "1/undefined/4/0;7/undefined/8/0;7/undefined/8/50;1/1/4/50;"
      And the log has no warnings

    Scenario: A Binding without a value leaves what is written to the property when it is turned off
      When the method "write" of "root" is called
      Then the property "seen" of "root" is "2/undefined/3/0;"

  Rule: What is given a property after the Binding last gave it a value stays when it lets go

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int k: 3
          property int v: 0
          property int bound: k * 10
          property int plain: 7
          property int rebound: k * 10
          property string seen
          Binding { id: b1; target: root; property: "bound"; value: root.v }
          Binding { id: b2; target: root; property: "plain"; value: root.v }
          Binding { id: b3; target: root; property: "rebound"; value: root.v }
          function look() { seen += [bound, plain, rebound].join(",") + ";" }
          function run(again) {
            bound = 55; plain = 55; rebound = Qt.binding(function () { return k + 100 })
            if (again) v = 1
            look(); b1.when = false; b2.when = false; b3.when = false
            look(); k = 4
            look()
          }
        }
        """

    Scenario: A value written and a binding given while it holds stay, and the binding goes on
      When the method "run" of "root" is called with false
      Then the property "seen" of "root" is "55,55,103;55,55,103;55,55,104;"

    Scenario: Once its value changes after them, what it holds comes back as before
      When the method "run" of "root" is called with true
      Then the property "seen" of "root" is "1,1,1;30,7,30;40,7,40;"

  Rule: A value written over a Binding's stays whatever its restore mode, and is no loop

    Scenario Outline: With <mode> a written value stays, and comes back only as what it had
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int k: 3
          property int a: k * 10
          property string seen
          Binding { id: b; target: root; property: "a"; value: 1; restoreMode: Binding.<mode> }
          function run() {
            a = 55; b.when = false; k = 4; seen += a + ";"
            b.when = true; seen += a + ";"
            b.when = false; k = 5; seen += a + ";"
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | mode                  | seen      |
        | RestoreNone           | 55;1;1;   |
        | RestoreBinding        | 55;1;1;   |
        | RestoreValue          | 55;1;55;  |
        | RestoreBindingOrValue | 55;1;55;  |

    Scenario: The value it already has, written, is not given
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int a: 7
          Binding { id: b; target: root; property: "a"; value: 1 }
          function run() { a = 1; b.when = false }
        }
        """
      When the method "run" of "root" is called
      Then the property "a" of "root" is 7

    Scenario: What a Binding gives another object by its id stays written too
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int k: 3
          Rectangle { id: box; objectName: "box"; width: root.k * 10 }
          Binding { id: b; box.width: root.k + 100 }
          function run() { box.width = 55; k = 4; b.when = false; k = 5 }
        }
        """
      When the method "run" of "root" is called
      Then the property "width" of "box" is 55

    Scenario: A handler that lets a Binding go, of a change a written value made, is no loop
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real given
          property real read: given
          property bool on: true
          Connections { target: root; function onReadChanged() { root.on = false } }
          Binding { target: root; property: "given"; value: 0; when: root.on }
        }
        """
      When the property "given" of "root" is set to 10
      Then the property "read" of "root" is 10
      And the property "given" of "root" is 10
      And the log has no warning matching "Binding loop detected"

  Rule: What is given over a Binding's value outlives it, whatever else holds the property

    # Each step of `run` turns a Binding (1, 2, 3) or the state (s) on or off, writes a value, or
    # gives a binding on `k` (bind7: 7 * 10). `seen` has the value after each that is turned off,
    # then the one once `base` and `k` have changed.
    Background:
      Given the file "Layered.qml":
        """qml
        import QtQuick
        Item {
          id: root
          property int base: 10; property int k
          property int a: base
          property alias lower: b1.restoreMode
          property alias upper: b2.restoreMode
          property string seen
          Binding { id: b1; target: root; property: "a"; value: 50; when: false }
          Binding { id: b2; target: root; property: "a"; value: 60; when: false }
          Binding { id: b3; target: root; property: "a"; value: 80; when: false }
          states: State { name: "s"; PropertyChanges { root.a: 90 } }
          function take(step) {
            const on = step[0] === "+"
            if (step[0] === "b") { k = Number(step[4]); a = Qt.binding(() => k * 10) }
            else if (!on && step[0] !== "-") a = Number(step)
            else if (step[1] === "s") state = on ? "s" : ""
            else [b1, b2, b3][step[1] - 1].when = on
            return step[0] === "-" ? a + " " : ""
          }
          function run(steps) {
            const each = steps.split(" ").map(step => take(step)).join("")
            base = 11; k += 1; seen = each + a
          }
        }
        """

    Scenario Outline: <what>
      Given the QML:
        """qml
        Layered { objectName: "root" }
        """
      When the method "run" of "root" is called with "<steps>"
      Then the property "seen" of "root" is "<seen>"

      Examples: One Binding
        | what                                               | steps       | seen  |
        | The Binding's own value, written after another     | +1 77 50 -1 | 10 11 |
        | A binding stays and goes on                        | +1 bind7 -1 | 70 80 |
        | A binding that gives the Binding's own value goes  | +1 bind5 -1 | 10 11 |

      Examples: Two Bindings
        | what                                               | steps                | seen        |
        | A value written under the second, first let go     | +1 77 +2 -1 -2       | 60 77 77    |
        | A binding given under the second, first let go     | +1 bind7 +2 -1 -2    | 60 70 80    |
        | One that gives the first's own value, first let go | +1 bind5 +2 -1 -2    | 60 50 60    |
        | One that gives it, second let go                   | +1 bind5 +2 -2 -1    | 50 10 11    |
        | A value written under the second, second let go    | +1 77 +2 -2 -1       | 77 77 77    |
        | The first's own value under the second             | +1 77 50 +2 -2 -1    | 50 10 11    |
        | A value written over both, first let go            | +1 +2 77 -1 -2       | 77 77 77    |
        | A value written over both, second let go           | +1 +2 77 -2 -1       | 77 77 77    |

      Examples: Three Bindings
        | what                                               | steps                | seen        |
        | Written over the first, let go 1 3 2               | +1 77 +2 +3 -1 -3 -2 | 80 60 77 77 |
        | Written over the first, let go 3 1 2               | +1 77 +2 +3 -3 -1 -2 | 60 60 77 77 |
        | Written over the first, let go 3 2 1               | +1 77 +2 +3 -3 -2 -1 | 60 77 77 77 |
        | Written over the second, let go 1 2 3              | +1 +2 77 +3 -1 -2 -3 | 80 80 77 77 |
        | Written over the second, let go 2 1 3              | +1 +2 77 +3 -2 -1 -3 | 80 80 77 77 |
        | Written over the second, let go 2 3 1              | +1 +2 77 +3 -2 -3 -1 | 80 77 77 77 |
        | Written over the second, let go 3 1 2              | +1 +2 77 +3 -3 -1 -2 | 77 77 77 77 |
        | Written over the third, let go 2 1 3               | +1 +2 +3 77 -2 -1 -3 | 77 77 77 77 |

      Examples: A Binding and a state
        | what                                               | steps                | seen        |
        | A value written under the state                    | +1 77 +s -1 -s       | 90 77 77    |
        | A binding given under the state                    | +1 bind7 +s -1 -s    | 90 70 80    |
        | One that gives the Binding's own value there       | +1 bind5 +s -1 -s    | 90 50 60    |
        | The Binding's own value under the state            | +1 77 50 +s -s -1    | 50 10 11    |
        | The Binding's own value over the state             | +s +1 77 50 -1 -s    | 90 10 11    |

    @api-QtQml.Binding.restoreMode
    Scenario Outline: With <lower> under <upper>, "<steps>" leaves "<seen>"
      Given the QML:
        """qml
        import QtQml
        Layered { objectName: "root"; lower: Binding.<lower>; upper: Binding.<upper> }
        """
      When the method "run" of "root" is called with "<steps>"
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | lower                 | upper                 | steps             | seen     |
        | RestoreNone           | RestoreNone           | +1 77 +2 -1 -2    | 60 60 60 |
        | RestoreNone           | RestoreValue          | +1 77 +2 -1 -2    | 60 77 77 |
        | RestoreBindingOrValue | RestoreBinding        | +1 77 +2 -1 -2    | 60 60 60 |
        | RestoreNone           | RestoreBinding        | +1 bind7 +2 -1 -2 | 60 70 80 |
        | RestoreBindingOrValue | RestoreValue          | +1 bind7 +2 -1 -2 | 60 60 60 |
        | RestoreNone           | RestoreBindingOrValue | +1 +2 -1 -2       | 60 50 50 |
        | RestoreValue          | RestoreBindingOrValue | +1 +2 -1 -2       | 60 50 50 |
        | RestoreNone           | RestoreBindingOrValue | +1 77 50 -1       | 50 50    |
        | RestoreBinding        | RestoreBindingOrValue | +1 77 50 -1       | 10 11    |
        | RestoreValue          | RestoreBindingOrValue | +1 77 50 -1       | 50 50    |

    # Each of Qt's Bindings keeps what the property had when it took it, so the last to let go
    # gives back the value of one that has long let go, or of one that let go under it and not
    # what was written there. In Ljós a value only a Binding gave goes with that Binding, in any
    # order, and what was written stays. The Binding's own value written back (50) is no other
    # one, under another Binding as on top.
    @qt-diverges
    Scenario Outline: A value only a Binding gave goes with it: "<steps>"
      Given the QML:
        """qml
        Layered { objectName: "root" }
        """
      When the method "run" of "root" is called with "<steps>"
      Then the property "seen" of "root" is "<seen>"

      Examples: Each ends on 50 or 60 in Qt
        | steps                | seen        |
        | +1 +2 -1 -2          | 60 10 11    |
        | +1 +s -1 -s          | 90 10 11    |
        | +1 +2 +3 -1 -2 -3    | 80 80 10 11 |
        | +1 +2 +3 -1 -3 -2    | 80 60 10 11 |
        | +1 +2 +3 -2 -1 -3    | 80 80 10 11 |
        | +1 +2 +3 -2 -3 -1    | 80 50 10 11 |
        | +1 +2 +3 -3 -1 -2    | 60 60 10 11 |
        | +1 77 50 +2 -1 -2    | 60 10 11    |
        | +1 77 +2 +3 -1 -2 -3 | 80 80 77 77 |
        | +1 77 +2 +3 -2 -1 -3 | 80 80 77 77 |
        | +1 77 +2 +3 -2 -3 -1 | 80 77 77 77 |

  Rule: Any property keeps it, whoever gives it

    Scenario Outline: The property may be <what>
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          id: root; objectName: "root"
          property int own: 10
          property int k: 7
          property alias size: inner.width
          property string seen
          x: own; border.width: own
          Item { id: inner; width: root.own }
          Binding { id: b1; target: root; property: "<name>"; value: 50; when: false }
          Binding { id: b2; target: root; property: "<name>"; value: 60; when: false }
          function under(given) {
            b1.when = true; given(); b2.when = true; b1.when = false
            seen += root.<name> + " "; b2.when = false; seen += root.<name> + " "
          }
          function run() {
            under(() => { root.<name> = 77; root.<name> = 50; b1.when = false })
            under(() => { root.<name> = 77 })
            under(() => { root.<name> = Qt.binding(() => k * 10) })
            k = 8; seen += root.<name>
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "60 10 60 77 60 70 80"

      Examples:
        | what                         | name         |
        | one of the object's own      | x            |
        | one of a group               | border.width |
        | an alias of another object's | size         |

    Scenario Outline: The property may be a value of which <what>
      Given the QML:
        """qml
        import QtQuick
        Text {
          id: root; objectName: "root"
          property int own: 10
          property int k: 30
          property alias px: root.font.pixelSize
          property alias bold: root.font.bold
          property string seen
          font.pixelSize: own
          Binding { id: b1; target: root; property: "font"; value: Qt.font({ pixelSize: 50 }); when: false }
          Binding { id: b2; target: root; property: "font"; value: Qt.font({ pixelSize: 60 }); when: false }
          function look() { seen += (seen ? " " : "") + px + (bold ? "b" : "") }
          function run() {
            b1.when = true; <given>; b2.when = true
            b1.when = false; look(); b2.when = false; look()
            k = 31; look(); bold = true; look(); k = 32; look()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | what                        | given                    | seen             |
        | a member is written         | px = 77                  | 60 77 77 77b 77b |
        | a member is given a binding | px = Qt.binding(() => k) | 60 30 31 31b 32b |

    Scenario: A member's binding that turns the Binding off as it runs leaves the others bound
      Given the QML:
        """qml
        import QtQuick
        Text {
          id: root; objectName: "root"
          property int own: 10
          property bool on: true
          property alias px: root.font.pixelSize
          property alias bold: root.font.bold
          property string seen
          font.pixelSize: own
          Binding { target: root; property: "font"; value: Qt.font({ pixelSize: 50 }); when: root.on }
          function look() { seen += (seen ? " " : "") + px + (bold ? "b" : "") }
          function run() {
            px = Qt.binding(() => { root.on = false; return 30 }); look()
            own = 11; look(); bold = true; look(); own = 12; look()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "10 11 11b 12b"

    # From 31 the binding turns the Binding off in its first run, when the property still has the
    # Binding's value; from 30 in its second, when it has the 20 the first gave.
    Scenario Outline: A binding that does "<does>" as it runs, from <k>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int own: 10
          property int k: <k>
          property bool on: true
          property int a: own
          property string seen
          Binding { target: root; property: "a"; value: 50; when: root.on }
          function look() { seen += (seen ? " " : "") + a }
          function run() {
            a = Qt.binding(() => { if (k === 30) return 20; <does>; return 40 }); look()
            k = 31; look(); own = 11; look(); k = 32; look()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | does                                         | k  | seen        |
        | a = Qt.binding(() => k * 2); on = false      | 31 | 62 62 62 64 |
        | a = Qt.binding(() => k * 2); on = false      | 30 | 20 62 62 64 |
        | on = false; a = Qt.binding(() => k * 2)      | 31 | 62 62 62 64 |
        | on = false; a = Qt.binding(() => k * 2)      | 30 | 20 62 62 64 |
        | a = Qt.binding(() => k ? 50 : 0); on = false | 31 | 10 10 11 11 |
        | a = Qt.binding(() => k ? 50 : 0); on = false | 30 | 20 10 11 11 |

    Scenario Outline: A member's binding that does "<does>" as it runs, from <k>
      Given the QML:
        """qml
        import QtQuick
        Text {
          id: root; objectName: "root"
          property int own: 10
          property int k: <k>
          property bool on: true
          property alias px: root.font.pixelSize
          property alias bold: root.font.bold
          property string seen
          font.pixelSize: own
          Binding { target: root; property: "font"; value: Qt.font({ pixelSize: 50 }); when: root.on }
          function look() { seen += (seen ? " " : "") + px + (bold ? "b" : "") }
          function run() {
            px = Qt.binding(() => { if (k === 30) return 20; <does>; return 40 }); look()
            k = 31; look(); own = 11; look(); k = 32; look()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | does                                          | k  | seen            |
        | bold = true; on = false                       | 31 | 40b 40b 40b 40b |
        | bold = true; on = false                       | 30 | 20 40b 40b 40b  |
        | on = false; bold = true                       | 31 | 10b 10b 11b 11b |
        | on = false; bold = true                       | 30 | 20 40b 40b 40b  |
        | bold = Qt.binding(() => k !== 32); on = false | 31 | 40b 40b 40b 40  |
        | bold = Qt.binding(() => k !== 32); on = false | 30 | 20 40b 40b 40   |
        | on = false; bold = Qt.binding(() => k !== 32) | 31 | 10b 10b 11b 11  |
        | on = false; bold = Qt.binding(() => k !== 32) | 30 | 20 40b 40b 40   |
        | px = Qt.binding(() => k); on = false          | 31 | 31 31 31 32     |
        | px = Qt.binding(() => k); on = false          | 30 | 20 31 31 32     |
        | on = false; px = Qt.binding(() => k)          | 31 | 31 31 31 32     |
        | on = false; px = Qt.binding(() => k)          | 30 | 20 31 31 32     |
        | px = Qt.binding(() => k ? 50 : 0); on = false | 31 | 10 10 11 11     |
        | px = Qt.binding(() => k ? 50 : 0); on = false | 30 | 20 10 11 11     |

    Scenario: What an animation, a Behavior, a positioner or the user gives over the value stays
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property bool on: true
          property real moved: 10
          property real eased: 10
          readonly property string seen: [moved, eased, laid.x, typed.text].join(" ")
          function change() { mover.start(); eased = 77; typed.insert(4, "x") }
          Behavior on eased { NumberAnimation { duration: 20 } }
          NumberAnimation { id: mover; target: root; property: "moved"; to: 100; duration: 20 }
          Row {
            Item { width: 30; height: 5 }
            Item { id: laid; x: 7; width: 5; height: 5 }
          }
          TextInput { id: typed; text: "own" }
          Binding { target: root; property: "moved"; value: 50; when: root.on }
          Binding { target: root; property: "eased"; value: 50; when: root.on }
          Binding { target: laid; property: "x"; value: 50; when: root.on }
          Binding { target: typed; property: "text"; value: "held"; when: root.on }
        }
        """
      When 100 milliseconds pass
      And the method "change" of "root" is called
      And 200 milliseconds pass
      And the property "on" of "root" is set to false
      Then the property "seen" of "root" is "100 77 30 heldx"

    # Qt compares the two after conversion, so the number 2 written over the text "2" is the
    # Binding's own there, and 7 comes back. In Ljós it is another value, as it is to ===.
    @qt-diverges
    Scenario: A value of another type than the Binding's is another value
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property var a: 7
          property string seen
          Binding { id: b; target: root; property: "a"; value: "2" }
          function run() { a = 2; b.when = false; seen = typeof a + " " + a }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "number 2"

    # In Qt it is left at 60: the third gives back what the second gave, which has let go.
    @qt-diverges
    Scenario: Bindings that let go in one evaluation leave what the property had
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property bool on: true
          property int base: 10
          property int a: base
          Binding { target: root; property: "a"; value: 50; when: root.on }
          Binding { target: root; property: "a"; value: 60; when: root.on }
          Binding { target: root; property: "a"; value: 80; when: root.on }
        }
        """
      When the property "on" of "root" is set to false
      And the property "base" of "root" is set to 11
      Then the property "a" of "root" is 11

  Rule: What a Binding's body binds goes on where the restore mode brings nothing back

    @api-QtQml.Binding.restoreMode
    Scenario Outline: With <mode> a property that had <had> has "<seen>"
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int base: 10
          property int n: 50
          property string seen
          Item { id: box; property int a: <own> }
          Binding { id: b; restoreMode: Binding.<mode>; box.a: root.n }
          function run() {
            b.when = false; seen = String(box.a)
            n = 51; base = 11; seen += " " + box.a
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | mode                  | had       | own       | seen  |
        | RestoreNone           | a binding | root.base | 50 51 |
        | RestoreNone           | a value   | 10        | 50 51 |
        | RestoreBinding        | a value   | 10        | 50 51 |
        | RestoreValue          | a binding | root.base | 50 51 |
        | RestoreBinding        | a binding | root.base | 10 11 |
        | RestoreValue          | a value   | 10        | 10 10 |
        | RestoreBindingOrValue | a binding | root.base | 10 11 |

    Scenario: The value it gives, written over it, stays
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int n: 50
          Item { id: box; objectName: "box"; property int a: 10 }
          Binding { id: b; box.a: root.n }
          function run() { box.a = 50; b.when = false; n = 51 }
        }
        """
      When the method "run" of "root" is called
      Then the property "a" of "box" is 50

  # A property QML cannot write, a Binding does not take either. One that
  # never changes after creation is read without a dependency, so a layer on
  # it would not reach what read it.
  Rule: A Binding does not take a read-only property

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          QtObject { id: o; readonly property int r: 1 }
          property int seen: o.r
          property bool same: Qt.styleHints.accessibility === root
          Binding { target: o; property: "r"; value: 7 }
          Binding { target: Qt.styleHints; property: "accessibility"; value: root }
        }
        """

    Scenario: A read-only property keeps its value and the Binding says why
      Then the property "seen" of "root" is 1
      And the log has a warning matching "Binding: Property 'r' on QtObject is read-only"

    Scenario: A property that never changes after creation keeps its value
      Then the property "same" of "root" is false
      And the log has a warning matching "Binding: Property 'accessibility' on \w+ is read-only"

  # Qt's `property` is a dotted name, as a property is named where it is
  # written: an attached one is the attaching type's name, then its own.
  Rule: A Binding may name an attached property

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"; width: 200; height: 100
          property bool on: true
          Rectangle {
            id: box; objectName: "box"; width: 50; height: 50
            Binding { target: box; property: "Accessible.name"; value: "Box"; when: root.on }
          }
        }
        """

    @api-QtQml.Binding.property
    Scenario: The attached property takes the value, with nothing said
      Then the property "Accessible.name" of "box" is "Box"
      And the log has no warning matching "does not exist"

    @api-QtQml.Binding.when
    Scenario: When the condition no longer holds the attached property has what it had
      When the property "on" of "root" is set to false
      Then the property "Accessible.name" of "box" is ""

  # The name is read in the file the Binding is written in, whatever another file imports.
  # Verified on Qt 6.12.1.
  Rule: The type of an attached property is one the Binding's own file imports

    @api-QtQml.Binding.property
    Scenario: A type that only another file imports attaches nothing
      Given the file "Cells.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        RowLayout { Item { objectName: "cell"; property real got: Layout.preferredWidth } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          Cells { id: row }
          Binding { target: row.children[0]; property: "Layout.preferredWidth"; value: 40 }
        }
        """
      Then the property "got" of "cell" is -1
      And the log has a warning matching "Property 'Layout.preferredWidth' does not exist"

    # Verified on Qt 6.11.2 and 6.12.1.
    @api-QtQml.Binding.property
    Scenario: A Binding in a text asks the text, whatever file has the url it was given
      Given the file "Plain.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          Plain { }
          function make() {
            Qt.createQmlObject(`
              import QtQuick
              import QtQuick.Layouts
              Item {
                Item { id: cell; objectName: "cell"; property real got: Layout.preferredWidth }
                Binding { target: cell; property: "Layout.preferredWidth"; value: 44 }
              }`, root, Qt.resolvedUrl("Plain.qml"))
          }
        }
        """
      When the method "make" of "root" is called
      Then the property "got" of "cell" is 44

    @api-QtQml.Binding.property
    Scenario: A type of a module imported under a name is written with the name
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts as L
        L.RowLayout {
          Item { id: named; objectName: "named"; property real got: L.Layout.preferredWidth }
          Item { id: bare; objectName: "bare"; property real got: L.Layout.preferredWidth }
          Binding { target: named; property: "L.Layout.preferredWidth"; value: 40 }
          Binding { target: bare; property: "Layout.preferredWidth"; value: 40 }
        }
        """
      Then the property "got" of "named" is 40
      And the property "got" of "bare" is -1
      And the log has a warning matching "Property 'Layout.preferredWidth' does not exist"
