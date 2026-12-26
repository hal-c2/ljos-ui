# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-flickable.html#contentItem-prop
#   https://doc.qt.io/qt-6/qml-qtquick-flickable.html#contentX-prop
#   https://doc.qt.io/qt-6/qml-qtquick-flickable.html#contentWidth-prop
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
@api-QtQuick.Flickable.contentItem
Feature: Where the contentItem of a Flickable is, is where the view is scrolled to
  A Flickable scrolls by moving its content item. Whoever moves that item
  scrolls the view, and a contentX given later moves the item again.

  Rule: A place that the file gives the content item

    Scenario Outline: The content item's place wins over a contentX written <where> it
      Given the QML:
        """qml
        import QtQuick
        Flickable {
          objectName: "f"
          width: 100; height: 100
          contentWidth: 300; contentHeight: 300
          <first>
          <second>
        }
        """
      Then the property "contentX" of "f" is -9
      And the property "contentItem.x" of "f" is 9
      When the property "contentX" of "f" is set to 50
      Then the property "contentItem.x" of "f" is -50
      When the property "contentX" of "f" is set to 51
      Then the property "contentItem.x" of "f" is -51
      And the log has no warnings

      Examples:
        | where | first            | second           |
        | above | contentX: 40     | contentItem.x: 9 |
        | below | contentItem.x: 9 | contentX: 40     |

    Scenario: The view follows a binding on the content item's place until it is scrolled
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int k: 9
          Flickable {
            id: f
            objectName: "f"
            width: 100; height: 100
            contentWidth: 300; contentHeight: 300
            contentItem.x: -root.k
          }
        }
        """
      Then the property "contentX" of "f" is 9
      When the property "k" of "root" is set to 11
      Then the property "contentX" of "f" is 11
      When the property "contentX" of "f" is set to 40
      Then the property "contentItem.x" of "f" is -40
      When the property "k" of "root" is set to 13
      Then the property "contentX" of "f" is 40
      And the property "contentItem.x" of "f" is -40

    Scenario: A binding on contentX has the last word
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int k: 9
          property var shown: [one.contentX, one.contentItem.x, both.contentX, both.contentItem.x]
          component View: Flickable {
            width: 100; height: 100
            contentWidth: 300; contentHeight: 300
          }
          View { id: one; contentItem.x: 9; contentX: root.k + 1 }
          View { id: both; contentItem.x: root.k; contentX: root.k + 1 }
        }
        """
      Then the property "shown" of "root" is [10, -10, -9, 9]
      When the property "k" of "root" is set to 11
      Then the property "shown" of "root" is [12, -12, 12, -12]

    Scenario: Content that starts after a margin starts there all the same
      Given the QML:
        """qml
        import QtQuick
        Flickable {
          objectName: "f"
          width: 100; height: 100
          contentWidth: 300; contentHeight: 300
          leftMargin: 7
          contentItem.x: 9
        }
        """
      Then the property "contentX" of "f" is -7
      And the property "contentItem.x" of "f" is 7

  Rule: A size that the file gives the content item

    Scenario: It has that size until the content gets a new one
      Given the QML:
        """qml
        import QtQuick
        Flickable {
          objectName: "f"
          width: 100; height: 100
          contentWidth: 300; contentHeight: 300
          contentItem.width: 70
        }
        """
      Then the property "contentItem.width" of "f" is 70
      And the property "contentWidth" of "f" is 300
      When the property "contentWidth" of "f" is set to 400
      Then the property "contentItem.width" of "f" is 400

    Scenario: Without a contentWidth it has that size until the view gets a new one
      Given the QML:
        """qml
        import QtQuick
        Flickable {
          objectName: "f"
          width: 100; height: 100
          contentItem.width: 70
        }
        """
      Then the property "contentItem.width" of "f" is 70
      When the property "width" of "f" is set to 120
      Then the property "contentItem.width" of "f" is 120

  Rule: A content item that is moved while the program runs

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int k: 5
          property bool bound: false
          property string heard: ""
          function move(x) { f.contentItem.x = x }
          function animate() { slide.start() }
          function follow() { f.contentItem.x = Qt.binding(() => -root.k) }
          Flickable {
            id: f
            objectName: "f"
            width: 100; height: 100
            contentWidth: 300; contentHeight: 300
            onContentXChanged: root.heard += contentX + "/" + contentItem.x + " "
            NumberAnimation { id: slide; target: f.contentItem; property: "x"; to: -50; duration: 100 }
          }
          Binding { target: f.contentItem; property: "x"; value: -33; when: root.bound }
        }
        """

    Scenario: A script moves the content item
      When the method "move" of "root" is called with -40
      Then the property "contentX" of "f" is 40
      When the property "contentX" of "f" is set to 10
      Then the property "contentItem.x" of "f" is -10
      And the property "heard" of "root" is "40/-40 10/-10 "

    Scenario: Past the bounds and between pixels, it stays where it is put
      When the property "pixelAligned" of "f" is set to true
      And the method "move" of "root" is called with 5.5
      Then the property "contentX" of "f" is -5.5
      When the method "move" of "root" is called with -500
      Then the property "contentX" of "f" is 500

    Scenario: A view scrolled to where its item once was is scrolled there, and rests on a whole pixel
      When the property "pixelAligned" of "f" is set to true
      And the method "move" of "root" is called with -5.25
      Then the property "contentX" of "f" is 5.25
      When the property "contentX" of "f" is set to 40
      And the property "contentX" of "f" is set to 5.25
      Then the property "contentX" of "f" is 5

    # On Qt both stay as they were until the view is scrolled another way,
    # so a scroll bar shows the wrong place.
    @qt-diverges
    Scenario: What tells how far the view is scrolled follows the content item
      When the method "move" of "root" is called with -40
      Then the property "visibleArea.xPosition" of "f" is within 0.0001 of 0.1333
      When the method "move" of "root" is called with -200
      Then the property "atXEnd" of "f" is true

    Scenario: A script binds the content item's place
      When the method "follow" of "root" is called
      Then the property "contentX" of "f" is 5
      When the property "k" of "root" is set to 6
      Then the property "contentX" of "f" is 6
      When the property "contentX" of "f" is set to 1
      And the property "k" of "root" is set to 7
      Then the property "contentX" of "f" is 1

    Scenario: An animation moves the content item
      When the method "animate" of "root" is called
      And 200 milliseconds pass
      Then the property "contentX" of "f" is 50
      When the property "contentX" of "f" is set to 10
      Then the property "contentItem.x" of "f" is -10

    Scenario: A Binding places the content item, and lets the view keep where it was scrolled to
      When the property "bound" of "root" is set to true
      Then the property "contentX" of "f" is 33
      When the property "contentX" of "f" is set to 5
      Then the property "contentItem.x" of "f" is -5
      When the property "bound" of "root" is set to false
      Then the property "contentX" of "f" is 5
      When the property "contentX" of "f" is set to 6
      Then the property "contentItem.x" of "f" is -6

  Rule: The views that make their rows as they are seen

    Scenario Outline: A <view> shows the rows at the place its content item has
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          function move(y) { view.contentItem.y = y }
          <view> {
            id: view
            objectName: "view"
            width: 100; height: 100
            model: 50
            delegate: Rectangle { implicitWidth: 100; implicitHeight: 20; width: 100; height: 20 }
            contentItem.y: -30
            <more>
          }
        }
        """
      Then the property "contentY" of "view" is 30
      And the property "contentItem.y" of "view" is -30
      When the method "move" of "root" is called with -400
      Then the property "contentY" of "view" is 400
      When the property "contentY" of "view" is set to 60
      Then the property "contentItem.y" of "view" is -60
      And the log has no warnings

      Examples:
        | view      | more           |
        | ListView  |                |
        | GridView  | cellHeight: 20 |
        | TableView |                |

    Scenario: The rows that come into view are made
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int at: -1
          function move() {
            view.contentItem.y = -400
            view.forceLayout()
            at = view.indexAt(1, view.contentY + 1)
          }
          ListView {
            id: view
            width: 100; height: 100
            model: 50
            delegate: Item { width: 100; height: 20 }
          }
        }
        """
      When the method "move" of "root" is called
      Then the property "at" of "root" is 20

    Scenario: A list with a header starts at the header
      Given the QML:
        """qml
        import QtQuick
        ListView {
          objectName: "view"
          width: 100; height: 100
          model: 50
          delegate: Item { width: 100; height: 20 }
          header: Item { width: 9; height: 30 }
          contentItem.y: -30
        }
        """
      Then the property "contentY" of "view" is -30
      And the property "contentItem.y" of "view" is 30
