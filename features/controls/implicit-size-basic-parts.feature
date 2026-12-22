# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-toolbar.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menubar.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-toolseparator.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-progressbar.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menuitem.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-tumbler.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-monthgrid.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-dayofweekrow.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-weeknumbercolumn.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: The room the Basic style's own parts ask for
  With one part of a control replaced or taken away, the style's other
  parts still ask for what they did: the size is then the sum the
  documentation of customizing a control gives, with the style's numbers.

  Rule: A bar has the padding of each side it is told, and not `padding`

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          ToolBar { objectName: "tools"; padding: 7; ToolButton { } }
          ToolBar { objectName: "told"; leftPadding: 5; topPadding: 4; ToolButton { } }
          MenuBar { objectName: "menus"; padding: 7 }
          MenuBar { objectName: "toldMenus"; padding: 7; topPadding: 20 }
        }
        """

    @api-QtQuick.Controls.ToolBar
    Scenario Outline: The <property> of the bar <bar>
      Then the property "<property>" of "<bar>" is <value>

      Examples:
        | bar       | property       | value |
        | tools     | leftPadding    | 0     |
        | tools     | topPadding     | 0     |
        | tools     | implicitWidth  | 40    |
        | tools     | implicitHeight | 40    |
        | told      | leftPadding    | 5     |
        | told      | topPadding     | 4     |
        | told      | implicitHeight | 44    |
        | menus     | implicitWidth  | 0     |
        | menus     | implicitHeight | 40    |
        | toldMenus | topPadding     | 20    |
        | toldMenus | implicitWidth  | 0     |
        | toldMenus | implicitHeight | 40    |

  Rule: A tool separator's padding is that along its line

    @api-QtQuick.Controls.ToolSeparator
    Scenario Outline: The padding moves the sides it is on
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          ToolSeparator { objectName: "upright"; padding: 5 }
          ToolSeparator { objectName: "lying"; padding: 5; orientation: Qt.Horizontal }
          ToolSeparator { objectName: "vertical"; verticalPadding: 5 }
        }
        """
      Then the property "leftPadding" of "<separator>" is <left>
      And the property "topPadding" of "<separator>" is <top>

      Examples:
        | separator | left | top |
        | upright   | 5    | 2   |
        | lying     | 5    | 6   |
        | vertical  | 6    | 5   |

  Rule: What is left of a control when a part is taken away or replaced

    Scenario Outline: The <name> asks for the room of the parts it still has
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          component Box: Item { implicitWidth: 151; implicitHeight: 61 }
          ProgressBar { objectName: "bar with a small background"; background: Box { } }
          ProgressBar { objectName: "bar without a background"; background: null }
          MenuItem { objectName: "menu item without parts"; background: null; contentItem: null }
          MenuItem { objectName: "checkable menu item"; checkable: true; background: null; contentItem: null }
          SearchField { objectName: "search field"; padding: 20 }
          SearchField { objectName: "search field without a background"; padding: 3; background: null }
          ComboBox { objectName: "combo box without a background"; background: null }
          Tumbler { objectName: "tumbler"; padding: 4 }
        }
        """
      Then the property "implicitWidth" of "<name>" is <width>
      And the property "implicitHeight" of "<name>" is <height>

      Examples:
        | name                              | width | height |
        | bar with a small background       | 151   | 61     |
        | bar without a background          | 116   | 6      |
        | menu item without parts           | 12    | 12     |
        | checkable menu item               | 12    | 40     |
        | search field                      | 200   | 68     |
        | search field without a background | 34    | 34     |
        | combo box without a background    | 40    | 28     |
        | tumbler                           | 68    | 208    |

  Rule: The parts of a calendar

    @api-QtQuick.Controls.MonthGrid
    Scenario Outline: The insets round the background of a <type> are not counted
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          <type> {
            objectName: "part"
            leftInset: 5; topInset: 1; rightInset: 9; bottomInset: 3
            background: Item { implicitWidth: 551; implicitHeight: 461 }
          }
        }
        """
      Then the property "implicitWidth" of "part" is 551
      And the property "implicitHeight" of "part" is 461

      Examples:
        | type             |
        | DayOfWeekRow     |
        | MonthGrid        |
        | WeekNumberColumn |

    @api-QtQuick.Controls.MonthGrid
    Scenario: A month asks for the widest of each column and the tallest of each row
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          MonthGrid {
            objectName: "month"; padding: 0; spacing: 0
            delegate: Item {
              required property int index
              implicitWidth: index === 0 || index === 8 ? 100 : 10
              implicitHeight: index === 0 || index === 8 ? 70 : 5
            }
          }
        }
        """
      Then the property "implicitWidth" of "month" is 250
      And the property "implicitHeight" of "month" is 160
