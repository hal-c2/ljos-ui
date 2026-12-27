# Sources:
#   https://doc.qt.io/qt-6/qml-matrix4x4.html
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html#matrix4x4-method
#   https://github.com/hal-c2/ljos-ui/issues/2168
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A matrix is a value with a type of its own
  A property declared `matrix4x4` holds a matrix whatever it is given. It starts as the
  identity, an object with some of the members gives those over the identity's, a text of
  sixteen numbers is read row by row, and what has no members of a matrix is the identity.
  A number, a bool, a url and a date are refused: a script's write throws, and a `Binding`
  and a state leave what is there. A property of a type from the library takes the same.

  Scenario Outline: A matrix given <given> by a script, a Binding and a state
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        component Own: Item { property matrix4x4 m: Qt.matrix4x4(7,0,0,0, 0,7,0,0, 0,0,7,0, 0,0,0,7) }
        property var given
        property string script; property string binding; property string change
        Own { id: written }
        Own { id: bound }
        Own { id: changed }
        Binding { id: held; target: bound; property: "m"; when: false }
        states: State { name: "on"; PropertyChanges { changed.m: root.given } }
        function text(m) {
          const all = [m.row(0), m.row(1), m.row(2), m.row(3)].map(r => [r.x, r.y, r.z, r.w].join(" ")).join(", ")
          return all.replace("1 0 0 0, 0 1 0 0, 0 0 1 0, 0 0 0 1", "identity").replace("7 0 0 0, 0 7 0 0, 0 0 7 0, 0 0 0 7", "own")
        }
        function run() {
          given = <given>
          try { written.m = given; script = text(written.m) } catch (e) { script = e.message }
          held.value = given; held.when = true; binding = text(bound.m)
          state = "on"; change = text(changed.m)
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "script" of "root" is "<script>"
    And the property "binding" of "root" is "<binding>"
    And the property "change" of "root" is "<state>"

    Examples:
      | given                                              | script                                           | binding                              | state                                |
      | ({ m12: 5 })                                       | 1 5 0 0, 0 1 0 0, 0 0 1 0, 0 0 0 1               | 1 5 0 0, 0 1 0 0, 0 0 1 0, 0 0 0 1   | 1 5 0 0, 0 1 0 0, 0 0 1 0, 0 0 0 1   |
      | ({ m12: true, m22: false, m41: "6" })              | 1 1 0 0, 0 0 0 0, 0 0 1 0, 6 0 0 1               | 1 1 0 0, 0 0 0 0, 0 0 1 0, 6 0 0 1   | 1 1 0 0, 0 0 0 0, 0 0 1 0, 6 0 0 1   |
      | ({ m11: "x", m22: null, m33: [5], m44: undefined }) | NaN 0 0 0, 0 0 0 0, 0 0 5 0, 0 0 0 1            | NaN 0 0 0, 0 0 0 0, 0 0 5 0, 0 0 0 1 | NaN 0 0 0, 0 0 0 0, 0 0 5 0, 0 0 0 1 |
      | ({ m11: new Date(5), m12: () => 1 })               | 5 NaN 0 0, 0 1 0 0, 0 0 1 0, 0 0 0 1             | 5 NaN 0 0, 0 1 0 0, 0 0 1 0, 0 0 0 1 | 5 NaN 0 0, 0 1 0 0, 0 0 1 0, 0 0 0 1 |
      | ({ m11: Qt.url("a:b"), m12: 5 })                   | 1 5 0 0, 0 1 0 0, 0 0 1 0, 0 0 0 1               | 1 5 0 0, 0 1 0 0, 0 0 1 0, 0 0 0 1   | 1 5 0 0, 0 1 0 0, 0 0 1 0, 0 0 0 1   |
      | "1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16"           | 1 2 3 4, 5 6 7 8, 9 10 11 12, 13 14 15 16        | 1 2 3 4, 5 6 7 8, 9 10 11 12, 13 14 15 16 | 1 2 3 4, 5 6 7 8, 9 10 11 12, 13 14 15 16 |
      | "1,2,3"                                            | identity                                         | identity                             | identity                             |
      | "a"                                                | identity                                         | identity                             | identity                             |
      | ({})                                               | identity                                         | identity                             | identity                             |
      | null                                               | identity                                         | identity                             | identity                             |
      | root                                               | identity                                         | identity                             | identity                             |
      | []                                                 | identity                                         | identity                             | identity                             |
      | [1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16]           | identity                                         | identity                             | identity                             |
      | Qt.point(1, 2)                                     | identity                                         | identity                             | identity                             |
      | Qt.vector4d(1, 2, 3, 4)                            | identity                                         | identity                             | identity                             |
      | Qt.rgba(1, 0, 0, 1)                                | identity                                         | identity                             | identity                             |
      | 5                                                  | Cannot assign int to QMatrix4x4                  | own                                  | own                                  |
      | 1.5                                                | Cannot assign double to QMatrix4x4               | own                                  | own                                  |
      | true                                               | Cannot assign bool to QMatrix4x4                 | own                                  | own                                  |
      | Qt.url("a:b")                                      | Cannot assign QUrl to QMatrix4x4                 | own                                  | own                                  |
      | new Date(5)                                        | Cannot assign QDateTime to QMatrix4x4            | own                                  | own                                  |

  Scenario: A function is no matrix to a script or a state, and is nothing to a Binding
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        component Own: Item { property matrix4x4 m: Qt.matrix4x4(7,0,0,0, 0,7,0,0, 0,0,7,0, 0,0,0,7) }
        property var given: () => 1
        property string seen
        Own { id: written }
        Own { id: bound }
        Own { id: changed }
        Component { id: binding; Binding {} }
        states: State { name: "on"; PropertyChanges { changed.m: root.given } }
        function run() {
          try { written.m = given } catch (e) { seen = e.message }
          binding.createObject(root, { target: bound, property: "m", value: given })
          state = "on"
          seen += [";", written.m.m11, bound.m.m11, changed.m.m11].join(" ")
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "Cannot assign JavaScript function to QMatrix4x4; 7 1 7"

  Scenario: One that is given nothing is the identity, and its members can be written
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property matrix4x4 m
        property matrix4x4 n
        property string seen
        function run() {
          n.m12 = 3
          seen = [m === Qt.matrix4x4(), m.m11, m.m12, n.m11, n.m12].join()
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "true,1,0,1,3"

  Scenario: A file writes the members of one
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        component Has: Item { property matrix4x4 m; property matrix4x4 n }
        Has { id: has; m.m12: 3; m.m21: root.x + 4; n { m13: 5; m31: 6 } }
        property string seen: [has.m.m11, has.m.m12, has.m.m21, has.n.m13, has.n.m31, has.n.m44].join()
      }
      """
    Then the property "seen" of "root" is "1,3,4,5,6,1"

  Scenario Outline: An object made with <given> for its matrix
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        Component { id: made; Item { property matrix4x4 m: Qt.matrix4x4(7,0,0,0, 0,7,0,0, 0,0,7,0, 0,0,0,7) } }
        property string seen
        function run() {
          const m = made.createObject(root, { m: <given> }).m
          seen = [m.m11, m.m12, m.m22].join()
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | given                                    | seen  |
      | { m12: 5 }                               | 1,5,1 |
      | "1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16" | 1,2,6 |
      | null                                     | 1,0,1 |

  Scenario: Only another matrix changes one
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property matrix4x4 m: Qt.matrix4x4()
        property int changes
        property string seen
        onMChanged: ++changes
        function run() {
          const counts = []; changes = 0
          m = Qt.matrix4x4(); counts.push(changes)
          m.m11 = 1; counts.push(changes)
          m = null; counts.push(changes)
          m.m11 = 2; counts.push(changes)
          m = { m11: 2 }; counts.push(changes)
          seen = counts.join()
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "0,0,0,1,1"

  Scenario Outline: A transform's matrix given <given> by a script
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        Matrix4x4 { id: t }
        property string seen
        function run() {
          try { t.matrix = <given>; seen = [t.matrix.m11, t.matrix.m12].join() } catch (e) { seen = e.message }
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | given                                    | seen                            |
      | ({ m12: 5 })                             | 1,5                             |
      | "2,3,3,4,5,6,7,8,9,10,11,12,13,14,15,16" | 2,3                             |
      | null                                     | 1,0                             |
      | 5                                        | Cannot assign int to QMatrix4x4 |

  Scenario Outline: The matrix made of <args> is <seen>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property string seen
        function run() {
          try { const m = Qt.matrix4x4(<args>); seen = [m.m11, m.m12, m.m21, m.m44].join() } catch (e) { seen = e.message }
        }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | args                                         | seen                                                                       |
      |                                              | 1,0,0,1                                                                    |
      | [1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16]     | 1,2,5,16                                                                   |
      | 1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16       | 1,2,5,16                                                                   |
      | "x",null,0,0,true,0,0,0,0,0,0,0,0,0,0,"5"    | NaN,0,1,5                                                                  |
      | [1]                                          | Qt.matrix4x4(): Invalid argument: not a valid matrix4x4 values array       |
      | 5                                            | Qt.matrix4x4(): Invalid argument: not a valid matrix4x4 values array       |
      | 1,2                                          | Too many arguments                                                         |

  Scenario Outline: <what> of a matrix is <seen>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property matrix4x4 m: Qt.matrix4x4(2,0,0,1, 0,4,0,2, 0,0,8,3, 0,0,0,1)
        property string seen
        function run() { try { seen = String(<what>) } catch (e) { seen = e.message } }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | what                                  | seen                                                                                     |
      | m                                     | QMatrix4x4(2, 0, 0, 1, 0, 4, 0, 2, 0, 0, 8, 3, 0, 0, 0, 1)                               |
      | m.determinant()                       | 64                                                                                       |
      | m.inverted()                          | QMatrix4x4(0.5, 0, 0, -0.5, 0, 0.25, 0, -0.5, 0, 0, 0.125, -0.375, 0, 0, 0, 1)           |
      | m.transposed().m41                    | 1                                                                                        |
      | m.times(2).m22                        | 8                                                                                        |
      | m.times(m).m14                        | 3                                                                                        |
      | m.times(Qt.vector3d(1, 2, 3))         | QVector3D(3, 10, 27)                                                                     |
      | m.times(Qt.vector4d(1, 2, 3, 0))      | QVector4D(2, 8, 24, 0)                                                                   |
      | m.plus(m).m11                         | 4                                                                                        |
      | m.minus(m).m11                        | 0                                                                                        |
      | m.row(1)                              | QVector4D(0, 4, 0, 2)                                                                    |
      | m.column(3)                           | QVector4D(1, 2, 3, 1)                                                                    |
      | m.map(Qt.point(1, 2))                 | QPointF(3, 10)                                                                           |
      | m.mapRect(Qt.rect(0, 0, 1, 1))        | QRectF(1, 2, 2, 4)                                                                       |
      | m.fuzzyEquals(m.times(1.0000001))     | true                                                                                     |
      | m.fuzzyEquals(m.times(2))             | false                                                                                    |
      | m.fuzzyEquals(m.times(2), 100)        | true                                                                                     |
      | m.plus()                              | Insufficient arguments                                                                   |
      | m.plus(1)                             | Passing incompatible arguments to C++ functions from JavaScript is not allowed.          |
      | m.plus(true)                          | Passing incompatible arguments to C++ functions from JavaScript is not allowed.          |
      | m.plus(Qt.url("a:b"))                 | Passing incompatible arguments to C++ functions from JavaScript is not allowed.          |
      | m.plus({ m11: 5 })                    | QMatrix4x4(7, 0, 0, 1, 0, 5, 0, 2, 0, 0, 9, 3, 0, 0, 0, 2)                               |
      | m.minus({ m11: 5 })                   | QMatrix4x4(-3, 0, 0, 1, 0, 3, 0, 2, 0, 0, 7, 3, 0, 0, 0, 0)                              |
      | m.plus([5]).m11                       | 3                                                                                        |
      | m.plus("a").m11                       | 3                                                                                        |
      | m.plus(undefined).m11                 | 3                                                                                        |
      | m.plus(() => 1).m11                   | 3                                                                                        |
      | m.plus(new Date(5)).m11               | 3                                                                                        |
      | m.times([1])                          | QVector4D(0, 0, 0, 0)                                                                    |
      | m.fuzzyEquals({ m11: 2 })             | false                                                                                    |
      | m.transposed().fuzzyEquals({}, 7)     | true                                                                                     |
      | m.fuzzyEquals(m.times(2), undefined)  | false                                                                                    |
      | m.fuzzyEquals(m.times(2), "x")        | true                                                                                     |
      | m.fuzzyEquals(m.times(2), [100])      | true                                                                                     |

  # Qt reads the memory past the matrix for one it has not, so what it answers is chance.
  @qt-diverges
  Scenario: A row or a column that a matrix has not is all zeros
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property matrix4x4 m: Qt.matrix4x4(1,2,3,4, 5,6,7,8, 9,10,11,12, 13,14,15,16)
        property string seen
        function run() { seen = [m.row(4), m.row(-1), m.column(4), m.column(-1)].join(" ") }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "QVector4D(0, 0, 0, 0) QVector4D(0, 0, 0, 0) QVector4D(0, 0, 0, 0) QVector4D(0, 0, 0, 0)"

  Scenario: The members are single-precision numbers
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property matrix4x4 m: Qt.matrix4x4(0.1, 100000, 123456789, 1e-4, 0,1,0,0, 0,0,1,0, 0,0,0,1)
        property string seen: [m.m11 === 0.1, m.m13 === 123456792, m].join()
      }
      """
    Then the property "seen" of "root" is "false,true,QMatrix4x4(0.10000000149011612, 1e+05, 123456792, 9.999999747378752e-05, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)"
