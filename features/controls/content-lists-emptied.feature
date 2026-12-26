# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-applicationwindow.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-dialogbuttonbox.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-container.html
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: What a script takes out of the content of a window or a button box leaves it
  The items of a list of content are children of the content item. Taken out
  of the list they are the children of nothing, and are shown no more.

  Rule: The contentData of an ApplicationWindow

    @api-QtQuick.Controls.ApplicationWindow.contentData
    Scenario Outline: <edit> leaves <left> in the window
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        ApplicationWindow {
          id: win
          objectName: "win"
          property string seen
          Item { id: a }
          Item { id: b }
          function parents() { return (a.parent === contentItem) + " " + (b.parent === contentItem) }
          function edit() {
            const l = win.contentData
            <edit>
            seen = l.length + " " + contentItem.children.length + " " + parents()
          }
        }
        """
      When the method "edit" of "win" is called
      Then the property "seen" of "win" is "<seen>"
      And the log has no warnings

      Examples:
        | edit                    | left     | seen            |
        | l.length = 0            | nothing  | 0 0 false false |
        | win.contentData = []    | nothing  | 0 0 false false |
        | l.length = 1            | one item | 1 1 true false  |
        | l.pop()                 | one item | 1 1 true false  |
        | l.length = 0; l.push(a) | one item | 1 1 true false  |

    @api-QtQuick.Controls.ApplicationWindow.contentData
    Scenario: An item that was moved out of the window before stays where it is
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        ApplicationWindow {
          id: win
          objectName: "win"
          property string seen
          Item { id: a }
          Item { id: other; parent: null }
          function edit() {
            a.parent = other
            win.contentData.length = 0
            seen = win.contentData.length + " " + (a.parent === other)
          }
        }
        """
      When the method "edit" of "win" is called
      Then the property "seen" of "win" is "0 true"

  Rule: The lists of a DialogButtonBox

    Background:
      Given the file "Box.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        DialogButtonBox {
          id: box
          buttonLayout: DialogButtonBox.WinLayout
          property string seen
          Button { id: a; text: "a"; DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole }
          Button { id: b; text: "b"; DialogButtonBox.buttonRole: DialogButtonBox.RejectRole }
          function show() {
            const lists = contentData.length + " " + contentChildren.length + " " + count
            seen = lists + " " + (a.parent !== null) + " " + (b.parent !== null)
          }
        }
        """

    @api-QtQuick.Controls.Container.contentChildren
    Scenario Outline: <edit> takes the buttons out of the box
      Given the QML:
        """qml
        import QtQuick
        Box {
          objectName: "box"
          function edit() { <edit>; show() }
        }
        """
      When the method "edit" of "box" is called
      Then the property "seen" of "box" is "<seen>"
      And the property "count" of "box" is <count>
      And the log has no warnings

      Examples:
        | edit                       | seen              | count |
        | contentChildren.length = 0 | 0 0 0 false false | 0     |
        | contentChildren = []       | 0 0 0 false false | 0     |
        | contentChildren.length = 1 | 1 1 1 true false  | 1     |
        | contentChildren.pop()      | 1 1 1 true false  | 1     |

    # Qt has two lists here, and only the one of the children holds them.
    @api-QtQuick.Controls.Container.contentData
    Scenario Outline: <edit> empties that list, and the buttons stay in the box
      Given the QML:
        """qml
        import QtQuick
        Box {
          objectName: "box"
          function edit() { <edit>; show() }
        }
        """
      When the method "edit" of "box" is called
      Then the property "seen" of "box" is "0 2 2 true true"

      Examples:
        | edit                   |
        | contentData.length = 0 |
        | contentData = []       |

    @api-QtQuick.Controls.DialogButtonBox.accepted
    Scenario: A button that was taken out tells the box nothing when it is clicked
      Given the QML:
        """qml
        import QtQuick
        Box {
          objectName: "box"
          property int accepts
          onAccepted: accepts += 1
          function edit() {
            const button = contentChildren[0]
            button.clicked()
            contentChildren.length = 0
            button.clicked()
          }
        }
        """
      When the method "edit" of "box" is called
      Then the property "accepts" of "box" is 1
