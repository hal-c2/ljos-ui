# Sources:
#   docs/design/interaction.md (focus-pointer-only), docs/design/accessibility.md,
#   docs/design/motion.md, docs/design/color.md, docs/design/layout.md
#   crates/ljos_design (the rules, their severities and limits)
# The design lints are Ljós's own: Qt has nothing to compare them with.
# A file given here is written without the spaces its doc string is indented by, so the
# first column of a line is 1.

@ljos-only @headless
Feature: What a component's root sets counts where the component is used
  A component is written once and used many times. What its root object
  sets (a way in for the keyboard, a name for a screen reader, a tooltip,
  a curve or a duration, a font size) is set on every object of it, so a
  rule that looks for it on an object looks in the object's component
  too. An instance need not repeat what its component already says.

  Background:
    Given the authoring tools are connected

  Rule: The keyboard reach a component declares on its root reaches its instances

    Scenario: A pointer area in a component that takes the keyboard is not the only way in
      Given the file "Grip.qml":
        """qml
        import QtQuick

        Item {
            width: 8
            height: 40
            activeFocusOnTab: true
            Keys.onLeftPressed: x -= 1
            Keys.onRightPressed: x += 1
            Accessible.role: Accessible.Grip
            Accessible.name: qsTr("Resize")
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200
            height: 80
            Grip {
                MouseArea {
                    anchors.fill: parent
                    onPressed: mouse => parent.x += mouse.x
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "focus-pointer-only"

    Scenario: A component that turns tab focus off lends its instances no keyboard
      Given the file "Strip.qml":
        """qml
        import QtQuick

        Item {
            width: 200
            height: 8
            activeFocusOnTab: false
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200
            height: 80
            Strip {
                MouseArea {
                    anchors.fill: parent
                    onClicked: console.log("strip")
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output mentions "Main.qml:9:13: warning:"
      And the command's output mentions "[focus-pointer-only]"

    Scenario: A component that turns its keys off lends its instances no keyboard
      Given the file "Plate.qml":
        """qml
        import QtQuick

        Item {
            width: 200
            height: 8
            Keys.enabled: false
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200
            height: 80
            Plate {
                MouseArea {
                    anchors.fill: parent
                    onClicked: console.log("picked")
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output mentions "Main.qml:9:13: warning:"
      And the command's output mentions "[focus-pointer-only]"

    Scenario: A component whose key handlers are switched off lends its instances no keyboard
      Given the file "Dial.qml":
        """qml
        import QtQuick

        Item {
            width: 40
            height: 40
            Keys.onLeftPressed: rotation -= 15
            Keys.enabled: false
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200
            height: 80
            Dial {
                MouseArea {
                    anchors.fill: parent
                    onClicked: parent.rotation += 15
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output mentions "Main.qml:9:13: warning:"
      And the command's output mentions "[focus-pointer-only]"

    Scenario: A pointer area in a component that holds a shortcut for the same action is not the only way in
      Given the file "Refresh.qml":
        """qml
        import QtQuick

        Item {
            id: refresh
            signal requested()
            width: 40
            height: 40
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Refresh")
            Shortcut {
                sequence: StandardKey.Refresh
                onActivated: refresh.requested()
            }
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200
            height: 80
            Refresh {
                id: refresh
                MouseArea {
                    anchors.fill: parent
                    onClicked: refresh.requested()
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "focus-pointer-only"

  Rule: A name a component gives its root names its instances

    Scenario: A click area in a component its root names needs no name of its own
      Given the file "Swatch.qml":
        """qml
        import QtQuick

        Rectangle {
            id: swatch
            signal picked()
            width: 40
            height: 40
            color: palette.highlight
            activeFocusOnTab: true
            Keys.onSpacePressed: swatch.picked()
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Pick the highlight colour")
            Accessible.onPressAction: swatch.picked()
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200
            height: 80
            Swatch {
                id: swatch
                MouseArea {
                    anchors.fill: parent
                    onClicked: swatch.picked()
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output does not mention "a11y-unnamed-interactive"

    Scenario: A component that says its root is not ignored does not name its instances
      Given the file "Surface.qml":
        """qml
        import QtQuick

        Item {
            width: 40
            height: 40
            Accessible.ignored: false
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 200
            height: 80
            Surface {
                MouseArea {
                    anchors.fill: parent
                    onClicked: console.log("x")
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output mentions "[a11y-unnamed-interactive]"

    Scenario: A field whose component names it is not named by its placeholder alone
      Given the file "NoteSearch.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        TextField {
            Accessible.name: qsTr("Search the notes")
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Column {
            Rectangle { width: 200; height: 1; color: palette.mid }
            NoteSearch { placeholderText: qsTr("Search") }
            Rectangle { width: 200; height: 1; color: palette.mid }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "a11y-placeholder-label"

    Scenario: An icon button whose component gives it text and a tooltip is not told it has neither
      Given the file "CloseButton.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        ToolButton {
            text: qsTr("Close")
            display: AbstractButton.IconOnly
            ToolTip.visible: hovered
            ToolTip.text: text
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Row {
            CloseButton { icon.name: "window-close" }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "a11y-icon-button-no-tooltip"

    Scenario: An icon button whose component holds its tooltip is not told it has none
      Given the file "IconButton.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        ToolButton {
            id: button
            display: AbstractButton.IconOnly
            ToolTip {
                visible: button.hovered
                text: button.text
            }
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Row {
            IconButton {
                icon.name: "window-close"
                text: qsTr("Close")
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "a11y-icon-button-no-tooltip"

  Rule: Motion a component's root sets is not taken for Qt's default

    Scenario: An animation whose component sets its curve is not linear
      Given the file "Settle.qml":
        """qml
        import QtQuick

        NumberAnimation {
            duration: 200
            easing.type: Easing.OutCubic
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Rectangle {
            width: 40
            height: 40
            color: palette.highlight
            Behavior on x { Settle { } }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "motion-default-easing"

    Scenario: An animation whose component sets a short duration is not given Qt's longer one
      Given the file "Quick.qml":
        """qml
        import QtQuick

        NumberAnimation {
            duration: 80
            easing.type: Easing.OutCubic
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            id: root
            width: 200
            height: 200
            property int currentIndex: 0
            Rectangle {
                width: 200
                height: 20
                color: palette.highlight
                y: root.currentIndex * 20
                Behavior on y { Quick { } }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "motion-frequent"

    Scenario: An animation whose component sets a long duration takes it
      Given the file "Slow.qml":
        """qml
        import QtQuick

        NumberAnimation {
            duration: 300
            easing.type: Easing.OutCubic
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            id: root
            width: 200
            height: 200
            property int currentIndex: 0
            Rectangle {
                width: 200
                height: 20
                color: palette.highlight
                y: root.currentIndex * 20
                Behavior on y { Slow { } }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output mentions "[motion-frequent]"
      And the command's output mentions "300 ms"

    Scenario: An exit whose component sets it short is not taken for slower than the entrance
      Given the file "FadeOut.qml":
        """qml
        import QtQuick

        NumberAnimation {
            property: "opacity"
            to: 0
            duration: 100
            easing.type: Easing.InCubic
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 200
            height: 200
            Popup {
                enter: Transition {
                    NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 150; easing.type: Easing.OutCubic }
                }
                exit: Transition { FadeOut { } }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "motion-exit-slower"

    Scenario: A popup whose component sets where it grows from is not told it grows from its centre
      Given the file "Sheet.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Popup {
            transformOrigin: Popup.Top
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 200
            height: 200
            Sheet {
                enter: Transition {
                    NumberAnimation { property: "scale"; from: 0.9; to: 1; duration: 150; easing.type: Easing.OutCubic }
                }
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "motion-origin"

  Rule: The text size a component's root sets is the size its contrast is held to

    Scenario: A large heading component is held to large text's contrast
      Given the file "Heading.qml":
        """qml
        import QtQuick

        Text {
            font.pixelSize: 24
            font.bold: true
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Rectangle {
            width: 200
            height: 60
            color: "#ffffff"
            Heading {
                color: "#888888"
                text: qsTr("Inbox")
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "color-text-contrast"

    Scenario: A use that writes its own whole font is held to that font, not its component's
      Given the file "Heading.qml":
        """qml
        import QtQuick

        Text {
            font.pixelSize: 24
            font.bold: true
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Rectangle {
            width: 200
            height: 60
            color: "#ffffff"
            Heading {
                color: "#888888"
                text: qsTr("Inbox")
                font: Qt.font({ pixelSize: 12 })
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output mentions "[color-text-contrast]"

    Scenario: A small text component is held to body text's contrast
      Given the file "Caption.qml":
        """qml
        import QtQuick

        Text {
            font.pixelSize: 12
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Rectangle {
            width: 200
            height: 60
            color: "#ffffff"
            Caption {
                color: "#888888"
                text: qsTr("Inbox")
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output mentions "[color-text-contrast]"

  Rule: An item whose component places it elsewhere is not laid out where it is written

    Scenario: An item whose component gives it another parent may be anchored in a layout
      Given the file "Badge.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Rectangle {
            parent: Overlay.overlay
            width: 16
            height: 16
            radius: 8
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQuick.Layouts

        ColumnLayout {
            Label {
                text: qsTr("Inbox")
            }
            Badge {
                anchors.right: parent.right
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "layout-anchors-in-layout"
