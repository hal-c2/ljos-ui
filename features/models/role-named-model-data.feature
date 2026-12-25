# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html#valueRole-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html#textRole-prop
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#section.property-prop
#   https://doc.qt.io/qt-6/qml-qt-labs-qmlmodels-delegatechooser.html#role-prop
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1705

@qt-parity
Feature: A role that names modelData
  A view or a control given the name of a role may be given modelData, or no name,
  for the row itself. A row of one field reads as that field.

  Rule: A ComboBox's textRole and valueRole

    Background:
      Given the file "Box.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        ComboBox {
          objectName: "box"
          function shown(v) { return v?.m === undefined ? JSON.stringify(v) : v.n + v.m }
          function all() {
            return [currentText, shown(currentValue), textAt(1), shown(valueAt(1))].join(",").replace(/"/g, "'")
          }
        }
        """

    Scenario Outline: With the roles "<role>", the rows <rows> read <read>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          Box { id: box; textRole: "<role>"; valueRole: "<role>"; model: <rows> }
          Component.onCompleted: got = box.all()
        }
        """
      Then the property "got" of "root" is "<read>"

      Examples: Rows that are one value
        | role      | rows       | read           |
        |           | ["a", "b"] | a,'a',b,'b'    |
        | modelData | ["a", "b"] | a,'a',b,'b'    |
        |           | [5, 6]     | 5,5,6,6        |
        | modelData | [5, 6]     | 5,5,6,6        |
        |           | 2          | 0,0,1,1        |
        | modelData | 2          | 0,0,1,1        |

      Examples: Rows of one field
        | role      | rows                       | read        |
        |           | [{ n: "a" }, { n: "b" }]   | a,'a',b,'b' |
        | modelData | [{ n: "a" }, { n: "b" }]   | a,'a',b,'b' |
        | n         | [{ n: "a" }, { n: "b" }]   | a,'a',b,'b' |

      Examples: Rows of two fields
        | role      | rows                                   | read                                  |
        |           | [{ n: "a", m: 1 }, { n: "b", m: 2 }]   | ,a1,,b2    |
        | modelData | [{ n: "a", m: 1 }, { n: "b", m: 2 }]   | ,a1,,b2    |
        | nope      | [{ n: "a", m: 1 }, { n: "b", m: 2 }]   | ,,,                |

    Scenario Outline: With the roles "<role>", a ListModel of one role reads as the role
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          ListModel { id: rows; ListElement { n: "a" } ListElement { n: "b" } }
          Box { id: box; textRole: "<role>"; valueRole: "<role>"; model: rows }
          Component.onCompleted: got = box.all()
        }
        """
      Then the property "got" of "root" is "a,'a',b,'b'"

      Examples:
        | role      |
        |           |
        | modelData |
        | n         |

    Scenario Outline: indexOfValue finds a row of one field by it with the valueRole "<role>"
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int got: -2
          Box { id: box; valueRole: "<role>"; model: [{ n: "a" }, { n: "b" }] }
          Component.onCompleted: got = box.indexOfValue("b")
        }
        """
      Then the property "got" of "root" is 1

      Examples:
        | role      |
        |           |
        | modelData |

    Scenario: currentValue finds and keeps a row of one field by it
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          Box { id: box; valueRole: "modelData"; model: [{ n: "a" }, { n: "b" }] }
          Component.onCompleted: { box.currentIndex = 1; got = box.currentValue }
        }
        """
      Then the property "got" of "root" is "b"

  Rule: A list's section.property

    Scenario Outline: The section of <rows> by modelData is "<section>"
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got: "none"
          ListModel { id: one; ListElement { n: "a" } }
          ListModel { id: two; ListElement { n: "a"; m: "b" } }
          ListView {
            width: 100; height: 100
            model: <rows>
            section.property: "modelData"
            delegate: Item {
              width: 100; height: 20
              property string section: ListView.section
              Component.onCompleted: got = Qt.binding(() => "[" + section + "]")
            }
          }
        }
        """
      When 50 milliseconds pass
      Then the property "got" of "root" is "[<section>]"

      Examples:
        | rows          | section |
        | one           | a       |
        | two           |         |
        | ["x"]         | x       |
        | [7]           | 7       |
        | 1             | 0       |
        | [{ n: "a" }]  |         |

  Rule: A DelegateChooser's role

    Scenario Outline: The rows <rows> are <made> by the choice for "a" of modelData
      Given the QML:
        """qml
        import QtQuick
        import Qt.labs.qmlmodels
        Item {
          objectName: "root"
          property string got: "none"
          ListModel { id: one; ListElement { n: "a" } }
          ListModel { id: two; ListElement { n: "a"; m: "b" } }
          Repeater {
            model: <rows>
            delegate: DelegateChooser {
              role: "modelData"
              DelegateChoice { roleValue: "a"; Item { Component.onCompleted: got = "shown" } }
              DelegateChoice { Item { Component.onCompleted: got = "passed over" } }
            }
          }
        }
        """
      Then the property "got" of "root" is "<made>"

      Examples:
        | rows          | made        |
        | one           | shown       |
        | two           | passed over |
        | ["a"]         | shown       |
        | [{ n: "a" }]  | passed over |
