# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#view-attached-prop
#   https://doc.qt.io/qt-6/qml-qtquick-gridview.html#view-attached-prop
#   https://doc.qt.io/qt-6/qml-qtquick-pathview.html#view-attached-prop
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#attached-properties
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: The view a delegate is told of is of the type it asked
  ListView.view is a ListView and GridView.view a GridView. A delegate that asks the type of
  another view than the one it is in is told of none, and of no row.

  @api-QtQuick.ListView.view @api-QtQuick.GridView.view @api-QtQuick.TableView.view @api-QtQuick.PathView.view
  Scenario Outline: In a <view>, only <view>.view has the view
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"; width: 200; height: 200
        property string seen: ""
        <view> {
          objectName: "shown"; anchors.fill: parent; model: 1; <more>
          delegate: Item {
            implicitWidth: 20; implicitHeight: 20; width: 20; height: 20
            Component.onCompleted: Qt.callLater(look)
            function look() {
              root.seen = [ListView.view, GridView.view, TableView.view, PathView.view].map(v => v ? v.objectName : "none").join(" ")
                + " " + ListView.isCurrentItem + " " + GridView.isCurrentItem
            }
          }
        }
      }
      """
    When 100 milliseconds pass
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | view      | more                                                           | seen                             |
      | ListView  |                                                                | shown none none none true false  |
      | GridView  |                                                                | none shown none none false true  |
      | TableView |                                                                | none none shown none false false |
      | PathView  | path: Path { startX: 9; startY: 9; PathLine { x: 99; y: 9 } }  | none none none shown false false |
