# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-text.html#contentHeight-prop
#   https://doc.qt.io/qt-6/qml-qtquick-text.html#baselineOffset-prop
#   https://doc.qt.io/qt-6/qml-qtquick-textedit.html#cursorRectangle-prop
# Verified on Qt 6.11.2 (qml6, offscreen).
# LjosEvenTest and LjosTallTest (features/text/fonts, made by
# make-symbols-test.py there) have two symbols and no letter. At 40 pixels a
# line of the first is 40 tall and one of the second 120, 80 of it above the
# baseline. That is more than any font the letters fall back to.

@qt-parity
Feature: Lines in a font without letters
  A line is at least as tall as the font its text asks for, also where the
  characters are set in another font because that one lacks them. An empty
  line has no character to tell the font by and is as tall as the font.

  Rule: Text in one font

    Background:
      Given the font file "LjosEvenTest-Regular.ttf"
      And the font file "LjosTallTest-Regular.ttf"

    Scenario Outline: A <type> with <what> in <font> is <height> tall
      Given the QML:
        """qml
        import QtQuick
        Item {
          property string sym: String.fromCharCode(0xF8F0)
          FontLoader { source: "LjosEvenTest-Regular.ttf" }
          FontLoader { source: "LjosTallTest-Regular.ttf" }
          <type> { objectName: "t"; text: <text>; font { family: "Ljos <font> Test"; pixelSize: 40 } }
        }
        """
      When 100 milliseconds pass
      Then the property "implicitHeight" of "t" is <height>

      Examples:
        | type      | what                     | font | text                | height |
        | Text      | no text                  | Even | ""                  | 40     |
        | Text      | no text                  | Tall | ""                  | 120    |
        | Text      | an empty line in between | Even | sym + "\n\n" + sym | 120    |
        | Text      | an empty line in between | Tall | sym + "\n\n" + sym | 360    |
        | Text      | letters                  | Tall | "abc"               | 120    |
        | Text      | a line of letters        | Tall | sym + "\nabc"       | 240    |
        | TextInput | no text                  | Even | ""                  | 40     |
        | TextInput | no text                  | Tall | ""                  | 120    |
        | TextInput | letters                  | Tall | "abc"               | 120    |
        | TextEdit  | no text                  | Even | ""                  | 40     |
        | TextEdit  | no text                  | Tall | ""                  | 120    |
        | TextEdit  | an empty line in between | Even | sym + "\n\n" + sym | 120    |
        | TextEdit  | letters                  | Tall | "abc"               | 120    |
        | TextEdit  | a line of letters        | Tall | sym + "\nabc"       | 240    |

    Scenario Outline: A <type> is in the font of the loader beside it once both are complete
      Given the QML:
        """qml
        import QtQuick
        Item {
          property string face: "Tall"
          FontLoader { source: <source> }
          <type> { id: t; font { family: "Ljos Tall Test"; pixelSize: 40 } }
          Component.onCompleted: console.info("tall", t.implicitHeight)
        }
        """
      Then the log has an info matching "^tall 120$"

      Examples:
        | type      | source                             |
        | TextInput | "LjosTallTest-Regular.ttf"         |
        | TextInput | "Ljos" + face + "Test-Regular.ttf" |
        | TextEdit  | "LjosTallTest-Regular.ttf"         |
        | TextEdit  | "Ljos" + face + "Test-Regular.ttf" |

    # The objects of a declaration are complete from the last one to the first,
    # so the editor after the loader is complete before it.
    Scenario Outline: A <type> declared <where> a loader is laid out in its font the first time
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string told
          <first>
          <second>
          component Loader: FontLoader { source: "LjosTallTest-Regular.ttf" }
          component Editor: <type> {
            font { family: "Ljos Tall Test"; pixelSize: 40 }
            onImplicitHeightChanged: root.told += "told " + implicitHeight + ", "
            Component.onCompleted: root.told += "complete at " + implicitHeight
          }
        }
        """
      Then the property "told" of "root" is "told 120, complete at 120"

      Examples:
        | type      | where  | first     | second    |
        | TextInput | before | Editor {} | Loader {} |
        | TextInput | after  | Loader {} | Editor {} |
        | TextEdit  | before | Editor {} | Loader {} |
        | TextEdit  | after  | Loader {} | Editor {} |

    Scenario Outline: The letters in a <type> stand on the font's baseline
      Given the QML:
        """qml
        import QtQuick
        Item {
          FontLoader { source: "LjosTallTest-Regular.ttf" }
          <type> { objectName: "t"; text: "abc"; font { family: "Ljos Tall Test"; pixelSize: 40 } }
        }
        """
      When 100 milliseconds pass
      Then the property "baselineOffset" of "t" is 80

      Examples:
        | type      |
        | Text      |
        | TextInput |
        | TextEdit  |

    @api-QtQuick.TextEdit.cursorRectangle
    Scenario: The cursor is as tall as the line, also where no character is
      Given the QML:
        """qml
        import QtQuick
        Item {
          FontLoader { source: "LjosTallTest-Regular.ttf" }
          TextEdit { objectName: "t"; text: "abc\n"; font { family: "Ljos Tall Test"; pixelSize: 40 } }
        }
        """
      When 100 milliseconds pass
      Then the property "cursorRectangle.height" of "t" is 120
      When the property "cursorPosition" of "t" is set to 4
      Then the property "cursorRectangle.y" of "t" is 120
      And the property "cursorRectangle.height" of "t" is 120

    Scenario Outline: A line that is <how> is as tall as one that is not
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property real perLine: t.contentHeight / t.lineCount
          FontLoader { source: "LjosTallTest-Regular.ttf" }
          Text {
            id: t
            width: 120; text: "some words of text"; <setting>
            font { family: "Ljos Tall Test"; pixelSize: 40 }
          }
        }
        """
      When 100 milliseconds pass
      Then the property "perLine" of "root" is 120

      Examples:
        | how       | setting                                                         |
        | wrapped   | wrapMode: Text.WordWrap                                         |
        | elided    | elide: Text.ElideRight                                          |
        | justified | wrapMode: Text.WordWrap; horizontalAlignment: Text.AlignJustify |

  Rule: A part of a rich text in such a font

    Background:
      Given the font file "LjosTallTest-Regular.ttf"

    Scenario Outline: The line of a <type> is as tall as the font the part asks for
      Given the QML:
        """qml
        import QtQuick
        Item {
          FontLoader { source: "LjosTallTest-Regular.ttf" }
          <type> {
            objectName: "t"
            textFormat: <type>.RichText
            text: "<markup>"
            font.pixelSize: 40
          }
        }
        """
      When 100 milliseconds pass
      Then the property "implicitHeight" of "t" is 120
      And the property "baselineOffset" of "t" is 80

      Examples:
        | type     | markup                                             |
        | Text     | a<span style='font-family:Ljos Tall Test'>b</span> |
        | TextEdit | a<span style='font-family:Ljos Tall Test'>b</span> |
