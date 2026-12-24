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
