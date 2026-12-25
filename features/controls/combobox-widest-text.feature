# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html#implicitContentWidthPolicy-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-control.html#implicitContentWidth-prop
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1833

@qt-parity @api-QtQuick.Controls.ComboBox.implicitContentWidthPolicy
Feature: A ComboBox as wide as its widest row
  The field in a combo box scrolls, so a long row does not widen the box.
  With implicitContentWidthPolicy it does: implicitContentWidth is what a
  TextInput needs for the widest row, with the field's padding. WidestText
  measures again when rows come, go or move, WidestTextWhenCompleted only
  once. Which row it is wide enough for is told here by measuring the texts
  in a TextInput with the field's font.

  Rule: The widest row counts from the start

    Scenario Outline: <policy> in the <style> style
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.<style>
        Item {
          objectName: "root"
          property bool atOnce
          property bool roomForPadding
          TextInput { id: like; font: box.contentItem.font; text: "a row that is the longest here" }
          ComboBox {
            id: box
            implicitContentWidthPolicy: ComboBox.<policy>
            model: ["x", "a row that is the longest here", "a row"]
          }
          Component.onCompleted: {
            const field = box.contentItem
            atOnce = box.implicitContentWidth
              === like.implicitWidth + field.leftPadding + field.rightPadding
            roomForPadding = box.implicitWidth
              === box.implicitContentWidth + box.leftPadding + box.rightPadding
          }
        }
        """
      Then the property "atOnce" of "root" is true
      And the property "roomForPadding" of "root" is true

      Examples:
        | style  | policy                  |
        | Basic  | WidestText              |
        | Basic  | WidestTextWhenCompleted |
        | Fusion | WidestText              |
        | Fusion | WidestTextWhenCompleted |

    Scenario Outline: Without it a long row leaves the box as it is (<style>)
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.<style>
        Item {
          ComboBox { objectName: "none" }
          ComboBox { objectName: "box"; model: ["a row that is longer than any box is wide by itself"] }
        }
        """
      Then the property "implicitContentWidth" of "box" is 0
      And the property "implicitWidth" of "box" is <width>
      And the property "implicitWidth" of "none" is <width>

      Examples:
        | style  | width |
        | Basic  | 140   |
        | Fusion | 120   |

    Scenario Outline: A row is measured as the field would show it (<case>)
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property bool same
          TextInput { id: like; font: box.contentItem.font; text: <shown> }
          ComboBox {
            id: box
            implicitContentWidthPolicy: ComboBox.WidestText
            model: <model>
            <set>
          }
          Component.onCompleted: same = box.implicitContentWidth === like.implicitWidth + 13
        }
        """
      Then the property "same" of "root" is true

      Examples:
        | case               | model                          | shown               | set                                       |
        | markup is text     | ["<b>bold</b> row"]            | "<b>bold</b> row"   |                                           |
        | two lines are one  | ["one\ntwo three"]             | "one\ntwo three"    |                                           |
        | a number of rows   | 1000                           | "999"               |                                           |
        | a role             | [{ t: "a row" }, { t: "i" }]   | "a row"             | textRole: "t"                             |
        | no such role       | ["a row"]                      | ""                  | textRole: "t"                             |
        | capitals           | ["a row"]                      | "a row"             | font.capitalization: Font.AllUppercase    |
        | letters far apart  | ["a row"]                      | "a row"             | font.letterSpacing: 5                     |
        | a large font       | ["a row"]                      | "a row"             | font.pixelSize: 40                        |
        | another text shown | ["a row"]                      | "a row"             | displayText: "a text that is much longer" |
        | one to type in     | ["a row"]                      | "a row"             | editable: true                            |
        | right to left      | ["a row"]                      | "a row"             | LayoutMirroring.enabled: true             |
        | an empty text      | [""]                           | ""                  |                                           |

  Rule: WidestText follows the rows, WidestTextWhenCompleted does not

    Scenario Outline: After <change>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string follows
          property string keeps
          TextInput { id: like; font: always.contentItem.font }
          function fits(box) {
            for (const text of ["i", "a row", "a longer row", "the longest row of all"]) {
              like.text = text
              if (box.implicitContentWidth === like.implicitWidth + 13) return text
            }
            return box.implicitContentWidth
          }
          ListModel { id: rows; ListElement { a: "a row"; b: "a longer row" } ListElement { a: "i"; b: "i" } }
          ComboBox { id: always; implicitContentWidthPolicy: ComboBox.WidestText; textRole: "a"; model: rows }
          ComboBox { id: once; implicitContentWidthPolicy: ComboBox.WidestTextWhenCompleted; textRole: "a"; model: rows }
          Component.onCompleted: {
            <change>
            follows = fits(always)
            keeps = fits(once)
          }
        }
        """
      Then the property "follows" of "root" is "<follows>"
      And the property "keeps" of "root" is "a row"

      Examples: Rows that come and go
        | change                                                               | follows                |
        | rows.append({ a: "a longer row", b: "" })                            | a longer row           |
        | rows.insert(0, { a: "a longer row", b: "" })                         | a longer row           |
        | rows.remove(0)                                                       | i                      |
        | rows.clear()                                                         | 0                      |
        | always.model = once.model = [{ a: "the longest row of all" }, 1]     | the longest row of all |
        | always.model = once.model = [{ a: "a longer row" }, { a: "i" }]      | a longer row           |
        | always.model = once.model = []                                       | 0                      |
        | always.model = once.model = undefined                                | 0                      |

      # A changed text is measured with the next row that comes, goes or moves.
      Examples: Texts that change
        | change                                                               | follows                |
        | rows.setProperty(1, "a", "a longer row")                             | a row                  |
        | rows.set(1, { a: "a longer row" })                                   | a row                  |
        | rows.setProperty(1, "a", "a longer row"); rows.move(0, 1, 1)         | a longer row           |
        | rows.setProperty(1, "a", "a longer row"); rows.append({ a: "", b: "" }) | a longer row        |
        | always.textRole = once.textRole = "b"                                | a row                  |
        | always.textRole = once.textRole = "b"; rows.remove(1)                | a longer row           |

    Scenario: WidestTextWhenCompleted waits for the first rows
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property var widths: []
          property bool first
          TextInput { id: like; font: box.contentItem.font; text: "a row" }
          ComboBox { id: box; implicitContentWidthPolicy: ComboBox.WidestTextWhenCompleted }
          Component.onCompleted: {
            const none = box.implicitContentWidth
            box.model = ["a row"]
            const one = box.implicitContentWidth
            box.model = ["the longest row of all"]
            first = none === 0 && one === like.implicitWidth + 13 && box.implicitContentWidth === one
          }
        }
        """
      Then the property "first" of "root" is true

    Scenario: implicitContentWidth says that it changed, and only then
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string told
          property int times
          ComboBox {
            id: box
            implicitContentWidthPolicy: ComboBox.WidestText
            model: ["a row"]
          }
          Connections { target: box; function onImplicitContentWidthChanged() { times++ } }
          Component.onCompleted: {
            times = 0
            for (const model of [["a longer row"], ["i", "a longer row"], ["i"], [], undefined]) {
              box.model = model
              told += times + " "
            }
          }
        }
        """
      Then the property "told" of "root" is "1 1 2 3 3 "

  Rule: The policy may be set later

    Scenario Outline: After <change>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          readonly property int own: ComboBox.ContentItemImplicitWidth
          readonly property int widest: ComboBox.WidestText
          readonly property int once: ComboBox.WidestTextWhenCompleted
          TextInput { id: like; font: box.contentItem.font }
          ComboBox { id: box; model: ["a row"]; property alias policy: box.implicitContentWidthPolicy }
          Component.onCompleted: {
            <change>
            got = box.implicitContentWidth
            for (const text of ["a row", "a longer row"]) {
              like.text = text
              if (box.implicitContentWidth === like.implicitWidth + 13) got = text
            }
          }
        }
        """
      Then the property "got" of "root" is "<got>"

      # Going back to the content item's implicit width does not take the
      # width back: it stays until that implicit width changes.
      Examples:
        | change                                                               | got          |
        | box.policy = widest                                                  | a row        |
        | box.policy = once                                                    | a row        |
        | box.policy = widest; box.policy = own                                | a row        |
        | box.policy = widest; box.policy = own; box.model = ["a longer row"]  | a row        |
        | box.policy = once; box.model = ["a longer row"]                      | a row        |
        | box.policy = once; box.model = ["a longer row"]; box.policy = widest | a longer row |
        | box.model = ["a longer row"]; box.policy = once                      | a longer row |
        | box.model = []; box.policy = widest                                  | 0            |

  Rule: It is the content item's field that is measured in

    Scenario Outline: A box with <item> as its content item
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property real over
          TextInput { id: like; font.pixelSize: 30; text: "a row" }
          ComboBox {
            id: box
            implicitContentWidthPolicy: ComboBox.WidestText
            model: ["a row"]
            contentItem: <item>
          }
          Component.onCompleted: over = box.implicitContentWidth - <less>
        }
        """
      Then the property "over" of "root" is <over>

      # Any other item has no field to measure in, and no width counts.
      Examples:
        | item                                                           | less               | over |
        | TextInput { font.pixelSize: 30 }                               | like.implicitWidth | 0    |
        | TextInput { font.pixelSize: 30; padding: 4; rightPadding: 7 }  | like.implicitWidth | 11   |
        | TextInput { font.pixelSize: 30; echoMode: TextInput.Password } | like.implicitWidth | 0    |
        | Text { text: "a row" }                                         | 0                  | 0    |
        | TextEdit { text: "a row" }                                     | 0                  | 0    |
        | Item { implicitWidth: 33 }                                     | 0                  | 0    |
        | null                                                           | 0                  | 0    |

    Scenario Outline: After <change>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property real always
          property real once
          TextInput { id: like; text: "a row" }
          component Box: ComboBox { model: ["a row"]; contentItem: TextInput { font: like.font; leftPadding: 5 } }
          Box { id: a; implicitContentWidthPolicy: ComboBox.WidestText }
          Box { id: b; implicitContentWidthPolicy: ComboBox.WidestTextWhenCompleted }
          Component { id: plain; Item { implicitWidth: 33 } }
          Component { id: field; TextInput { font: like.font; leftPadding: 60 } }
          Component.onCompleted: {
            for (const box of [a, b]) { <change> }
            always = a.implicitContentWidth - like.implicitWidth
            once = b.implicitContentWidth
          }
        }
        """
      Then the property "always" of "root" is <always>
      And the property "once" of "root" is <once>

      # Once the content item says it has another implicit width, that is
      # what counts for WidestTextWhenCompleted.
      Examples:
        | change                                    | always | once |
        | box.contentItem.leftPadding = 100         | 100    | 100  |
        | box.contentItem = field.createObject(box) | 60     | 60   |
