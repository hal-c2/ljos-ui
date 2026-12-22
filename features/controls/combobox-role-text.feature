# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html#textRole-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html#textAt-method
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html#find-method
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1654

@qt-parity @api-QtQuick.Controls.ComboBox.textRole
Feature: The text a ComboBox shows for a value that is not a text
  A row's role may hold any value. ComboBox shows it as a text, and textAt(),
  currentText, displayText and find() all go by that text.

  Rule: A named role

    Scenario Outline: <value> is shown as "<text>"
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          ComboBox {
            id: box; objectName: "box"
            textRole: "t"
            model: [{ t: <value> }, { t: "last" }]
          }
          Component.onCompleted: got = "[" + box.textAt(0) + "] " + box.textAt(1)
        }
        """
      Then the property "got" of "root" is "[<text>] last"
      And the property "currentText" of "box" is "<text>"
      And the property "displayText" of "box" is "<text>"

      Examples: Numbers
        | value                 | text                    |
        | 5                     | 5                       |
        | -12                   | -12                     |
        | 0                     | 0                       |
        | -0                    | 0                       |
        | 1000000               | 1000000                 |
        | 2147483648            | 2147483648              |
        | 9007199254740992      | 9007199254740992        |
        | 1.5                   | 1.5                     |
        | -0.25                 | -0.25                   |
        | 123456789.125         | 123456789.125           |
        | 0.00015               | 0.00015                 |
        | 0.0001                | 1e-04                   |
        | 0.00001               | 1e-05                   |
        | 1e-7                  | 1e-07                   |
        | -1.5e-7               | -1.5e-07                |
        | 1e10                  | 1e+10                   |
        | 1e21                  | 1e+21                   |
        | 1.5e300               | 1.5e+300                |
        | 1.7976931348623157e308 | 1.7976931348623157e+308 |
        | 5e-324                | 5e-324                  |
        | NaN                   | nan                     |
        | Infinity              | inf                     |
        | -Infinity             | -inf                    |

      Examples: Dates, in local time
        | value                              | text                    |
        | new Date(2020, 0, 2, 3, 4, 5)      | 2020-01-02T03:04:05.000 |
        | new Date(2020, 11, 31, 23, 59, 59, 7) | 2020-12-31T23:59:59.007 |
        | new Date(NaN)                      |                         |

      Examples: Others
        | value                  | text      |
        | true                   | true      |
        | false                  | false     |
        | ""                     |           |
        | null                   |           |
        | undefined              |           |
        | [1, 2]                 |           |
        | ({ a: 1 })             |           |
        | Qt.point(1, 2)         |           |
        | Qt.rgba(1, 0, 0, 1)    | #ff0000   |
        | Qt.rgba(1, 0, 0, 0.5)  | #80ff0000 |
        | Qt.resolvedUrl("http://x.com/a.png") | http://x.com/a.png |

    Scenario Outline: A ListModel's <value> is shown as "<text>"
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          ListModel { id: rows }
          ComboBox { id: box; objectName: "box"; textRole: "t"; model: rows }
          Component.onCompleted: { rows.append({ t: <value> }); box.currentIndex = 0 }
        }
        """
      Then the property "displayText" of "box" is "<text>"

      Examples:
        | value                         | text                    |
        | 5                             | 5                       |
        | 1000000                       | 1e+06                   |
        | 1e-7                          | 1e-07                   |
        | true                          | true                    |
        | new Date(2020, 0, 2, 3, 4, 5) | 2020-01-02T03:04:05.000 |

    Scenario: An object's property is shown by its type
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          component Row: QtObject { property real wide: 1000000; property int whole: 1000000 }
          ComboBox { id: wide; textRole: "wide"; model: [one] }
          ComboBox { id: whole; textRole: "whole"; model: [one] }
          Row { id: one }
          Component.onCompleted: got = wide.textAt(0) + " " + whole.textAt(0)
        }
        """
      Then the property "got" of "root" is "1e+06 1000000"

    Scenario Outline: find(<text>) goes by the text shown
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property int got: -2
          ComboBox {
            id: box
            textRole: "t"
            model: [{ t: 1e-7 }, { t: new Date(2020, 0, 2) }, { t: NaN }, { t: null }, { t: true }]
          }
          Component.onCompleted: got = box.find(<text>)
        }
        """
      Then the property "got" of "root" is <row>

      Examples:
        | text                         | row |
        | "1e-07"                      | 0   |
        | "1e-7"                       | -1  |
        | "2020-01-02T00:00:00.000"    | 1   |
        | "nan"                        | 2   |
        | ""                           | 3   |
        | "true"                       | 4   |
        | "TRUE", Qt.MatchFixedString  | 4   |
        | "1e", Qt.MatchStartsWith     | 0   |

  Rule: The row itself

    Scenario Outline: With no role, the row <row> is shown as "<text>"
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          ComboBox { id: box; model: [<row>, "last"] }
          ComboBox { id: named; textRole: "modelData"; model: [<row>, "last"] }
          Component.onCompleted: got = "[" + box.textAt(0) + "] [" + named.textAt(0) + "]"
        }
        """
      Then the property "got" of "root" is "[<text>] [<text>]"

      Examples:
        | row                         | text                    |
        | "x"                         | x                       |
        | 1e-7                        | 1e-07                   |
        | new Date(2020, 0, 2)        | 2020-01-02T00:00:00.000 |
        | null                        |                         |
        | [1, 2]                      |                         |
        | ({ only: "one" })           | one                     |
        | ({ only: 1e-7 })            | 1e-07                   |
        | ({ only: null })            |                         |
        | ({ first: "a", next: "b" }) |                         |

    Scenario Outline: The <role> of <row> is shown as "<text>"
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          ComboBox { id: box; textRole: "<role>"; model: [<row>] }
          Component.onCompleted: got = "[" + box.textAt(0) + "]"
        }
        """
      Then the property "got" of "root" is "[<text>]"

      Examples:
        | role   | row                             | text  |
        | x      | Qt.point(1000000, 2)            | 1e+06 |
        | y      | Qt.point(1, 1e-7)               | 1e-07 |
        | width  | Qt.size(1000000, 2)             | 1e+06 |
        | scalar | Qt.quaternion(1000000, 2, 3, 4) | 1e+06 |
        | r      | Qt.color("red")                 | 1     |
        | family | Qt.font({ family: "Arial" })    |       |

    Scenario Outline: A role no row has, <role>, is shown as an empty text
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          ComboBox { id: box; textRole: "<role>"; model: [{ t: "a", u: "b" }, "text"] }
          Component.onCompleted: got = "[" + box.textAt(0) + "] [" + box.textAt(1) + "]"
        }
        """
      Then the property "got" of "root" is "[] []"

      Examples:
        | role   |
        | nope   |
        | length |
        | index  |
