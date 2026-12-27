# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-layouts-stacklayout.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: StackLayout
  A StackLayout shows one of its children at a time, at the layout's size.

  Rule: One page at a time

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          StackLayout {
            objectName: "stack"
            width: 200; height: 100
            Item { objectName: "a"; implicitWidth: 40; implicitHeight: 10 }
            Item { objectName: "b"; implicitWidth: 60; implicitHeight: 30 }
            Item { objectName: "c"; implicitWidth: 20; implicitHeight: 50; Layout.fillWidth: false }
          }
          StackLayout { objectName: "empty" }
        }
        """
      When 100 milliseconds pass

    Scenario: The first child is shown and the others are hidden
      Then the property "currentIndex" of "stack" is 0
      And the property "count" of "stack" is 3
      And the property "visible" of "a" is true
      And the property "visible" of "b" is false
      And the property "visible" of "c" is false

    Scenario: The shown child gets the layout's size
      Then the property "width" of "a" is 200
      And the property "height" of "a" is 100

    Scenario: Changing the current index shows another child
      When the property "currentIndex" of "stack" is set to 1
      And 100 milliseconds pass
      Then the property "visible" of "a" is false
      And the property "visible" of "b" is true
      And the property "width" of "b" is 200
      And the property "height" of "b" is 100

    Scenario: A child told not to fill keeps its preferred width
      When the property "currentIndex" of "stack" is set to 2
      And 100 milliseconds pass
      Then the property "visible" of "c" is true
      And the property "width" of "c" is 20
      And the property "height" of "c" is 100

    Scenario: The layout prefers the size of its largest child
      Then the property "implicitWidth" of "stack" is 60
      And the property "implicitHeight" of "stack" is 50

    Scenario: An index with no child hides them all
      When the property "currentIndex" of "stack" is set to 7
      And 100 milliseconds pass
      Then the property "currentIndex" of "stack" is 7
      And the property "visible" of "a" is false
      And the property "visible" of "b" is false
      And the property "visible" of "c" is false

    Scenario: An empty StackLayout has no current child
      Then the property "currentIndex" of "empty" is -1
      And the property "count" of "empty" is 0

  Rule: A window is no page

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          StackLayout {
            objectName: "stack"
            width: 200; height: 100
            Window { objectName: "hidden"; width: 90; height: 80 }
            Window { objectName: "shown"; visible: true; width: 90; height: 80 }
            Item { objectName: "page"; implicitWidth: 40; implicitHeight: 10 }
          }
        }
        """
      When 100 milliseconds pass

    Scenario: The windows declared in it are not counted
      Then the property "count" of "stack" is 1
      And the property "visible" of "page" is true
      And the property "implicitWidth" of "stack" is 40

    @api-QtQuick.Window.visible
    Scenario: The windows declared in it go by their own say
      Then the property "visible" of "hidden" is false
      And the property "visible" of "shown" is true
      And the property "width" of "shown" is 90

  Rule: A page's margins grow it and do not move it
    Unlike the other layouts, a StackLayout adds a page's Layout margins to
    the page's own size, leaves it in the corner and ignores its
    Layout.alignment.

    Background:
      Given the file "Page.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        StackLayout { width: 50; height: 50 }
        """
      And the file "Fixed.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          Page {
            Item {
              objectName: "aligned"
              width: 10; height: 10
              Layout.topMargin: 3; Layout.leftMargin: 7
              Layout.fillWidth: false; Layout.fillHeight: false
              Layout.alignment: Qt.AlignHCenter | Qt.AlignBottom
            }
          }
          Page {
            Item {
              objectName: "fractional"
              width: 10; height: 10
              Layout.topMargin: 0.3; Layout.leftMargin: 0.7
              Layout.fillWidth: false; Layout.fillHeight: false
            }
          }
        }
        """
      And the file "Hinted.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          Page { Item { objectName: "filling"; Layout.margins: 4 } }
          Page {
            Item {
              objectName: "large"
              implicitWidth: 80; implicitHeight: 80; Layout.margins: 4
              Layout.fillWidth: false; Layout.fillHeight: false
            }
          }
          Page {
            Item { objectName: "capped"; Layout.maximumWidth: 20; Layout.maximumHeight: 20; Layout.margins: 4 }
          }
          Page {
            Item { objectName: "smallest"; Layout.minimumWidth: 60; Layout.minimumHeight: 60; Layout.margins: 4 }
          }
          Page {
            Item { objectName: "half"; Layout.preferredWidth: 20; Layout.fillHeight: false; Layout.margins: 2.5 }
          }
        }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          width: 300; height: 300
          Fixed {}
          Hinted {}
          StackLayout {
            objectName: "implicit"
            Item { implicitWidth: 10; implicitHeight: 20; Layout.margins: 3; Layout.rightMargin: 5 }
          }
          RowLayout {
            width: 5; height: 4; spacing: 0
            StackLayout {
              objectName: "squeezed"
              Layout.fillHeight: true
              Item {
                implicitWidth: 10; implicitHeight: 20
                Layout.minimumWidth: 4; Layout.minimumHeight: 2
                Layout.margins: 3; Layout.rightMargin: 5
              }
            }
          }
        }
        """
      When 100 milliseconds pass

    Scenario Outline: A page sits in the corner, its margins added to its size
      Then the property "x" of "<page>" is 0
      And the property "y" of "<page>" is 0
      And the property "width" of "<page>" is <width>
      And the property "height" of "<page>" is <height>

      Examples:
        | page       | width | height |
        | aligned    | 17    | 13     |
        | fractional | 10.7  | 10.3   |
        | filling    | 50    | 50     |
        | large      | 88    | 88     |
        | capped     | 28    | 28     |
        | smallest   | 68    | 68     |
        | half       | 50    | 5      |

    Scenario: The layout's preferred size counts its pages' margins
      Then the property "implicitWidth" of "implicit" is 18
      And the property "implicitHeight" of "implicit" is 26

    Scenario: The layout's minimum size counts its pages' margins
      Then the property "width" of "squeezed" is 12
      And the property "height" of "squeezed" is 8

  @api-QtQuick.Layouts.StackLayout.index @api-QtQuick.Layouts.StackLayout.isCurrentItem
  @api-QtQuick.Layouts.StackLayout.layout
  Rule: What it attaches to its pages

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          id: root; objectName: "root"
          property string seen: ""
          function look() {
            seen = [a, b, deep, rows.itemAt(0), rows.itemAt(1)].map(o => o
              ? o.StackLayout.index + (o.StackLayout.isCurrentItem ? "*" : "") + (o.StackLayout.layout === stack ? "" : "?")
              : "gone").join(" ")
          }
          function secondOut() { b.parent = root; look() }
          StackLayout {
            id: stack; objectName: "stack"
            width: 200; height: 100
            currentIndex: 1
            Item {
              id: a; objectName: "a"
              property int changes: 0
              StackLayout.onIsCurrentItemChanged: ++changes
              Item { id: deep }
            }
            Item { id: b }
            Repeater { id: rows; model: 2; Item { } }
          }
        }
        """
      When 100 milliseconds pass

    Scenario: A page knows its place, whether it is shown, and its layout; an item in a page has none
      When the method "look" of "root" is called
      Then the property "seen" of "root" is "0 1* -1? 2 3"

    Scenario: Another page is the current one
      When the property "currentIndex" of "stack" is set to 0
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "0* 1 -1? 2 3"
      And the property "changes" of "a" is 1

    Scenario: A page that is taken out is none, and those after it move up
      When the method "secondOut" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "0 -1? -1? 1* 2"
