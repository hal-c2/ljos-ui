# Sources:
#   docs/DIALECT.md §4.16 (Ljós's own style)
#   https://doc.qt.io/qt-6/qml-qtquick-controls-control.html#font-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#font-prop

@ljos-only
Feature: The font of Ljós's own style
  Ljós's style gives its controls a font of its own: the theme's type size,
  smaller for a tool tip, a tab and a calendar's headings, and a medium
  weight for a button. That font is the style's, not the author's: what an
  author sets on a control, a pane or a popup reaches the controls and
  labels inside, the way it does in Qt's styles, and what one of them sets
  itself stays.

  Rule: The style's own font

    Background:
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
            objectName: "root"
            width: 400; height: 300
            function grow() { Theme.fontSize = 16 }
            Column {
                Label { objectName: "label"; text: "Label" }
                Button { objectName: "button"; text: "Button" }
                ToolTip { objectName: "tip"; text: "Tip" }
                TabButton { objectName: "tab"; text: "Tab" }
                Text { objectName: "plain"; text: "Plain" }
            }
        }
        """

    Scenario Outline: A control nobody gave a font has the style's
      Then the property "<property>" of "<object>" is <value>

      Examples:
        | object | property       | value |
        | label  | font.pixelSize | 13    |
        | label  | font.weight    | 400   |
        | button | font.pixelSize | 13    |
        | button | font.weight    | 500   |
        | tip    | font.pixelSize | 12    |
        | tab    | font.pixelSize | 12    |

    Scenario: A new type size for the theme reaches every control
      When the method "grow" of "root" is called
      Then the property "font.pixelSize" of "label" is 16
      And the property "font.pixelSize" of "button" is 16
      And the property "font.weight" of "button" is 500

  Rule: A pane's font reaches what is inside

    Background:
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
            objectName: "root"
            width: 400; height: 400
            function grow() { Theme.fontSize = 16 }
            Pane {
                font.pixelSize: 20
                Column {
                    Label { objectName: "inPane"; text: "In a pane" }
                    Button { objectName: "buttonInPane"; text: "B" }
                }
            }
        }
        """

    Scenario: A label and a button in a pane take its size, the button its weight too
      Then the property "font.pixelSize" of "inPane" is 20
      And the property "font.pixelSize" of "buttonInPane" is 20
      And the property "font.weight" of "buttonInPane" is 500

    Scenario: A new type size for the theme leaves what is in a sized pane
      When the method "grow" of "root" is called
      Then the property "font.pixelSize" of "inPane" is 20

  Rule: A popup's font reaches what it holds

    Background:
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
            objectName: "root"
            width: 400; height: 400
            function grow() { Theme.fontSize = 16 }
            Popup {
                objectName: "popup"; visible: true; font.pixelSize: 30
                contentItem: Column {
                    Label { objectName: "l"; text: "Hi" }
                    Button { objectName: "b"; text: "B" }
                    Label { objectName: "own"; text: "Own"; font.pixelSize: 12 }
                }
            }
            Dialog {
                objectName: "dialog"; visible: true; font.pixelSize: 24
                contentItem: Label { objectName: "dl"; text: "In a dialog" }
            }
            Menu { visible: true; font.pixelSize: 22; MenuItem { objectName: "mi"; text: "Open" } }
        }
        """

    Scenario Outline: What a popup, a dialog or a menu holds takes its font
      Then the property "<property>" of "<object>" is <value>

      Examples:
        | object | property       | value |
        | l      | font.pixelSize | 30    |
        | b      | font.pixelSize | 30    |
        | b      | font.weight    | 500   |
        | dl     | font.pixelSize | 24    |
        | mi     | font.pixelSize | 22    |

    Scenario: An attribute a child sets itself wins
      Then the property "font.pixelSize" of "own" is 12

    Scenario: A later change to the popup's font reaches what it holds
      When the property "font.pixelSize" of "popup" is set to 40
      And the property "font.pixelSize" of "dialog" is set to 18
      Then the property "font.pixelSize" of "l" is 40
      And the property "font.pixelSize" of "b" is 40
      And the property "font.pixelSize" of "own" is 12
      And the property "font.pixelSize" of "dl" is 18

    Scenario: A new type size for the theme leaves what an author sized
      When the method "grow" of "root" is called
      Then the property "font.pixelSize" of "l" is 30
      And the property "font.pixelSize" of "own" is 12
