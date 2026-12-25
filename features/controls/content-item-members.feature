# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-control.html#contentItem-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#contentItem-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-scrollview.html
#   https://doc.qt.io/qt-6/qml-qtquick-window.html#contentItem-prop
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: What is given through a control's contentItem
  A control that holds other items has a content item of its own when
  nobody gives it one. A file may give that item values, bindings and
  children, although the control is not complete yet.

  Rule: The control's own content item takes them

    Scenario Outline: A value and a binding given through the contentItem of a <control>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          property int k: 3
          property var shown: [control.contentItem.z, control.contentItem.objectName,
            Math.round(control.contentItem.opacity * 10), child.parent === control.contentItem]
          <control> {
            id: control
            contentItem.z: 2
            contentItem.objectName: "mine"
            contentItem.opacity: root.k / 10
            Item { id: child }
          }
        }
        """
      Then the property "shown" of "root" is [2, "mine", 3, true]
      When the property "k" of "root" is set to 7
      Then the property "shown" of "root" is [2, "mine", 7, true]
      And the log has no warnings

      Examples:
        | control  |
        | Pane     |
        | Page     |
        | Frame    |
        | GroupBox |
        | ToolBar  |
        | Popup    |
        | Dialog   |
        | Drawer   |

    Scenario Outline: A <window> takes them too
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property var shown: [window.contentItem.z, child.parent === window.contentItem]
          <window> {
            id: window
            contentItem.z: 2
            Item { id: child }
          }
        }
        """
      Then the property "shown" of "root" is [2, true]
      And the log has no warnings

      Examples:
        | window            |
        | Window            |
        | ApplicationWindow |

    Scenario: A content item given where the control is used takes the place of the control's own
      Given the file "Raised.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Pane { contentItem.z: 2 }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property var shown: [pane.contentItem === own, own.z, child.parent === own]
          Raised {
            id: pane
            contentItem: Item { id: own }
            Item { id: child }
          }
        }
        """
      Then the property "shown" of "root" is [true, 0, true]
      And the log has no warnings

  Rule: A ScrollView scrolls the Flickable that is declared in it

    Scenario Outline: What is given through contentItem is the declared view's, <where> it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property var shown: [scroll.contentItem === list, list.z]
          ScrollView {
            id: scroll
            width: 90; height: 90
            <before>
            ListView { id: list }
            <after>
          }
        }
        """
      Then the property "shown" of "root" is [true, 2]
      And the log has no warnings

      Examples:
        | where         | before           | after            |
        | written above | contentItem.z: 2 |                  |
        | written below |                  | contentItem.z: 2 |

    Scenario: Around any other item it is the Flickable the ScrollView makes
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property var shown: [scroll.contentItem.z, scroll.contentItem.contentWidth,
            scroll.contentItem.contentHeight, child.parent === scroll.contentItem.contentItem]
          ScrollView {
            id: scroll
            width: 90; height: 90
            contentItem.z: 2
            Item { id: child; implicitWidth: 300; implicitHeight: 200 }
          }
        }
        """
      Then the property "shown" of "root" is [2, 300, 200, true]
      And the log has no warnings

  Rule: Children go through a default property to the content item

    Scenario Outline: A file around a <control> passes its children on
      Given the file "Around.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          readonly property Item inside: control.contentItem
          readonly property int listed: control.contentChildren.length
          default property alias content: control.contentItem.data
          <control> { id: control; width: 50; height: 50 }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property var shown: [one.parent === around.inside, two.parent === around.inside,
            around.inside.children[0] === one, around.listed]
          Around {
            id: around
            Item { id: one }
            Item { id: two }
          }
        }
        """
      Then the property "shown" of "root" is [true, true, true, 2]
      And the log has no warnings

      Examples:
        | control |
        | Page    |
        | Popup   |
