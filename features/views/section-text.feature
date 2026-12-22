# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#section.property-prop
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#section.criteria-prop
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1654

@qt-parity @api-QtQuick.ListView.section.property
Feature: The section of a row whose role is not a text
  A section is a text. A role that holds another kind of value gives the text
  every other place that shows a role gives it, and rows whose texts are the
  same share a section.

  Scenario Outline: The section of <value> is "<text>"
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string got: "none"
        ListModel { id: rows }
        ListView {
          width: 100; height: 100
          model: rows
          section.property: "kind"
          delegate: Item {
            width: 100; height: 20
            property string section: ListView.section
            Component.onCompleted: got = Qt.binding(() => "[" + section + "]")
          }
        }
        Component.onCompleted: rows.append({ kind: <value> })
      }
      """
    When 50 milliseconds pass
    Then the property "got" of "root" is "[<text>]"

    Examples:
      | value                         | text                    |
      | "fruit"                       | fruit                   |
      | 5                             | 5                       |
      | 1.5                           | 1.5                     |
      | 1000000                       | 1e+06                   |
      | 1e-7                          | 1e-07                   |
      | NaN                           | nan                     |
      | Infinity                      | inf                     |
      | true                          | true                    |
      | new Date(2020, 0, 2, 3, 4, 5) | 2020-01-02T03:04:05.000 |
      | new Date(NaN)                 |                         |

  Scenario: Rows whose texts are the same share a section
    Given the QML:
      """qml
      import QtQuick
      ListView {
        objectName: "list"
        width: 100; height: 200
        model: [1e-7, "1e-07", new Date(2020, 0, 2), "2020-01-02T00:00:00.000", 7]
        section.property: "modelData"
        section.delegate: Item { width: 100; height: 10 }
        delegate: Item {
          required property int index
          objectName: "row" + index
          width: 100; height: 20
        }
      }
      """
    Then the property "ListView.section" of "row0" is "1e-07"
    And the property "ListView.section" of "row3" is "2020-01-02T00:00:00.000"
    And the property "y" of "row0" is 10
    And the property "y" of "row1" is 30
    And the property "y" of "row2" is 60
    And the property "y" of "row3" is 80
    And the property "y" of "row4" is 110
    And the property "contentHeight" of "list" is 130

  Scenario: A section by first character goes by the text
    Given the QML:
      """qml
      import QtQuick
      ListView {
        width: 100; height: 200
        model: [NaN, "north", true, "tall"]
        section.property: "modelData"
        section.criteria: ViewSection.FirstCharacter
        delegate: Item {
          required property int index
          objectName: "row" + index
          width: 100; height: 20
        }
      }
      """
    Then the property "ListView.section" of "row0" is "n"
    And the property "ListView.section" of "row2" is "t"
