# Sources:
#   docs/DIALECT.md (§4.16 the controls, §6 the compat pass)
#   docs/design/color.md
#   https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html
#   https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html
#   https://www.w3.org/WAI/WCAG22/Understanding/focus-appearance.html
# Ljós's own style is Ljós's: Qt has no Ljos.Controls to compare it with, so
# every scenario is `@ljos-only`. The colours expected are those
# crates/ljos_design/src/roles.rs derives from the same three colours.

@ljos-only
Feature: Ljós's own style: the controls of Ljos.Controls
  A file that imports Ljos.Controls gets Ljós's own style: compact
  controls drawn with the roles of one Theme. Every role is derived from
  three colours, the ground, the text and the accent, which follow
  Ljos.Design's palette in light and dark until an app gives its own;
  each role that is read is moved toward the text until it meets its
  WCAG ratio against the fills it is drawn on. An app may set any role
  itself. A file that wants Qt's Basic look imports Ljos.Controls.Basic,
  and that is what a file lowered from QtQuick.Controls.Basic imports, so
  it looks as it did.

  Rule: A file that imports Ljos.Controls gets Ljós's style

    Scenario: A button and a field are drawn with the theme's roles
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          width: 320; height: 200
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          Button { objectName: "save"; x: 10; y: 10; text: "Save" }
          Button { objectName: "send"; x: 10; y: 50; text: "Send"; primary: true }
          TextField { objectName: "field"; x: 10; y: 90; placeholderText: "Name" }
        }
        """
      Then the property "implicitHeight" of "save" is 28
      And the property "background.color" of "save" is "#f5f5f5"
      And the property "background.radius" of "save" is 8
      And the property "background.color" of "send" is "#0066cc"
      And the property "implicitHeight" of "field" is 28
      And the property "background.color" of "field" is "#f5f5f5"
      And the property "background.border.color" of "field" is "#808080"
      And the property "placeholderTextColor" of "field" is "#6a6a6a"

    Scenario: A check box and a switch are as tall as their text, so a list of options stays dense
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 320; height: 200
          CheckBox { objectName: "hidden"; text: "Show hidden files" }
          Switch { objectName: "wrap"; y: 40; text: "Wrap lines" }
        }
        """
      Then the property "padding" of "hidden" is 4
      And the property "implicitHeight" of "hidden" is at most 26
      And the property "padding" of "wrap" is 4
      And the property "implicitHeight" of "wrap" is at most 26

    Scenario: A file that wants Basic's look imports Ljos.Controls.Basic
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Basic
        Item {
          Button { objectName: "save"; text: "Save" }
        }
        """
      Then the property "implicitHeight" of "save" is 40

  Rule: The roles derive from three colours and meet their ratios

    Scenario Outline: The <role> of white, black and blue is <color>
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          readonly property color role: Theme["<role>"]
        }
        """
      Then the property "role" of "root" is "<color>"

      Examples:
        | role                  | color   |
        | canvas                | #ffffff |
        | surface               | #f5f5f5 |
        | surfaceRaised         | #ededed |
        | surfaceOverlay        | #e6e6e6 |
        | border                | #d6d6d6 |
        | input                 | #808080 |
        | text                  | #000000 |
        | textMuted             | #575757 |
        | placeholder           | #6a6a6a |
        | iconMuted             | #707070 |
        | accent                | #0066cc |
        | accentForeground      | #ffffff |
        | accentSurface         | #bdcfe1 |
        | accentHover           | #005ebc |
        | accentPressed         | #0056ab |
        | focus                 | #0066cc |
        | link                  | #0063c7 |
        | errorForeground       | #9b3134 |
        | warningForeground     | #824704 |
        | destructive           | #9b3134 |
        | destructiveForeground | #ffffff |
        | destructiveHover      | #8f2d30 |
        | destructivePressed    | #82292c |

    Scenario: A dark ground, a light text and a violet give their own roles
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          Component.onCompleted: {
            Theme.canvas = "#1e1e2e"
            Theme.text = "#e6e6f0"
            Theme.accent = "#7c3aed"
          }
          readonly property color raised: Theme.surfaceRaised
          readonly property color input: Theme.input
          readonly property color muted: Theme.textMuted
          readonly property color focusRing: Theme.focus
          readonly property color error: Theme.errorForeground
        }
        """
      Then the property "raised" of "root" is "#2c2c3c"
      And the property "input" of "root" is "#7d7d8a"
      And the property "muted" of "root" is "#a4a4af"
      And the property "focusRing" of "root" is "#9969ee"
      And the property "error" of "root" is "#e58b92"

    Scenario Outline: In <scheme>, the roles follow Ljos.Design's palette and meet their ratios
      Given the system setting "color scheme" is "<scheme>"
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Design
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          readonly property bool follows: "" + Theme.canvas === "" + Colors.canvas
            && "" + Theme.text === "" + Colors.text && "" + Theme.accent === "" + Colors.accent
          // A module's functions say nothing of what they give, so a ratio
          // is held as `unknown`.
          readonly property unknown input: Theme.contrast(Theme.input, Theme.surfaceRaised)
          readonly property unknown focusRing: Theme.contrast(Theme.focus, Theme.surfaceRaised)
          readonly property unknown muted: Theme.contrast(Theme.textMuted, Theme.surfaceOverlay)
          readonly property unknown mutedSelected: Theme.contrast(Theme.textMuted, Theme.accentSurface)
          readonly property unknown placeholder: Theme.contrast(Theme.placeholder, Theme.surfaceRaised)
          readonly property unknown icon: Theme.contrast(Theme.iconMuted, Theme.surfaceOverlay)
          readonly property unknown error: Theme.contrast(Theme.errorForeground, Theme.surfaceOverlay)
          readonly property unknown warning: Theme.contrast(Theme.warningForeground, Theme.surfaceOverlay)
          readonly property unknown onAccent: Theme.contrast(Theme.accentForeground, Theme.accent)
        }
        """
      Then the property "follows" of "root" is true
      And the property "input" of "root" is at least 3
      And the property "focusRing" of "root" is at least 3
      And the property "muted" of "root" is at least 4.5
      And the property "mutedSelected" of "root" is at least 4.5
      And the property "placeholder" of "root" is at least 4.5
      And the property "icon" of "root" is at least 3
      And the property "error" of "root" is at least 4.5
      And the property "warning" of "root" is at least 4.5
      And the property "onAccent" of "root" is at least 4.5

      Examples:
        | scheme |
        | light  |
        | dark   |

  Rule: What is drawn on a fill stays legible in every state of it

    # A mid-grey accent is the hardest: black and white are each only a little
    # over 4.5:1 on it, so a shade toward the ink would take the text under.
    Scenario Outline: A <kind> button <state> keeps its text at 4.5:1 on a mid-grey accent
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 240; height: 120
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#777777"
          }
          Button { id: b; objectName: "b"; x: 10; y: 10; width: 100; text: "Send"; <kind>: true; checkable: true }
          readonly property real ratio: Theme.contrast(b.ink, b.background.color)
        }
        """
      When <step>
      And 200 milliseconds pass
      Then the property "ratio" of "root" is at least 4.5

      Examples:
        | kind        | state   | step                                                 |
        | primary     | hovered | the user moves the pointer to 30, 24                 |
        | primary     | pressed | the user presses the pointer at 30, 24               |
        | primary     | checked | the property "checked" of "b" is set to true         |
        | destructive | hovered | the user moves the pointer to 30, 24                 |
        | destructive | pressed | the user presses the pointer at 30, 24               |
        | destructive | checked | the property "checked" of "b" is set to true         |

    # #767676 is 4.54:1 on white and #757575 4.56:1 on black: a fill lifted its
    # whole way toward such a text would take it, and the muted text and the
    # placeholder reached toward it, under 4.5:1.
    Scenario Outline: A text only just legible on <canvas> keeps it, and its muted text and placeholder, on every fill
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          Component.onCompleted: {
            Theme.canvas = "<canvas>"
            Theme.text = "<text>"
            Theme.accent = "<accent>"
          }
          function least(c) {
            return Math.min(Theme.contrast(c, Theme.canvas), Theme.contrast(c, Theme.surface),
                            Theme.contrast(c, Theme.surfaceRaised), Theme.contrast(c, Theme.surfaceOverlay),
                            Theme.contrast(c, Theme.accentSurface))
          }
          readonly property real text: least(Theme.text)
          readonly property real muted: least(Theme.textMuted)
          readonly property real placeholder: Theme.contrast(Theme.placeholder, Theme.surfaceRaised)
        }
        """
      Then the property "text" of "root" is at least 4.5
      And the property "muted" of "root" is at least 4.5
      And the property "placeholder" of "root" is at least 4.5

      Examples:
        | canvas  | text    | accent  |
        | #ffffff | #767676 | #888888 |
        | #000000 | #757575 | #888888 |
        | #ffffff | #767676 | #0066cc |

    Scenario Outline: A link is 4.5:1 on every ground, on <canvas> with <accent>
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          Component.onCompleted: {
            Theme.canvas = "<canvas>"
            Theme.text = "<text>"
            Theme.accent = "<accent>"
          }
          Label { id: l; text: "\u003ca href='https://ljos.dev'>more\u003c/a>" }
          readonly property real least: Math.min(
            Theme.contrast(l.linkColor, Theme.canvas), Theme.contrast(l.linkColor, Theme.surface),
            Theme.contrast(l.linkColor, Theme.surfaceRaised), Theme.contrast(l.linkColor, Theme.surfaceOverlay))
        }
        """
      Then the property "least" of "root" is at least 4.5

      Examples:
        | canvas  | text    | accent  |
        | #ffffff | #000000 | #888888 |
        | #ffffff | #000000 | #ffcc00 |
        | #1e1e2e | #e6e6f0 | #7c3aed |
        | #000000 | #ffffff | #0066cc |

    # The focus colour is a ring on the grounds, the edge of a field or a combo
    # box that is hovered or open, and the check of a highlighted row.
    Scenario Outline: The focus colour is 3:1 on every fill, a highlighted row's too, on <canvas> with <accent>
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          Component.onCompleted: {
            Theme.canvas = "<canvas>"
            Theme.text = "<text>"
            Theme.accent = "<accent>"
          }
          readonly property real selected: Theme.contrast(Theme.focus, Theme.accentSurface)
          readonly property real least: Math.min(
            Theme.contrast(Theme.focus, Theme.canvas), Theme.contrast(Theme.focus, Theme.surface),
            Theme.contrast(Theme.focus, Theme.surfaceRaised), Theme.contrast(Theme.focus, Theme.surfaceOverlay))
        }
        """
      Then the property "selected" of "root" is at least 3
      And the property "least" of "root" is at least 3

      Examples:
        | canvas  | text    | accent  |
        | #ffffff | #000000 | #888888 |
        | #ffffff | #000000 | #0066cc |
        | #1e1e2e | #e6e6f0 | #7c3aed |
        | #000000 | #ffffff | #888888 |

  Rule: A spin box's step buttons look as usable as they are

    # The box says which of its buttons can step (`enabled` of each
    # indicator): a reversed range steps both ways, and one that wraps
    # steps on at its ends.
    Scenario Outline: A spin box from <from> to <to> at <value>, wrapping <wrap>, draws its plus in <up> and its minus in <down>
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          width: 240; height: 120
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          SpinBox { x: 10; y: 10; from: <from>; to: <to>; value: <value>; wrap: <wrap> }
        }
        """
      Then the property "color" of "increase" is "<up>"
      And the property "color" of "decrease" is "<down>"

      Examples:
        | from | to | value | wrap  | up      | down    |
        | 0    | 10 | 5     | false | #000000 | #000000 |
        | 0    | 10 | 10    | false | #707070 | #000000 |
        | 0    | 10 | 0     | false | #000000 | #707070 |
        | 10   | 5  | 7     | false | #000000 | #000000 |
        | 10   | 5  | 5     | false | #707070 | #000000 |
        | 0    | 10 | 10    | true  | #000000 | #000000 |
        | 0    | 10 | 0     | true  | #000000 | #000000 |

  Rule: A checked button shows it by more than its colour

    Scenario Outline: A checkable <kind> button passes the design audit, in <scheme>
      Given the system setting "color scheme" is "<scheme>"
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Rectangle {
          width: 240; height: 120; color: Theme.canvas
          Button { x: 16; y: 16; text: "Bold"; checkable: true; <set> }
        }
        """
      Then the design audit finds nothing

      Examples:
        | kind        | set               | scheme |
        | plain       | objectName: "b"   | light  |
        | plain       | objectName: "b"   | dark   |
        | primary     | primary: true     | light  |
        | primary     | primary: true     | dark   |
        | destructive | destructive: true | light  |
        | destructive | destructive: true | dark   |
        | subtle      | subtle: true      | light  |
        | subtle      | subtle: true      | dark   |

    Scenario: A checked button that is filled has a mark in its text's colour
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          width: 240; height: 120
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          Button { objectName: "b"; x: 10; y: 10; text: "Bold"; primary: true; checkable: true }
        }
        """
      Then the property "visible" of "checkedMark" is false
      When the property "checked" of "b" is set to true
      Then the property "visible" of "checkedMark" is true
      And the property "border.color" of "checkedMark" is "#ffffff"

    Scenario: A checkable button keeps room for its mark inside its edge, checked or not
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 240; height: 120
          Button { objectName: "b"; x: 10; y: 10; text: "Bold"; checkable: true }
          Button { objectName: "p"; x: 10; y: 60; text: "Bold" }
        }
        """
      Then the property "leftPadding" of "b" is 12
      And the property "rightPadding" of "b" is 12
      And the property "leftPadding" of "p" is 8
      When the property "checked" of "b" is set to true
      Then the property "leftPadding" of "b" is 12

    Scenario: A role set by the app is the one the controls draw with
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
            Theme.input = "#b00020"
          }
          TextField { objectName: "field"; placeholderText: "Name" }
        }
        """
      Then the property "background.border.color" of "field" is "#b00020"
      And the property "placeholderTextColor" of "field" is "#6a6a6a"

    Scenario: A new accent derives the roles drawn from it again
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#ffcc00"
          }
          readonly property color onAccent: Theme.accentForeground
          Button { objectName: "send"; text: "Send"; primary: true }
        }
        """
      Then the property "onAccent" of "root" is "#000000"
      And the property "background.color" of "send" is "#ffcc00"

  Rule: Every control passes the design audit

    # The audit asks of each control a name, a target of 24 px, 4.5:1 for its
    # text and 3:1 for its parts, a ring where the keyboard is, and motion that
    # is short and eases out (ljos_audit). `QtQuick` is imported for
    # `Accessible`, which Ljos.Ui has not taken yet.
    Scenario Outline: The controls in <scheme> have nothing to report
      Given the system setting "color scheme" is "<scheme>"
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Rectangle {
          width: 480; height: 400; color: Theme.canvas
          Grid {
            x: 16; y: 16; columns: 2; spacing: 12
            Button { text: "Save" }
            Button { text: "Send"; primary: true }
            Button { text: "Delete"; destructive: true }
            Button { text: "More"; subtle: true; chevron: true }
            Switch { text: "Wrap lines" }
            CheckBox { text: "Show hidden files"; checked: true }
            ComboBox { model: ["Small", "Medium", "Large"]; Accessible.name: "Size" }
            ComboBox { model: ["One", "Two"]; outline: true; Accessible.name: "Count" }
            TextField { placeholderText: "Name"; Accessible.name: "Name" }
            SpinBox { value: 4; Accessible.name: "Columns" }
            Slider { value: 0.5; Accessible.name: "Volume" }
            Label { text: "Ready" }
          }
        }
        """
      Then the design audit finds nothing

      Examples:
        | scheme |
        | light  |
        | dark   |

    Scenario Outline: A menu that has faded in, in <scheme>, has nothing to report
      Given the system setting "color scheme" is "<scheme>"
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Rectangle {
          width: 480; height: 400; color: Theme.canvas
          Menu {
            Component.onCompleted: open()
            MenuItem { text: "Cut"; shortcut: "Ctrl+X"; iconName: "minus" }
            MenuItem { text: "Paste"; shortcut: "Ctrl+V" }
            MenuSeparator {}
            MenuItem { text: "Wrap"; checkable: true; checked: true }
            MenuItem { text: "Delete"; destructive: true }
          }
        }
        """
      When 200 milliseconds pass
      Then the design audit finds nothing

      Examples:
        | scheme |
        | light  |
        | dark   |

  Rule: The palette's highlighted text reads at 4.5:1 on its highlight

    # Basic's pair, #090909 on #0066ff, is 4.12:1 (#1018). The style's own
    # pair is Ljos.Design's accent and the text on it, as the native styles
    # draw a highlight.
    Scenario: A file of Ljos.Controls has the accent as its highlight
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Rectangle {
          width: 200; height: 100; color: Theme.canvas
          Label { objectName: "l"; text: "A" }
        }
        """
      Then the property "palette.highlight" of "l" is "#007cb7"
      And the property "palette.highlightedText" of "l" is "#ffffff"

    Scenario Outline: A list's current row in the palette's highlight, in <scheme>, has nothing to report
      Given the system setting "color scheme" is "<scheme>"
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Rectangle {
          width: 240; height: 120; color: Theme.canvas
          ListView {
            anchors.fill: parent
            model: ["apple", "banana", "cherry"]
            highlight: Rectangle { color: palette.highlight }
            delegate: Text {
              width: ListView.view.width; height: 28; text: modelData
              font.pixelSize: 12; verticalAlignment: Text.AlignVCenter
              color: ListView.isCurrentItem ? palette.highlightedText : Theme.text
            }
          }
        }
        """
      Then the design audit finds nothing

      Examples:
        | scheme |
        | light  |
        | dark   |

  Rule: The ring of the focus shows where the keyboard is

    Scenario: A key that brings the focus to a button shows its ring
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          width: 240; height: 120
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          Button { objectName: "save"; x: 10; y: 10; text: "Save" }
        }
        """
      Then the property "visible" of "focusRing" is false
      When the user presses "Tab"
      Then the property "visualFocus" of "save" is true
      And the property "visible" of "focusRing" is true
      And the property "border.width" of "focusRing" is 2
      And the property "border.color" of "focusRing" is "#0066cc"

    Scenario: A field with the keyboard has the focus colour as its edge
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          width: 240; height: 120
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          TextField { objectName: "field"; x: 10; y: 10; placeholderText: "Name" }
        }
        """
      When the user presses "Tab"
      Then the property "background.border.width" of "field" is 2
      And the property "background.border.color" of "field" is "#0066cc"

    # A highlighted row's fill, accentSurface, is only 1.28:1 on the popup's
    # surfaceOverlay for these three, so the row the keys are on has an edge
    # in the focus colour, which is 3:1 on both.
    Scenario: The row of a combo box's popup that the keys are on has an edge in the focus colour
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 240; height: 200
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          ComboBox { id: c; objectName: "c"; width: 160; model: ["One", "Two", "Three"] }
          readonly property real ratio: Math.min(Theme.contrast(Theme.focus, Theme.surfaceOverlay),
                                                 Theme.contrast(Theme.focus, Theme.accentSurface))
        }
        """
      When the user touches 70, 14
      And the user presses "Down"
      Then the property "highlightedIndex" of "c" is 1
      And the property "background.border.width" of "row1" is 2
      And the property "background.border.color" of "row1" is "#0066cc"
      And the property "background.border.width" of "row0" is 0
      And the property "ratio" of "root" is at least 3
      # The check stays on the current row, which Return has not changed.
      And the property "chosen" of "row0" is true
      And the property "chosen" of "row1" is false

    Scenario: The row of a menu that the keys are on has an edge in the focus colour
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          width: 320; height: 240
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          Menu {
            objectName: "menu"
            Component.onCompleted: open()
            MenuItem { objectName: "cut"; text: "Cut" }
            MenuItem { objectName: "copy"; text: "Copy" }
          }
        }
        """
      Then the property "background.border.width" of "cut" is 0
      When the user presses "Down"
      Then the property "highlighted" of "cut" is true
      And the property "background.border.width" of "cut" is 2
      And the property "background.border.color" of "cut" is "#0066cc"
      And the property "background.border.width" of "copy" is 0

  Rule: Reduced motion moves nothing, and a change still shows

    Scenario: A switch's thumb slides to its end
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 240; height: 120
          Switch { objectName: "wrap"; text: "Wrap lines" }
        }
        """
      When the property "checked" of "wrap" is set to true
      And 50 milliseconds pass
      Then the property "x" of "thumb" is at least 3
      And the property "x" of "thumb" is at most 13
      When 200 milliseconds pass
      Then the property "x" of "thumb" is 14

    Scenario: With reduced motion a switch's thumb is at its end at once, and its track still fades
      Given the system setting "reduced motion" is true
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          width: 240; height: 120
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          Switch { objectName: "wrap"; text: "Wrap lines" }
        }
        """
      When the property "checked" of "wrap" is set to true
      And 50 milliseconds pass
      Then the property "x" of "thumb" is 14
      And the property "indicator.color" of "wrap" is not "#0066cc"
      When 200 milliseconds pass
      Then the property "indicator.color" of "wrap" is "#0066cc"

    Scenario: A pressed button gives a little
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 240; height: 120
          Button { objectName: "save"; x: 10; y: 10; text: "Save" }
        }
        """
      When the user presses the pointer at 30, 24
      And 200 milliseconds pass
      Then the property "scale" of "save" is 0.97

    Scenario: With reduced motion a pressed button keeps its size, and its fill still changes
      Given the system setting "reduced motion" is true
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          width: 240; height: 120
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          Button { objectName: "save"; x: 10; y: 10; text: "Save" }
        }
        """
      When the user presses the pointer at 30, 24
      And 200 milliseconds pass
      Then the property "scale" of "save" is 1
      And the property "background.color" of "save" is "#bdcfe1"

  Rule: A menu's rows line up

    Scenario: A row without an icon keeps the icons' column where another row has one
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          width: 320; height: 240
          Menu {
            Component.onCompleted: open()
            MenuItem { objectName: "cut"; text: "Cut"; iconName: "minus"; shortcut: "Ctrl+X" }
            MenuItem { objectName: "paste"; text: "Paste"; shortcut: "Ctrl+V" }
          }
          Menu {
            Component.onCompleted: open()
            MenuItem { objectName: "undo"; text: "Undo" }
          }
        }
        """
      Then the property "iconSpace" of "paste" is true
      And the property "contentItem.gutter" of "paste" is 24
      And the property "contentItem.gutter" of "cut" is 24
      And the property "iconSpace" of "undo" is false
      And the property "contentItem.gutter" of "undo" is 0

    Scenario: A row's shortcut is muted at its end
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          width: 320; height: 240
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          Menu {
            Component.onCompleted: open()
            MenuItem { objectName: "cut"; text: "Cut"; shortcut: "Ctrl+X" }
          }
        }
        """
      Then the property "text" of "keys" is "Ctrl+X"
      And the property "color" of "keys" is "#575757"
      And the property "visible" of "keys" is true

  Rule: A menu is as wide as its widest row, within bounds

    Scenario: A long row widens the menu to fit it
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 640; height: 400
          Menu {
            id: menu; objectName: "menu"
            Component.onCompleted: open()
            MenuItem { id: long; text: "Show the whole path of the file"; shortcut: "Ctrl+Shift+P" }
            MenuItem { text: "Cut" }
          }
          readonly property bool fits: menu.contentWidth === long.implicitWidth
        }
        """
      Then the property "fits" of "root" is true
      And the property "width" of "menu" is at least 240
      And the property "width" of "menu" is at most 360

    Scenario: A menu of short rows keeps its least width, and one of very long rows its most
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          width: 900; height: 400
          Menu {
            objectName: "short"
            Component.onCompleted: open()
            MenuItem { text: "Cut" }
          }
          Menu {
            objectName: "wide"
            Component.onCompleted: open()
            MenuItem { text: "A row whose text goes on far past what any menu should be as wide as" }
          }
        }
        """
      Then the property "width" of "short" is 220
      And the property "width" of "wide" is 360

  Rule: A combo box's popup says which way it opened

    # Its rows are made as it says it is about to show, so a rule that
    # chose the side then saw a popup of no rows.
    Scenario Outline: A combo box <where> opens <way>
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 300; height: 300
          ComboBox {
            id: c; objectName: "c"; x: 10; y: <y>; width: 160
            model: ["One", "Two", "Three", "Four"]
          }
          function show() { c.popup.open() }
          readonly property bool below: c.popup.y >= c.height
        }
        """
      When the method "show" of "root" is called
      Then the property "popup.upward" of "c" is <upward>
      And the property "below" of "root" is <below>

      Examples:
        | where                     | way    | y   | upward | below |
        | with room below           | below  | 100 | false  | true  |
        | at the foot of the window | upward | 250 | true   | false |

  Rule: A popup, a menu and a combo box's list share one surface

    # Ljos.Controls' Popup is the style's own, and its Menu and its combo
    # box's list are drawn with the same parts: the overlay surface in a
    # rounded frame with a shadow, a 120 ms fade in, no fade out, and the
    # style's shade under it.
    Scenario: A popup is drawn on the style's surface
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 300; height: 300
          Popup { id: p; objectName: "p"; width: 120; height: 80 }
          Menu { id: m; objectName: "m"; MenuItem { text: "Cut" } }
          ComboBox { id: c; objectName: "c"; model: ["One", "Two"] }
          function onSurface(bg) {
            return bg.children.length === 2 && bg.children[1].radius === Theme.radiusLarge
              && bg.children[1].color === Theme.surfaceOverlay
          }
          readonly property real popupPadding: p.padding
          readonly property real listPadding: c.popup.padding
          readonly property bool popupFades: p.enter !== null
          readonly property bool popupOnSurface: onSurface(p.background)
          readonly property bool menuOnSurface: onSurface(m.background)
          readonly property bool listOnSurface: onSurface(c.popup.background)
        }
        """
      Then the property "popupPadding" of "root" is 4
      And the property "listPadding" of "root" is 4
      And the property "popupFades" of "root" is true
      And the property "popupOnSurface" of "root" is true
      And the property "menuOnSurface" of "root" is true
      And the property "listOnSurface" of "root" is true

    Scenario Outline: A <control> fades in, closes at once and shades what is under it
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 300; height: 300
          Popup { id: p; width: 120; height: 80 }
          Menu { id: m; MenuItem { text: "Cut" } }
          property var c: <control>
          function show() { c.modal = true; c.open() }
          function hide() { c.close() }
          function shadeOf() {
            const items = [p, m].map(x => x.contentItem.parent)
            const kids = c.contentItem.parent.parent.children
            for (let i = 0; i < kids.length; i++)
              if (items.indexOf(kids[i]) < 0) return kids[i]
            return null
          }
          readonly property string shade: {
            const s = shadeOf(); if (!s || !s.color) return "none"
            return Math.round(s.color.r * 255) + " " + Math.round(s.color.g * 255) + " "
              + Math.round(s.color.b * 255) + " " + s.color.a.toFixed(2)
          }
          property real fade: c.opacity
        }
        """
      When the method "show" of "root" is called
      Then the property "fade" of "root" is within 0.15 of 0
      And the property "shade" of "root" is "40 40 42 0.50"
      When 200 milliseconds pass
      Then the property "fade" of "root" is 1
      When the method "hide" of "root" is called
      Then the property "c.visible" of "root" is false

      Examples:
        | control |
        | p       |
        | m       |

  Rule: The tool tip of a control is drawn in the control's style

    Scenario: A button's tool tip is the style's
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 240; height: 120
          property unknown tip: save.ToolTip.toolTip
          Button { id: save; x: 10; y: 60; text: "Save"; ToolTip.text: "Writes the file"; ToolTip.visible: true }
        }
        """
      Then the property "tip.background.radius" of "root" is 6
      And the property "tip.font.pixelSize" of "root" is 12

    Scenario: A Basic button's tool tip stays Basic's
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Basic
        Item {
          id: root; objectName: "root"
          width: 240; height: 120
          property unknown tip: save.ToolTip.toolTip
          Button { id: save; x: 10; y: 60; text: "Save"; ToolTip.text: "Writes the file"; ToolTip.visible: true }
        }
        """
      Then the property "tip.background.radius" of "root" is 0

  Rule: A control's corners are the roles of Ljos.Design's Corners

    # A control is rounded by Corners.medium, what sits inside one by
    # Corners.small and a surface by Corners.large, so a theme.json rounds
    # every control at once; a tab's corner is between the small and the
    # control's.
    Scenario: Corners.medium is a radius every block reads
      Given the theme file "theme.json" is:
        """json
        { "Corners": { "small": 2, "medium": 6, "large": 10 } }
        """
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          objectName: "root"
          width: 300; height: 200
          Button { id: b; text: "Save" }
          Card { id: c; y: 40; width: 120; height: 80 }
          readonly property real control: Theme.radius
          readonly property real inner: Theme.radiusSmall
          readonly property real tab: Theme.radiusMedium
          readonly property real surface: Theme.radiusLarge
          readonly property real button: b.background.radius
          readonly property real card: c.background.radius
        }
        """
      Then the property "control" of "root" is 6
      And the property "inner" of "root" is 2
      And the property "tab" of "root" is 4
      And the property "surface" of "root" is 10
      And the property "button" of "root" is 6
      And the property "card" of "root" is 10
      And there is no reload error

    Scenario: With no theme the corners are the module's own
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          objectName: "root"
          readonly property real control: Theme.radius
          readonly property real inner: Theme.radiusSmall
          readonly property real tab: Theme.radiusMedium
          readonly property real surface: Theme.radiusLarge
        }
        """
      Then the property "control" of "root" is 8
      And the property "inner" of "root" is 4
      And the property "tab" of "root" is 6
      And the property "surface" of "root" is 12

    # The tab's corner of an app's own radius is three quarters of it, as
    # it was before there were roles: 3 gives 2, not the 3 between 2 and 3.
    Scenario Outline: An app that sets its own radius keeps the others in proportion
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          objectName: "root"
          readonly property real inner: Theme.radiusSmall
          readonly property real tab: Theme.radiusMedium
          readonly property real surface: Theme.radiusLarge
          function round() { Theme.radius = <radius> }
        }
        """
      When the method "round" of "root" is called
      Then the property "inner" of "root" is <inner>
      And the property "tab" of "root" is <tab>
      And the property "surface" of "root" is <surface>

      Examples:
        | radius | inner | tab | surface |
        | 16     | 8     | 12  | 24      |
        | 3      | 2     | 2   | 5       |

  Rule: Ljos.Controls has every control Ljos.Controls.Basic has

    Scenario: A file finds each control and the dialogs, drawn or borrowed
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 320; height: 240
          TextArea { objectName: "notes"; text: "Notes" }
          ItemDelegate { objectName: "row"; text: "Row" }
          Dialog { objectName: "confirm"; title: "Delete?" }
          ScrollView { objectName: "scroll" }
          FileDialog { objectName: "open"; title: "Open notes" }
          FolderDialog { objectName: "where"; title: "Where" }
        }
        """
      Then the property "implicitHeight" of "row" is 36
      And the property "text" of "notes" is "Notes"
      And the property "visible" of "confirm" is false
      And the property "title" of "open" is "Open notes"
      And the property "title" of "where" is "Where"

  Rule: A file lowered from QtQuick.Controls.Basic keeps Basic's look

    @headless
    Scenario: Basic's controls are lowered to Ljos.Controls.Basic
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Button { text: "Save" }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        lowered ./Main.qml (2 edits)
        renamed ./Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Basic
        Button { text: "Save" }
        """

    Scenario: A file lowered from Basic draws Basic's button
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          Button { objectName: "save"; text: "Save" }
        }
        """
      Then the property "implicitHeight" of "save" is 40
