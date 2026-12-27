# Sources:
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
#   https://doc.qt.io/qt-6/qtqml-syntax-signals.html
# Verified on Qt 6.11.2 (qml6, offscreen).
# Found by ljos-fuzz (bindings); each scenario names its bucket.

@qt-parity
Feature: A value a binding gives a property of another type
  A binding's value is converted to the type of the property it is bound to. Some conversions
  keep what they can of the value, and some give the property its empty value and warn.

  # Bucket value:string:string-times-one (and value:bool:string-lt, which compares it).
  Scenario Outline: A string property given <number> reads "<text>"
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string s: <number>
      }
      """
    Then the property "s" of "root" is "<text>"

    Examples:
      | number       | text |
      | ("a" * 1)    | nan  |
      | (1 / 0)      | inf  |
      | Math.log(0)  | -inf |

  # Bucket value:list<real>:Qt.tint.
  Scenario: A list of reals given a colour holds one zero
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property list<real> l: Qt.tint("#000000", "#000000")
      }
      """
    Then the property "l" of "root" is [0]

  # Bucket value:rect:Qt.point.
  Scenario: A rect given a point keeps the point's x and y
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property rect r: Qt.point(3, 7)
        property real rx: r.x
        property real ry: r.y
        property real rw: r.width
      }
      """
    Then the property "rx" of "root" is 3
    And the property "ry" of "root" is 7
    And the property "rw" of "root" is 0

  # Buckets value:string:literal and warning:assign(qt-only):literal.
  # Bucket warning:assign(qt-only):Unable_to_assign_QSizeF_to_QString for a size.
  Scenario Outline: A string given a <type> is empty and warned about
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string s: <value>
      }
      """
    Then the property "s" of "root" is ""
    And the log has a warning matching "Unable to assign <qt> to QString"

    Examples:
      | type  | value          | qt      |
      | point | Qt.point(0, 0) | QPointF |
      | size  | Qt.size(0, 0)  | QSizeF  |

  # Bucket value:var(array):pair.
  Scenario: A real property keeps the sign of zero
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property real zero: -0
        property string inverse: String(1 / zero)
      }
      """
    Then the property "inverse" of "root" is "-Infinity"

  Scenario: A script's -0 keeps its sign in a real, a var and a list of reals
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property real r
        property var v
        property list<real> l
        property string seen
        function write() {
          const zero = -0
          r = zero; v = zero; l = [zero]; l.push(zero)
          seen = [1 / r, 1 / v, 1 / l[0], 1 / l[1]].join(" ")
        }
      }
      """
    When the method "write" of "root" is called
    Then the property "seen" of "root" is "-Infinity -Infinity -Infinity -Infinity"

  # Bucket value:var(number):step-emit(color.hslLightness).
  Scenario: A real parameter of a signal given undefined is NaN
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string seen: ""
        signal moved(real x)
        onMoved: function (x) { seen = typeof x + " " + isNaN(x) }
        function send() { moved(undefined) }
      }
      """
    When the method "send" of "root" is called
    Then the property "seen" of "root" is "number true"

  # Bucket warning:assign(ljos-only):Unable_to_assign_QColor_to_rect is the last row.
  # Buckets warning:assign(ljos-only):Unable_to_assign_QJSValue_to_rect, …_to_point and
  # …_to_color (the colour is in features/language/color-values.feature), and
  # warning:assign(ljos-only):Unable_to_assign_double_to_color and …_bool_to_color.
  Scenario Outline: A <type> given <value> is empty and not warned about
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property <type> v: <value>
        property real vx: <x>
      }
      """
    Then the property "vx" of "root" is 0
    And the log has no warning matching "assign"

    Examples:
      | type  | value     | x       |
      | rect  | []        | v.x     |
      | point | []        | v.x     |
      | color | (1 + 0)   | v.r     |
      | rect  | Qt.tint("#000000", "#000000") | v.x |
      | color | ("" == 0) | v.r     |

  # Bucket warning:assign(qt-only):Unable_to_assign_QUrl_to_double.
  @backlog
  Scenario: A real bound to a url is zero and warned about
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property url address: "a.png"
        property real n: address
      }
      """
    Then the property "n" of "root" is 0
    And the log has a warning matching "Unable to assign QUrl to double"

  # Bucket value:list<real>:step-push(color.r).
  Scenario: undefined pushed onto a list of reals is NaN
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property list<real> l
        property string seen: ""
        function add() { l.push(undefined); seen = l.length + " " + isNaN(l[0]) }
      }
      """
    When the method "add" of "root" is called
    Then the property "seen" of "root" is "1 true"

  Scenario: An entry of a list of reals never written is 0, and one given undefined NaN
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property list<real> l: [1]
        property string seen: ""
        function add() {
          l[4] = 5; l[1] = undefined; l.splice(3, 0, undefined)
          seen = l.join(" ")
          l.length = 8
          seen += "; " + l.join(" ")
        }
      }
      """
    When the method "add" of "root" is called
    Then the property "seen" of "root" is "1 NaN 0 NaN 0 5; 1 NaN 0 NaN 0 5 0 0"

  # Bucket value:url:default.
  Scenario: A font given an array is unchanged and told as a change
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property font f: [1 + 0]
        property int changes: 0
        onFChanged: changes++
        property font plain
        property bool same: f.family === plain.family && f.pixelSize === plain.pixelSize
      }
      """
    Then the property "changes" of "root" is 1
    And the property "same" of "root" is true

  Scenario: A declared colour or font tells its first write as a change, even of what it held
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property color c
        property font f
        property font plain
        property int cs: 0
        property int fs: 0
        onCChanged: cs++
        onFChanged: fs++
        property string seen
        function write() {
          f = plain; f = {}; c = []; c = [1]
          seen = [cs, fs, c === Qt.color("#00000000") || !c.valid, f == plain].join(" ")
          c = "transparent"
          seen += "; " + cs
        }
      }
      """
    When the method "write" of "root" is called
    Then the property "seen" of "root" is "1 1 true true; 2"

  # Bucket warning:assign(qt-only):Unable_to_assign_[undefined]_to_int.
  Scenario: An int bound to undefined is zero and warned about
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property int n: "#000000".r
      }
      """
    Then the property "n" of "root" is 0
    And the log has a warning matching "Unable to assign .undefined. to int"

  # Bucket warning:assign(qt-only):Unable_to_assign_[undefined]_to_double.
  Scenario: A real bound to undefined is zero and warned about
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property real n: "#000000".r
      }
      """
    Then the property "n" of "root" is 0
    And the log has a warning matching "Unable to assign .undefined. to double"

  # Bucket warning:assign(ljos-only):Unable_to_assign_QString_to_font.
  Scenario: A font given text takes it as its family and is not warned about
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property font f: "a"
        property string family: f.family
      }
      """
    Then the property "family" of "root" is "a"
    And the log has no warning matching "assign"

  # Seed 202, bucket warning:assign(qt-only):Unable_to_assign_QString_to_QFont.
  Scenario: A font bound to empty text keeps what it had, and says it cannot take it
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property string t: "a"
        property font f: t
        function run() { t = "" }
      }
      """
    When the method "run" of "root" is called
    Then the property "f.family" of "root" is "a"
    And the log has 1 warning matching "Scenario.qml:5:\d+: Unable to assign QString to QFont$"

  Scenario: A script that gives a font empty text is thrown an error, and the font is unchanged
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property font f: Qt.font({family: "Serif", pixelSize: 20})
        property string seen
        function run() { try { f = "" } catch (e) { seen = e.message }; seen += "/" + f.family + "/" + f.pixelSize }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "Cannot assign QString to QFont/Serif/20"

  # Bucket warning:assign(ljos-only):Unable_to_assign_QColor_to_size.
  Scenario: A size given a colour is invalid and not warned about
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property size s: Qt.darker("#000000", 1.5)
        property real w: s.width
        property real h: s.height
      }
      """
    Then the property "w" of "root" is -1
    And the property "h" of "root" is -1
    And the log has no warning matching "assign"

  # Buckets value:list<string>:Qt.darker and value:var(array):ref.
  Scenario: A list of strings given a colour holds the colour's name
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property color c
        property list<string> names: c
        property string seen: names.length + " " + names[0]
      }
      """
    Then the property "seen" of "root" is "1 #000000"

  # Bucket value:var(array):step-push(literal).
  # Bound to the list itself, the var is given the list's entries without a script, and so
  # without its type: the binding's plan would have to say where the list came from.
  @backlog
  Scenario: A var given a list of strings holds a copy that makes text of what is pushed
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property list<string> names
        property var held: names
        property string seen: ""
        function add() { held.push(0); seen = typeof held[0] + " " + names.length }
      }
      """
    When the method "add" of "root" is called
    Then the property "seen" of "root" is "string 0"

  Scenario: A var a script gives a typed list holds a copy that makes entries of its type
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property list<string> names: ["a"]
        property list<real> reals: [1]
        property list<int> ints: [1]
        property var held
        property var again
        property var hr
        property var hi
        property string seen
        function add() {
          held = names; hr = reals; hi = ints
          held.push(0, null, {}, true); held.splice(1, 0, 2)
          again = held; again.push(3)
          hr.push("2", undefined); hi.push(1.5, "x")
          seen = [held.map(x => typeof x + ":" + x).join(","), held.length, again[6],
                  typeof again[6], names.length, hr.join(","), hi.join(","), reals.length].join(" ")
        }
      }
      """
    When the method "add" of "root" is called
    Then the property "seen" of "root" is "string:a,string:2,string:0,string:,string:,string:true 6 3 string 1 1,2,NaN 1,2,0 1"

  Scenario: A var bound to a typed list holds such a copy too
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property int n: 1
        property list<string> names: ["a"]
        property list<int> ints: [1]
        property var held: names
        property var chosen: n > 0 ? ints : names
        property string seen
        function add() {
          held.push(0); chosen.push(1.5, "x")
          seen = [typeof held[1], held.join(","), names.length, chosen.join(","), ints.length].join(" ")
        }
      }
      """
    When the method "add" of "root" is called
    Then the property "seen" of "root" is "string a,0 1 1,2,0 1"

  Scenario: A typed copy in a var makes what is written to an index an entry of its type
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property list<string> names: ["a", "b"]
        property list<real> reals: [1, 2]
        property list<int> ints: [1, 2]
        property var held
        property var hr
        property var hi
        property string seen
        function show(a) { return Array.from(a, x => typeof x + ":" + x).join(",") }
        function write() {
          held = names; hr = reals; hi = ints
          held[1] = 5; held[3] = true
          hr[0] = "2"; hr[1] = undefined; hr[3] = "x"
          hi[0] = 1.7; hi[1] = "9"
          const one = show(held) + " " + show(hr) + " " + show(hi)
          held.length = 5; delete held[0]
          seen = [one, show(held), JSON.stringify(held).replace(/"/g, "'"), names.join(",")].join(";")
        }
      }
      """
    When the method "write" of "root" is called
    Then the property "seen" of "root" is "string:a,string:5,string:,string:true number:2,number:NaN,number:0,number:NaN number:2,number:9;string:,string:5,string:,string:true,string:;['','5','','true',''];a,b"

  # Bucket result:none/none:call(number-plus-string).
  Scenario: An int parameter of a function drops what is after the point
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        function whole(a: int) { return a + "" }
        property string seen: whole(1.75) + " " + whole(-1.75)
      }
      """
    Then the property "seen" of "root" is "1 -1"

  Scenario Outline: A <type> parameter of a function given <given> reads <seen>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        function read(first: int, v: <type>): string { return typeof v + ":" + v }
        property string seen: read(<given>)
      }
      """
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | type   | given        | seen               |
      | int    | 0, "3"       | number:3           |
      | int    | 0, "x"       | number:0           |
      | int    | 0, null      | number:0           |
      | int    | 0, 3e9       | number:-1294967296 |
      | int    | 0, true      | number:1           |
      | int    | 0            | number:0           |
      | real   | 0, "2"       | number:2           |
      | real   | 0, undefined | number:NaN         |
      | real   | 0, null      | number:0           |
      | double | 0, "x"       | number:NaN         |
      | string | 0, 5         | string:5           |
      | string | 0, undefined | string:undefined   |
      | string | 0, null      | string:null        |
      | bool   | 0, 0         | boolean:false      |
      | bool   | 0, "x"       | boolean:true       |
      | bool   | 0            | boolean:false      |
      | var    | 0, "2"       | string:2           |

  # Found by ljos-fuzz (rotating), bucket warning:Error(qt-only):fN.
  Scenario Outline: A function with a parameter left bare, <signature>, leaves every argument as given
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        function show(v) { return typeof v + ":" + v }
        function read(<signature>) { return show(first) + " " + show(second) }
        property string seen: read(<given>)
      }
      """
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | signature                 | given     | seen                                |
      | first, second: real       | "2", "3"  | string:2 string:3                   |
      | first, second: real       | 1         | number:1 undefined:undefined        |
      | first: int, second        | "2.5", 1  | string:2.5 number:1                 |
      | first: int, second: string | "2.5", 1 | number:2 string:1                   |
      | first: var, second: int   | "2", "3.5" | string:2 number:3                  |

  Scenario: A string given a list of numbers is made of those character codes
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property list<real> codes: [65, 66]
        property string text: codes
      }
      """
    Then the property "text" of "root" is "AB"

  # Bucket value:load:text-rounding.
  Scenario: A number halfway between two shortest texts is written with the even one
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property list<string> names: [0.50000762939453125]
        property string seen: names[0]
      }
      """
    Then the property "seen" of "root" is "0.5000076293945312"

  # Found by ljos-fuzz (bindings), seen beside warning:assign(ljos-only):Unable_to_assign_int_to_QFont.
  Scenario Outline: A refused number <value> is named <name>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property font face: (<value>)
      }
      """
    Then the log has 1 warning matching "Unable to assign <name> to QFont"

    Examples:
      | value | name   |
      | 1     | int    |
      | -0    | double |
      | 1.5   | double |

  # Issue #1224: Ljós's own types had these as lists of anything, which a script's one value
  # could not be given.
  Scenario Outline: A toolkit's list of strings a script gives <given> holds it alone
    Given the QML:
      """qml
      import QtQuick
      import Qt.labs.folderlistmodel
      Item {
        objectName: "root"
        DropArea { id: area }
        Item { id: dragged }
        FolderListModel { id: folder }
        property string seen
        Component.onCompleted: {
          <list> = <given>
          seen = <list>.length + " " + <list>[0]
        }
      }
      """
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | list               | given        | seen         |
      | area.keys          | "text/plain" | 1 text/plain |
      | area.keys          | 7            | 1 7          |
      | dragged.Drag.keys  | "a"          | 1 a          |
      | folder.nameFilters | "*.qml"      | 1 *.qml      |

  # Issue #2066: what a script's own object converts to. The same on Qt 6.11.2 and 6.12.1.
  Scenario Outline: A <type> given <value>, which a var holds, is <seen> whoever gives it
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property var loose: <value>
        property bool on: false
        property <type> declared: loose
        property <type> chosen: on ? loose : <own>
        property <type> given: <own>
        property <type> written: <own>
        property <type> stated: <own>
        property string seen: [declared, chosen, given, written, stated].map(String).join(" ")
        Binding { target: root; property: "given"; value: root.loose }
        states: State { name: "on"; PropertyChanges { target: root; stated: root.loose } }
        function run() {
          on = true
          state = "on"
          written = loose
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "<seen> <seen> <seen> <seen> <seen>"
    And the log has no warnings

    Examples:
      | type   | value                         | own    | seen         |
      | string | new URL("http://a.b/c")       | "own"  | http://a.b/c |
      | url    | new URL("http://a.b/c")       | "x:y"  | http://a.b/c |
      | color  | ({ r: 1 })                    | "blue" | #ff0000      |
      | color  | ({ r: 0, g: 1, b: 0, a: 1 })  | "blue" | #00ff00      |
      | real   | new Date(4)                   | 5      | 4            |
      | real   | ({ valueOf: () => 6 })        | 5      | 6            |
      | real   | [3]                           | 5      | 3            |
      | real   | ({ r: 1 })                    | 5      | NaN          |

  Scenario: A font family given a script's URL object is its address
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property var loose: new URL("http://a.b/c")
        property string seen: bound.font.family + " " + given.font.family + " " + stated.font.family
        Text { id: bound; font.family: root.loose }
        Text { id: given }
        Text { id: stated }
        Binding { target: given; property: "font.family"; value: root.loose }
        states: State { name: "on"; when: true; PropertyChanges { target: stated; font.family: root.loose } }
      }
      """
    Then the property "seen" of "root" is "http://a.b/c http://a.b/c http://a.b/c"
    And the log has no warnings

  Scenario: createObject gives a string and a url a script's URL object
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property var loose: new URL("http://a.b/c")
        property string seen
        Component { id: component; QtObject { property string words; property url address } }
        function run() {
          const made = component.createObject(root, { words: loose, address: loose })
          seen = made.words + " " + made.address
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "http://a.b/c http://a.b/c"
    And the log has no warnings
