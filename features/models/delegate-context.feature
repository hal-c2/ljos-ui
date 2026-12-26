# Sources:
#   https://doc.qt.io/qt-6/qtquick-modelviewsdata-modelview.html
#   https://doc.qt.io/qt-6/qml-qtquick-repeater.html
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: What a delegate sees of its row
  A delegate reads its row through index, model, modelData and the role names, or through
  required properties.

  Rule: Roles, index and model are names in the delegate

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          ListModel {
            id: lm
            objectName: "lm"
            ListElement { name: "a"; cost: 1 }
            ListElement { name: "b"; cost: 2 }
          }
          Repeater {
            model: lm
            Item {
              objectName: "d-" + name
              property int row: index
              property int price: cost
              property int viaModel: model.cost
              property int modelRow: model.index
              property string data: typeof modelData
              function raise() { model.cost = cost + 10 }
              function assign() { cost = 50 }
            }
          }
        }
        """

    Scenario: A delegate reads its row by role name, through model and by index
      Then the property "row" of "d-b" is 1
      And the property "price" of "d-b" is 2
      And the property "viaModel" of "d-b" is 2
      And the property "modelRow" of "d-b" is 1

    Scenario: A ListModel with several roles has no modelData
      Then the property "data" of "d-a" is "undefined"

    Scenario: A binding on a role follows the model
      When the method "setProperty" of "lm" is called with 1, "cost", 7
      Then the property "price" of "d-b" is 7
      And the property "viaModel" of "d-b" is 7

    Scenario: A binding on index follows the row's position
      When the method "insert" of "lm" is called with 0, {"name": "n", "cost": 0}
      Then the property "row" of "d-n" is 0
      And the property "row" of "d-a" is 1
      And the property "modelRow" of "d-b" is 2

    Scenario: Writing through model changes the model
      When the method "raise" of "d-a" is called
      Then the property "price" of "d-a" is 11
      And the property "count" of "lm" is 2

    Scenario: Assigning to a role name changes the model
      When the method "assign" of "d-b" is called
      Then the property "viaModel" of "d-b" is 50

  Rule: Required properties take the place of the injected names

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          ListModel {
            id: lm
            objectName: "lm"
            ListElement { name: "a"; cost: 1 }
            ListElement { name: "b"; cost: 2 }
          }
          Repeater {
            model: lm
            Item {
              required property string name
              required property int index
              objectName: "d-" + name
              property int row: index
              property string others: typeof cost + " " + typeof model + " " + typeof modelData
            }
          }
        }
        """

    Scenario: Required properties are filled from the roles of the same name
      Then the property "name" of "d-b" is "b"
      And the property "index" of "d-b" is 1

    Scenario: Roles that are not required are not names in the delegate
      Then the property "others" of "d-a" is "undefined undefined undefined"

    Scenario: A required property follows the model
      When the method "setProperty" of "lm" is called with 0, "name", "z"
      Then the object "d-z" exists
      And the object "d-a" does not exist

    Scenario: A required index follows the row's position
      When the method "insert" of "lm" is called with 0, {"name": "n", "cost": 0}
      Then the property "row" of "d-n" is 0
      And the property "row" of "d-b" is 2

  Rule: model and modelData can be required too

    Scenario: A required model gives access to every role
      Given the QML:
        """qml
        import QtQuick
        Item {
          ListModel {
            id: lm
            objectName: "lm"
            ListElement { name: "a"; cost: 1 }
          }
          Repeater {
            model: lm
            Item {
              required property var model
              objectName: "d-" + model.name
              property int price: model.cost
              property int row: model.index
              function raise() { model.cost = model.cost + 10 }
            }
          }
        }
        """
      Then the property "price" of "d-a" is 1
      And the property "row" of "d-a" is 0
      When the method "raise" of "d-a" is called
      Then the property "price" of "d-a" is 11

    Scenario: A required modelData is filled from an array
      Given the QML:
        """qml
        import QtQuick
        Item {
          Repeater {
            model: ["p", "q"]
            Item {
              required property var modelData
              required property int index
              objectName: "d-" + modelData
              property string both: modelData + index
            }
          }
        }
        """
      Then the property "both" of "d-q" is "q1"

    Scenario: A required property with no role of that name stops the delegate
      Given the QML:
        """qml
        import QtQuick
        Item {
          Repeater {
            objectName: "rep"
            model: 2
            Item { objectName: "d" + index; required property string missing }
          }
        }
        """
      Then the object "d0" does not exist
      And the log has a warning matching "Required property missing was not initialized"

  Rule: A required model reaches the members of a row that is a JavaScript object
    # Without required properties a row of an array of objects is read through modelData only
    # (models/model-kinds.feature); a delegate that requires model reads the members through it.

    Scenario Outline: A <view> delegate reads a member by name, by key and through modelData
      Given the QML:
        """qml
        import QtQuick
        Item {
          width: 100; height: 100
          <view> {
            width: 100; height: 100
            model: [{label: "x", n: 4}, {label: "y", n: 5}]
            delegate: Item {
              required property var model
              required property int index
              objectName: "d" + index
              width: 100; height: 20
              property string byName: model.label
              property string byKey: model["label"]
              property int number: model.n
              property string data: model.modelData.label + model.index
            }
          }
        }
        """
      Then the property "byName" of "d1" is "y"
      And the property "byKey" of "d1" is "y"
      And the property "number" of "d0" is 4
      And the property "data" of "d1" is "y1"

      Examples:
        | view     |
        | Repeater |
        | ListView |

    Scenario: A member only some rows have is undefined in the others
      Given the QML:
        """qml
        import QtQuick
        Item {
          Repeater {
            model: [{n: 4}, {n: 5, extra: "e"}, 7]
            Item {
              required property var model
              required property int index
              objectName: "d" + index
              property string seen: typeof model.n + " " + model.extra + " " + typeof model.modelData
            }
          }
        }
        """
      Then the property "seen" of "d0" is "number undefined object"
      And the property "seen" of "d1" is "number e object"
      And the property "seen" of "d2" is "undefined undefined number"

  Rule: model.row and model.column say where the row is in the model

    Scenario Outline: The delegates of <view> over <rows> have a row and a column
      Given the QML:
        """qml
        import QtQuick
        Item {
          width: 100; height: 100
          ListModel { id: lm; ListElement { a: "x" } ListElement { a: "y" } }
          QtObject { id: one }
          <view> {
            width: 100; height: 100
            model: <model>
            delegate: Item {
              objectName: "d" + index
              width: 100; height: 20
              property string place: model.row + " " + model["column"]
              property string alone: typeof row + " " + typeof column
            }
          }
        }
        """
      Then the property "place" of "d0" is "0 0"
      And the property "place" of "d1" is "1 0"
      And the property "alone" of "d1" is "undefined undefined"

      Examples:
        | view     | rows               | model            |
        | Repeater | a ListModel        | lm               |
        | ListView | a ListModel        | lm               |
        | Repeater | a number           | 2                |
        | Repeater | an array           | ["p", "q"]       |
        | Repeater | JavaScript objects | [{a: 1}, {a: 2}] |
        | Repeater | objects            | [one, one]       |

    Scenario Outline: Required, they are the row's place over <rows>
      Given the QML:
        """qml
        import QtQuick
        Item {
          ListModel { id: lm; ListElement { a: "x" } ListElement { a: "y" } }
          QtObject { id: one }
          Repeater {
            model: <model>
            Item {
              required property int index
              required property int row
              required property int column
              objectName: "d" + index
              property string place: row + " " + column
            }
          }
        }
        """
      Then the property "place" of "d0" is "0 0"
      And the property "place" of "d1" is "1 0"

      Examples:
        | rows               | model            |
        | a ListModel        | lm               |
        | a number           | 2                |
        | an array           | ["p", "q"]       |
        | JavaScript objects | [{a: 1}, {a: 2}] |
        | objects            | [one, one]       |

    Scenario: They follow the row, and are -1 once it is gone
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string gone
          ListModel {
            id: lm
            objectName: "lm"
            ListElement { a: "x" }
            ListElement { a: "y" }
          }
          Repeater {
            model: lm
            Item {
              objectName: "d-" + model.a
              property string place: model.row + " " + model.column
              Component.onDestruction: root.gone = place + ", " + model.row + " " + model.column
            }
          }
        }
        """
      When the method "insert" of "lm" is called with 0, {"a": "n"}
      Then the property "place" of "d-n" is "0 0"
      And the property "place" of "d-y" is "2 0"
      When the method "move" of "lm" is called with 0, 2, 1
      Then the property "place" of "d-n" is "2 0"
      And the property "place" of "d-x" is "0 0"
      When the method "remove" of "lm" is called with 0
      Then the property "gone" of "root" is "-1 -1, -1 -1"
      And the property "place" of "d-y" is "0 0"

    Scenario: Required, they follow the row too
      Given the QML:
        """qml
        import QtQuick
        Item {
          ListModel {
            id: lm
            objectName: "lm"
            ListElement { a: "x" }
            ListElement { a: "y" }
          }
          Repeater {
            model: lm
            Item {
              required property string a
              required property int row
              required property int column
              objectName: "d-" + a
              property string place: row + " " + column
            }
          }
        }
        """
      When the method "insert" of "lm" is called with 0, {"a": "n"}
      Then the property "place" of "d-y" is "2 0"
      When the method "remove" of "lm" is called with 0, 2
      Then the property "place" of "d-y" is "0 0"

    Scenario: A role named row or column takes the name
      Given the QML:
        """qml
        import QtQuick
        Item {
          ListModel {
            id: lm
            ListElement { row: "R0"; column: "C0" }
            ListElement { row: "R1"; column: "C1" }
          }
          Repeater {
            model: lm
            Item {
              objectName: "d" + index
              property string both: model.row + " " + column
            }
          }
          Repeater {
            model: lm
            Item {
              required property int index
              required property string row
              required property string column
              objectName: "r" + index
              property string both: row + " " + column
            }
          }
        }
        """
      Then the property "both" of "d1" is "R1 C1"
      And the property "both" of "r1" is "R1 C1"

    Scenario Outline: A member of <row> does not take the name
      Given the QML:
        """qml
        import QtQuick
        Item {
          QtObject { id: cell; property int row: 7; property int column: 8 }
          Repeater {
            model: [<row>, <row>]
            Item {
              required property int index
              required property var model
              required property int row
              required property int column
              objectName: "d" + index
              property string place: model.row + " " + model.column
              property string wanted: row + " " + column
              property string own: model.modelData.row + " " + model.modelData.column
            }
          }
        }
        """
      Then the property "place" of "d1" is "1 0"
      And the property "wanted" of "d1" is "1 0"
      And the property "own" of "d1" is "7 8"

      Examples:
        | row                 |
        | {row: 7, column: 8} |
        | cell                |

    Scenario Outline: A delegate cannot write <what>
      Given the QML:
        """qml
        import QtQuick
        Item {
          ListModel { id: lm; ListElement { a: "x" } ListElement { a: "y" } }
          Repeater {
            model: lm
            Item {
              objectName: "d" + index
              property string said
              property string place: model.index + " " + model.row + " " + model.column
              function put() {
                try { <what> = 5; said = "ok" } catch (e) { said = String(e) }
              }
            }
          }
        }
        """
      When the method "put" of "d1" is called
      Then the property "said" of "d1" is "TypeError: Cannot assign to read-only property \"<name>\""
      And the property "place" of "d1" is "1 1 0"

      Examples:
        | what         | name   |
        | model.row    | row    |
        | model.column | column |
        | model.index  | index  |
        | index        | index  |
        | model.model  | model  |
