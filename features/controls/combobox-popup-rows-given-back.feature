# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html (delegateModel, popup)
#   https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html (delegateModel, popup)
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#positionViewAtIndex-method
#   https://github.com/hal-c2/ljos-ui/issues/1691 (the rows a column was left without)
# Verified on Qt 6.12.1 (qml6, offscreen).

# Qt 6.12 shows no rows in a content item that is no view, so where they lie
# there is Ljós's own. A view of Qt's leaves a row it lets go of where the
# view had it, and so do Ljós's.
@qt-diverges
Feature: Where the rows a popup list gets back from a view lie
  A view that is given a combo box's or a search field's `delegateModel`
  takes the rows from the open popup and places them, and the popup has them
  back when the view goes. An item that lays nothing out has each row where
  its delegate put it, and a column has them one under the other, however
  the view lay and wherever it was scrolled to.

  `seen` is the text and the place of rows 0, 1, 4, 5 and 29 in the popup,
  and `count` how many rows there are.

  Background:
    Given the file "PlacedRow.qml":
      """qml
      import QtQuick.Controls.Basic
      ItemDelegate {
        required property int index; required property string modelData
        x: 7; y: 10 + index * 25; width: 30; height: 20; text: modelData
      }
      """
    And the file "ItemPopup.qml":
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Popup { width: 90; height: 90; contentItem: Item {} }
      """
    And the file "ColumnPopup.qml":
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Popup { width: 90; height: 90; contentItem: Column {} }
      """
    And the file "Views.qml":
      """qml
      import QtQuick
      Item {
        ListView { width: 90; height: 60; cacheBuffer: 0 }
        ListView { width: 90; height: 60; cacheBuffer: 0; orientation: ListView.Horizontal }
        GridView { width: 90; height: 60; cacheBuffer: 0; cellWidth: 45; cellHeight: 30 }
        PathView { width: 90; height: 60; pathItemCount: 4; path: Path { startX: 5; startY: 40; PathLine { x: 85; y: 50 } } }
      }
      """
    And the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"
        property Item box; property Item view; property int count: -1; property string seen: ""
        readonly property var names: Array.from({ length: 30 }, (_, i) => "r" + i)
        ComboBox { id: combo; model: root.names; delegate: PlacedRow {} popup: ItemPopup {} }
        ComboBox { id: comboColumn; model: root.names; delegate: PlacedRow {} popup: ColumnPopup {} }
        SearchField { id: search; suggestionModel: root.names; delegate: PlacedRow {} popup: ItemPopup {} }
        SearchField { id: searchColumn; suggestionModel: root.names; delegate: PlacedRow {} popup: ColumnPopup {} }
        Views { id: views; x: 300 }
        function choose(kind) { box = { combo, comboColumn, search, searchColumn }[kind] }
        function open(kind) { choose(kind); box.popup.open() }
        function lend(to) { view = views.children[["list", "row", "grid", "path"].indexOf(to)]; view.model = box.delegateModel }
        function go(row) { view.positionViewAtIndex(row, ListView.Beginning) }
        function shut() { box.popup.close() }
        function takeBack() { view.model = null }
        function look() {
          const rows = Array.from(box.popup.contentItem.children).filter(k => k.text !== undefined && k.visible)
          count = rows.length
          seen = rows.filter(k => [0, 1, 4, 5, 29].includes(k.index)).map(k => `${k.text}@${k.x},${k.y}`).join(" ")
        }
      }
      """

  Scenario Outline: The open <kind> has its rows where they were after a <view> went to row <first> and row <then>
    When the method "open" of "root" is called with "<kind>"
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "r0@7,10 r1@7,35 r4@7,110 r5@7,135 r29@7,735"
    When the method "lend" of "root" is called with "<view>"
    And 100 milliseconds pass
    And the method "go" of "root" is called with <first>
    And 100 milliseconds pass
    And the method "go" of "root" is called with <then>
    And 100 milliseconds pass
    And the method "takeBack" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "r0@7,10 r1@7,35 r4@7,110 r5@7,135 r29@7,735"
    And the property "count" of "root" is 30

    Examples:
      | kind   | view | first | then |
      | combo  | list | 0     | 0    |
      | combo  | list | 4     | 4    |
      | combo  | list | 4     | 0    |
      | combo  | list | 29    | 29   |
      | combo  | list | 29    | 0    |
      | combo  | row  | 4     | 4    |
      | combo  | row  | 29    | 0    |
      | combo  | grid | 4     | 4    |
      | combo  | grid | 29    | 0    |
      | combo  | path | 4     | 4    |
      | combo  | path | 29    | 0    |
      | search | list | 4     | 4    |
      | search | list | 4     | 0    |
      | search | list | 29    | 29   |
      | search | row  | 29    | 0    |
      | search | grid | 29    | 0    |
      | search | path | 29    | 0    |

  Scenario Outline: The column of the open <kind> has its rows one under the other after a <view> went to row <first> and row <then>
    When the method "open" of "root" is called with "<kind>"
    And 100 milliseconds pass
    And the method "lend" of "root" is called with "<view>"
    And 100 milliseconds pass
    And the method "go" of "root" is called with <first>
    And 100 milliseconds pass
    And the method "go" of "root" is called with <then>
    And 100 milliseconds pass
    And the method "takeBack" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "r0@7,0 r1@7,20 r4@7,80 r5@7,100 r29@7,580"
    And the property "count" of "root" is 30

    Examples:
      | kind         | view | first | then |
      | comboColumn  | list | 4     | 4    |
      | comboColumn  | list | 29    | 0    |
      | comboColumn  | row  | 29    | 29   |
      | comboColumn  | grid | 4     | 0    |
      | comboColumn  | path | 29    | 29   |
      | searchColumn | list | 29    | 29   |
      | searchColumn | row  | 4     | 0    |

  Scenario Outline: The rows of the open <kind> lie where they were after one view after the other had them
    When the method "open" of "root" is called with "<kind>"
    And 100 milliseconds pass
    And the method "lend" of "root" is called with "path"
    And 100 milliseconds pass
    And the method "go" of "root" is called with 4
    And 100 milliseconds pass
    And the method "takeBack" of "root" is called
    And the method "lend" of "root" is called with "row"
    And 100 milliseconds pass
    And the method "takeBack" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "r0@7,10 r1@7,35 r4@7,110 r5@7,135 r29@7,735"
    And the property "count" of "root" is 30

    Examples:
      | kind   |
      | combo  |
      | search |

  # A view keeps the rows it shows when the popup opens, as on Qt.
  Scenario Outline: The <kind> opened again has its rows where they were, those a <view> took while it was closed too
    When the method "open" of "root" is called with "<kind>"
    And 100 milliseconds pass
    And the method "shut" of "root" is called
    And the method "lend" of "root" is called with "<view>"
    And 100 milliseconds pass
    And the method "go" of "root" is called with 29
    And 100 milliseconds pass
    And the method "go" of "root" is called with 4
    And 100 milliseconds pass
    And the method "open" of "root" is called with "<kind>"
    And 100 milliseconds pass
    And the method "takeBack" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "r0@7,10 r1@7,35 r4@7,110 r5@7,135 r29@7,735"
    And the property "count" of "root" is 30

    Examples:
      | kind   | view |
      | combo  | list |
      | combo  | grid |
      | combo  | path |
      | search | list |
      | search | path |

  Scenario Outline: The <kind> first opened while a <view> has its model has every row back in place
    When the method "choose" of "root" is called with "<kind>"
    And the method "lend" of "root" is called with "<view>"
    And 100 milliseconds pass
    And the method "open" of "root" is called with "<kind>"
    And 100 milliseconds pass
    And the method "takeBack" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "r0@7,10 r1@7,35 r4@7,110 r5@7,135 r29@7,735"
    And the property "count" of "root" is 30

    Examples:
      | kind   | view |
      | combo  | list |
      | combo  | row  |
      | combo  | grid |
      | combo  | path |
      | search | list |
      | search | path |
