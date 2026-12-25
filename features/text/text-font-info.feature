# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-text.html#fontInfo-prop
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1705

@qt-parity @api-QtQuick.Text.fontInfo
Feature: The font a Text is set in
  A Text's fontInfo tells the family, the style and the size its text is set at,
  which need not be those its font asks for.

  Rule: What it tells

    Scenario Outline: <member> of a Text is <value>
      Given the font file "LjosAlternateTest-Regular.ttf"
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          FontLoader { id: loader; source: "LjosAlternateTest-Regular.ttf" }
          property string got: String(text.fontInfo.<member>)
          Text {
            id: text; text: "A"
            font { family: loader.name; pixelSize: 20; weight: Font.Bold; italic: true }
          }
        }
        """
      When 100 milliseconds pass
      Then the property "got" of "root" is "<value>"

      Examples:
        | member    | value               |
        | family    | Ljos Alternate Test |
        | styleName | Regular             |
        | bold      | true                |
        | weight    | 700                 |
        | italic    | true                |
        | pixelSize | 20                  |
        | pointSize | 15                  |

    Scenario: A Text made smaller to fit tells the size it is set at
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property bool shrunk: fits.fontInfo.pixelSize < 40 && fits.fontInfo.pixelSize >= 5
          property bool asked: fits.font.pixelSize === 40
          Text {
            id: fits; text: "a long line of text"
            width: 100; height: 40
            fontSizeMode: Text.Fit; minimumPixelSize: 5; font.pixelSize: 40
          }
        }
        """
      When 100 milliseconds pass
      Then the property "shrunk" of "root" is true
      And the property "asked" of "root" is true

    Scenario: A family there is none of tells the one shown instead
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property bool other: text.fontInfo.family !== "No Such Family" && text.fontInfo.family !== ""
          Text { id: text; text: "A"; font.family: "No Such Family" }
        }
        """
      When 100 milliseconds pass
      Then the property "other" of "root" is true

  Rule: What it is

    Scenario: It is an object of its seven values, made for each reading
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string keys
          property string got
          Text { id: text; text: "A" }
          Component.onCompleted: {
            keys = Object.keys(text.fontInfo).sort().join()
            got = [text.fontInfo, Qt.isQtObject(text.fontInfo), text.fontInfo === text.fontInfo].join()
          }
        }
        """
      Then the property "keys" of "root" is "bold,family,italic,pixelSize,pointSize,styleName,weight"
      And the property "got" of "root" is "[object Object],false,false"

    Scenario: It cannot be given
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          Text { id: text; text: "A"; font.pixelSize: 20 }
          Component.onCompleted: {
            text.fontInfo.pixelSize = 7
            try { text.fontInfo = null } catch (e) { got = e.message.replace(/"/g, "'") }
            got += " " + text.fontInfo.pixelSize
          }
        }
        """
      Then the property "got" of "root" is "Cannot assign to read-only property 'fontInfo' 20"

    Scenario Outline: A <type> <has> it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property bool got: "fontInfo" in it
          <type> { id: it }
        }
        """
      Then the property "got" of "root" is <answer>

      Examples:
        | type      | has           | answer |
        | Text      | has           | true   |
        | Label     | has           | true   |
        | TextInput | does not have | false  |
        | TextEdit  | does not have | false  |

  Rule: Its changes

    Scenario: A binding follows the font
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int size: text.fontInfo.pixelSize
          property bool bold: text.fontInfo.bold
          Text { id: text; text: "A"; font.pixelSize: 20 }
          function change() { text.font.pixelSize = 30; text.font.bold = true }
        }
        """
      When the method "change" of "root" is called
      And 100 milliseconds pass
      Then the property "size" of "root" is 30
      And the property "bold" of "root" is true

    Scenario: A handler is told of a change of the font
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int told
          Text { id: text; text: "A"; font.pixelSize: 20; onFontInfoChanged: root.told = fontInfo.pixelSize }
          id: root
          function change() { text.font.pixelSize = 30 }
        }
        """
      When 100 milliseconds pass
      And the method "change" of "root" is called
      And 100 milliseconds pass
      Then the property "told" of "root" is 30
