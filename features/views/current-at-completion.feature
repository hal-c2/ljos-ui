# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#isCurrentItem-attached-prop
#   https://doc.qt.io/qt-6/qml-qtquick-gridview.html#isCurrentItem-attached-prop
#   https://doc.qt.io/qt-6/qml-qtquick-pathview.html#isCurrentItem-attached-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
@api-QtQuick.ListView.isCurrentItem @api-QtQuick.GridView.isCurrentItem @api-QtQuick.PathView.isCurrentItem
Feature: A delegate is the current one after it is complete
  No row is the current one while its Component.onCompleted runs, not even the row at the view's
  current index: the view makes it so afterwards, and says so. So a handler of the change hears of
  the first current row as it does of every later one.

  Scenario Outline: The current row of a <view> hears that it is
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 300; height: 300
        property string log: ""
        <view> {
          objectName: "view"
          width: 100; height: 100
          model: 3
          currentIndex: 1
          <more>
          delegate: Item {
            required property int index
            width: 20; height: 20
            <view>.onIsCurrentItemChanged: root.log += "=" + index + <view>.isCurrentItem
            Component.onCompleted: if (<view>.isCurrentItem) root.log += "!" + index
          }
        }
      }
      """
    When 100 milliseconds pass
    Then the property "log" of "root" is "=1true"
    When the property "currentIndex" of "view" is set to 2
    And 100 milliseconds pass
    Then the property "log" of "root" is "=1true=1false=2true"

    Examples:
      | view     | more                                                             |
      | ListView |                                                                  |
      | GridView | cellWidth: 20; cellHeight: 20                                    |
      | PathView | path: Path { startX: 0; startY: 0; PathLine { x: 100; y: 100 } } |
