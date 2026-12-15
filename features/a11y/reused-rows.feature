# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#reuseItems-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html
#   https://doc.qt.io/qt-6/qml-qtquick-accessible.html (the role ListItem)
#   docs/ARCHITECTURE.md section 14 (what a view tells assistive technology)
# Accessible has no property for the place of a row among its rows, and the Qt
# oracle cannot read one through QML, so these scenarios run on Ljós only.

@a11y @ljos-only
Feature: A reused row tells the place of the row it shows now
  A view that reuses its delegates gives a delegate scrolled out of sight to
  a row scrolled into it. The delegate then tells an assistive technology the
  place of its new row, also when nothing else it says changed with it.

  Each delegate keeps the name of the row it was made for, so what it says
  does not change when it is reused. A view keeps its current row, the first,
  when that row is scrolled out of sight.

  Background:
    Given the system setting "screen reader" is false

  Rule: A row of a list

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          width: 200; height: 20
          ListView {
            objectName: "list"
            anchors.fill: parent
            cacheBuffer: 0; reuseItems: true
            model: 40
            Accessible.role: Accessible.List
            Accessible.name: "Messages"
            delegate: Item {
              width: 200; height: 20
              property int made: -1
              Component.onCompleted: made = index
              Accessible.role: Accessible.ListItem
              Accessible.name: "Message " + made
            }
          }
        }
        """
      And an assistive technology is listening

    Scenario: The first row tells its place
      Then the "listitem" named "Message 0" is item 1 of 40

    @api-QtQuick.ListView.reuseItems
    Scenario: A delegate reused for a row further down tells that row's place
      When the property "contentY" of "list" is set to 400
      And 100 milliseconds pass
      Then the "listitem" named "Message 1" is item 21 of 40
      And the "listitem" named "Message 0" is item 1 of 40

  Rule: A row of a combo box's popup

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 400
          ComboBox {
            id: c; objectName: "c"
            model: 40
            delegate: ItemDelegate {
              width: 100; height: 30
              property int made: -1
              Component.onCompleted: made = index
              text: "Row " + made
            }
            popup: Popup {
              height: 30; padding: 0
              contentItem: ListView {
                objectName: "rows"
                clip: true; cacheBuffer: 0; reuseItems: true
                model: c.delegateModel
              }
            }
          }
        }
        """
      And an assistive technology is listening

    Scenario: The row in view tells its place among the combo box's rows
      When the user clicks the "combobox" "0"
      Then the "listitem" named "Row 0" is item 1 of 40

    @api-QtQuick.Controls.ComboBox.delegate
    Scenario: A delegate reused for a row further down tells that row's place
      When the user clicks the "combobox" "0"
      And the property "contentY" of "rows" is set to 600
      And 100 milliseconds pass
      Then the "listitem" named "Row 1" is item 21 of 40
      And the "listitem" named "Row 0" is item 1 of 40
