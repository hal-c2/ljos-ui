# Sources:
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
#   https://doc.qt.io/qt-6/qml-string.html
#   https://doc.qt.io/qt-6/qml-list.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: What a value type makes of a value of another type
  A point, size, rect or vector given another of them keeps the parts the two share: a
  rect's corner is a point, its size a size, and a point is a rect with no size. One of them
  given a list, an object or a colour is its empty value, and a colour given what is no
  colour is an invalid one, all without a word; a number or a bool is refused and warned
  about. A string given a list is a character for each item, and a font is Qt's text of it.
  A script's write is converted by the same rules, and throws where a binding warns.

  Scenario Outline: A <type> given <value> reads <seen>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        function pass(v) { return v }
        property <type> v: pass(<value>)
        property string seen: JSON.stringify(v).replace(/"/g, "'")
      }
      """
    Then the property "seen" of "root" is "<seen>"
    And the log has no warning matching "assign"

    Examples:
      | type     | value                     | seen                                                                                                                            |
      | rect     | Qt.size(3, 4)             | {'x':0,'y':0,'width':3,'height':4,'left':0,'right':3,'top':0,'bottom':4}                                                        |
      | rect     | Qt.vector3d(1, 2, 3)      | {'x':1,'y':2,'width':0,'height':0,'left':1,'right':1,'top':2,'bottom':2}                                                        |
      | rect     | null                      | {'x':0,'y':0,'width':0,'height':0,'left':0,'right':0,'top':0,'bottom':0}                                                        |
      | point    | Qt.rect(1, 2, 3, 4)       | {'x':1,'y':2}                                                                                                                   |
      | point    | Qt.quaternion(1, 2, 3, 4) | {'x':2,'y':3}                                                                                                                   |
      | point    | Qt.size(3, 4)             | {'x':0,'y':0}                                                                                                                   |
      | size     | Qt.rect(1, 2, 3, 4)       | {'width':3,'height':4}                                                                                                          |
      | size     | Qt.point(3, 4)            | {'width':-1,'height':-1}                                                                                                        |
      | size     | ({ width: 3 })            | {'width':3,'height':-1}                                                                                                         |
      | size     | ({})                      | {'width':-1,'height':-1}                                                                                                        |
      | vector2d | Qt.rect(1, 2, 3, 4)       | {'x':1,'y':2}                                                                                                                   |
      | vector2d | "zz"                      | {'x':0,'y':0}                                                                                                                   |
      | vector3d | Qt.point(1, 2)            | {'x':1,'y':2,'z':0}                                                                                                             |
      | vector3d | Qt.vector4d(1, 2, 3, 4)   | {'x':1,'y':2,'z':3}                                                                                                             |
      | color    | ({})                      | {'r':0,'g':0,'b':0,'a':1,'hsvHue':0,'hsvSaturation':0,'hsvValue':0,'hslHue':0,'hslSaturation':0,'hslLightness':0,'valid':false} |
      | color    | Qt.size(1, 2)             | {'r':0,'g':0,'b':0,'a':1,'hsvHue':0,'hsvSaturation':0,'hsvValue':0,'hslHue':0,'hslSaturation':0,'hslLightness':0,'valid':false} |

  Scenario Outline: A <type> given an object <how> takes the parts it has
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property var o: (<object>)
        property <type> v: <given>
        property string seen: String(v)
      }
      """
    Then the property "seen" of "root" is "<seen>"
    And the log has no warning matching "assign"

    Examples:
      | type     | how             | object             | given        | seen                |
      | point    | written out     | null               | ({ x: 7 })   | QPointF(7, 0)       |
      | point    | a variable has  | { x: 7, y: 8 }     | o            | QPointF(7, 8)       |
      | point    | a member has    | { p: { y: 8 } }    | o.p          | QPointF(0, 8)       |
      | size     | a variable has  | { width: 7 }       | o            | QSizeF(7, -1)       |
      | rect     | a variable has  | { x: 7, width: 3 } | o            | QRectF(7, 0, 3, 0)  |
      | vector2d | a variable has  | { x: 7 }           | o            | QVector2D(7, 0)     |

  Scenario Outline: A <type> given <value> is its empty value and warned about
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        function pass(v) { return v }
        property <type> v: pass(<value>)
        property string seen: JSON.stringify(v).replace(/"/g, "'")
      }
      """
    Then the property "seen" of "root" is "<seen>"
    And the log has a warning matching "Unable to assign <what> to <qt>"

    Examples:
      | type     | value | seen                                                                     | what   | qt        |
      | rect     | 5     | {'x':0,'y':0,'width':0,'height':0,'left':0,'right':0,'top':0,'bottom':0} | int    | QRectF    |
      | point    | true  | {'x':0,'y':0}                                                            | bool   | QPointF   |
      | size     | 2.5   | {'width':-1,'height':-1}                                                 | double | QSizeF    |
      | vector3d | false | {'x':0,'y':0,'z':0}                                                      | bool   | QVector3D |

  Scenario Outline: A string given <value> is the characters <codes>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        function pass(v) { return v }
        property string s: pass(<value>)
        property string codes: Array.from(s).map(c => c.charCodeAt(0)).join(" ")
      }
      """
    Then the property "codes" of "root" is "<codes>"
    And the log has no warning matching "assign"

    Examples:
      | value                      | codes       |
      | [true, 72]                 | 1 72        |
      | ["", "xy", 72]             | 0 120 72    |
      | [72.9, -1, 65536 + 72]     | 72 65535 72 |
      | [{}, Qt.point(1, 2), null] | 0 0 0       |

  Scenario: A script's write is converted as a binding's value is, and throws where it warns
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property rect r
        property vector2d v: Qt.vector2d(1, 1)
        property string s
        property string t
        property font f
        property string seen
        function t1(write) { try { write(); return "ok" } catch (e) { return e.message } }
        function write() {
          seen = [t1(() => r = Qt.size(1, 2)), t1(() => v = "zz"), t1(() => s = NaN), t1(() => t = Qt.font({ family: "x" })),
                  t1(() => f = "q"), t1(() => f = 5), t1(() => r = 5), r.width, v.x, s, t, f.family].join(";")
        }
      }
      """
    When the method "write" of "root" is called
    Then the property "seen" of "root" is "ok;ok;ok;ok;ok;Cannot assign int to QFont;Cannot assign int to QRectF;1;0;nan;x,9,-1,5,400,0,0,0,0,0,0,0,0,0,0,1,,0,0;q"

  Scenario: A colour or font pushed onto a list of strings is its text
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property list<string> names
        property string seen
        function add() {
          names.push(Qt.rgba(1, 0, 0, 1)); names.push(Qt.font({ family: "x" })); names.push(Qt.point(1, 2))
          seen = names.join("|")
        }
      }
      """
    When the method "add" of "root" is called
    Then the property "seen" of "root" is "#ff0000|x,9,-1,5,400,0,0,0,0,0,0,0,0,0,0,1,,0,0|"

  # https://github.com/hal-c2/ljos-ui/issues/2052
  # One rule makes a value one of the type, whichever way it comes; what differs is who hears of one
  # it makes nothing of. A script is thrown it, a Binding says nothing, and a state warns (qml6).
  Scenario Outline: A <type> given <given> by a script, a Binding and a state
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        component Own: Item { property <type> p: <own> }
        property var given
        property string script; property string binding; property string change
        Own { id: written }
        Own { id: bound }
        Own { id: changed }
        Component { id: binding_; Binding {} }
        states: State { name: "on"; PropertyChanges { changed.p: root.given } }
        function text(p) {
          if (p instanceof Date) return "" + p.getTime()
          return typeof p.length == "number" ? JSON.stringify(Array.from(p)) : "" + p
        }
        function run() {
          given = <given>
          try { written.p = given; script = text(written.p) } catch (e) { script = e.message }
          binding_.createObject(root, { target: bound, property: "p", value: given })
          binding = text(bound.p)
          state = "on"
          change = text(changed.p)
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "script" of "root" is "<script>"
    And the property "binding" of "root" is "<binding>"
    And the property "change" of "root" is "<change>"

    Examples:
      | type         | own                       | given               | script                                         | binding                | change                 |
      | date         | new Date(5)               | "hello"             | Cannot assign QString to QDateTime             | 5                      | 5                      |
      | date         | new Date(5)               | 7                   | Cannot assign int to QDateTime                 | 5                      | 5                      |
      | date         | new Date(5)               | true                | Cannot assign bool to QDateTime                | 5                      | 5                      |
      | date         | new Date(5)               | ({})                | Cannot assign QJSValue to QDateTime            | 5                      | 5                      |
      | date         | new Date(5)               | null                | Cannot assign std::nullptr_t to QDateTime      | 5                      | 5                      |
      | date         | new Date(5)               | undefined           | Cannot assign [undefined] to QDateTime         | 5                      | 5                      |
      | date         | new Date(5)               | () => 1             | Cannot assign JavaScript function to QDateTime | 5                      | 5                      |
      | date         | new Date(5)               | new Date(8)         | 8                                              | 8                      | 8                      |
      | real         | 7                         | new Date(5)         | 5                                              | 5                      | 5                      |
      | real         | 7                         | ({})                | NaN                                            | NaN                    | NaN                    |
      | real         | 7                         | () => 1             | Cannot assign JavaScript function to double    | NaN                    | 7                      |
      | real         | 7                         | undefined           | Cannot assign [undefined] to double            | NaN                    | 7                      |
      | vector2d     | Qt.vector2d(1, 2)         | () => 1             | Cannot assign JavaScript function to QVector2D | QVector2D(0, 0)        | QVector2D(1, 2)        |
      | vector4d     | Qt.vector4d(1, 2, 3, 4)   | null                | QVector4D(0, 0, 0, 0)                          | QVector4D(0, 0, 0, 0)  | QVector4D(0, 0, 0, 0)  |
      | vector4d     | Qt.vector4d(1, 2, 3, 4)   | ({ x: 6, w: 7 })    | QVector4D(6, 0, 0, 7)                          | QVector4D(6, 0, 0, 7)  | QVector4D(6, 0, 0, 7)  |
      | vector4d     | Qt.vector4d(1, 2, 3, 4)   | "a"                 | QVector4D(0, 0, 0, 0)                          | QVector4D(0, 0, 0, 0)  | QVector4D(0, 0, 0, 0)  |
      | vector4d     | Qt.vector4d(1, 2, 3, 4)   | Qt.vector3d(5, 6, 7) | QVector4D(5, 6, 7, 0)                         | QVector4D(5, 6, 7, 0)  | QVector4D(5, 6, 7, 0)  |
      | vector4d     | Qt.vector4d(1, 2, 3, 4)   | 5                   | Cannot assign int to QVector4D                 | QVector4D(1, 2, 3, 4)  | QVector4D(1, 2, 3, 4)  |
      | quaternion   | Qt.quaternion(1, 2, 3, 4) | null                | QQuaternion(1, 0, 0, 0)                        | QQuaternion(1, 0, 0, 0) | QQuaternion(1, 0, 0, 0) |
      | quaternion   | Qt.quaternion(1, 2, 3, 4) | ({ scalar: 5, x: 6 }) | QQuaternion(5, 6, 0, 0)                      | QQuaternion(5, 6, 0, 0) | QQuaternion(5, 6, 0, 0) |
      | quaternion   | Qt.quaternion(1, 2, 3, 4) | "a"                 | QQuaternion(1, 0, 0, 0)                        | QQuaternion(1, 0, 0, 0) | QQuaternion(1, 0, 0, 0) |
      | quaternion   | Qt.quaternion(1, 2, 3, 4) | Qt.vector4d(5, 6, 7, 8) | QQuaternion(1, 5, 6, 7)                    | QQuaternion(1, 5, 6, 7) | QQuaternion(1, 5, 6, 7) |
      | quaternion   | Qt.quaternion(1, 2, 3, 4) | () => 1             | Cannot assign JavaScript function to QQuaternion | QQuaternion(1, 0, 0, 0) | QQuaternion(1, 2, 3, 4) |
      | quaternion   | Qt.quaternion(1, 2, 3, 4) | true                | Cannot assign bool to QQuaternion              | QQuaternion(1, 2, 3, 4) | QQuaternion(1, 2, 3, 4) |

  # https://github.com/hal-c2/ljos-ui/issues/2052
  Scenario Outline: A <type> given <given> as the whole of it
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        component Own: Item { property <type> p: [<own>] }
        property var given
        property string script
        property string binding
        property string change
        Own { id: written }
        Own { id: bound }
        Own { id: changed }
        Component { id: binding_; Binding {} }
        states: State { name: "on"; PropertyChanges { changed.p: root.given } }
        function text(p) { return p.length + ":" + Array.from(p).join() }
        function run() {
          given = <given>
          try { written.p = given; script = text(written.p) } catch (e) { script = e.message }
          binding_.createObject(root, { target: bound, property: "p", value: given })
          binding = text(bound.p)
          state = "on"
          change = text(changed.p)
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "script" of "root" is "<script>"
    And the property "binding" of "root" is "<binding>"
    And the property "change" of "root" is "<change>"

    Examples:
      | type         | own            | given          | script                                           | binding         | change          |
      | list<int>    | 1, 2           | 5              | 1:5                                              | 1:5             | 1:5             |
      | list<int>    | 1, 2           | "ab"           | 2:97,98                                          | 2:97,98         | 2:97,98         |
      | list<int>    | 1, 2           | null           | 1:0                                              | 1:0             | 1:0             |
      | list<int>    | 1, 2           | ({})           | 1:0                                              | 1:0             | 1:0             |
      | list<int>    | 1, 2           | undefined      | Cannot assign [undefined] to QList<int>          | 1:0             | 2:1,2           |
      | list<int>    | 1, 2           | () => 1        | Cannot assign JavaScript function to QList<int>  | 1:0             | 2:1,2           |
      | list<real>   | 1.5            | "ab"           | 2:0,0                                            | 2:0,0           | 2:0,0           |
      | list<real>   | 1.5            | ({})           | 1:0                                              | 1:0             | 1:0             |
      | list<bool>   | true           | ({})           | 1:false                                          | 1:false         | 1:false         |
      | list<bool>   | true           | 5              | 1:true                                           | 1:true          | 1:true          |
      | list<bool>   | true           | "ab"           | 2:true,true                                      | 2:true,true     | 2:true,true     |
      | list<string> | "a"            | 5              | 1:5                                              | 1:5             | 1:5             |
      | list<string> | "a"            | "ab"           | 2:a,b                                            | 2:a,b           | 2:a,b           |
      | list<string> | "a"            | () => 1        | Cannot assign JavaScript function to QStringList | 1:              | 1:a             |
      | list<url>    | "a:b"          | "x:y"          | 1:x:y                                            | 1:x:y           | 1:x:y           |
      | list<url>    | "a:b"          | 5              | 0:                                               | 0:              | 0:              |
      | list<url>    | "a:b"          | undefined      | Cannot assign [undefined] to QList<QUrl>         | 0:              | 1:a:b           |
      | list<point>  | Qt.point(1, 2) | Qt.point(3, 4) | 1:QPointF(3, 4)                                  | 1:QPointF(3, 4) | 1:QPointF(3, 4) |
      | list<point>  | Qt.point(1, 2) | 5              | 1:QPointF(0, 0)                                  | 1:QPointF(0, 0) | 1:QPointF(0, 0) |
      | list<date>   | new Date(NaN)  | null           | 1:Invalid Date                                   | 1:Invalid Date  | 1:Invalid Date  |
      | list<var>    | 1              | undefined      | Cannot assign [undefined] to QVariantList        | 1:              | 1:1             |

  # https://github.com/hal-c2/ljos-ui/issues/2052
  Scenario Outline: The <property> of an item given <given> by a script, a Binding and a state stays
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property var given
        property string seen
        Item { id: written; <property>: 7 }
        Item { id: bound; <property>: 7 }
        Item { id: changed; <property>: 7 }
        Binding { id: held; target: bound; property: "<property>"; when: false }
        states: State { name: "on"; PropertyChanges { changed.<property>: root.given } }
        function run() {
          given = <given>
          written.<property> = given
          held.value = given
          held.when = true
          state = "on"
          seen = [written.<property>, bound.<property>, changed.<property>].join()
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "7,7,7"

    Examples:
      | property | given |
      | width    | NaN   |
      | width    | "nan" |
      | height   | NaN   |
      | x        | NaN   |
      | y        | NaN   |
