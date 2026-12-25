# Sources:
#   https://doc.qt.io/qt-6/qml-list.html
#   https://doc.qt.io/qt-6/qtqml-typesystem-objecttypes.html
#   https://github.com/hal-c2/ljos-ui/issues/1816
#   https://github.com/hal-c2/ljos-ui/issues/1817
#
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A list of objects holds objects of its type
  A `list<Item>` declared in QML has Items in it and `null`, whatever a script writes: an object of
  another type becomes `null` with a warning, and a function of the list that is given what is no
  object throws and leaves the list as it was.

  Rule: What a script puts into the list is an object of its type or null

    Background:
      Given the file "Lists.qml":
        """qml
        import QtQuick
        Item {
          property list<Item> l
          readonly property Item a: Item { objectName: "a" }
          readonly property Item b: Item { objectName: "b" }
          readonly property Timer timer: Timer { objectName: "timer" }
          property string thrown: "nothing"
          function names() {
            const names = []
            for (let i = 0; i < l.length; ++i) names.push(l[i] ? l[i].objectName : "" + l[i])
            return names.join()
          }
        }
        """
      And the file "Rows.qml":
        """qml
        import QtQuick
        ListView { enum Side { Near } }
        """

    Scenario Outline: <write>, on a list that has <start>
      Given the QML:
        """qml
        import QtQuick
        Lists {
          objectName: "root"
          property string seen
          function run() {
            l = <start>
            try { <write> } catch (e) { thrown = ("" + e).replace(/"/g, "'") }
            seen = names()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "<list>"
      And the property "thrown" of "root" is "<thrown>"
      And the log has <warnings> warnings matching "Cannot <put> QQmlTimer\(0x[0-9a-f]+, name = .timer.\) (to|into) a QML list of QQuickItem\*"

      Examples: An object of another type is null, and a warning
        | start  | write                    | list          | thrown  | put     | warnings |
        | []     | l.push(timer)            | null          | nothing | append  | 1        |
        | []     | l.push(a, timer, b)      | a,null,b      | nothing | append  | 1        |
        | [a]    | l.unshift(timer)         | null,a        | nothing | unshift | 1        |
        | [a, b] | l.splice(0, 1, timer)    | null,b        | nothing | splice  | 1        |
        | [a, b] | l.fill(timer)            | null,null     | nothing | insert  | 2        |
        | [a]    | l[0] = timer             | null          | nothing | insert  | 1        |
        | []     | l = [a, timer]           | a,null        | nothing | append  | 1        |
        | [a]    | l = timer                | null          | nothing | append  | 1        |

      Examples: What is no object throws, and the list stays as it was
        | start  | write                    | list | thrown                                                                       | put    | warnings |
        | [a]    | l.push(1)                | a    | TypeError: Type error                                                        | append | 0        |
        | [a]    | l.push("x")              | a    | TypeError: Type error                                                        | append | 0        |
        | [a]    | l.push(undefined)        | a    | TypeError: Type error                                                        | append | 0        |
        | [a]    | l.push({})               | a    | TypeError: Type error                                                        | append | 0        |
        | [a]    | l.push([b])              | a    | TypeError: Type error                                                        | append | 0        |
        | [a]    | l.push(Rows)             | a    | TypeError: Type error                                                        | append | 0        |
        | [a]    | l.splice(0, 1, Rows)     | a    | TypeError: Type error                                                        | append | 0        |
        | [a]    | l.push(b, 1)             | a    | TypeError: Type error                                                        | append | 0        |
        | [a]    | l.push(b, timer, 1)      | a    | TypeError: Type error                                                        | append | 0        |
        | [a]    | l.unshift(b, 1)          | a    | TypeError: Type error                                                        | append | 0        |
        | [a]    | l.splice(0, 1, 1)        | a    | TypeError: Type error                                                        | append | 0        |
        | [a]    | l.splice(0, 0, undefined) | a   | TypeError: Type error                                                        | append | 0        |
        | [a, b] | l.fill(1, 1)             | a,b  | TypeError: Cannot assign to read-only property '1'                           | append | 0        |
        | [a, b] | l.fill(undefined)        | a,b  | TypeError: Value is undefined and could not be converted to an object        | append | 0        |
        | [a]    | l[0] = undefined         | a    | TypeError: Value is undefined and could not be converted to an object        | append | 0        |

      Examples: An entry written with what is no object stays as it was
        | start  | write                    | list      | thrown  | put    | warnings |
        | [a]    | l[0] = "x"               | a         | nothing | append | 0        |
        | [a]    | l[0] = 1                 | a         | nothing | append | 0        |
        | [a, b] | delete l[0]              | a,b       | nothing | append | 0        |

      Examples: An array assigned has null for what is no object
        | start  | write                    | list           | thrown  | put    | warnings |
        | []     | l = [a, 1]               | a,null         | nothing | append | 0        |
        | []     | l = [a, undefined]       | a,null         | nothing | append | 0        |
        | []     | l = ["x", {}, null]      | null,null,null | nothing | append | 0        |
        | [a, b] | l = null                 | null           | nothing | append | 0        |
        | [a, b] | l = 1                    | null           | nothing | append | 0        |

      Examples: Objects of the type and null go in as they are
        | start  | write                    | list          | thrown  | put    | warnings |
        | []     | l.push(null)             | null          | nothing | append | 0        |
        | [a]    | l.push()                 | a             | nothing | append | 0        |
        | [a]    | l.unshift(b, null)       | b,null,a      | nothing | append | 0        |
        | [a]    | l[0] = null              | null          | nothing | append | 0        |
        | [a, b] | l.fill(null)             | null,null     | nothing | append | 0        |
        | []     | l.fill(1)                |               | nothing | append | 0        |
        | [a, b] | l.reverse()              | b,a           | nothing | append | 0        |
        | [a]    | l = b                    | b             | nothing | append | 0        |

    # Qt 6.11.2 lets a write past the end of a list of objects go, without a
    # word; 6.12.1 makes the list that long, as a list of values. Ljós follows
    # 6.12.
    @qt-diverges
    Scenario Outline: <write>, past the end of the list
      Given the QML:
        """qml
        import QtQuick
        Lists {
          objectName: "root"
          property string seen
          function run() {
            <write>
            seen = names()
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "<list>"
      And the log has <warnings> warnings matching "Cannot insert QQmlTimer\(0x[0-9a-f]+, name = .timer.\) (to|into) a QML list of QQuickItem\*"

      Examples:
        | write        | list           | warnings |
        | l[0] = timer | null           | 1        |
        | l[2] = timer | null,null,null | 1        |
        | l[2] = 1     | null,null      | 0        |
        | l[2] = a     | null,null,a    | 0        |

    Scenario: A list of QtObject takes an object of any type
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property list<QtObject> l
          property string thrown: "nothing"
          property bool both: l[0] === timer && l[1] === item
          Timer { id: timer }
          Item { id: item }
          function run() {
            l.push(timer, item)
            try { l.push(1) } catch (e) { thrown = "" + e }
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "l.length" of "root" is 2
      And the property "both" of "root" is true
      And the property "thrown" of "root" is "TypeError: Type error"
      And the log has no warnings

    Scenario: A list of a type written in a file takes that type and what is made of it
      Given the file "Thing.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          component Inner: Item { }
          property list<Thing> things
          property list<Inner> inners
          property string seen
          Thing { id: thing }
          Thing { id: wide; property int more }
          Inner { id: inner }
          Item { id: item }
          function run() {
            things.push(thing, wide, item)
            inners.push(inner, item)
            seen = [things[0] === thing, things[1] === wide, things[2], inners[0] === inner, inners[1]].join()
          }
        }
        """
      When the method "run" of "root" is called
      # Joining makes `null` an empty text.
      Then the property "seen" of "root" is "true,true,,true,"
      And the log has 1 warnings matching "Cannot append QQuickItem.* to a QML list of Thing"
      And the log has 2 warnings matching "Cannot append QQuickItem"

    Scenario: A type named through its import is that type
      Given the QML:
        """qml
        import QtQuick
        import QtQuick as Quick
        Item {
          objectName: "root"
          property list<Quick.Item> l
          property bool held: l[0] === item && l[1] === box
          Item { id: item }
          Rectangle { id: box }
          function run() { l.push(item, box) }
        }
        """
      When the method "run" of "root" is called
      Then the property "l.length" of "root" is 2
      And the property "held" of "root" is true
      And the log has no warnings

    Scenario: A list of var given the list takes anything
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property list<Item> l
          property list<var> copy
          property string seen
          Item { id: a }
          Timer { id: timer }
          function run() {
            l = [a]
            copy = l
            copy.push(timer, 1)
            seen = copy.length + " " + (copy[1] === timer) + " " + copy[2] + " " + l.length
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "3 true 1 1"
      And the log has no warnings

    Scenario: A binding gives the list objects of its type
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property bool more: false
          property list<Item> l: more ? [a, timer, 1] : [a]
          property int nulls: l.filter(o => o === null).length
          Item { id: a }
          Timer { id: timer }
        }
        """
      Then the property "l.length" of "root" is 1
      And the log has no warnings
      When the property "more" of "root" is set to true
      Then the property "l.length" of "root" is 3
      And the property "nulls" of "root" is 2
      And the log has 1 warnings matching "Cannot append QQmlTimer"

  Rule: Emptying an array leaves nothing in it

    Scenario: An array emptied after a write past its end is empty
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string emptied
          property string written
          function run() {
            const t = [0, 1, 2, 3, 4, 5, 6, 7]
            t[10] = 10
            t.length = 0
            emptied = t.length + " " + t[10] + " " + Object.keys(t).length
            t[10] = "new"
            written = t.length + " " + t[10]
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "emptied" of "root" is "0 undefined 0"
      And the property "written" of "root" is "11 new"

    Scenario: A write past the end of a list makes it that long
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property list<int> numbers: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
          property string seen
          function run() {
            numbers[20] = 21
            numbers[30] = 31
            seen = [numbers.length, numbers[20], numbers[30]].join(" ")
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "seen" of "root" is "31 21 31"
