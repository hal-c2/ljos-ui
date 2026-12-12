# Sources:
#   https://doc.qt.io/qt-6/qfont.html#details
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menuitem.html
# Qt has no fonts of its own: it draws these characters in whatever font of
# the machine has them, so what it draws is the machine's, not something
# the oracle can be held to. The runner reads no system fonts, as `ljos
# render` without --system-fonts and an application shipped without them,
# so what is drawn here comes from the fonts Ljós bundles alone.
# Ljos Symbols (crates/ljos_text/fonts, made by scripts/symbols-font.py)
# holds the key, mark and triangle symbols Liberation Sans lacks, cut from
# Noto Sans Symbols, Symbols 2 and Math; the widths below are its advances
# at 20 pixels, in the 64ths of a pixel the shaper works in. A box is
# Liberation Sans's, 15 pixels wide.

Feature: The symbols a command writes, with no system fonts
  A menu's shortcut column and a toolbar write ⌘, ⌥, ⇧, ⌫, ✓, ▾ and their
  kind. With only the bundled fonts they are drawn, not as boxes, and a
  line with one in it is no taller than a line without.

  @ljos-only
  Scenario Outline: A key, mark or triangle symbol is set in the bundled symbols face
    Given the QML:
      """qml
      import QtQuick
      Text { objectName: "symbol"; text: String.fromCodePoint(<code>); font.pixelSize: 20 }
      """
    When 100 milliseconds pass
    Then the property "contentWidth" of "symbol" is <width>

    Examples:
      | code   | width     |
      | 0x2318 | 16.265625 |
      | 0x2315 | 12.671875 |
      | 0x21E5 | 20.234375 |
      | 0x21E4 | 20.234375 |
      | 0x2325 | 17.75     |
      | 0x21E7 | 13.234375 |
      | 0x2303 | 10.234375 |
      | 0x23CE | 14.96875  |
      | 0x232B | 23.9375   |
      | 0x238B | 15.46875  |
      | 0x2713 | 16.578125 |
      | 0x2715 | 17.265625 |
      | 0x25BE | 7.390625  |

  @ljos-only
  Scenario: A shortcut's symbol makes its line no taller
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property bool same: plain.contentHeight === shortcut.contentHeight
        Text { id: plain; text: "Save S"; font.pixelSize: 20 }
        Text { id: shortcut; text: "Save ⌘S ⇧⌥⎋ ✓ ▾"; font.pixelSize: 20 }
      }
      """
    When 100 milliseconds pass
    Then the property "same" of "root" is true
