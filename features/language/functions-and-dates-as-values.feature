# Sources:
#   https://doc.qt.io/qt-6/qtqml-javascript-expressions.html
#   https://doc.qt.io/qt-6/qml-date.html
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A function or a Date given to a property of another type
  Only a var holds a function: a binding that gives one to a property of any other type is
  warned about and leaves the property as it was, though a bool takes it as true. A Date is
  its time to a real, its text to a string, true to a bool and an invalid colour to a colour,
  without a word; an int, point, size, rect, vector, font or url refuses it by Qt's name for it, QDateTime, and
  keeps its empty value. A script's write is refused by the same names, and throws.

  Scenario Outline: A <type> bound to a function keeps what it had and is warned about
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        function pass(v) { return v }
        property bool on: false
        property <type> v: on ? pass(function () { return 1 }) : <first>
        property string seen: String(v)
      }
      """
    When the property "on" of "root" is set to true
    Then the property "seen" of "root" is "<seen>"
    And the log has a warning matching "Unable to assign a function to a property of any type other than var."

    Examples:
      | type   | first           | seen               |
      | real   | 7               | 7                  |
      | int    | 7               | 7                  |
      | string | "a"             | a                  |
      | color  | "red"           | #ff0000            |
      | point  | Qt.point(1, 2)  | QPointF(1, 2)      |
      | rect   | Qt.rect(1, 2, 3, 4) | QRectF(1, 2, 3, 4) |

  Scenario: A bool bound to a function is true
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        function pass(v) { return v }
        property bool v: pass(function () { return 0 })
      }
      """
    Then the property "v" of "root" is true
    And the log has no warning matching "assign"

  Scenario Outline: A <type> given a Date reads <seen>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        function pass(v) { return v }
        property <type> v: pass(new Date(5000))
        property string seen: String(<read>)
      }
      """
    Then the property "seen" of "root" is "<seen>"
    And the log has no warning matching "assign"

    Examples:
      | type       | read    | seen  |
      | real       | v       | 5000  |
      | bool       | v       | true  |
      | color      | v.valid | false |
      | list<real> | v       | 0     |

  Scenario: A string given a Date is the text the Date has
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        readonly property var date: new Date(5000)
        property string bound: date
        property string assigned
        property font face: Qt.font({ family: "own" })
        property bool same
        function write() {
          assigned = date
          face.family = date
          same = bound === String(date) && assigned === String(date) && face.family === String(date)
        }
      }
      """
    When the method "write" of "root" is called
    Then the property "same" of "root" is true
    And the log has no warnings

  Scenario Outline: A <type> given a Date is its empty value and warned about
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        function pass(v) { return v }
        property <type> v: pass(new Date(5000))
        property string seen: String(<read>)
      }
      """
    Then the property "seen" of "root" is "<seen>"
    And the log has a warning matching "Unable to assign QDateTime to <qt>"

    Examples:
      | type     | read   | seen               | qt        |
      | int      | v      | 0                  | int       |
      | point    | v      | QPointF(0, 0)      | QPointF   |
      | size     | v      | QSizeF(-1, -1)     | QSizeF    |
      | rect     | v      | QRectF(0, 0, 0, 0) | QRectF    |
      | vector3d | v      | QVector3D(0, 0, 0) | QVector3D |
      | font     | v.bold | false              | QFont     |
      | url      | v      |                    | QUrl      |

  # Issue #2066. The same on Qt 6.11.2 and 6.12.1.
  Scenario Outline: A <type> refuses <given> by its class, <class>, and keeps what it had
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property var loose
        property <type> bound: loose === undefined ? <own> : loose
        property <type> written: <own>
        property string said
        property string seen: [bound, written].map(String).join(" ")
        function run() {
          loose = <given>
          try { written = loose } catch (e) { said = e.message }
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "<seen> <seen>"
    And the property "said" of "root" is "Cannot assign <class> to <qt>"
    And the log has a warning matching "Unable to assign <class> to <qt>"

    Examples:
      | type   | own            | given                   | seen          | class              | qt      |
      | int    | 9              | new URL("http://a.b/c") | 9             | QUrl               | int     |
      | int    | 9              | /a/                     | 9             | QRegularExpression | int     |
      | point  | Qt.point(9, 9) | new URL("http://a.b/c") | QPointF(9, 9) | QUrl               | QPointF |
      | point  | Qt.point(9, 9) | /a/                     | QPointF(9, 9) | QRegularExpression | QPointF |
      | color  | "blue"         | /a/                     | #0000ff       | QRegularExpression | QColor  |
      | string | "own"          | /a/                     | own           | QRegularExpression | QString |
      | url    | "x:y"          | /a/                     | x:y           | QRegularExpression | QUrl    |
      | url    | "x:y"          | new Date(4)             | x:y           | QDateTime          | QUrl    |

  Scenario: A script's write of a function or a Date is refused by the same names
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property int i: 3
        property real r
        property point p: Qt.point(1, 2)
        property string seen
        function t(write) { try { write(); return "ok" } catch (e) { return e.message } }
        function write() {
          seen = [t(() => i = new Date(5000)), t(() => p = new Date(5000)), t(() => r = new Date(5000)),
                  t(() => p = function () {}), t(() => r = function () {}), i, p.x, r].join(";")
        }
      }
      """
    When the method "write" of "root" is called
    Then the property "seen" of "root" is "Cannot assign QDateTime to int;Cannot assign QDateTime to QPointF;ok;Cannot assign JavaScript function to QPointF;Cannot assign JavaScript function to double;3;1;5000"

  # https://github.com/hal-c2/ljos-ui/issues/2052
  Scenario: A date property is a Date, whichever way it is given a text that names one
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        component Day: Item { property date d }
        property date unset
        property date written: "2020-06-01"
        property string words: "2020-06-01"
        property date bound: words
        property date scripted
        property string seen
        Component { id: day; Day {} }
        Day { id: held }
        Binding { target: held; property: "d"; value: "2020-06-01" }
        Day { id: changed }
        states: State { name: "on"; PropertyChanges { changed.d: "2020-06-01" } }
        function at(d) { return d instanceof Date ? [d.getFullYear(), d.getMonth(), d.getDate(), d.getHours()].join("-") : typeof d }
        function run() {
          scripted = "2020-06-01"
          state = "on"
          const made = day.createObject(root, { d: "2020-06-01" })
          seen = [unset, written, bound, scripted, held.d, changed.d, made.d].map(at).join(" ")
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "NaN-NaN-NaN-NaN 2020-5-1-0 2020-5-1-0 2020-5-1-0 2020-5-1-0 2020-5-1-0 2020-5-1-0"

  Scenario Outline: The text <text> given to a date is <seen>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property date d: new Date(NaN)
        property string seen
        function pad(n, to) { return String(n).padStart(to, "0") }
        function here(d) {
          return [d.getFullYear(), pad(d.getMonth() + 1, 2), pad(d.getDate(), 2)].join("-") + " "
            + [pad(d.getHours(), 2), pad(d.getMinutes(), 2), pad(d.getSeconds(), 2)].join(":") + "." + pad(d.getMilliseconds(), 3)
        }
        function run() {
          try { d = "<text>"; seen = <read> } catch (e) { seen = e.message }
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | text                      | read            | seen                               |
      | 2020-06-01T10:20:30       | here(d)         | 2020-06-01 10:20:30.000            |
      | 2020-06-01 10:20          | here(d)         | 2020-06-01 10:20:00.000            |
      | 2020-06-01T10:20:30.1256  | here(d)         | 2020-06-01 10:20:30.126            |
      | 2020-06-01T24:00          | here(d)         | 2020-06-02 00:00:00.000            |
      | 2020/06/01                | here(d)         | 2020-06-01 00:00:00.000            |
      | 2020-06-01T10:20:30Z      | d.toISOString() | 2020-06-01T10:20:30.000Z           |
      | 2020-06-01T10:20:30+02:00 | d.toISOString() | 2020-06-01T08:20:30.000Z           |
      | 2020-06-01T10:20:30-0130  | d.toISOString() | 2020-06-01T11:50:30.000Z           |
      | 2020-06-01T10:20:30+ 2:30 | d.toISOString() | 2020-06-01T07:50:30.000Z           |
      | 2020-06-01T10:20:30+02:   | d.toISOString() | 2020-06-01T08:20:30.000Z           |
      | 2020-02-30                | here(d)         | Cannot assign QString to QDateTime |
      | 2020-6-1                  | here(d)         | Cannot assign QString to QDateTime |
      | 2020-06-01T25:00          | here(d)         | Cannot assign QString to QDateTime |
      | June 1, 2020              | here(d)         | Cannot assign QString to QDateTime |
      |                           | here(d)         | Cannot assign QString to QDateTime |

  Scenario: The date a signal takes is a Date, and an invalid one of what is none
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        signal told(date when)
        property string seen
        onTold: when => seen += (when instanceof Date ? when.getTime() : typeof when) + ";"
        function run() { told(new Date(5)); told("2020-06-01T00:00:00Z"); told(5); told(null) }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "5;1590969600000;NaN;NaN;"
    And the log has a warning matching "Could not convert argument 0 from 5 to QDateTime"

  Scenario: A list of dates has a Date for every entry
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property list<date> days: [new Date(5), "2020-06-01T00:00:00Z", 7]
        property string seen
        function run() { seen = Array.from(days).map(d => d instanceof Date ? d.getTime() : typeof d).join() }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "5,1590969600000,NaN"

  # https://github.com/hal-c2/ljos-ui/issues/2162
  Scenario Outline: A <how> that gives a colour a RegExp leaves it as it was
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property bool on: false
        property var pattern: /a/
        property color tint: "blue"
        state: on ? "on" : ""
        <what>
      }
      """
    When the property "on" of "root" is set to true
    Then the property "tint" of "root" is "#0000ff"
    And the log has <warnings> warnings matching "Unable to assign QRegularExpression to QColor"

    Examples:
      | how     | what                                                                                | warnings |
      | Binding | Binding { target: root; property: "tint"; value: root.pattern; when: root.on }      | 0        |
      | state   | states: State { name: "on"; PropertyChanges { target: root; tint: root.pattern } }  | 1        |
