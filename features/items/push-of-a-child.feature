# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#children-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#data-prop
#   https://doc.qt.io/qt-6/qml-qtquick-flickable.html#flickableChildren-prop
#   https://github.com/hal-c2/ljos-ui/issues/1820
# The Qt docs do not say what a push of an item that is a child already does, or of what is no
# object. Every scenario was run on Qt.
# Verified on Qt 6.11.2 and 6.12.1

@qt-parity
Feature: Pushing an item that is a child already
  An item pushed to the `children` it is in goes to their end, without a
  parent on the way. Pushed to `data` it stays where it is. What a push
  leaves out, or had already, is warned about; what is no object at all
  is an error, and then nothing is pushed.

  Scenario Outline: <push> leaves <children>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property string seen: ""
        function names(l) { return Array.from(l, i => i.objectName).join("") }
        function act() {
          let got
          try { got = <push> } catch (e) { got = e.name + ": " + e.message }
          seen = got + " " + names(box.children) + " " + names(box.data)
        }
        Item {
          id: box
          Item { id: a; objectName: "a" }
          Item { id: b; objectName: "b" }
          Item { id: c; objectName: "c" }
        }
        Item { id: x; objectName: "x" }
        Timer { id: t; objectName: "t" }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "<got> <children> <data>"
    And the log has <warnings> warnings matching "QML Item: List didn't append all objects"

    Examples: A child of the item's own
      | push                    | got | children | data | warnings |
      | box.children.push(a)    | 3   | bca      | bca  | 1        |
      | box.children.push(c)    | 3   | abc      | abc  | 1        |
      | box.children.push(a, b) | 3   | cab      | cab  | 1        |
      | box.children.push(b, x) | 4   | acbx     | acbx | 1        |
      | box.data.push(a)        | 3   | abc      | abc  | 1        |
      | box.data.push(a, x)     | 4   | abcx     | abcx | 1        |

    Examples: Another object, or none
      | push                       | got | children | data | warnings |
      | box.children.push(x)       | 4   | abcx     | abcx | 0        |
      | box.children.push()        | 3   | abc      | abc  | 0        |
      | box.children.push(null)    | 3   | abc      | abc  | 1        |
      | box.children.push(x, null) | 4   | abcx     | abcx | 1        |
      | box.children.push(t)       | 3   | abc      | abc  | 1        |
      | box.children.push(root)    | 3   | abc      | abc  | 1        |
      | box.children.push(box)     | 3   | abc      | abc  | 1        |
      | box.data.push(null)        | 3   | abc      | abc  | 1        |

    Examples: What is no object
      | push                         | got                   | children | data | warnings |
      | box.children.push(1)         | TypeError: Type error | abc      | abc  | 0        |
      | box.children.push("s")       | TypeError: Type error | abc      | abc  | 0        |
      | box.children.push(undefined) | TypeError: Type error | abc      | abc  | 0        |
      | box.children.push({})        | TypeError: Type error | abc      | abc  | 0        |
      | box.children.push([x])       | TypeError: Type error | abc      | abc  | 0        |
      | box.children.push(x, 1)      | TypeError: Type error | abc      | abc  | 0        |
      | box.children.push(1, a)      | TypeError: Type error | abc      | abc  | 0        |
      | box.data.push(1)             | TypeError: Type error | abc      | abc  | 0        |

  Scenario: A list whose entries go nowhere takes one twice and says nothing
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property string seen: ""
        function act() { seen = states.push(one) + " " + states.length }
        states: State { id: one }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "2 2"
    And the log has no warnings

  Scenario Outline: An item pushed to the children it is in, <how>, has no parent on the way
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int changes: 0
        property string seen: ""
        function act() { box.children.push(a) }
        Item {
          id: box
          objectName: "box"
          onChildrenChanged: root.changes++
          Item {
            id: a
            objectName: "a"
            <own>
            onParentChanged: root.seen += parent ? parent.objectName + " " : "none "
          }
          Item { objectName: "b" }
        }
      }
      """
    When the property "seen" of "root" is set to ""
    And the property "changes" of "root" is set to 0
    And the method "act" of "root" is called
    Then the property "seen" of "root" is "none box "
    And the property "changes" of "root" is 2
    And the property "parent.objectName" of "a" is "box"

    Examples:
      | how                    | own         |
      | declared in it         |             |
      | its parent bound to it | parent: box |
      | with the focus         | focus: true |

  Scenario: A row lays out a child pushed to it again at its end
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        function act() { row.children.push(a) }
        Row {
          id: row
          Item { id: a; objectName: "a"; width: 10; height: 10 }
          Item { objectName: "b"; width: 20; height: 10 }
          Item { objectName: "c"; width: 30; height: 10 }
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "x" of "a" becomes 50 within 1000 milliseconds
    And the property "x" of "b" is 0
    And the property "x" of "c" is 20
    And the log has 1 warning matching "QML Row: List didn't append all objects"

  Scenario Outline: <push> on a Flickable
    Given the QML:
      """qml
      import QtQuick
      Flickable {
        id: flick
        objectName: "flick"
        width: 100; height: 100
        property string seen: ""
        function names(l) { return Array.from(l, i => i.objectName).join("") }
        function act() {
          <push>
          seen = names(flickableChildren) + " " + names(contentItem.children)
        }
        Item { id: a; objectName: "a" }
        Item { id: b; objectName: "b" }
      }
      """
    When the method "act" of "flick" is called
    Then the property "seen" of "flick" is "<seen>"
    And the log has 1 warning matching "List didn't append all objects"

    Examples:
      | push                         | seen  |
      | flickableChildren.push(a)    | ba ba |
      | flickableChildren.push(a, b) | ab ab |
      | flickableData.push(a)        | ab ab |
      | flickableData.push(b, a)     | ab ab |

  Scenario: The warning names the file's type and where the list's owner is
    Given the file "Shelf.qml":
      """qml
      import QtQuick
      Item {
        property Item book: Item {}
        function again() { children.push(first) }
        Item { id: first }
      }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        Shelf { objectName: "shelf" }
      }
      """
    When the method "again" of "shelf" is called
    Then the log has 1 warning matching "qml:3:9: QML Shelf: List didn't append all objects"
