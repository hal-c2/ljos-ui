# Sources:
#   https://doc.qt.io/qt-6/qml-list.html
#   https://doc.qt.io/qt-6/qtqml-typesystem-sequencetypes.html
#   https://doc.qt.io/qt-6/qml-var.html
#   https://github.com/hal-c2/ljos-ui/issues/1909
# The Qt docs do not say what a var holds of a list of objects. Every scenario was run on Qt.
# Verified on Qt 6.11.2 and 6.12.1

@qt-parity
Feature: A var given a list of objects holds that list
  A `var` property given a list of objects, one declared in the file or one
  of a type's own (`children`, `states`), holds the property's list and no
  copy of its entries: what is done to either is done to both. A binding
  that reads the entries through the `var` follows the `var`, not the list.
  A list of values is copied.

  Scenario Outline: The var holds the list: <do>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property <list> l: [a, b]
        property var v
        property string seen
        Item { id: a; objectName: "a" }
        Item { id: b; objectName: "b" }
        Item { id: c; objectName: "c" }
        function names(of) {
          const s = []
          for (let i = 0; i < of.length; i++) s.push(of[i].objectName)
          return s.join("")
        }
        function act() {
          v = l
          <do>
          seen = names(l) + " " + names(v)
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples: What is done to the property's list
      | list           | do             | seen    |
      | list<Item>     | l.push(c)      | abc abc |
      | list<Item>     | l[0] = c       | cb cb   |
      | list<QtObject> | l.length = 1   | a a     |
      | list<Item>     | l = [c]        | c c     |
      | list<QtObject> | l.splice(0, 1) | b b     |
      | list<Item>     | l.reverse()    | ba ba   |

    Examples: What is done to the var's
      | list           | do                                            | seen      |
      | list<Item>     | v.push(c)                                     | abc abc   |
      | list<Item>     | v[0] = c                                      | cb cb     |
      | list<QtObject> | v.length = 1                                  | a a       |
      | list<Item>     | v.splice(0, 1)                                | b b       |
      | list<Item>     | v.reverse()                                   | ba ba     |
      | list<QtObject> | v.push(c); l.push(a)                          | abca abca |
      | list<Item>     | const kept = v; v = null; kept.push(c); v = l | abc abc   |

  Scenario Outline: <type>'s <list> in a var is the list it was read from
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Item {
        id: root
        objectName: "root"
        property var v
        property string seen
        <type> { id: it }
        Component { id: made; <entry> {} }
        function act() {
          v = it.<list>
          const had = it.<list>.length
          it.<list>.push(made.createObject(root))
          seen = String(v.length - had)
          v.push(made.createObject(root))
          seen += " " + (it.<list>.length - had) + " " + (v.length - had)
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "1 2 2"

    Examples:
      | type | list            | entry |
      | Item | children        | Item  |
      | Item | data            | Item  |
      | Item | resources       | Timer |
      | Item | states          | State |
      | Item | transform       | Scale |
      | Pane | contentChildren | Item  |
      | Pane | contentData     | Item  |

  Scenario Outline: The list reaches a var <way>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property <list> l: [a]
        property var v
        property var bound: root.l
        property var picked: root.width >= 0 ? root.l : null
        property string seen
        signal sent(var got)
        signal listed(<list> got)
        onSent: got => { v = got }
        onListed: got => { v = got }
        Item { id: a; objectName: "a" }
        Item { id: b; objectName: "b" }
        Component { id: made; Item { property var v } }
        function same(x) { return x }
        function store(x) { v = x }
        function act() { <do>; l.push(b); v.push(a); seen = l.length + " " + v.length }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "3 3"

    Examples:
      | list           | way                           | do                                      |
      | list<Item>     | written by a script           | v = l                                   |
      | list<Item>     | through a binding             | v = bound                               |
      | list<QtObject> | through a conditional binding | v = picked                              |
      | list<Item>     | through a signal's var        | sent(l)                                 |
      | list<Item>     | through a signal's list       | listed(l)                               |
      | list<QtObject> | through createObject          | v = made.createObject(root, { v: l }).v |
      | list<Item>     | through Qt.binding            | v = Qt.binding(() => l)                 |
      | list<Item>     | through an argument           | store(l)                                |
      | list<QtObject> | through a function's result   | v = same(l)                             |
      | list<Item>     | through another var           | bound = l; v = bound                    |
      | list<Item>     | through an array              | bound = [l]; v = bound[0]               |
      | list<QtObject> | through an object             | bound = { l: l }; v = bound.l           |

  Scenario: A binding that reads the entries follows the var and not the list
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property list<Item> l: [a]
        property var v: null
        property int count: v ? v.length : -1
        property int changes: 0
        property string seen
        onVChanged: changes += 1
        Item { id: a }
        function note() { seen += " " + count + "/" + changes }
        function act() {
          v = l; note()
          l.push(a); note()
          v.push(a); note()
          v = l; note()
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is " 1/1 1/1 1/1 3/2"

  Scenario: A var bound to the list is given it again when the list changes
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property list<Item> l: [a]
        property var v: root.l
        property int count: v.length
        property string seen
        Item { id: a }
        function act() {
          l.push(a); seen = String(count)
          v.push(a); seen += " " + count
          l = [a]; seen += " " + count
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "2 3 1"

  Scenario Outline: What the var holds is a list to a script: <read>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property <list> l: [a, b]
        property var v
        property string seen
        Item { id: a; objectName: "a" }
        Item { id: b; objectName: "b" }
        function act() {
          v = l
          try { seen = String(<read>) } catch (e) { seen = String(e) }
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | list           | read                              | seen                  |
      | list<Item>     | typeof v                          | object                |
      | list<Item>     | v === v                           | true                  |
      | list<QtObject> | v instanceof Array                | true                  |
      | list<Item>     | Object.prototype.toString.call(v) | [object QML List]     |
      | list<Item>     | v[1].objectName                   | b                     |
      | list<QtObject> | v[2]                              | undefined             |
      | list<Item>     | v.map(i => i.objectName)          | a,b                   |
      | list<Item>     | v.indexOf(b)                      | 1                     |
      | list<QtObject> | [...v].length                     | 2                     |
      | list<Item>     | v.push(1)                         | TypeError: Type error |

  Scenario: A list property given what the var holds has a copy of the entries
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property list<Item> l: [a]
        property list<QtObject> other
        property var v
        property string seen
        Item { id: a }
        function act() {
          v = l
          other = v
          l.push(a)
          seen = v.length + " " + other.length
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "2 1"

  Scenario Outline: A <list> in a var is a copy
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property <list> l: [<entry>]
        property var v
        property var bound: root.width >= 0 ? root.l : null
        property string seen
        function act() {
          v = l
          v.push(<entry>)
          bound.push(<entry>)
          seen = l.length + " " + v.length + " " + bound.length
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "1 2 2"

    Examples:
      | list         | entry |
      | list<int>    | 1     |
      | list<string> | "a"   |
      | list<var>    | "a"   |
      | list<color>  | "red" |

  Scenario: A Repeater's rows are the entries the list had when it was given
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property list<Item> l: [a, a]
        property var v: null
        property string seen
        Item { id: a }
        Repeater { id: rows; model: root.v; Item {} }
        function act() {
          v = l; seen = String(rows.count)
          l.push(a); seen += " " + rows.count
          v = null; v = l; seen += " " + rows.count
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "2 2 3"
