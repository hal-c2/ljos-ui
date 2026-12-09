// Sources: Sources/GlassReference/Scenes.swift (SidebarScene, the same rows);
//   docs/ARCHITECTURE.md ("A window asks the window system for a blurred backdrop");
//   https://doc.qt.io/qt-6/qt.html#WindowType-enum (ExpandedClientAreaHint,
//   NoTitleBarBackgroundHint); https://doc.qt.io/qt-6/qml-qtquick-safearea.html
// The shape of a Mac app's split view made the way an application on Ljós makes
// it: the window system's glass behind a transparent window, a sidebar column
// that only tints it, a hairline, and an opaque canvas for the detail with its
// header in the title band, so the window has one row of chrome. AppKit keeps
// the traffic lights, which sit in that band. Opened by `ljos run` in a real
// window, because `ljos render` has no window backdrop: run.sh captures it with
// the reference app (`--window-of`), over the same colour bars Apple's is over.
//
// The numbers are a starting point to measure, not Apple's: the sidebar's width
// and tints, the band's height and the toggle's inset come from an application
// built on Ljós. The report says how far each is from Apple's.
import QtQuick
import QtQuick.Controls
import QtQuick.Controls.impl

Window {
    id: root

    // run.sh's dark pass writes true here, as it does in Glass.ljos.
    readonly property bool dark: false
    readonly property color canvas: dark ? "#1c1c1e" : "#fafafa"
    readonly property color hairline: dark ? "#24ffffff" : "#14000000"
    // What the sidebar lays over the backdrop: the material carries its own
    // tint, so this one is light. QML's colours are #AARRGGBB; the theme the
    // numbers come from writes CSS's #RRGGBBAA.
    readonly property color glassTint: dark ? "#401e1e20" : "#33f6f6f8"
    readonly property color label: dark ? "#d9ffffff" : "#d9000000"
    // The band the traffic lights sit in: AppKit's title bar, reported as the
    // top safe area, at least 44 as a toolbar is.
    readonly property real chromeHeight: Math.max(44, body.SafeArea.margins.top)
    readonly property real lightsInset: 80
    readonly property int sidebarWidth: 256

    width: 720
    height: 440
    visible: true
    color: "transparent"
    title: ""
    flags: Qt.Window | Qt.ExpandedClientAreaHint | Qt.NoTitleBarBackgroundHint
    backdrop: Window.GlassBackdrop
    // Bottom right of the screen, out of the way, as Apple's scene window is.
    x: Screen.desktopAvailableWidth - width - 8
    y: Screen.desktopAvailableHeight - height - 8

    Component.onCompleted: Qt.styleHints.colorScheme = dark ? Qt.ColorScheme.Dark : Qt.ColorScheme.Light

    Item {
        id: body

        anchors.fill: parent

        Rectangle {
            id: content

            anchors.fill: parent
            anchors.leftMargin: root.sidebarWidth
            color: root.canvas

            Item {
                id: header

                width: parent.width
                height: root.chromeHeight
            }
            Rectangle {
                y: header.height
                width: parent.width
                height: 1
                color: root.hairline
            }
            Text {
                anchors.centerIn: parent
                color: root.label
                font.pixelSize: 13
                text: "Detail"
            }
        }

        Rectangle {
            id: sidebar

            width: root.sidebarWidth
            height: parent.height
            color: root.glassTint

            Button {
                x: root.lightsInset
                y: (root.chromeHeight - height) / 2
                flat: true
                display: AbstractButton.IconOnly
                icon.name: "sidebar.left"
                text: "Hide Sidebar"
                ToolTip.text: text
                ToolTip.visible: hovered
                implicitWidth: 32
                implicitHeight: 28
            }
            Column {
                y: root.chromeHeight + 8
                x: 10
                width: parent.width - 20
                Repeater {
                    model: ["Inbox", "Drafts", "Sent", "Archive", "Trash"]
                    Row {
                        required property string modelData
                        height: 28
                        spacing: 6
                        IconImage {
                            Accessible.ignored: true
                            anchors.verticalCenter: parent.verticalCenter
                            name: "folder"
                            color: root.label
                            sourceSize: Qt.size(16, 16)
                        }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            color: root.label
                            font.pixelSize: 13
                            text: parent.modelData
                        }
                    }
                }
            }
            Rectangle {
                anchors.right: parent.right
                width: 1
                height: parent.height
                color: root.hairline
            }
        }
    }
}
