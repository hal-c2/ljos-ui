# Sources:
#   docs/design/motion.md, docs/design/accessibility.md, docs/design/content.md,
#   docs/design/layout.md, docs/design/interaction.md
#   docs/theme.md (which theme file is read, and Spacing.unit)
#   crates/ljos_design (the rules, their severities and limits)
# The design lints are Ljós's own: Qt has nothing to compare them with.
# A file given here is written without the spaces its doc string is indented by, so the
# first column of a line is 1.

@ljos-only @headless
Feature: More design rules a file's source can show
  Motion that flashes or never ends, a size animated outside a
  disclosure, a field that only its placeholder names, a button whose
  text says nothing, and the like are told by the source alone. The
  check reports each under the rule's code, an error fails it, and a
  warning is kept with a reason in an `ljos-allow` comment.

  Background:
    Given the authoring tools are connected

  Rule: Motion that flashes is an error

    Scenario: A colour that strobes fails the check
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 200; height: 80
            Rectangle {
                width: 40; height: 40
                color: palette.window
                SequentialAnimation on color { loops: Animation.Infinite
                    ColorAnimation { to: palette.highlight; duration: 120 }
                    ColorAnimation { to: palette.window; duration: 120 }
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 1
      And the command's output mentions "Main.qml:9:9: error:"
      And the command's output mentions "[motion-flash]"

    Scenario: The same colour changing under three times a second passes
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 200; height: 80
            Rectangle {
                width: 40; height: 40
                color: palette.window
                SequentialAnimation on color { loops: 3
                    ColorAnimation { to: palette.highlight; duration: 400 }
                    ColorAnimation { to: palette.window; duration: 400 }
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output does not mention "[motion-flash]"

  Rule: Motion that never stops is a warning

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 120; height: 40
            Rectangle {
                width: 100; height: 12
                color: palette.mid
                SequentialAnimation on opacity { loops: Animation.Infinite
                    NumberAnimation { to: 0.5; duration: 1000 }
                    NumberAnimation { to: 1; duration: 1000 }
                }
            }
        }
        """

    Scenario: A fade that loops for ever is a warning
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "motion-endless"
      And the answer's "/diagnostics/0/severity" is "warning"
      And the answer's "/diagnostics/0/line" is 9

    Scenario: An allow with a reason keeps the warning
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 120; height: 40
            // ljos-allow(motion-endless): the placeholder shows only while the first load runs
            Rectangle {
                width: 100; height: 12
                color: palette.mid
                SequentialAnimation on opacity { loops: Animation.Infinite
                    NumberAnimation { to: 0.5; duration: 1000 }
                    NumberAnimation { to: 1; duration: 1000 }
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors, 0 warnings"

    Scenario: A busy indicator is the message and is left alone
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        BusyIndicator {
            running: true
            contentItem: Item {
                Rectangle {
                    width: 8; height: 8
                    color: palette.highlight
                    RotationAnimator on rotation { from: 0; to: 360; duration: 1000; loops: Animation.Infinite }
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "[motion-endless]"
      And the command's output does not mention "[motion-reduced-ignored]"

  Rule: A size animates only as a disclosure that clips

    Scenario: A section whose height animates with nothing clipped is a warning
      Given the file "Main.qml":
        """qml
        import QtQuick

        Column {
            width: 200
            property bool open: false
            Rectangle {
                width: parent.width
                height: parent.open ? 120 : 0
                Behavior on height { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "motion-layout-property"
      And the answer's "/diagnostics/0/severity" is "warning"
      And the answer's "/diagnostics/0/line" is 9

    Scenario: What a layout attaches animates as a size, whatever its module is imported as
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts as L

        L.RowLayout {
            width: 300
            property bool open: false
            Rectangle {
                height: 40
                L.Layout.preferredWidth: parent.open ? 120 : 0
                Behavior on L.Layout.preferredWidth { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "motion-layout-property"
      And the answer's "/diagnostics/0/line" is 10

    Scenario: An accordion's section that clips opens with no warning
      Given the file "Main.qml":
        """qml
        import QtQuick

        Column {
            width: 200
            property bool open: false
            Item {
                width: parent.width
                height: parent.open ? body.height : 0
                clip: true
                Behavior on height { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
                Rectangle { id: body; width: parent.width; height: 120 }
            }
            Rectangle { width: parent.width; height: 32 }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors, 0 warnings"

    Scenario: A clipped section's Behavior that sizes another item is a warning
      Given the file "Main.qml":
        """qml
        import QtQuick

        Column {
            width: 200
            property bool open: false
            Item {
                width: parent.width
                height: parent.open ? 120 : 0
                clip: true
                Behavior on height {
                    NumberAnimation { target: footer; property: "height"; to: 64; duration: 200; easing.type: Easing.OutCubic }
                }
            }
            Rectangle { id: footer; width: parent.width; height: 32 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "motion-layout-property"
      And the answer's "/diagnostics/0/line" is 11

    Scenario: A clipped section's Behavior that names the section as its target opens with no warning
      Given the file "Main.qml":
        """qml
        import QtQuick

        Column {
            width: 200
            property bool open: false
            Item {
                id: section
                width: parent.width
                height: parent.open ? body.height : 0
                clip: true
                Behavior on height {
                    NumberAnimation { target: section; duration: 200; easing.type: Easing.OutCubic }
                }
                Rectangle { id: body; width: parent.width; height: 120 }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors, 0 warnings"

  Rule: Movement that ignores the reduced motion setting is a hint

    Scenario: A spinning decoration with nothing reading the preference
      Given the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 80; height: 80
            Rectangle {
                width: 20; height: 20
                RotationAnimator on rotation { from: 0; to: 360; duration: 2000; loops: Animation.Infinite }
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "motion-reduced-ignored"
      And the answer's "/diagnostics/0/severity" is "hint"

  Rule: A field that only its placeholder names is a warning

    Scenario: A search field with a placeholder and nothing else
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQuick.Layouts

        ColumnLayout {
            width: 240
            TextField { placeholderText: qsTr("Search") }
            Button { text: qsTr("Find") }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "a11y-placeholder-label"
      And the answer's "/diagnostics/0/severity" is "warning"
      And the answer's "/diagnostics/0/line" is 7

    Scenario Outline: A name, or a label beside the field, answers the rule
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQuick.Layouts

        ColumnLayout {
            width: 240
            <before>
            TextField { placeholderText: qsTr("Search"); <naming> }
            Button { text: qsTr("Find") }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "[a11y-placeholder-label]"

      Examples:
        | before                      | naming                          |
        | Label { text: qsTr("Find") } | Layout.fillWidth: true          |
        | Item {}                     | Accessible.name: qsTr("Search") |

  Rule: A button's text says what it does

    Scenario: A button that says only OK
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 200; height: 80
            Button { text: qsTr("&OK"); onClicked: console.log("saved") }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "content-vague-action"
      And the answer's "/diagnostics/0/severity" is "hint"
      And the answer's "/diagnostics/0/line" is 6

    Scenario: The standard buttons of a dialog are exempt
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 200; height: 80
            Dialog { standardButtons: Dialog.Ok | Dialog.Cancel }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "[content-vague-action]"

  Rule: A menu entry that opens a dialog ends in an ellipsis

    Scenario: Rename opens a dialog and says so
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 200; height: 200
            Dialog { id: renameDialog; title: qsTr("Rename"); standardButtons: Dialog.Ok | Dialog.Cancel }
            Menu {
                MenuItem { text: qsTr("Rename"); onTriggered: renameDialog.open() }
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "content-menu-ellipsis"
      And the answer's "/diagnostics/0/severity" is "hint"
      And the answer's "/diagnostics/0/line" is 8

  Rule: A destructive action asks first or can be undone

    Scenario: Delete at once
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 200; height: 80
            Button { text: qsTr("Delete project"); onClicked: console.log("deleted") }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "focus-destructive-undo"
      And the answer's "/diagnostics/0/line" is 6

  Rule: A popup grows from where it opened, and corners nest

    Scenario: A menu that scales about its centre
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 200; height: 200
            Menu {
                enter: Transition {
                    NumberAnimation { property: "scale"; from: 0.9; to: 1; duration: 150; easing.type: Easing.OutCubic }
                }
                MenuItem { text: qsTr("Cut") }
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "motion-origin"
      And the answer's "/diagnostics/0/line" is 7

    Scenario: A card whose corners are rounder than its frame
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Rectangle {
            width: 200; height: 100
            radius: 6
            color: palette.window
            Rectangle {
                anchors.fill: parent
                radius: 12
                color: palette.base
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-nested-radius"
      And the answer's "/diagnostics/0/line" is 10

  Rule: The spacing scale is counted in the theme's unit

    Scenario: A step of the theme's unit is on the scale
      Given the file "theme.json":
        """json
        { "Spacing": { "unit": 5 } }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 10 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-spacing-scale"

    Scenario: A gap off the theme's scale is given that scale's steps
      Given the file "theme.json":
        """json
        { "Spacing": { "unit": 5 } }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 8 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-spacing-scale"
      And the answer's "/diagnostics/0/message" matches "multiple of 5 \(5 or 10\)"

    Scenario: A component in a directory below takes the project's unit
      Given the file "theme.json":
        """json
        { "Spacing": { "unit": 5 } }
        """
      And the file "parts/Gap.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 10 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["parts/Gap.qml"]}
        """
      Then the answer does not contain "layout-spacing-scale"

    Scenario: Themes that agree on the unit leave it known
      Given the file "theme.json":
        """json
        { "Spacing": { "unit": 5 } }
        """
      And the file "app/theme.json":
        """json
        { "Spacing": { "unit": 5 } }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 8 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["app/Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-spacing-scale"
      And the answer's "/diagnostics/0/message" matches "multiple of 5 \(5 or 10\)"

    Scenario: Themes of different units leave nothing to advise
      Given the file "theme.json":
        """json
        { "Spacing": { "unit": 5 } }
        """
      And the file "app/theme.json":
        """json
        { "Spacing": { "md": 20 } }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 7 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-spacing-scale"

    Scenario: A unit set for a part of the project leaves nothing to advise
      Given the file "app/theme.json":
        """json
        { "Spacing": { "unit": 5 } }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 7 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["app/Main.qml"]}
        """
      Then the answer does not contain "layout-spacing-scale"

    Scenario: A theme that cannot be read and names a unit leaves nothing to advise
      Given the file "theme.json":
        """json
        { "Spacing": { "unit": 5, } }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 7 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-spacing-scale"

    Scenario: A theme that is refused and names a unit leaves nothing to advise
      Given the file "theme.json":
        """json
        { "Spacing": { "unit": 5 }, "Colors": { "text": "#ffffff" } }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 7 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-spacing-scale"

    Scenario Outline: A theme that is refused and names no unit leaves nothing to advise (<why>)
      Given the file "theme.json":
        """json
        <theme>
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 7 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-spacing-scale"

      Examples:
        | why          | theme                                  |
        | unreadable   | { "Spacing": { "md": 20, } }           |
        | low contrast | { "Colors": { "text": "#ffffff" } }    |

    Scenario: A unit of 0 has no steps to advise
      Given the file "theme.json":
        """json
        { "Spacing": { "unit": 0 } }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 7 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-spacing-scale"

    Scenario: No theme leaves the scale at 4
      Given the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 10 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-spacing-scale"
      And the answer's "/diagnostics/0/message" matches "multiple of 4 \(8 or 12\)"

    Scenario: A theme with no unit leaves the scale at 4
      Given the file "theme.json":
        """json
        { "Spacing": { "md": 20 } }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 10 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-spacing-scale"
      And the answer's "/diagnostics/0/message" matches "multiple of 4 \(8 or 12\)"

  Rule: A spacing unit the scan cannot see leaves nothing to advise

    Scenario Outline: A theme that is a link leaves the unit unknown (<link>)
      Given the file "elsewhere/theme.json" outside the project:
        """json
        { "Spacing": { "unit": 5 } }
        """
      And the project's "<link>" is a link to "elsewhere/theme.json" outside the project
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 7 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-spacing-scale"

      Examples:
        | link |
        | theme.json |
        | app/theme.json |

    Scenario: A linked theme beside one that can be read leaves the unit unknown
      Given the file "theme.json":
        """json
        { "Spacing": { "unit": 5 } }
        """
      And the file "elsewhere/theme.json" outside the project:
        """json
        { "Spacing": { "unit": 5 } }
        """
      And the project's "app/theme.json" is a link to "elsewhere/theme.json" outside the project
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 8 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-spacing-scale"

    Scenario: A link of another name leaves the unit known
      Given the file "elsewhere/notes.json" outside the project:
        """json
        {}
        """
      And the project's "notes.json" is a link to "elsewhere/notes.json" outside the project
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200; height: 80
            Column { spacing: 7 }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-spacing-scale"
      And the answer's "/diagnostics/0/message" matches "multiple of 4"
