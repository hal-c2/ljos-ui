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

  # Verified on Qt 6.12.1 (qml6, offscreen), as the rest of this file from here on.
  # A font, a point, a rectangle and a color are values, of which a property holds the whole. Qt
  # gives each member a binding of its own, so a Binding takes the one it names.
  Rule: A Binding may name one member of a value, and leaves the others alone

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property bool on: false
          property int n: 20
          property int size: 12
          property bool slanted: true
          readonly property string named: label.font.pixelSize + " " + label.font.italic
          readonly property string written: other.font.pixelSize + " " + other.font.italic
          Text { id: label; font.pixelSize: root.size; font.italic: root.slanted }
          Text { id: other; font.pixelSize: root.size; font.italic: root.slanted }
          Binding { target: label; property: "font.pixelSize"; value: root.n; when: root.on }
          Binding { other.font.pixelSize: root.n; when: root.on }
          function each(give) { give(label); give(other) }
          function write() { each(t => t.font.pixelSize = 33) }
          function bind() { each(t => t.font.pixelSize = Qt.binding(() => root.size + 30)) }
          function upright() { each(t => t.font.italic = false) }
          function whole() { each(t => t.font = Qt.font({pixelSize: 44, italic: false})) }
        }
        """

    @api-QtQml.Binding.property
    Scenario: The member has the value while the condition holds, and then what it had
      Then the property "named" of "root" is "12 true"
      And the property "written" of "root" is "12 true"
      When the property "on" of "root" is set to true
      Then the property "named" of "root" is "20 true"
      And the property "written" of "root" is "20 true"
      When the property "n" of "root" is set to 21
      Then the property "named" of "root" is "21 true"
      And the property "written" of "root" is "21 true"
      When the property "on" of "root" is set to false
      Then the property "named" of "root" is "12 true"
      And the property "written" of "root" is "12 true"
      And the log has no warnings

    Scenario: The other members go on following, and the binding that comes back follows too
      When the property "on" of "root" is set to true
      And the property "slanted" of "root" is set to false
      And the property "size" of "root" is set to 14
      Then the property "named" of "root" is "20 false"
      And the property "written" of "root" is "20 false"
      When the property "on" of "root" is set to false
      Then the property "named" of "root" is "14 false"
      And the property "written" of "root" is "14 false"
      When the property "size" of "root" is set to 16
      Then the property "named" of "root" is "16 false"
      And the property "written" of "root" is "16 false"

    Scenario Outline: What the member is given by <method> meanwhile stays
      When the property "on" of "root" is set to true
      And the method "<method>" of "root" is called
      Then the property "named" of "root" is "<given>"
      And the property "written" of "root" is "<given>"
      When the property "on" of "root" is set to false
      Then the property "named" of "root" is "<given>"
      And the property "written" of "root" is "<given>"
      When the property "size" of "root" is set to 15
      Then the property "named" of "root" is "<then>"
      And the property "written" of "root" is "<then>"

      Examples:
        | method | given    | then     |
        | write  | 33 true  | 33 true  |
        | bind   | 42 true  | 45 true  |
        | whole  | 44 false | 44 false |

    # A binding given in the body is one of the member's, which a write ends. A `value` is
    # written again each time it changes.
    Scenario: A new value takes the member again, and what it had first comes back
      When the property "on" of "root" is set to true
      And the method "write" of "root" is called
      And the property "n" of "root" is set to 22
      Then the property "named" of "root" is "22 true"
      And the property "written" of "root" is "33 true"
      When the property "on" of "root" is set to false
      Then the property "named" of "root" is "12 true"
      And the property "written" of "root" is "33 true"
      When the property "size" of "root" is set to 15
      Then the property "named" of "root" is "15 true"
      And the property "written" of "root" is "33 true"

    Scenario: What another member is given meanwhile stays, and the Binding goes on
      When the property "on" of "root" is set to true
      And the method "upright" of "root" is called
      Then the property "named" of "root" is "20 false"
      And the property "written" of "root" is "20 false"
      When the property "n" of "root" is set to 22
      Then the property "named" of "root" is "22 false"
      And the property "written" of "root" is "22 false"
      When the property "on" of "root" is set to false
      Then the property "named" of "root" is "12 false"
      And the property "written" of "root" is "12 false"

  Rule: Any member of any value may be named, through whatever leads to it

    Scenario Outline: The member "<member>" of "<object>" is <given> while the condition holds
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property bool on: false
          property point p: Qt.point(1, 2)
          property rect r: Qt.rect(1, 2, 3, 4)
          property color c: "red"
          property alias size: label.font.pixelSize
          property alias face: label.font
          property alias inner: label
          Text { id: label; font.pixelSize: 12; font.italic: true }
          Rectangle { id: box; border.color: "black" }
          readonly property string is: [p, r, c, label.font.pixelSize, label.font.italic,
                                        box.border.color].join(" ")
          Binding { target: <object>; property: "<member>"; value: <value>; when: root.on }
        }
        """
      When the property "on" of "root" is set to true
      Then the property "is" of "root" is "<is>"
      When the property "on" of "root" is set to false
      Then the property "is" of "root" is "QPointF(1, 2) QRectF(1, 2, 3, 4) #ff0000 12 true #000000"
      And the log has no warnings

      Examples:
        | object | member               | value | given     | is                                                           |
        | root   | p.x                  | 9     | 9         | QPointF(9, 2) QRectF(1, 2, 3, 4) #ff0000 12 true #000000     |
        | root   | r.width              | 9     | 9         | QPointF(1, 2) QRectF(1, 2, 9, 4) #ff0000 12 true #000000     |
        | root   | c.g                  | 1     | 1         | QPointF(1, 2) QRectF(1, 2, 3, 4) #ffff00 12 true #000000     |
        | box    | border.color.g       | 1     | 1         | QPointF(1, 2) QRectF(1, 2, 3, 4) #ff0000 12 true #00ff00     |
        | label  | font.pixelSize       | 20.7  | rounded   | QPointF(1, 2) QRectF(1, 2, 3, 4) #ff0000 21 true #000000     |
        | label  | font.pixelSize       | "x"   | unchanged | QPointF(1, 2) QRectF(1, 2, 3, 4) #ff0000 12 true #000000     |
        | label  | font.pixelSize       | NaN   | unchanged | QPointF(1, 2) QRectF(1, 2, 3, 4) #ff0000 12 true #000000     |
        | root   | size                 | 20    | 20        | QPointF(1, 2) QRectF(1, 2, 3, 4) #ff0000 20 true #000000     |
        | root   | face.pixelSize       | 20    | 20        | QPointF(1, 2) QRectF(1, 2, 3, 4) #ff0000 20 true #000000     |
        | root   | inner.font.pixelSize | 20    | 20        | QPointF(1, 2) QRectF(1, 2, 3, 4) #ff0000 20 true #000000     |

    # No row gives an int 0: a font takes no pixel size of 0, and an int property does. The
    # same on Qt 6.11.2 and 6.12.1.
    Scenario Outline: A member converts <value> as a whole property does
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property var given: 1; property bool on: false
          property bool yes: true; property bool no: false
          property int n: 5; property real r: 5
          property string s: "own"
          property point p: Qt.point(5, 5)
          readonly property string flags: yes + " " + no
          readonly property string flagsOfFont: t.font.bold + " " + t.font.italic
          readonly property string amount: String(r)
          readonly property string amountOfPoint: String(p.x)
          Text { id: t; objectName: "t"; font { pixelSize: 5; bold: true; italic: false; family: "own" } }
          Binding { target: root; property: "yes"; value: root.given; when: root.on }
          Binding { target: root; property: "no"; value: root.given; when: root.on }
          Binding { target: root; property: "n"; value: root.given; when: root.on }
          Binding { target: root; property: "r"; value: root.given; when: root.on }
          Binding { target: root; property: "s"; value: root.given; when: root.on }
          Binding { target: t; property: "font.bold"; value: root.given; when: root.on }
          Binding { target: t; property: "font.italic"; value: root.given; when: root.on }
          Binding { target: t; property: "font.pixelSize"; value: root.given; when: root.on }
          Binding { target: t; property: "font.family"; value: root.given; when: root.on }
          Binding { target: root; property: "p.x"; value: root.given; when: root.on }
          function give() { given = <value>; on = true }
        }
        """
      When the method "give" of "root" is called
      Then the property "flags" of "root" is "<flags>"
      And the property "flagsOfFont" of "root" is "<flags>"
      And the property "n" of "root" is <number>
      And the property "font.pixelSize" of "t" is <number>
      And the property "amount" of "root" is "<amount>"
      And the property "amountOfPoint" of "root" is "<amount>"
      And the property "s" of "root" is "<words>"
      And the property "font.family" of "t" is "<words>"
      And the log has no warnings

      Examples:
        | value           | flags       | number | amount | words   |
        | 2.6             | true true   | 3      | 2.6    | 2.6     |
        | NaN             | false false | 5      | NaN    | nan     |
        | true            | true true   | 1      | 1      | true    |
        | null            | false false | 5      | 0      |         |
        | undefined       | false false | 5      | NaN    | own     |
        | ''              | false false | 5      | 0      |         |
        | '12'            | true true   | 12     | 12     | 12      |
        | 'abc'           | true true   | 5      | NaN    | abc     |
        | 'false'         | true true   | 5      | NaN    | false   |
        | []              | true true   | 5      | 0      |         |
        | ['a', 'b']      | true true   | 5      | NaN    | ab      |
        | ({ a: 1 })      | true true   | 5      | NaN    | own     |
        | root            | true true   | 5      | NaN    | own     |
        | Qt.point(1, 2)  | true true   | 5      | NaN    | own     |
        | Qt.color('red') | true true   | 5      | NaN    | #ff0000 |

    # What the property keeps is what the Binding gave it last, not what it had before. The
    # same on Qt 6.11.2 and 6.12.1.
    Scenario Outline: A Binding that holds 7 and is then given <value> gives what converts, and keeps 7 where nothing does
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property var given: 7
          property bool yes
          property int n
          property real r
          property string s
          property point p
          Text { id: t }
          Binding { target: root; property: "yes"; value: root.given }
          Binding { target: root; property: "n"; value: root.given }
          Binding { target: root; property: "r"; value: root.given }
          Binding { target: root; property: "s"; value: root.given }
          Binding { target: t; property: "font.bold"; value: root.given }
          Binding { target: t; property: "font.pixelSize"; value: root.given }
          Binding { target: root; property: "p.x"; value: root.given }
          Binding { target: t; property: "font.family"; value: root.given }
          readonly property string whole: [yes, n, r, s].join(" ")
          readonly property string members: [t.font.bold, t.font.pixelSize, p.x, t.font.family].join(" ")
          function give() { given = <value> }
          function giveNumber() { given = 8 }
        }
        """
      Then the property "whole" of "root" is "true 7 7 7"
      When the method "give" of "root" is called
      Then the property "whole" of "root" is "<seen>"
      And the property "members" of "root" is "<seen>"
      When the method "giveNumber" of "root" is called
      Then the property "whole" of "root" is "true 8 8 8"
      And the property "members" of "root" is "true 8 8 8"
      And the log has no warnings

      Examples:
        | value         | seen            |
        | undefined     | false 7 NaN 7   |
        | ({ a: 1 })    | true 7 NaN 7    |
        | root          | true 7 NaN 7    |
        | NaN           | false 7 NaN nan |

    # The url comes from a url property by a binding: one a script holds (`given = address`) is
    # its text in Ljós, and converts as a text does. The same on Qt 6.11.2 and 6.12.1.
    Scenario: A url that a Binding gives leaves false false and a number as it was, whole or as a member
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property url address: "x:y"
          property var held: address
          property bool on: false
          property bool yes: true; property bool no: false
          property int n: 5; property real r: 5; property string s: "own"
          property point p: Qt.point(5, 5)
          readonly property string whole: [yes, no, n, r, s].join(" ")
          readonly property string members: [t.font.bold, t.font.italic, t.font.pixelSize, p.x, t.font.family].join(" ")
          Text { id: t; font { pixelSize: 5; bold: true; italic: false; family: "own" } }
          Binding { target: root; property: "yes"; value: root.held; when: root.on }
          Binding { target: root; property: "no"; value: root.held; when: root.on }
          Binding { target: root; property: "n"; value: root.held; when: root.on }
          Binding { target: root; property: "r"; value: root.held; when: root.on }
          Binding { target: root; property: "s"; value: root.held; when: root.on }
          Binding { target: t; property: "font.bold"; value: root.held; when: root.on }
          Binding { target: t; property: "font.italic"; value: root.held; when: root.on }
          Binding { target: t; property: "font.pixelSize"; value: root.held; when: root.on }
          Binding { target: t; property: "font.family"; value: root.held; when: root.on }
          Binding { target: root; property: "p.x"; value: root.held; when: root.on }
        }
        """
      When the property "on" of "root" is set to true
      Then the property "whole" of "root" is "true false 5 5 x:y"
      And the property "members" of "root" is "true false 5 5 x:y"
      And the log has no warnings

    # The same on Qt 6.11.2 and 6.12.1.
    Scenario: A Binding that gave 7 and then gives a url keeps 7 in a number
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property url address: "x:y"
          property var held: 7
          property bool on: false
          property bool yes; property int n; property real r; property string s
          property point p
          Text { id: t }
          Binding { target: root; property: "held"; value: root.address; when: root.on }
          Binding { target: root; property: "yes"; value: root.held }
          Binding { target: root; property: "n"; value: root.held }
          Binding { target: root; property: "r"; value: root.held }
          Binding { target: root; property: "s"; value: root.held }
          Binding { target: t; property: "font.bold"; value: root.held }
          Binding { target: t; property: "font.pixelSize"; value: root.held }
          Binding { target: root; property: "p.x"; value: root.held }
          Binding { target: t; property: "font.family"; value: root.held }
          readonly property string whole: [yes, n, r, s].join(" ")
          readonly property string members: [t.font.bold, t.font.pixelSize, p.x, t.font.family].join(" ")
        }
        """
      When the property "on" of "root" is set to true
      Then the property "whole" of "root" is "true 7 7 x:y"
      And the property "members" of "root" is "true 7 7 x:y"
      When the property "on" of "root" is set to false
      Then the property "whole" of "root" is "true 7 7 7"
      And the property "members" of "root" is "true 7 7 7"
      And the log has no warnings

    Scenario Outline: A Binding gives <type> <seen> for a Date, whole or as a member
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          readonly property var when: new Date(5000)
          property var given: 7
          property <type> held
          property point p
          Text { id: t }
          Binding { target: root; property: "held"; value: root.given }
          Binding { target: <object>; property: "<member>"; value: root.given }
          readonly property bool whole: held === <seen>
          readonly property bool part: <object>.<member> === <seen>
          function give() { given = when }
        }
        """
      When the method "give" of "root" is called
      Then the property "whole" of "root" is true
      And the property "part" of "root" is true
      And the log has no warnings

      Examples:
        | type   | object | member         | seen         |
        | bool   | t      | font.bold      | true         |
        | int    | t      | font.pixelSize | 7            |
        | real   | root   | p.x            | 5000         |
        | string | t      | font.family    | String(when) |

    Scenario: A member of a value that is only read is not taken, and the Binding says why
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          readonly property alias face: label.font
          readonly property font fixed: Qt.font({pixelSize: 5})
          readonly property string is: label.font.pixelSize + " " + fixed.pixelSize
          Text { id: label; font.pixelSize: 12 }
          Binding { target: root; property: "face.pixelSize"; value: 20 }
          Binding { target: root; property: "fixed.pixelSize"; value: 20 }
          Binding { target: label; property: "font.nope"; value: 20 }
        }
        """
      Then the property "is" of "root" is "12 5"
      And the log has a warning matching "Binding: Property 'face.pixelSize' on \w+ is read-only"
      And the log has a warning matching "Binding: Property 'fixed.pixelSize' on \w+ is read-only"
      And the log has a warning matching "Binding: Property 'font.nope' does not exist on Text"

    Scenario Outline: The member "<member>" of a value of numbers, or of an object held, is taken
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property bool on: false
          property vector2d a: Qt.vector2d(1, 2)
          property vector3d b: Qt.vector3d(1, 2, 3)
          property vector4d c: Qt.vector4d(1, 2, 3, 4)
          property quaternion q: Qt.quaternion(1, 2, 3, 4)
          property size s: Qt.size(1, 2)
          property Item sub: Item {
            width: 1; property alias held: inner.font
            Text { id: inner; font.pixelSize: 3 }
          }
          readonly property string is: [a.x, a.y, b.y, b.z, c.w, c.x, q.scalar, q.x, s.width,
                                        s.height, sub.width, sub.held.pixelSize].join(" ")
          Binding { target: root; property: "<member>"; value: 9; when: root.on }
        }
        """
      When the property "on" of "root" is set to true
      Then the property "is" of "root" is "<is>"
      When the property "on" of "root" is set to false
      Then the property "is" of "root" is "1 2 2 3 4 1 1 2 1 2 1 3"
      And the log has no warnings

      Examples:
        | member             | is                      |
        | a.x                | 9 2 2 3 4 1 1 2 1 2 1 3 |
        | b.y                | 1 2 9 3 4 1 1 2 1 2 1 3 |
        | c.w                | 1 2 2 3 9 1 1 2 1 2 1 3 |
        | q.scalar           | 1 2 2 3 4 1 9 2 1 2 1 3 |
        | s.width            | 1 2 2 3 4 1 1 2 9 2 1 3 |
        | sub.width          | 1 2 2 3 4 1 1 2 1 2 9 3 |
        | sub.held.pixelSize | 1 2 2 3 4 1 1 2 1 2 1 9 |

    Scenario: Each name a Binding cannot take is told of, and again when it turns on again
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property bool on: false
          property int n: 1
          property string name: "font.nope"
          readonly property point fixed: Qt.point(1, 2)
          property Item sub: Item { }
          Binding { target: root; property: root.name; value: root.n; when: root.on }
        }
        """
      Then the log has no warnings
      When the property "on" of "root" is set to true
      And the property "n" of "root" is set to 2
      Then the log has 1 warning matching "Binding: Property 'font.nope' does not exist on \w+"
      When the property "name" of "root" is set to "fixed.x"
      And the property "name" of "root" is set to "sub.nope"
      Then the log has 1 warning matching "Binding: Property 'fixed.x' on \w+ is read-only"
      And the log has 1 warning matching "Binding: Property 'sub.nope' does not exist on \w+"
      When the property "on" of "root" is set to false
      And the property "on" of "root" is set to true
      Then the log has 2 warnings matching "Binding: Property 'sub.nope' does not exist on \w+"

  Rule: The restore mode says what of a member comes back

    Scenario Outline: With <mode> a bound member is <bound> afterwards and a plain one <plain>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property bool on: true
          property int size: 12
          readonly property string is: follows.font.pixelSize + " " + plain.font.pixelSize
          Text { id: follows; font.pixelSize: root.size; font.italic: true }
          Text { id: plain; font.pixelSize: 13; font.italic: root.on }
          Binding {
            target: follows; property: "font.pixelSize"; value: 20; when: root.on
            restoreMode: Binding.<mode>
          }
          Binding {
            target: plain; property: "font.pixelSize"; value: 20; when: root.on
            restoreMode: Binding.<mode>
          }
        }
        """
      Then the property "is" of "root" is "20 20"
      When the property "on" of "root" is set to false
      And the property "size" of "root" is set to 14
      Then the property "is" of "root" is "<bound> <plain>"

      Examples:
        | mode                  | bound | plain |
        | RestoreNone           | 20    | 20    |
        | RestoreBinding        | 14    | 20    |
        | RestoreValue          | 20    | 13    |
        | RestoreBindingOrValue | 14    | 13    |

  Rule: A member of a value that is bound whole is taken too

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property bool on: false
          property bool more: false
          property int n: 20
          property int size: 12
          readonly property string is: label.font.pixelSize + " " + label.font.italic
          Text { id: from; font.pixelSize: root.size; font.italic: true }
          Text { id: label; font: from.font }
          Binding { target: label; property: "font.pixelSize"; value: root.n; when: root.on }
          Binding { target: label; property: "font.italic"; value: false; when: root.more }
          function write() { label.font.pixelSize = 33 }
        }
        """

    Scenario: The binding of the whole value comes back
      When the property "on" of "root" is set to true
      Then the property "is" of "root" is "20 true"
      When the property "on" of "root" is set to false
      Then the property "is" of "root" is "12 true"
      When the property "size" of "root" is set to 14
      Then the property "is" of "root" is "14 true"

    Scenario: Two Bindings take a member each
      When the property "on" of "root" is set to true
      And the property "more" of "root" is set to true
      Then the property "is" of "root" is "20 false"
      When the property "n" of "root" is set to 22
      Then the property "is" of "root" is "22 false"
      When the property "more" of "root" is set to false
      Then the property "is" of "root" is "22 true"
      When the property "on" of "root" is set to false
      And the property "size" of "root" is set to 14
      Then the property "is" of "root" is "14 true"

    Scenario: What the member is given meanwhile stays, and the whole is bound no more
      When the property "on" of "root" is set to true
      And the method "write" of "root" is called
      And the property "on" of "root" is set to false
      And the property "size" of "root" is set to 14
      Then the property "is" of "root" is "33 true"

  Rule: A Binding's body may give several members, and those of an attached object

    Scenario: Each member given is taken, and comes back
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          id: root; objectName: "root"
          property bool on: false
          property bool slanted: true
          readonly property string is: [label.font.pixelSize, label.font.bold, label.font.italic,
                                        label.Layout.fillWidth].join(" ")
          Text { id: label; font.pixelSize: 12; font.bold: true }
          Binding {
            label.font.pixelSize: 20
            label.font.bold: false
            label.font.italic: root.slanted
            label.Layout.fillWidth: true
            when: root.on
          }
        }
        """
      When the property "on" of "root" is set to true
      Then the property "is" of "root" is "20 false true true"
      When the property "slanted" of "root" is set to false
      Then the property "is" of "root" is "20 false false true"
      When the property "on" of "root" is set to false
      Then the property "is" of "root" is "12 true false false"

    Scenario: A Binding in a component made later takes a member of an object outside it
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property bool made: false
          property bool on: true
          readonly property string is: [inner.font.pixelSize, label.font.pixelSize, label.width,
                                        box.border.width, other.font.pixelSize,
                                        other.font.italic].join(" ")
          Text { id: inner; font.pixelSize: 10 }
          Text { id: label; font.pixelSize: 10; width: 20 }
          Rectangle { id: box; border.width: 1 }
          Text { id: other; font.pixelSize: 10; font.italic: root.on }
          Binding { inner.font.pixelSize: 30 }
          Binding { label.font.pixelSize: 40; label.width: 77 }
          Binding { box.border.width: 5 }
          Component { id: late; Item { Binding { other.font.pixelSize: 50; when: root.on } } }
          Loader { active: root.made; sourceComponent: late }
        }
        """
      Then the property "is" of "root" is "30 40 77 5 10 true"
      When the property "made" of "root" is set to true
      Then the property "is" of "root" is "30 40 77 5 50 true"
      When the property "on" of "root" is set to false
      Then the property "is" of "root" is "30 40 77 5 10 false"
      And the log has no warnings

    Scenario: The members of every kind of value are taken, and an alias of one
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property bool on: false
          component Labelled: Text {
            property alias inside: inner.font.pixelSize
            property rect area: Qt.rect(1, 2, 3, 4)
            property color tint: "#ff0000"
            font.pixelSize: 3
            Text { id: inner; font.pixelSize: 3 }
          }
          Labelled { id: t }
          Rectangle { id: r; border.width: 3; border.color: "#ff0000" }
          readonly property string is: [t.font.pixelSize, t.area.width, t.tint, t.inside,
                                        r.border.width, r.border.color].join(" ")
          Binding {
            when: root.on
            t.font.pixelSize: 9; t.area.width: 9; t.tint.g: 1; t.inside: 9
            r.border.width: 9; r.border.color: "#0000ff"
          }
        }
        """
      When the property "on" of "root" is set to true
      Then the property "is" of "root" is "9 9 #ffff00 9 9 #0000ff"
      When the property "on" of "root" is set to false
      Then the property "is" of "root" is "3 3 #ff0000 3 3 #ff0000"
      And the log has no warnings

  # https://github.com/hal-c2/ljos-ui/issues/2055
  Rule: Of several holders of a property the one that wrote last counts, and a refused value ends its own binding

    Scenario Outline: Two Bindings on <property> take turns
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int a: 10
          property int b: 20
          property bool second: true
          property string is
          Text { id: t; width: 5; font.pixelSize: 5 }
          Binding { target: t; property: "<property>"; value: root.a }
          Binding { target: t; property: "<property>"; value: root.b; when: root.second }
          function look() { is += t.<property> + " " }
          function run() {
            look(); a = 11; look(); b = 21; look(); a = 12; look(); second = false; look(); a = 13; look()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "is" of "root" is "10 11 21 12 12 13 "

      Examples:
        | property       |
        | width          |
        | font.pixelSize |

    Scenario Outline: A Binding on <property> writes over what a state gives it
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int a: 10
          property int b: 20
          property string is
          Text { id: t; width: 5; font.pixelSize: 5 }
          Binding { target: t; property: "<property>"; value: root.a }
          states: State { name: "on"; PropertyChanges { t.<property>: root.b } }
          function look() { is += t.<property> + " " }
          function run() {
            look(); state = "on"; look(); a = 11; look(); b = 21; look(); state = ""; look(); a = 13; look()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "is" of "root" is "10 20 11 11 10 13 "

      Examples:
        | property       |
        | width          |
        | font.pixelSize |

    Scenario Outline: A Binding on <property> that wrote over a later one takes its value with it
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int own: 5
          property int a: 10
          property int b: 20
          property bool first: true
          property bool second: false
          property string is
          Text { id: t; width: root.own; font.pixelSize: root.own }
          Binding { target: t; property: "<property>"; value: root.a; when: root.first }
          Binding { target: t; property: "<property>"; value: root.b; when: root.second }
          function look() { is += t.<property> + " " }
          function run() {
            second = true; look(); a = 12; look()
            first = false; look(); own = 6; look(); b = 22; look(); second = false; look(); own = 7; look()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "is" of "root" is "20 12 5 6 22 10 10 "

      Examples:
        | property       |
        | width          |
        | font.pixelSize |

    # https://github.com/hal-c2/ljos-ui/issues/2164
    # Qt's later holder keeps the first one's 10, which it found, and gives that back though the
    # first has let go: "10 20 20 10 10 ", and the property never follows its own binding again.
    # The same on Qt 6.11.2 and 6.12.1. In Ljós a value goes with the one that gave it, in any
    # order, so the property is its own binding's once nobody holds it. This stays so.
    @qt-diverges
    Scenario Outline: <property>, let go by its first holder and then by <later>, follows its own binding
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int own: 5
          property bool first: false
          property bool second: false
          property string is
          Text { id: t; width: root.own; font.pixelSize: root.own }
          Binding { target: t; property: "<property>"; value: 10; when: root.first }
          Binding { target: t; property: "<property>"; value: 20; when: root.second }
          states: State { name: "on"; PropertyChanges { t.<property>: 20 } }
          function look() { is += t.<property> + " " }
          function run() {
            first = true; look(); <on>; look()
            first = false; look(); <off>; look(); own = 8; look()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "is" of "root" is "10 20 20 5 8 "

      Examples:
        | property       | later            | on            | off            |
        | width          | a second Binding | second = true | second = false |
        | font.pixelSize | a second Binding | second = true | second = false |
        | width          | a state          | state = "on"  | state = ""     |
        | font.pixelSize | a state          | state = "on"  | state = ""     |

    Scenario Outline: A Binding on <property> whose value a state took back lets go of nothing
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int own: 5
          property int a: 10
          property bool held: true
          property string is
          Text { id: t; width: root.own; font.pixelSize: root.own }
          Binding { target: t; property: "<property>"; value: root.a; when: root.held }
          states: State { name: "on"; PropertyChanges { t.<property>: 20 } }
          function look() { is += t.<property> + " " }
          function run() {
            state = "on"; look(); a = 12; look(); state = ""; look(); held = false; look(); own = 6; look()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "is" of "root" is "20 12 10 10 10 "

      Examples:
        | property       |
        | width          |
        | font.pixelSize |

    Scenario Outline: A Binding that gives <property> <given>, which it refuses, ends its own binding
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 1
          property bool on: false
          property int i: n * 10
          property real r: n * 10
          property point p: Qt.point(n, 0)
          property color c: n == 1 ? "red" : "blue"
          property url l: "x:" + n
          property var v: n
          property font f: Qt.font({ pixelSize: n * 10, bold: n == 1 })
          property string is
          Binding { target: root; property: "<property>"; value: <given>; when: root.on }
          function look() { is += <read> + " " }
          function run() {
            look(); on = true; look(); n = 2; look(); on = false; look(); n = 3; look()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "is" of "root" is "<is> "

      Examples:
        | property    | given     | read                          | is                                    |
        | i           | "text"    | i                             | 10 10 10 10 10                        |
        | i           | undefined | i                             | 10 10 10 10 10                        |
        | r           | "text"    | r                             | 10 NaN NaN NaN NaN                    |
        | p           | 5         | p.x                           | 1 1 1 1 1                             |
        | p.x         | undefined | p.x                           | 1 NaN NaN NaN NaN                     |
        | c           | undefined | c                             | #ff0000 #ff0000 #ff0000 #ff0000 #ff0000 |
        | l           | undefined | l                             | x:1 x:1 x:1 x:1 x:1                   |
        | v           | NaN       | v                             | 1 NaN NaN NaN NaN                     |
        | f.pixelSize | "text"    | [f.pixelSize, f.bold].join()  | 10,true 10,true 10,true 10,true 10,true |

    Scenario Outline: A Binding that gives <property> <given>, which it takes, gives its own binding back
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 1
          property bool on: false
          property real r: n * 10
          property bool b: n == 1
          property var v: n
          property point p: Qt.point(n, 0)
          property string is
          Binding { target: root; property: "<property>"; value: <given>; when: root.on }
          function look() { is += <property> + " " }
          function run() {
            look(); on = true; look(); n = 2; look(); on = false; look(); n = 3; look()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "is" of "root" is "<is> "

      Examples:
        | property | given     | is                            |
        | r        | null      | 10 0 0 20 30                  |
        | p.x      | null      | 1 0 0 2 3                     |
        | b        | undefined | true false false false false  |
        | v        | undefined | 1 undefined undefined 2 3     |

    # https://github.com/hal-c2/ljos-ui/issues/2162
    Scenario Outline: A <type> given <given> does not follow its own binding again
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 1
          property bool on: false
          property var loose: <given>
          property <type> held: <own>
          property string is
          Item { id: one; objectName: "one" }
          Item { id: two; objectName: "two" }
          Binding { target: root; property: "held"; value: root.loose; when: root.on }
          function look() { is += (is ? " " : "") + <read> }
          function run() {
            look(); on = true; look(); n = 2; look(); on = false; look(); n = 3; look()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "is" of "root" is "<before> <then> <then> <then> <then>"

      Examples:
        | type     | own                          | given                    | read               | before  | then    |
        | color    | n == 1 ? "red" : "blue"      | null                     | held               | #ff0000 | #000000 |
        | color    | n == 1 ? "red" : "blue"      | 5                        | held               | #ff0000 | #000000 |
        | color    | n == 1 ? "red" : "blue"      | true                     | held               | #ff0000 | #000000 |
        | color    | n == 1 ? "red" : "blue"      | Qt.point(7, 8)           | held               | #ff0000 | #000000 |
        | color    | n == 1 ? "red" : "blue"      | new Date(5)              | held               | #ff0000 | #000000 |
        | color    | n == 1 ? "red" : "blue"      | new URL("http://a.b/c")  | held               | #ff0000 | #000000 |
        | color    | n == 1 ? "red" : "blue"      | /a/                      | held               | #ff0000 | #ff0000 |
        | point    | Qt.point(n, 0)               | null                     | held.x             | 1       | 0       |
        | point    | Qt.point(n, 0)               | Qt.rect(7, 8, 9, 9)      | held.x             | 1       | 7       |
        | point    | Qt.point(n, 0)               | new Date(5)              | held.x             | 1       | 1       |
        | size     | Qt.size(n, 1)                | true                     | held.width         | 1       | 1       |
        | rect     | Qt.rect(n, 0, 1, 1)          | Qt.point(7, 8)           | held.x             | 1       | 7       |
        | vector3d | Qt.vector3d(n, 0, 0)         | 5                        | held.x             | 1       | 1       |
        | font     | Qt.font({ pixelSize: n })    | 5                        | held.pixelSize     | 1       | 1       |
        | Item     | n == 1 ? one : two           | null                     | held?.objectName   | one     | undefined |
        | real     | n                            | one                      | held               | 1       | NaN     |
        | real     | n                            | new URL("http://a.b/c")  | held               | 1       | 1       |
        | bool     | n != 2                       | new URL("http://a.b/c")  | held               | true    | true    |

    # https://github.com/hal-c2/ljos-ui/issues/2162
    Scenario Outline: A <type> given <given> follows its own binding again
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 1
          property bool on: false
          property var loose: <given>
          property <type> held: <own>
          property string is
          Binding { target: root; property: "held"; value: root.loose; when: root.on }
          function look() { is += (is ? " " : "") + <read> }
          function run() {
            look(); on = true; look(); n = 2; look(); on = false; look(); n = 3; look()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "is" of "root" is "<is>"

      Examples:
        | type     | own                          | given          | read           | is                                      |
        | color    | n == 1 ? "red" : "blue"      | "nothing"      | held           | #ff0000 #000000 #000000 #0000ff #0000ff |
        | color    | n == 1 ? "red" : "blue"      | [7]            | held           | #ff0000 #000000 #000000 #0000ff #0000ff |
        | color    | n == 1 ? "red" : "blue"      | ({ x: 3 })     | held           | #ff0000 #000000 #000000 #0000ff #0000ff |
        | point    | Qt.point(n, 0)               | ({ x: 3 })     | held.x         | 1 3 3 2 3                               |
        | point    | Qt.point(n, 0)               | [7]            | held.x         | 1 0 0 2 3                               |
        | rect     | Qt.rect(n, 0, 1, 1)          | []             | held.x         | 1 0 0 2 3                               |
        | vector3d | Qt.vector3d(n, 0, 0)         | "nothing"      | held.x         | 1 0 0 2 3                               |
        | vector3d | Qt.vector3d(n, 0, 0)         | [7]            | held.x         | 1 0 0 2 3                               |
        | real     | n                            | new Date(5)    | held           | 1 5 5 2 3                               |
        | bool     | n != 2                       | NaN            | held           | true false false false true             |
        | string   | "s" + n                      | NaN            | held           | s1 nan nan s2 s3                        |

    # https://github.com/hal-c2/ljos-ui/issues/2057
    # `icon` is a value the control holds, where `border` is an object: a file names a member of
    # it, and no member of that. A script may write one. The same on Qt 6.11.2 and 6.12.1.
    Scenario: A member of a member of a group that is a value does not exist
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Templates as T
        Item {
          id: root; objectName: "root"
          T.Button { id: button; icon.color: "#102030" }
          Rectangle { id: box; border.color: "#102030" }
          Binding { target: button; property: "icon.color.b"; value: 1 }
          Binding { target: box; property: "border.color.b"; value: 1 }
          states: State { name: "on"; PropertyChanges { target: button; icon.color.b: 1 } }
          function write() { button.icon.color.b = 1 }
          property string is: button.icon.color + " " + box.border.color
        }
        """
      Then the property "is" of "root" is "#102030 #1020ff"
      And the log has a warning matching "QML Binding: Property 'icon.color.b' does not exist on \w+"
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "#102030 #1020ff"
      And the log has a warning matching "QML PropertyChanges: Cannot assign to non-existent property .icon.color.b."
      When the method "write" of "root" is called
      Then the property "is" of "root" is "#1020ff #1020ff"
