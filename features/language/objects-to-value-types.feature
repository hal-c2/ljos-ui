# Sources:
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
#   https://doc.qt.io/qt-6/qml-qtqml-binding.html
#   https://doc.qt.io/qt-6/qml-qtquick-propertychanges.html
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#createObject-method
#   https://doc.qt.io/qt-6/qml-qtquick-propertyaction.html
#   docs/ARCHITECTURE.md section 5.4 (code compiled ahead of time)
# Verified on Qt 6.11.2 (qml6, offscreen).

Feature: An object given to a value type gives it its members
  `({ x: 3 })` is a point at 3, 0: the type starts from its empty value and takes each
  member the object has, in a binding, a Binding, a state, a script's write, a signal's
  argument, a list's entry and an initial property alike. Whether a script or code
  compiled ahead of time gives the object makes no difference.

  Background:
    Given the file "Members.qml":
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int n: 3
        property string seen: ""
        property point text: ({ x: "3", y: n > 2 })
        property point none: ({ x: null, y: n + "px" })
        property point inside: ({ x: [n + 1], y: {} })
        property point twice: ({ x: n, x: n + 2, other: n })
        property size sizeOfNull: ({ width: n > 2 ? null : 1 })
        property size sizeOfNone: ({ other: n })
        property quaternion turn: ({ scalar: "3", w: n + 1 })
        property color hsv: ({ hsvHue: 0.5, hsvSaturation: 1, hsvValue: n - 2 })
        property color hsl: ({ hslHue: 0.5, hslSaturation: 1, hslLightness: 0.5 * (n - 2) })
        property color hueOverRed: ({ hsvHue: 0.5, hsvSaturation: 1, hsvValue: 1, r: n - 2 })
        property color noColour: ({ other: n })
        property font weightWins: ({ weight: n * 100, bold: true })
        property font pixelsWin: ({ pixelSize: "10", pointSize: n })
        function show(name) {
          const v = root[name]
          seen = name == "weightWins" ? v.weight : name == "pixelsWin" ? v.pixelSize : String(v)
        }
      }
      """
    And the file "Box.qml":
      """qml
      import QtQuick
      Item {
        objectName: "made"
        property string seen: ""
        property point at
        property size area
        property rect r
        property vector3d v
        property quaternion q
        property color c
        property font f
        function show() { seen = [at, area, r, v, q, c, [f.family, f.pixelSize, f.weight].join()].join(" ") }
        function showTwo() { seen = [at, area].join(" ") }
      }
      """
    And the file "Created.qml":
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int n: 3
        Component { id: box; Box {} }
        function create() {
          box.createObject(root, {
            at: { x: n, y: "2" }, area: { width: n }, r: { width: n }, v: { y: n }, q: { x: n },
            c: { hsvHue: 0.5, hsvSaturation: 1, hsvValue: n - 2 }, f: { family: "x", pixelSize: n * 4, bold: true }
          })
        }
        function createOfNull() {
          box.createObject(root, { at: { x: null, y: n > 2 }, area: { width: n + "px", height: n } })
        }
      }
      """
    And the file "Later.qml":
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int n: 3
        Component { id: box; Box {} }
        Loader { id: loader }
        function incubate() {
          box.incubateObject(root, {
            at: { x: n, y: "2" }, area: { width: n }, r: { width: n }, v: { y: n }, q: { x: n },
            c: { hsvHue: 0.5, hsvSaturation: 1, hsvValue: n - 2 }, f: { family: "x", pixelSize: n * 4, bold: true }
          }, Qt.Synchronous)
        }
        function load() {
          loader.setSource("Box.qml", {
            at: { x: n, y: "2" }, area: { width: n }, r: { width: n }, v: { y: n }, q: { x: n },
            c: { hsvHue: 0.5, hsvSaturation: 1, hsvValue: n - 2 }, f: { family: "x", pixelSize: n * 4, bold: true }
          })
        }
      }
      """
    And the file "Maps.qml":
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int n: 3
        property string seen: ""
        property font bound: ({ features: { liga: n - 3 }, variableAxes: { wght: n * 100 } })
        property font written: ({ variableAxes: { wght: 1 } })
        property real axis: 0
        Component { id: box; Box {} }
        function write() {
          written = { features: { liga: n - 3 }, variableAxes: { wght: n * 100 } }
          axis = written.variableAxes.wght
        }
        function create() {
          box.createObject(root, { f: { features: { liga: n - 3 }, variableAxes: { wght: n * 100 } } })
        }
        function look() {
          const maps = [bound, written, root.children[0].f].map(f => JSON.stringify([f.features, f.variableAxes]).replace(/"/g, "'"))
          seen = [...new Set(maps), axis, bound == written].join(" ")
        }
      }
      """
    And the file "Animated.qml":
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int n: 3
        property string seen: ""
        property point at: Qt.point(9, 9)
        property size area: Qt.size(9, 9)
        property color c: "red"
        property point end: Qt.point(9, 9)
        PropertyAction { id: a; target: root; property: "at"; value: ({ x: root.n }) }
        PropertyAction { id: b; target: root; property: "area"; value: ({ width: root.n }) }
        PropertyAction { id: d; target: root; property: "c"; value: ({ g: root.n }) }
        PropertyAnimation { id: e; target: root; property: "end"; to: ({ x: root.n }); duration: 20 }
        function start() { a.start(); b.start(); d.start(); e.start() }
        function look() { seen = [at, area, c, end].join(" ") }
      }
      """

  @ljos-only
  Rule: Code compiled ahead of time gives it

    Background:
      Given the files are compiled ahead of time
      And the compiled code cross-check is off

    Scenario Outline: A <type> has the members of an object, whichever way it is given
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 3
          property bool on: false
          property <type> bound: (<object>)
          property <type> held
          property <type> changed
          property <type> written
          property <type> sent
          property list< <type> > many: [<object>]
          property string seen: ""
          signal send(v: <type>)
          onSend: (v) => sent = v
          Binding { target: root; property: "held"; value: (<object>) }
          states: State { when: root.on; PropertyChanges { root.changed: (<object>) } }
          function show(v) { return v.family === undefined ? String(v) : [v.family, v.pixelSize, v.weight].join() }
          function change() { on = true }
          function write() { written = <object> }
          function tell() { send(<object>) }
          function look() { seen = [...new Set([bound, held, changed, written, sent, many[0]].map(show))].join("; ") }
        }
        """
      When "Main.qml" is loaded
      And the method "change" of "root" is called
      And the method "write" of "root" is called
      And the method "tell" of "root" is called
      And 50 milliseconds pass
      Then no compiled code has fallen back to a script
      And the file "Main.qml" ran compiled code
      When the method "look" of "root" is called
      Then the property "seen" of "root" is "<seen>"
      And the log has no warning matching "assign"

      Examples:
        | type       | object                                        | seen                    |
        | point      | { x: n }                                      | QPointF(3, 0)           |
        | size       | { width: n }                                  | QSizeF(3, -1)           |
        | rect       | { x: n, width: 4 }                            | QRectF(3, 0, 4, 0)      |
        | vector2d   | { y: n }                                      | QVector2D(0, 3)         |
        | vector3d   | { z: n }                                      | QVector3D(0, 0, 3)      |
        | vector4d   | { w: n }                                      | QVector4D(0, 0, 0, 3)   |
        | quaternion | { x: n }                                      | QQuaternion(1, 3, 0, 0) |
        | color      | { r: 1, g: n - 3, a: 0.5 }                    | #80ff0000               |
        | font       | { family: "x", pixelSize: n * 4, bold: true } | x,12,700                |

    Scenario Outline: The members of <name> are converted as JavaScript does
      When "Members.qml" is loaded
      Then no compiled code has fallen back to a script
      And the file "Members.qml" ran compiled code
      When the method "show" of "root" is called with "<name>"
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | name       | seen                    |
        | text       | QPointF(3, 1)           |
        | none       | QPointF(0, nan)         |
        | inside     | QPointF(4, nan)         |
        | twice      | QPointF(5, 0)           |
        | sizeOfNull | QSizeF(0, -1)           |
        | sizeOfNone | QSizeF(-1, -1)          |
        | turn       | QQuaternion(3, 0, 0, 0) |
        | hsv        | #00ffff                 |
        | hsl        | #00ffff                 |
        | hueOverRed | #00ffff                 |
        | noColour   | #000000                 |
        | weightWins | 300                     |
        | pixelsWin  | 10                      |

    Scenario Outline: An object that <method> makes has them in its initial properties
      When "<file>" is loaded
      And the method "<method>" of "root" is called
      Then no compiled code has fallen back to a script
      And the file "<file>" ran compiled code
      When the method "show" of "made" is called
      Then the property "seen" of "made" is "QPointF(3, 2) QSizeF(3, -1) QRectF(0, 0, 3, 0) QVector3D(0, 3, 0) QQuaternion(1, 3, 0, 0) #00ffff x,12,700"
      And the log has no warning matching "Could not"

      Examples:
        | file        | method   |
        | Created.qml | create   |
        | Later.qml   | incubate |
        | Later.qml   | load     |

    Scenario: A member that createObject can make nothing of is told, and is as if it were not given
      When "Created.qml" is loaded
      And the method "createOfNull" of "root" is called
      Then no compiled code has fallen back to a script
      And the file "Created.qml" ran compiled code
      When the method "showTwo" of "made" is called
      Then the property "seen" of "made" is "QPointF(0, 1) QSizeF(-1, 3)"
      And the log has a warning matching "Could not convert .* to double for property x"
      And the log has a warning matching "Could not convert .* to double for property width"

    # Qt 6.11.2 reads no members here, where the property's own type is not known.
    Scenario: The value of a PropertyAction and the end of a PropertyAnimation are the empty value
      When "Animated.qml" is loaded
      And the method "start" of "root" is called
      And 200 milliseconds pass
      Then no compiled code has fallen back to a script
      And the file "Animated.qml" ran compiled code
      When the method "look" of "root" is called
      Then the property "seen" of "root" is "QPointF(0, 0) QSizeF(-1, -1) #000000 QPointF(0, 0)"

    Scenario: A font keeps the features and the axes of an object
      When "Maps.qml" is loaded
      And the method "write" of "root" is called
      And the method "create" of "root" is called
      Then no compiled code has fallen back to a script
      And the file "Maps.qml" ran compiled code
      When the method "look" of "root" is called
      Then the property "seen" of "root" is "[{'liga':0},{'wght':300}] 300 true"

  @qt-parity
  Rule: A script gives it

    Scenario Outline: A <type> has the members of an object, whichever way it is given
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 3
          property bool on: false
          property <type> bound: (<object>)
          property <type> held
          property <type> changed
          property <type> written
          property <type> sent
          property list< <type> > many: [<object>]
          property string seen: ""
          signal send(v: <type>)
          onSend: (v) => sent = v
          Binding { target: root; property: "held"; value: (<object>) }
          states: State { when: root.on; PropertyChanges { root.changed: (<object>) } }
          function show(v) { return v.family === undefined ? String(v) : [v.family, v.pixelSize, v.weight].join() }
          function change() { on = true }
          function write() { written = <object> }
          function tell() { send(<object>) }
          function look() { seen = [...new Set([bound, held, changed, written, sent, many[0]].map(show))].join("; ") }
        }
        """
      When "Main.qml" is loaded
      And the method "change" of "root" is called
      And the method "write" of "root" is called
      And the method "tell" of "root" is called
      And 50 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "<seen>"
      And the log has no warning matching "assign"

      Examples:
        | type       | object                                        | seen                    |
        | point      | { x: n }                                      | QPointF(3, 0)           |
        | size       | { width: n }                                  | QSizeF(3, -1)           |
        | rect       | { x: n, width: 4 }                            | QRectF(3, 0, 4, 0)      |
        | vector2d   | { y: n }                                      | QVector2D(0, 3)         |
        | vector3d   | { z: n }                                      | QVector3D(0, 0, 3)      |
        | vector4d   | { w: n }                                      | QVector4D(0, 0, 0, 3)   |
        | quaternion | { x: n }                                      | QQuaternion(1, 3, 0, 0) |
        | color      | { r: 1, g: n - 3, a: 0.5 }                    | #80ff0000               |
        | font       | { family: "x", pixelSize: n * 4, bold: true } | x,12,700                |

    Scenario Outline: The members of <name> are converted as JavaScript does
      When "Members.qml" is loaded
      And the method "show" of "root" is called with "<name>"
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | name       | seen                    |
        | text       | QPointF(3, 1)           |
        | none       | QPointF(0, nan)         |
        | inside     | QPointF(4, nan)         |
        | twice      | QPointF(5, 0)           |
        | sizeOfNull | QSizeF(0, -1)           |
        | sizeOfNone | QSizeF(-1, -1)          |
        | turn       | QQuaternion(3, 0, 0, 0) |
        | hsv        | #00ffff                 |
        | hsl        | #00ffff                 |
        | hueOverRed | #00ffff                 |
        | noColour   | #000000                 |
        | weightWins | 300                     |
        | pixelsWin  | 10                      |

    Scenario Outline: An object that <method> makes has them in its initial properties
      When "<file>" is loaded
      And the method "<method>" of "root" is called
      And the method "show" of "made" is called
      Then the property "seen" of "made" is "QPointF(3, 2) QSizeF(3, -1) QRectF(0, 0, 3, 0) QVector3D(0, 3, 0) QQuaternion(1, 3, 0, 0) #00ffff x,12,700"
      And the log has no warning matching "Could not"

      Examples:
        | file        | method   |
        | Created.qml | create   |
        | Later.qml   | incubate |
        | Later.qml   | load     |

    Scenario: A member that createObject can make nothing of is told, and is as if it were not given
      When "Created.qml" is loaded
      And the method "createOfNull" of "root" is called
      And the method "showTwo" of "made" is called
      Then the property "seen" of "made" is "QPointF(0, 1) QSizeF(-1, 3)"
      And the log has a warning matching "Could not convert .* to double for property x"
      And the log has a warning matching "Could not convert .* to double for property width"

    # Qt 6.11.2 reads no members here, where the property's own type is not known.
    Scenario: The value of a PropertyAction and the end of a PropertyAnimation are the empty value
      When "Animated.qml" is loaded
      And the method "start" of "root" is called
      And 200 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "QPointF(0, 0) QSizeF(-1, -1) #000000 QPointF(0, 0)"

    Scenario: A font keeps the features and the axes of an object
      When "Maps.qml" is loaded
      And the method "write" of "root" is called
      And the method "create" of "root" is called
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "[{'liga':0},{'wght':300}] 300 true"

    # Qt 6.11.2: createObject copies the whole object, so it reads a member the type lacks too.
    Scenario Outline: What <way> reads of a script's object, each member once
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var reads: ["read"]
          property string seen: ""
          property point at
          Component { id: box; Item { property point at } }
          PropertyAction { id: action; target: root; property: "at" }
          PropertyAnimation { id: animation; target: root; property: "at"; duration: 1 }
          function counted() {
            return {
              get x() { root.reads.push("x"); return 3 },
              get y() { root.reads.push("y"); return 4 },
              get other() { root.reads.push("other"); return 5 }
            }
          }
          function assign() { at = counted() }
          function create() { box.createObject(root, { at: counted() }) }
          function incubate() { box.incubateObject(root, { at: counted() }, Qt.Synchronous) }
          function act() { action.value = counted(); action.start() }
          function animate() { animation.to = counted(); animation.from = counted(); animation.start() }
          function look() { seen = reads.join(" ") }
        }
        """
      When "Main.qml" is loaded
      And the method "<way>" of "root" is called
      And 50 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | way      | seen           |
        | assign   | read x y       |
        | create   | read x y other |
        | incubate | read x y       |
        | act      | read           |
        | animate  | read           |
