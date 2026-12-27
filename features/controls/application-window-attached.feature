# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-applicationwindow.html (attached properties)
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
@api-QtQuick.Controls.ApplicationWindow.window @api-QtQuick.Controls.ApplicationWindow.contentItem
@api-QtQuick.Controls.ApplicationWindow.header @api-QtQuick.Controls.ApplicationWindow.footer
@api-QtQuick.Controls.ApplicationWindow.menuBar
Feature: What an ApplicationWindow attaches to what is in it
  An item finds the application window it is in, and the bars and the content of that window,
  through ApplicationWindow's attached properties. A plain window has none of them, so an item in
  one, or in no window, reads null.

  Rule: The window an item is in

    Scenario Outline: <what> reads <seen>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        ApplicationWindow {
          id: win
          objectName: "win"
          width: 300; height: 200
          visible: true
          property string seen: ""
          function named(o) { return o === null ? "null" : o === win.contentItem ? "content" : o.objectName }
          function look() {
            <first>
            const a = <asked>.ApplicationWindow
            seen = [a.window, a.contentItem, a.menuBar, a.header, a.footer].map(named).join(" ")
          }
          menuBar: MenuBar { objectName: "menus" }
          header: ToolBar { objectName: "head"; Item { id: inHeader } }
          footer: ToolBar { objectName: "foot" }
          Item { id: inContent }
          Popup { id: pop; visible: true; Item { id: inPopup } }
          Window { id: plain; visible: true; Item { id: inPlain } }
          QtObject { id: thing }
        }
        """
      When the method "look" of "win" is called
      Then the property "seen" of "win" is "<seen>"

      Examples:
        | what                                    | asked           | first                                | seen                        |
        | An item of the content                  | inContent       |                                      | win content menus head foot |
        | An item of the header                   | inHeader        |                                      | win content menus head foot |
        | A popup                                 | pop             |                                      | win content menus head foot |
        | An item of a popup                      | inPopup         |                                      | win content menus head foot |
        | The content item                        | win.contentItem |                                      | win content menus head foot |
        | The window itself                       | win             |                                      | null null null null null    |
        | An item of a plain window in it         | inPlain         |                                      | null null null null null    |
        | The plain window                        | plain           |                                      | null null null null null    |
        | An object that is no item               | thing           |                                      | null null null null null    |
        | An item once the header is gone         | inContent       | header = null                        | win content menus null foot |
        | An item once it moved to a plain window | inContent       | inContent.parent = plain.contentItem | null null null null null    |

  @api-QtQuick.Controls.ApplicationWindow.activeFocusControl
  Rule: The control that has the active focus

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        ApplicationWindow {
          objectName: "win"
          width: 300; height: 200
          visible: true
          Component.onCompleted: requestActivate()
          readonly property string own: activeFocusControl ? activeFocusControl.objectName : "null"
          readonly property string attached: inContent.control
          Item {
            id: inContent
            property string control: ApplicationWindow.activeFocusControl ? ApplicationWindow.activeFocusControl.objectName : "null"
          }
          TextField { objectName: "field" }
          SpinBox { id: spin; objectName: "spin"; editable: true }
          Pane { objectName: "pane"; Item { objectName: "deep" } }
          TextInput { objectName: "bare" }
          Label { objectName: "label" }
          function focusInput() { spin.contentItem.forceActiveFocus() }
        }
        """
      When 100 milliseconds pass

    Scenario: Nothing has it at first
      Then the property "own" of "win" is "null"
      And the property "attached" of "win" is "null"

    Scenario Outline: With the focus on <what> it is <control>
      When the method "forceActiveFocus" of "<focused>" is called
      And 100 milliseconds pass
      Then the property "own" of "win" is "<control>"
      And the property "attached" of "win" is "<control>"

      Examples:
        | what                     | focused | control |
        | a control             | field   | field   |
        | an item in a control  | deep    | pane    |
        | an item in no control | bare    | null    |
        | a label               | label   | null    |

    Scenario: With the focus on a part of a control it is the control
      When the method "focusInput" of "win" is called
      And 100 milliseconds pass
      Then the property "own" of "win" is "spin"
      And the property "attached" of "win" is "spin"
