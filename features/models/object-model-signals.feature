# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-models-objectmodel.html
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity @api-QtQml.Models.ObjectModel.children @api-QtQml.Models.ObjectModel.count
Feature: What an ObjectModel tells when its objects change
  First each object whose place is another says so, then the number of
  them, then the list. A property bound to the list follows it. An object
  that is taken out is told before the number changes, the others after.

  Rule: The places are told first, then the number, then the list

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        Item {
          id: root; objectName: "root"
          property string log: ""; property int followed: rows.children.length
          function add(what) { log += (log ? " " : "") + what }
          function append() { log = ""; rows.append(c) }
          function insert() { log = ""; rows.insert(0, c) }
          function move() { log = ""; rows.move(0, 1) }
          function remove() { log = ""; rows.remove(0) }
          function clear() { log = ""; rows.clear() }
          ObjectModel {
            id: rows
            onCountChanged: root.add("count " + children.length + "/" + count)
            onChildrenChanged: root.add("children " + children.length + "/" + count)
            Item { ObjectModel.onIndexChanged: root.add("a" + ObjectModel.index) }
            Item { ObjectModel.onIndexChanged: root.add("b" + ObjectModel.index) }
          }
          Item { id: c; ObjectModel.onIndexChanged: root.add("c" + ObjectModel.index) }
        }
        """

    Scenario Outline: <what>
      When the method "<method>" of "root" is called
      Then the property "log" of "root" is "<log>"
      And the property "followed" of "root" is <length>

      Examples:
        | what                                        | method | log                              | length |
        | An object is added after the others         | append | c2 count 3/3 children 3/3        | 3      |
        | An object is put in before the others       | insert | c0 a1 b2 count 3/3 children 3/3  | 3      |
        | An object that moves leaves the number      | move   | b0 a1 children 2/2               | 2      |
        | An object that is taken out has no place    | remove | a-1 b0 count 1/1 children 1/1    | 1      |
        | The objects of a model that is emptied      | clear  | a-1 b-1 count 0/0 children 0/0   | 0      |

  Rule: The number and the list an object reads as it is told its place

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        Item {
          id: root; objectName: "root"
          property string log: ""; property string bound: ""; property int followed: rows.children.length
          function add(what) { log += (log ? ", " : "") + what + " " + rows.count + " " + rows.children.length; bound += (bound ? ", " : "") + what + " " + followed }
          function insert() { log = ""; bound = ""; rows.insert(0, c) }
          function remove() { log = ""; bound = ""; rows.remove(0) }
          ObjectModel {
            id: rows
            Item { ObjectModel.onIndexChanged: root.add("a" + ObjectModel.index) }
          }
          Item { id: c; ObjectModel.onIndexChanged: root.add("c" + ObjectModel.index) }
        }
        """

    Scenario: An object that comes reads them as they are, one that goes as they were
      When the method "insert" of "root" is called
      Then the property "log" of "root" is "c0 2 2, a1 2 2"
      When the method "remove" of "root" is called
      Then the property "log" of "root" is "c-1 2 2, a0 1 1"

    # Ljós brings a binding that one object reads up to date before the next
    # object is told: a1 and a0 read the new length.
    @backlog
    Scenario: What is bound to the list is as it was for every object that is told
      When the method "insert" of "root" is called
      Then the property "bound" of "root" is "c0 1, a1 1"
      When the method "remove" of "root" is called
      Then the property "bound" of "root" is "c-1 2, a0 2"

  # An object can be in several rows. It has one index: the last one it was
  # told. A row of it that goes takes the index away, and it gets one again
  # only when another of its rows may be at another place.
  Rule: An object in several rows has the place it was told last

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        Item {
          id: root; objectName: "root"
          property string log: ""; property string shown: ""; property string places: ""
          function add(what) { log += (log ? " " : "") + what }
          function change(how) {
            const [start, method, ...args] = how.split(" ")
            rows.clear()
            for (const name of start) rows.append({ a, b, c }[name])
            log = ""
            rows[method](...args.map(Number))
            shown = ""
            for (let i = 0; i < rows.count; i++) shown += rows.get(i).objectName
            places = [a, b, c].map(o => o.ObjectModel.index).join(" ")
          }
          Item { id: a; objectName: "a"; ObjectModel.onIndexChanged: root.add("a" + ObjectModel.index) }
          Item { id: b; objectName: "b"; ObjectModel.onIndexChanged: root.add("b" + ObjectModel.index) }
          Item { id: c; objectName: "c"; ObjectModel.onIndexChanged: root.add("c" + ObjectModel.index) }
          ObjectModel {
            id: rows
            onCountChanged: root.add("count " + count)
            onChildrenChanged: root.add("children " + children.length)
          }
        }
        """

    @api-QtQml.Models.ObjectModel.remove @api-QtQml.Models.ObjectModel.clear
    Scenario Outline: Rows go: <change>
      When the method "change" of "root" is called with "<change>"
      Then the property "shown" of "root" is "<shown>"
      And the property "places" of "root" is "<places>"
      And the property "log" of "root" is "<log>"

      Examples:
        | change          | shown | places   | log                              |
        | aa remove 1 1   | a     | -1 -1 -1 | a-1 count 1 children 1           |
        | aa remove 0 1   | a     | 0 -1 -1  | a-1 a0 count 1 children 1        |
        | aab remove 0 1  | ab    | 0 1 -1   | a-1 a0 b1 count 2 children 2     |
        | aab remove 1 1  | ab    | -1 1 -1  | a-1 b1 count 2 children 2        |
        | aba remove 0 1  | ba    | 1 0 -1   | a-1 b0 a1 count 2 children 2     |
        | aba remove 1 1  | aa    | 1 -1 -1  | b-1 a1 count 2 children 2        |
        | aba remove 2 1  | ab    | -1 1 -1  | a-1 count 2 children 2           |
        | abab remove 0 2 | ab    | 0 1 -1   | a-1 b-1 a0 b1 count 2 children 2 |
        | abab remove 1 2 | ab    | -1 1 -1  | b-1 a-1 b1 count 2 children 2    |
        | abab remove 2 2 | ab    | -1 -1 -1 | a-1 b-1 count 2 children 2       |
        | caba remove 3 1 | cab   | -1 2 0   | a-1 count 3 children 3           |
        | aba clear       |       | -1 -1 -1 | a-1 b-1 count 0 children 0       |

    @api-QtQml.Models.ObjectModel.move
    Scenario Outline: Rows move: <change>
      When the method "change" of "root" is called with "<change>"
      Then the property "shown" of "root" is "<shown>"
      And the property "places" of "root" is "<places>"
      And the property "log" of "root" is "<log>"

      Examples:
        | change          | shown | places  | log                    |
        | aba move 0 1 1  | baa   | 1 0 -1  | b0 a1 children 3       |
        | aba move 2 1 1  | aab   | 1 2 -1  | a1 b2 children 3       |
        | aba move 0 2 1  | baa   | 2 0 -1  | b0 a1 a2 children 3    |
        | aab move 0 2 1  | aba   | 2 1 -1  | a0 b1 a2 children 3    |
        | aab move 0 1 1  | aab   | 1 2 -1  | a0 a1 children 3       |
        | abac move 0 3 1 | baca  | 3 0 2   | b0 a1 c2 a3 children 4 |
        | abab move 0 2 2 | abab  | 2 3 -1  | a0 b1 a2 b3 children 4 |
