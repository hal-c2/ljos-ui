# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#section.property-prop
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#section.criteria-prop
#   https://doc.qt.io/qt-6/qtquick-modelviewsdata-modelview.html
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity @api-QtQuick.ListView.section
Feature: Sections of a ListView, whatever its model is
  The section property is a role of the model. A row that is an object has its properties as
  roles, and a row that is one value has the value itself as the role modelData.

  Rule: Every kind of model

    Scenario Outline: The rows of <rows> are grouped by <role>
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        ListView {
          objectName: "list"
          width: 200; height: 300
          model: <model>
          section.property: "<role>"
          section.delegate: Item {
            required property string section
            objectName: "s-" + section; width: 200; height: 20
          }
          delegate: Item { objectName: "row" + index; width: 200; height: 10 }
          QtObject { id: one; property string kind: "a" }
          QtObject { id: two; property string kind: "b" }
          ListModel { id: names; ListElement { name: "a" } ListElement { name: "a" } ListElement { name: "b" } }
        }
        """
      Then the property "y" of "s-<first>" is 0
      And the property "y" of "s-<second>" is 40
      And the property "ListView.section" of "row1" is "<first>"
      And the property "ListView.nextSection" of "row1" is "<second>"
      And the property "ListView.previousSection" of "row2" is "<first>"
      And the property "currentSection" of "list" is "<first>"
      And the property "contentHeight" of "list" is 70

      Examples:
        | rows                         | role      | first | second | model                                            |
        | an array of objects          | kind      | a     | b      | [{ kind: "a" }, { kind: "a" }, { kind: "b" }]    |
        | an array of strings          | modelData | a     | b      | ["a", "a", "b"]                                  |
        | an array of numbers          | modelData | 1     | 2      | [1, 1, 2]                                        |
        | an array of points           | x         | 1     | 3      | [Qt.point(1, 2), Qt.point(1, 4), Qt.point(3, 4)] |
        | an array of QtObjects        | kind      | a     | b      | [one, one, two]                                  |
        | QtObjects and objects in one | kind      | a     | b      | [one, { kind: "a" }, { kind: "b" }]              |
        | a ListModel with one role    | modelData | a     | b      | names                                            |

    Scenario: The rows of a number are grouped by their number
      Given the QML:
        """qml
        import QtQuick
        ListView {
          objectName: "list"
          width: 200; height: 300
          model: 3
          section.property: "modelData"
          section.delegate: Item {
            required property string section
            objectName: "s-" + section; width: 200; height: 20
          }
          delegate: Item { width: 200; height: 10 }
        }
        """
      Then the property "y" of "s-0" is 0
      And the property "y" of "s-1" is 30
      And the property "y" of "s-2" is 60

    Scenario: A DelegateModel over an array has the sections of the array
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        ListView {
          objectName: "list"
          width: 200; height: 300
          section.property: "kind"
          section.delegate: Item {
            required property string section
            objectName: "s-" + section; width: 200; height: 20
          }
          model: DelegateModel {
            model: [{ kind: "a" }, { kind: "a" }, { kind: "b" }]
            delegate: Item { width: 200; height: 10 }
          }
        }
        """
      Then the property "y" of "s-a" is 0
      And the property "y" of "s-b" is 40

  Rule: An array that is given again

    Background:
      Given the QML:
        """qml
        import QtQuick
        ListView {
          id: list
          objectName: "list"
          width: 200; height: 300
          property var rows: [{ kind: "apple" }, { kind: "avocado" }, { kind: "banana" }, { kind: "cherry" }]
          function insertFirst(kind) { rows = [{ kind: kind }].concat(rows) }
          function moveLastFirst() { rows = [rows[3], rows[0], rows[1], rows[2]] }
          function keepOnly(row) { rows = [rows[row]] }
          model: rows
          section.property: "kind"
          section.criteria: ViewSection.FirstCharacter
          section.delegate: Item { objectName: "s-" + section; width: 200; height: 20 }
          delegate: Item { objectName: modelData.kind; width: 200; height: 10 }
        }
        """

    Scenario: Rows with the same first character are one section
      Then the property "y" of "s-a" is 0
      And the property "y" of "avocado" is 30
      And the property "y" of "s-b" is 40
      And the property "y" of "s-c" is 70

    Scenario: The whole value makes a section of each row
      When the property "section.criteria" of "list" is set to 0
      And 100 milliseconds pass
      Then the property "y" of "s-apple" is 0
      And the property "y" of "s-avocado" is 30
      And the property "y" of "s-banana" is 60

    Scenario: A row added before the others gets a section of its own
      When the method "insertFirst" of "list" is called with "zucchini"
      And 100 milliseconds pass
      Then the property "y" of "s-z" is 0
      And the property "y" of "s-a" is 30
      And the property "y" of "s-b" is 70
      And the property "y" of "s-c" is 100

    Scenario: A row added to a section makes the section longer
      When the method "insertFirst" of "list" is called with "apricot"
      And 100 milliseconds pass
      Then the property "y" of "s-a" is 0
      And the property "y" of "s-b" is 50

    Scenario: Rows that move take their sections with them
      When the method "moveLastFirst" of "list" is called
      And 100 milliseconds pass
      Then the property "y" of "s-c" is 0
      And the property "y" of "s-a" is 30
      And the property "y" of "s-b" is 70

    Scenario: The sections of rows that are gone go too
      When the method "keepOnly" of "list" is called with 2
      And 100 milliseconds pass
      Then the property "y" of "s-b" is 0
      And the property "contentHeight" of "list" is 30
      And the property "currentSection" of "list" is "b"

  Rule: What a section is called

    Scenario Outline: Rows of <value> are in the section "<section>"
      Given the QML:
        """qml
        import QtQuick
        ListView {
          width: 200; height: 300
          model: [{ of: <value> }]
          section.property: "of"
          delegate: Item { objectName: "row"; width: 200; height: 10 }
        }
        """
      Then the property "ListView.section" of "row" is "<section>"

      Examples:
        | value           | section |
        | 1.5             | 1.5     |
        | true            | true    |
        | Qt.color("red") | #ff0000 |
        | null            |         |
        | { a: 1 }        |         |
        | [1, 2]          |         |
        | Qt.point(1, 2)  |         |

    Scenario: A row without the role between rows that have it has a section without a name
      Given the QML:
        """qml
        import QtQuick
        ListView {
          width: 200; height: 300
          model: [{ kind: "a" }, {}, { kind: "b" }]
          section.property: "kind"
          section.delegate: Item {
            required property string section
            objectName: "s-" + section; width: 200; height: 20
          }
          delegate: Item { width: 200; height: 10 }
        }
        """
      Then the property "y" of "s-a" is 0
      And the property "y" of "s-" is 30
      And the property "y" of "s-b" is 60

  Rule: What is no role

    Scenario Outline: <what> is no section property
      Given the QML:
        """qml
        import QtQuick
        ListView {
          objectName: "list"
          width: 200; height: 300
          model: <model>
          section.property: "<role>"
          section.delegate: Item { width: 200; height: 20 }
          delegate: Item { objectName: "row" + index; width: 200; height: 10 }
        }
        """
      Then the property "ListView.section" of "row0" is ""
      And the property "contentHeight" of "list" is 20

      Examples:
        | what                               | role      | model                                                        |
        | A field no row has                 | nope      | [{ kind: "a" }, { kind: "b" }]                               |
        | A path to a field of a field       | k.n       | [{ k: { n: "a" } }, { k: { n: "b" } }]                       |
        | A member every object is born with | toString  | [{ kind: "a" }, { kind: "b" }]                               |
        | A field of the object's prototype  | kind      | [Object.create({ kind: "a" }), Object.create({ kind: "b" })] |
        | The length of a string             | length    | ["a", "bb"]                                                  |
        | The length of an array             | length    | [["a"], ["b", "c"]]                                          |
        | The object a row is                | modelData | [{ kind: "a" }, { kind: "b" }]                               |
