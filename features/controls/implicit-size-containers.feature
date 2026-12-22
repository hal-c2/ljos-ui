# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-swipeview.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-tabbar.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menubar.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menu.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-scrollview.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-splitview.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-horizontalheaderview.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-verticalheaderview.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: What a container of items asks for
  A container's content size is not always its content item's: a swipe
  view asks for the page it shows, a tab bar and a menu bar for the
  buttons in them, a menu for its content item whatever that is, and a
  split view for none of what it splits.

  Rule: A swipe view is as big as the page it shows

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          SwipeView {
            objectName: "view"
            Item { objectName: "one"; implicitWidth: 40; implicitHeight: 30 }
            Item { objectName: "two"; implicitWidth: 123; implicitHeight: 47 }
          }
          SwipeView {
            objectName: "own"
            contentItem: Item { implicitWidth: 323; implicitHeight: 147 }
          }
        }
        """

    @api-QtQuick.Controls.SwipeView
    Scenario: The size is the current page's
      When the property "currentIndex" of "view" is set to 1
      Then the property "implicitWidth" of "view" is 123
      And the property "implicitHeight" of "view" is 47
      And the property "implicitContentWidth" of "view" is 123

    Scenario: The size follows the page as that grows
      When the property "implicitWidth" of "one" is set to 111
      Then the property "implicitWidth" of "view" is 111
      And the property "implicitHeight" of "view" is 30

    Scenario: The size of a content item of the application's own does not count
      Then the property "implicitWidth" of "own" is 0
      And the property "implicitHeight" of "own" is 0

  Rule: A tab bar is as big as its tab buttons

    @api-QtQuick.Controls.TabBar.contentWidth
    Scenario: An item that is no tab button takes no room of theirs
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Templates as T
        Item {
          width: 900; height: 700
          TabBar {
            objectName: "bar"; width: 200
            readonly property real plainWidth: plain.width
            T.TabButton { objectName: "tab"; implicitWidth: 50; implicitHeight: 20 }
            Item { id: plain; implicitWidth: 40; implicitHeight: 30; width: 40; height: 30 }
          }
          TabBar { objectName: "none"; background: null; Item { implicitWidth: 40; implicitHeight: 30 } }
        }
        """
      Then the property "contentWidth" of "bar" is 50
      And the property "contentHeight" of "bar" is 20
      And the property "width" of "tab" is 200
      And the property "plainWidth" of "bar" is 40
      And the property "implicitWidth" of "none" is 0
      And the property "implicitHeight" of "none" is 0

  Rule: A menu bar is as big as its items, whatever they are laid out in

    @api-QtQuick.Controls.MenuBar.contentWidth
    Scenario: The bar's own spacing is counted, and its content item is not
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          component Entry: MenuBarItem {
            background: null; leftPadding: 0; rightPadding: 0; topPadding: 0; bottomPadding: 0
            contentItem: Item { implicitWidth: 40; implicitHeight: 30 }
          }
          MenuBar {
            objectName: "bar"; background: null; spacing: 5
            delegate: Entry { }
            contentItem: Item { implicitWidth: 323; implicitHeight: 147 }
            Menu { title: "File" }
            Menu { title: "Edit" }
          }
          MenuBar { objectName: "none"; background: null; contentItem: Item { implicitWidth: 323; implicitHeight: 147 } }
        }
        """
      Then the property "contentWidth" of "bar" is 85
      And the property "contentHeight" of "bar" is 30
      And the property "implicitWidth" of "bar" is 85
      And the property "implicitWidth" of "none" is 0

  Rule: A menu is as big as its content item

    @api-QtQuick.Controls.Menu
    Scenario: A closed menu with a content item of its own has its size
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          Menu {
            objectName: "menu"; background: null; padding: 4
            contentItem: Item { objectName: "content"; implicitWidth: 323; implicitHeight: 147 }
            MenuItem { text: "Open" }
            MenuItem { text: "Close" }
          }
        }
        """
      Then the property "contentWidth" of "menu" is 323
      And the property "contentHeight" of "menu" is 147
      And the property "implicitWidth" of "menu" is 331
      And the property "implicitHeight" of "menu" is 155

  Rule: A scroll view is as big as an item it is given to show

    @api-QtQuick.Controls.ScrollView.contentWidth
    Scenario Outline: A scroll view given a <view> item is as big as that
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          ScrollView {
            objectName: "sized"
            contentItem: Item { implicitWidth: 40; implicitHeight: 30; Item { implicitWidth: 90; implicitHeight: 80 } }
          }
          ScrollView {
            objectName: "column"
            contentItem: Column {
              Item { implicitWidth: 90; implicitHeight: 80; width: 90; height: 80 }
              Item { implicitWidth: 90; implicitHeight: 80; width: 90; height: 80 }
            }
          }
        }
        """
      Then the property "contentWidth" of "<view>" is <width>
      And the property "contentHeight" of "<view>" is <height>
      And the property "implicitWidth" of "<view>" is <width>
      And the property "implicitHeight" of "<view>" is <height>

      Examples:
        | view   | width | height |
        | sized  | 40    | 30     |
        | column | 90    | 160    |

  Rule: A split view asks for no room for what it splits

    @api-QtQuick.Controls.SplitView
    Scenario: The items of a split view give it no size and its paddings do
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          SplitView {
            objectName: "split"; padding: 4
            Item { implicitWidth: 90; implicitHeight: 80 }
            Item { implicitWidth: 90; implicitHeight: 80 }
          }
          SplitView { objectName: "told"; contentWidth: 77 }
        }
        """
      Then the property "implicitWidth" of "split" is 8
      And the property "implicitHeight" of "split" is 8
      And the property "implicitWidth" of "told" is 77
      And the property "implicitHeight" of "told" is 0

  Rule: A header view with no rows is not without a size

    Scenario: The side a header lays its sections across is never nothing
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          HorizontalHeaderView { objectName: "columns" }
          VerticalHeaderView { objectName: "rows" }
        }
        """
      Then the property "implicitWidth" of "columns" is 0
      And the property "implicitHeight" of "columns" is 1
      And the property "implicitWidth" of "rows" is 1
      And the property "implicitHeight" of "rows" is 0
