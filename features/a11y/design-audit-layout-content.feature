# Sources:
#   docs/design/layout.md, docs/design/content.md and docs/design/typography.md (the rules and why)
#   https://www.w3.org/WAI/WCAG22/Understanding/reflow.html
#   https://www.w3.org/WAI/WCAG22/Understanding/visual-presentation.html
#   https://web.dev/articles/cls
#   https://www.nngroup.com/articles/ten-usability-heuristics/
#   https://doc.qt.io/qt-6/qml-qtquick-text.html#textFormat-prop
#   https://webaim.org/techniques/skipnav/ (a skip link shown on focus)
# The design audit is a Ljós extension: Qt has nothing to compare it with.
# The names and roles of the live tree are in design-audit-names-layout-content.feature.

@ljos-only @a11y
Feature: The design audit checks layout and content in the live tree
  How a window looks and what it says are only known once it is laid out
  and drawn. The design audit reads the drawn scene and says where things
  run into each other, miss a line, move after they are shown, or cannot
  be found, and where a text shows what a user should never read, says
  nothing, says it twice, or is too small or too wide to read.

  Rule: Layout, as the window draws it

    Scenario: Two labels placed apart that run into each other
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 400; height: 200
          color: "white"
          Label { x: 20; y: 20; text: "Destination folder" }
          Label { x: 60; y: 22; text: "Downloads" }
        }
        """
      Then the design audit reports "layout-overlap" at line 7

    Scenario: Two labels a layout places side by side
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 400; height: 200
          color: "white"
          RowLayout {
            x: 20; y: 20
            Label { text: "Destination folder" }
            Label { text: "Downloads" }
          }
        }
        """
      Then the design audit does not report "layout-overlap"

    Scenario: One field of a column a little wider than the others
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 320; height: 200
          color: "white"
          Column {
            spacing: 8
            ComboBox { Accessible.name: "Paper"; model: ["A4", "A5"]; width: 200 }
            ComboBox { Accessible.name: "Tray"; model: ["Top", "Bottom"]; width: 200 }
            ComboBox { Accessible.name: "Sides"; model: ["One", "Two"]; width: 240 }
          }
        }
        """
      Then the design audit reports "layout-misaligned" at line 10

    Scenario: A status line that comes late pushes the rows under it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          id: page
          width: 300; height: 300
          color: "white"
          property bool busy: false
          Timer { interval: 200; running: true; onTriggered: page.busy = true }
          Column {
            Label { text: "Saving…"; visible: page.busy }
            Button { text: "Row one" }
            Button { text: "Row two" }
          }
        }
        """
      When 500 milliseconds pass
      Then the design audit reports "layout-shift" at line 10

    Scenario: A status line that has its room from the start
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          id: page
          width: 300; height: 300
          color: "white"
          property bool busy: false
          Timer { interval: 200; running: true; onTriggered: page.busy = true }
          Column {
            Label { text: "Saving…"; opacity: page.busy ? 1 : 0 }
            Button { text: "Row one" }
            Button { text: "Row two" }
          }
        }
        """
      When 500 milliseconds pass
      Then the design audit does not report "layout-shift"

    Scenario: What the user's own click opens is not a shift
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          id: page
          width: 300; height: 300
          color: "white"
          property bool open: false
          Column {
            Button { text: "More"; onClicked: page.open = !page.open }
            Label { text: "The details"; visible: page.open }
            Button { text: "Row two" }
          }
        }
        """
      When the user clicks the "button" "More"
      And 500 milliseconds pass
      Then the design audit does not report "layout-shift"

    Scenario: What moves by itself after a click is still a shift
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          id: page
          width: 300; height: 300
          color: "white"
          property bool busy: false
          Column {
            Button { text: "Save"; onClicked: later.start() }
            Label { text: "Saving…"; visible: page.busy }
            Button { text: "Row two" }
          }
          Timer { id: later; interval: 700; onTriggered: page.busy = true }
        }
        """
      When the user clicks the "button" "Save"
      And 1000 milliseconds pass
      Then the design audit reports "layout-shift" at line 10

    Scenario: What the user's own click slides open is not a shift
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          id: page
          width: 300; height: 300
          color: "white"
          property bool open: false
          Column {
            Button { text: "More"; onClicked: page.open = !page.open }
            Rectangle {
              width: 200; height: page.open ? 80 : 0
              Behavior on height { NumberAnimation { duration: 250 } }
            }
            Button { text: "Row two" }
          }
        }
        """
      When the user clicks the "button" "More"
      And 1000 milliseconds pass
      Then the design audit does not report "layout-shift"

    Scenario: Two popups that both dim the window
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 400; height: 300
          color: "white"
          Popup { modal: true; Component.onCompleted: open(); Label { text: "First" } }
          Popup { modal: true; Component.onCompleted: open(); Label { text: "Second" } }
        }
        """
      Then the design audit reports "layout-stacked-scrims" at line 6

    Scenario: A popup whose page scrolls deep inside its layouts
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            RowLayout {
              anchors.fill: parent
              ColumnLayout {
                Layout.fillWidth: true; Layout.fillHeight: true
                StackLayout {
                  Layout.fillWidth: true; Layout.fillHeight: true
                  Flickable {
                    clip: true; implicitWidth: 280
                    implicitHeight: contentHeight; contentHeight: 600
                  }
                }
              }
            }
          }
        }
        """
      Then the design audit does not report "layout-popup-fit"

    Scenario: A popup whose content asks for more than it has and does not scroll
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            RowLayout {
              anchors.fill: parent
              ColumnLayout {
                Layout.fillWidth: true; Layout.fillHeight: true
                StackLayout {
                  Layout.fillWidth: true; Layout.fillHeight: true
                  Item { implicitWidth: 280; implicitHeight: 600 }
                }
              }
            }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A popup whose fixed content overflows beside a small scroller
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            ColumnLayout {
              anchors.fill: parent
              Item { implicitWidth: 280; implicitHeight: 600 }
              ScrollView {
                Layout.fillWidth: true; implicitHeight: 60
                TextArea {}
              }
            }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A popup whose fixed content overflows beside a tall scroller in a row
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            RowLayout {
              anchors.fill: parent
              Item { implicitWidth: 140; implicitHeight: 600 }
              Flickable {
                implicitWidth: 140; implicitHeight: 600
                contentHeight: 600
              }
            }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A popup whose content a layout keeps high overflows beside a tall scroller
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            RowLayout {
              anchors.fill: parent
              Item { implicitWidth: 140; Layout.preferredHeight: 600 }
              Flickable {
                Layout.fillHeight: true
                implicitWidth: 140; implicitHeight: 600
                contentHeight: 600
              }
            }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A popup whose scroller the layout does not let shrink
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            ColumnLayout {
              anchors.fill: parent
              Flickable {
                Layout.fillWidth: true; Layout.preferredHeight: 600
                implicitWidth: 280; contentHeight: 600
              }
            }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A popup whose scroller fills an item the layout keeps at its size
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            ColumnLayout {
              anchors.fill: parent
              Item {
                implicitWidth: 280; implicitHeight: 600
                Flickable { anchors.fill: parent; contentHeight: 600 }
              }
            }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A popup whose fixed content overflows beside a hidden scroller
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            ColumnLayout {
              anchors.fill: parent
              Item { implicitWidth: 280; implicitHeight: 600 }
              Flickable {
                visible: false; implicitWidth: 280; implicitHeight: 600
                contentHeight: 600
              }
            }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A popup whose content size its scroller of no size of its own scrolls through
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            contentHeight: 600
            contentItem: Flickable { clip: true; contentHeight: 600 }
          }
        }
        """
      Then the design audit does not report "layout-popup-fit"

    Scenario: A popup whose scroller fills the item that asks for its size
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            padding: 0
            contentItem: Item {
              implicitWidth: 280; implicitHeight: 600
              Flickable { anchors.fill: parent; contentHeight: 600 }
            }
          }
        }
        """
      Then the design audit does not report "layout-popup-fit"

    Scenario: A popup whose scroller a column keeps at its own height
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            contentItem: Column {
              Flickable { width: 280; implicitHeight: 600; contentHeight: 900 }
            }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A popup whose row keeps the margins of a fixed item beside a scroller
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            padding: 0
            contentItem: RowLayout {
              Item {
                implicitWidth: 140; implicitHeight: 200
                Layout.topMargin: 100; Layout.bottomMargin: 100
              }
              Flickable {
                Layout.fillHeight: true
                implicitWidth: 140; implicitHeight: 600; contentHeight: 600
              }
            }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A popup whose column of uniform cells keeps each as high as the highest minimum
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            padding: 0
            contentItem: ColumnLayout {
              uniformCellSizes: true
              Flickable {
                Layout.fillHeight: true
                implicitWidth: 280; implicitHeight: 200; contentHeight: 600
              }
              Flickable {
                Layout.fillHeight: true; Layout.minimumHeight: 180
                implicitWidth: 280; implicitHeight: 200; contentHeight: 600
              }
            }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A popup whose scroller cannot move across the way its content overflows
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            StackLayout {
              anchors.fill: parent
              Flickable {
                clip: true; implicitWidth: 280
                implicitHeight: 600; contentHeight: 600
                flickableDirection: Flickable.HorizontalFlick
              }
            }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A popup whose page scrolls beside an item of a height of its own
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            StackLayout {
              anchors.fill: parent
              Item {
                implicitWidth: 280; implicitHeight: 600
                Item { width: 280; height: 600 }
                Flickable { anchors.fill: parent; clip: true; contentHeight: 600 }
              }
            }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A popup whose scroller nothing makes smaller than its own height
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240; clip: true
            StackLayout {
              anchors.fill: parent
              Item {
                implicitWidth: 280; implicitHeight: 600
                Flickable {
                  clip: true; width: 280
                  implicitHeight: 600; contentHeight: 900
                }
              }
            }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A popup whose loader makes the scroller it loads as small as the page it is given
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            ColumnLayout {
              anchors.fill: parent
              Loader {
                Layout.fillWidth: true; Layout.fillHeight: true
                Layout.preferredHeight: 600
                sourceComponent: Flickable { clip: true; contentHeight: 600 }
              }
            }
          }
        }
        """
      Then the design audit does not report "layout-popup-fit"

    Scenario: A popup whose view scrolls by its bar where the pointer cannot
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            contentItem: ScrollView {
              implicitWidth: 280; implicitHeight: 600
              Flickable {
                contentHeight: 600
                flickableDirection: Flickable.HorizontalFlick
              }
            }
          }
        }
        """
      Then the design audit does not report "layout-popup-fit"

    Scenario: A popup whose view has its bar switched off where the pointer cannot scroll
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320; height: 240
            contentItem: ScrollView {
              implicitWidth: 280; implicitHeight: 600
              ScrollBar.vertical.policy: ScrollBar.AlwaysOff
              Flickable {
                contentHeight: 600
                flickableDirection: Flickable.HorizontalFlick
              }
            }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A popup whose label wraps to the width it is given
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            width: 320
            Label {
              width: 296; wrapMode: Text.Wrap
              text: "Every word of this sentence wraps onto a line of its own " +
                    "inside the popup, which is narrower than it would be in one line."
            }
          }
        }
        """
      Then the design audit does not report "layout-popup-fit"

    Scenario: A dialog whose header holds an item wider than the dialog
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 700; height: 500
          color: "white"
          Dialog {
            Component.onCompleted: open()
            width: 320
            header: Item {
              implicitWidth: 600; implicitHeight: 40
              Rectangle { width: 600; height: 40; color: "gray" }
            }
            Label { text: "Body" }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A dialog whose footer holds an item wider than the dialog
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 700; height: 500
          color: "white"
          Dialog {
            Component.onCompleted: open()
            width: 320
            footer: Item {
              implicitWidth: 600; implicitHeight: 40
              Rectangle { width: 600; height: 40; color: "gray" }
            }
            Label { text: "Body" }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A dialog of no size that holds only a header
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 700; height: 500
          color: "white"
          Dialog {
            Component.onCompleted: open()
            width: 0; height: 0
            header: Label { text: "Saved"; padding: 12 }
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A dialog of no size that holds only a footer
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 700; height: 500
          color: "white"
          Dialog {
            Component.onCompleted: open()
            width: 0; height: 0
            standardButtons: Dialog.Ok
          }
        }
        """
      Then the design audit reports "layout-popup-fit" at line 7

    Scenario: A dialog that holds only a header and has room for it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 700; height: 500
          color: "white"
          Dialog {
            Component.onCompleted: open()
            header: Label { text: "Saved"; padding: 12 }
          }
        }
        """
      Then the design audit does not report "layout-popup-fit"

    Scenario: A popup drawn at twice its size whose scroller reaches all it holds
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            x: 100; y: 100
            width: 160; height: 120
            scale: 2
            contentItem: Flickable {
              clip: true
              implicitWidth: 136; implicitHeight: 600
              contentHeight: 600
              Rectangle { width: 136; height: 600; color: "gray" }
            }
          }
        }
        """
      Then the design audit does not report "layout-popup-fit"

    Scenario: A popup whose scroller is turned on its side
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 600; height: 500
          color: "white"
          Popup {
            Component.onCompleted: open()
            x: 100; y: 100
            width: 160; height: 160
            contentItem: Item {
              implicitWidth: 136; implicitHeight: 600
              Flickable {
                anchors.centerIn: parent
                width: 136; height: 136
                rotation: 90
                clip: true
                contentWidth: 600
                flickableDirection: Flickable.HorizontalFlick
                Rectangle { width: 600; height: 136; color: "gray" }
              }
            }
          }
        }
        """
      Then the design audit does not report "layout-popup-fit"

    Scenario: A split handle that draws nothing
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 400; height: 200
          color: "white"
          SplitView {
            anchors.fill: parent
            handle: Item { implicitWidth: 6 }
            Rectangle { SplitView.preferredWidth: 150; color: "white" }
            Rectangle { SplitView.fillWidth: true; color: "white" }
          }
        }
        """
      Then the design audit reports "layout-resize-handle" at line 8

    Scenario: A wrapped row of buttons that starts a line with a separator
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 200; height: 160
          color: "white"
          Flow {
            width: parent.width; spacing: 6
            Repeater {
              model: ["Cut", "Copy", "Paste", "Undo"]
              Row {
                spacing: 6
                Rectangle { width: 1; height: 24; color: "#767676" }
                Button { text: modelData }
              }
            }
          }
        }
        """
      Then the design audit reports "layout-wrap-separator" at line 12

    Scenario: A wrapped row that hides the separator at a line's start by its opacity
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 200; height: 160
          color: "white"
          Flow {
            width: parent.width; spacing: 6
            Repeater {
              model: ["Cut", "Copy", "Paste", "Undo"]
              Row {
                spacing: 6
                Rectangle { width: 1; height: 24; color: "#767676"; opacity: parent.x === 0 ? 0 : 1 }
                Button { text: modelData }
              }
            }
          }
        }
        """
      Then the design audit does not report "layout-wrap-separator"

    Scenario: A wrapped row whose spacer, which paints nothing, starts a line
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 200; height: 160
          color: "white"
          Flow {
            width: parent.width; spacing: 6
            Text { text: "Frames recorded" }
            Item { width: 150; height: 1 }
            Button { text: "Record" }
            Button { text: "Clear" }
          }
        }
        """
      Then the design audit does not report "layout-wrap-separator"

    Scenario: A menu a repeater fills with twelve items and no group
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 300; height: 500
          color: "white"
          Menu {
            Component.onCompleted: open()
            Repeater { model: 12; MenuItem { text: "Item " + (index + 1) } }
          }
        }
        """
      Then the design audit reports "layout-menu-ungrouped" at line 6

    Scenario: Text that keeps its own width in a narrow window
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          anchors.fill: parent
          color: "white"
          Flickable {
            anchors.fill: parent
            contentWidth: notes.width; contentHeight: notes.height
            clip: true
            Label { id: notes; width: 640; wrapMode: Text.Wrap; text: "Release notes. ".repeat(300) }
          }
        }
        """
      When the design audit runs at font scale 1 and window size 320x480
      Then the design audit reports "layout-reflow" at line 6

    Scenario: Text that takes the width of a narrow window
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          anchors.fill: parent
          color: "white"
          Flickable {
            id: view
            anchors.fill: parent
            contentWidth: width; contentHeight: notes.height
            clip: true
            Label { id: notes; width: view.width; wrapMode: Text.Wrap; text: "Release notes. ".repeat(300) }
          }
        }
        """
      When the design audit runs at font scale 1 and window size 320x480
      Then the design audit does not report "layout-reflow"

    Scenario: A side panel that keeps its width crushes the column that fills
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 400; height: 200
          color: "white"
          RowLayout {
            width: 300; height: 100
            ColumnLayout {
              Layout.fillWidth: true
              RowLayout {
                Flow {
                  Layout.fillWidth: true
                  Button { implicitWidth: 80; text: "Open" }
                  Button { implicitWidth: 80; text: "Save" }
                }
                Button { implicitWidth: 80; text: "Send" }
              }
            }
            Rectangle { Layout.preferredWidth: 180; Layout.fillHeight: true; color: "#eee" }
          }
        }
        """
      Then the design audit reports "layout-fill-crushed" at line 9

    Scenario: A column that fills with a minimum of its own
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 400; height: 200
          color: "white"
          RowLayout {
            width: 300; height: 100
            ColumnLayout {
              Layout.fillWidth: true
              Layout.minimumWidth: 165
              RowLayout {
                Flow {
                  Layout.fillWidth: true
                  Button { implicitWidth: 80; text: "Open" }
                  Button { implicitWidth: 80; text: "Save" }
                }
                Button { implicitWidth: 80; text: "Send" }
              }
            }
            Rectangle { Layout.preferredWidth: 120; Layout.fillHeight: true; color: "#eee" }
          }
        }
        """
      Then the design audit does not report "layout-fill-crushed"

    Scenario: A row that fills and holds items of no size
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 400; height: 200
          color: "white"
          RowLayout {
            width: 300; height: 100
            Row {
              Layout.fillWidth: true
              spacing: 40
              Button { implicitWidth: 80; text: "Open" }
              Item { width: 0; height: 0 }
              Item { width: 0; height: 0 }
            }
            Rectangle { Layout.preferredWidth: 180; Layout.fillHeight: true; color: "#eee" }
          }
        }
        """
      Then the design audit does not report "layout-fill-crushed"

    Scenario: A row that fills and holds items of negative size, which it still spaces
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 400; height: 200
          color: "white"
          RowLayout {
            width: 300; height: 100
            Row {
              Layout.fillWidth: true
              spacing: 40
              Button { implicitWidth: 80; text: "Open" }
              Item { width: -1; height: -1 }
              Item { width: -1; height: -1 }
            }
            Rectangle { Layout.preferredWidth: 180; Layout.fillHeight: true; color: "#eee" }
          }
        }
        """
      Then the design audit reports "layout-fill-crushed" at line 9

    Scenario: A column that fills and holds a repeater
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 400; height: 300; color: "white"
          ColumnLayout {
            width: 400
            spacing: 8
            Label { text: "Heading"; color: "black" }
            ColumnLayout {
              Layout.fillWidth: true
              spacing: 8
              Repeater {
                model: 2
                delegate: Button { text: "Row " + index }
              }
            }
          }
        }
        """
      Then the design audit does not report "layout-fill-crushed"

    Scenario: A row too short for its content and the style's padding
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 400; height: 200
          color: "white"
          ItemDelegate {
            x: 10; y: 10; width: 300; height: 28
            contentItem: RowLayout {
              Label { text: "Medium"; Layout.fillWidth: true }
            }
          }
        }
        """
      Then the design audit reports "layout-content-overflow" at line 7

    Scenario: A row whose padding leaves its content room
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Layouts
        Rectangle {
          width: 400; height: 200
          color: "white"
          ItemDelegate {
            x: 10; y: 10; width: 300; height: 28
            verticalPadding: 4
            contentItem: RowLayout {
              Label { text: "Medium"; Layout.fillWidth: true }
            }
          }
        }
        """
      Then the design audit does not report "layout-content-overflow"

    Scenario: A button under a layer that only watches presses
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 320; height: 200
          color: "white"
          Button { x: 20; y: 20; text: "Press me" }
          Item {
            anchors.fill: parent
            z: 1
            PointHandler {}
            WheelHandler {}
          }
        }
        """
      Then the design audit does not report "layout-occluded"

    # Where the view's edge cuts the last row is chance (#1097). With
    # nothing to scroll sideways the across bar is not there at all
    # (ScrollBar.AsNeeded); with something, scrolling down still brings
    # the row out from under it.
    Scenario Outline: A scroll view <height> tall, its content <width> wide, cuts a row at its edge without its own bar covering it
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        ScrollView {
          implicitWidth: 200; implicitHeight: <height>
          contentWidth: <width>
          Column {
            CheckBox { text: "One" }
            CheckBox { text: "Two" }
            CheckBox { text: "Three" }
            CheckBox { text: "Four" }
          }
        }
        """
      Then the design audit does not report "layout-occluded"

      Examples:
        | height | width          |
        | 60     | availableWidth |
        | 80     | availableWidth |
        | 90     | availableWidth |
        | 80     | 400            |

    Scenario: A button under a layer that takes presses
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 320; height: 200
          color: "white"
          Button { x: 20; y: 20; text: "Press me" }
          Item {
            anchors.fill: parent
            z: 1
            TapHandler { gesturePolicy: TapHandler.WithinBounds }
          }
        }
        """
      Then the design audit reports "layout-occluded" at line 6

    Scenario: A button under a layer that is not enabled
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 320; height: 200
          color: "white"
          Button { x: 20; y: 20; text: "Press me" }
          Item {
            anchors.fill: parent
            z: 1
            enabled: false
            TapHandler { gesturePolicy: TapHandler.WithinBounds }
          }
        }
        """
      Then the design audit does not report "layout-occluded"

    # What a press beside it closes covers the page only until then, as a
    # menu does, and a command palette stays non-modal so that the window's
    # shortcuts still reach it (#1682).
    Scenario Outline: A button under an open popup that closes with <policy>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 400; height: 300
          color: "white"
          Button { x: 120; y: 120; text: "Save" }
          Popup {
            x: 50; y: 50; width: 300; height: 200
            closePolicy: <policy>
            background: Rectangle { color: "#f4f4f4" }
            contentItem: Label { text: "Recent files" }
            Component.onCompleted: open()
          }
        }
        """
      Then the design audit does not report "layout-occluded"

      Examples:
        | policy                                         |
        | Popup.CloseOnPressOutside                      |
        | Popup.CloseOnPressOutsideParent                |
        | Popup.CloseOnReleaseOutside                    |
        | Popup.CloseOnReleaseOutsideParent              |
        | Popup.CloseOnEscape \| Popup.CloseOnPressOutside |

    Scenario Outline: A button under an open popup that no press closes, with <policy>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 400; height: 300
          color: "white"
          Button { x: 120; y: 120; text: "Save" }
          Popup {
            x: 50; y: 50; width: 300; height: 200
            closePolicy: <policy>
            background: Rectangle { color: "#f4f4f4" }
            contentItem: Label { text: "Recent files" }
            Component.onCompleted: open()
          }
        }
        """
      Then the design audit reports "layout-occluded" on the "button" named "Save"

      Examples:
        | policy              |
        | Popup.NoAutoClose   |
        | Popup.CloseOnEscape |

    # A policy closes nothing where the window has no place to press that it
    # means: the overlay leaves a popup open that is pressed in, or beside
    # it but in its parent.
    Scenario Outline: A button under a popup that closes outside its parent, the window's toolbar, with <policy>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 400; height: 400
          color: "white"
          Button { x: 120; y: 120; text: "Save" }
          Item {
            width: 400; height: 40
            Popup {
              x: 50; y: 50; width: 300; height: 200
              closePolicy: <policy>
              background: Rectangle { color: "#f4f4f4" }
              contentItem: Label { text: "Recent files" }
              Component.onCompleted: open()
            }
          }
        }
        """
      Then the design audit does not report "layout-occluded"

      Examples:
        | policy                            |
        | Popup.CloseOnPressOutsideParent   |
        | Popup.CloseOnReleaseOutsideParent |

    Scenario Outline: A button under a popup that closes outside its parent, which fills the window, with <policy>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 400; height: 400
          color: "white"
          Button { x: 120; y: 120; text: "Save" }
          Popup {
            x: 50; y: 50; width: 300; height: 200
            closePolicy: <policy>
            background: Rectangle { color: "#f4f4f4" }
            contentItem: Label { text: "Recent files" }
            Component.onCompleted: open()
          }
        }
        """
      Then the design audit reports "layout-occluded" on the "button" named "Save"

      Examples:
        | policy                            |
        | Popup.CloseOnPressOutsideParent   |
        | Popup.CloseOnReleaseOutsideParent |

    Scenario: A button under a popup that closes on a press outside it and fills the window
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 400; height: 400
          color: "white"
          Button { x: 120; y: 120; text: "Save" }
          Popup {
            width: 400; height: 400
            closePolicy: Popup.CloseOnPressOutside
            background: Rectangle { color: "#f4f4f4" }
            contentItem: Label { text: "Recent files" }
            Component.onCompleted: open()
          }
        }
        """
      Then the design audit reports "layout-occluded" on the "button" named "Save"

    # Closing the popup takes the button away with the notice.
    Scenario Outline: A button in a <kind> under a notice in the same one
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 400; height: 400
          color: "white"
          <kind> {
            width: 300; height: 200
            contentItem: Item {
              Button { x: 20; y: 20; text: "Save" }
              Rectangle { width: 200; height: 100; color: "#d0ffd0" }
            }
            Component.onCompleted: open()
          }
        }
        """
      When 1 second passes
      Then the design audit reports "layout-occluded" on the "button" named "Save"

      Examples:
        | kind   |
        | Popup  |
        | Dialog |
        | Drawer |

    Scenario: A button in a popup under a second popup that a press beside it closes
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 400; height: 400
          color: "white"
          Component.onCompleted: { form.open(); hint.open() }
          Popup {
            id: form
            width: 300; height: 200
            contentItem: Item {
              Button { x: 20; y: 20; text: "Save" }
            }
          }
          Popup {
            id: hint
            width: 200; height: 120
            background: Rectangle { color: "#f4f4f4" }
            contentItem: Label { text: "Saved a minute ago" }
          }
        }
        """
      Then the design audit does not report "layout-occluded"

    Scenario: A button under a popup of the application's own type that a press beside it closes
      Given the file "Switcher.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Popup {
          x: 50; y: 50; width: 300; height: 200
          background: Rectangle { color: "#f4f4f4" }
          contentItem: TextField {
            placeholderText: "Search"
            placeholderTextColor: "#444444"
            Accessible.name: "Search"
          }
          Component.onCompleted: open()
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 400; height: 300
          color: "white"
          Button { x: 120; y: 120; text: "Save" }
          Switcher {}
        }
        """
      When "Main.qml" is loaded
      Then the design audit does not report "layout-occluded"

    Scenario: A button under a layer whose tap and drag take the press only once it moves
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 320; height: 200
          color: "white"
          Button { x: 20; y: 20; text: "Press me" }
          Item {
            anchors.fill: parent
            z: 1
            TapHandler {}
            DragHandler {}
          }
        }
        """
      Then the design audit does not report "layout-occluded"

    Scenario: A narrow splitter the arrow keys move
      Given the QML:
        """qml
        import QtQuick
        Row {
          width: 480; height: 300
          Rectangle {
            id: list
            width: 200; height: parent.height
            color: "#eeeeee"
            MouseArea {
              anchors.right: parent.right
              width: 6; height: parent.height
              activeFocusOnTab: true
              Accessible.role: Accessible.Splitter
              Accessible.name: "Resize list"
              Accessible.onPressAction: list.width = 200
              Keys.onLeftPressed: list.width -= 16
              Keys.onRightPressed: list.width += 16
            }
          }
          Rectangle { width: 280; height: parent.height; color: "white" }
        }
        """
      Then the design audit does not report "a11y-target-size"

    Scenario: A narrow splitter only the pointer moves
      Given the QML:
        """qml
        import QtQuick
        Row {
          width: 480; height: 300
          Rectangle {
            id: list
            width: 200; height: parent.height
            color: "#eeeeee"
            MouseArea {
              anchors.right: parent.right
              width: 6; height: parent.height
              Accessible.role: Accessible.Splitter
              Accessible.name: "Resize list"
              Accessible.onPressAction: list.width = 200
            }
          }
          Rectangle { width: 280; height: parent.height; color: "white" }
        }
        """
      Then the design audit reports "a11y-target-size" at line 8

    Scenario: A skip link that slides into the window with keyboard focus
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 400; height: 200
          fill: "white"
          Rectangle {
            id: skip
            objectName: "skip"
            x: 12
            y: skip.activeFocus ? 12 : -height - 12
            Behavior on y { NumberAnimation { duration: 150 } }
            width: 160; height: 40
            fill: "white"
            border.color: "black"; border.width: 2
            activeFocusOnTab: true
            Accessible.role: Accessible.Link
            Accessible.name: "Skip to content"
            Text { anchors.centerIn: parent; text: "Skip to content"; color: "black"; Accessible.ignored: true }
          }
        }
        """
      Then the design audit does not report "layout-offscreen"
      And the property "y" of "skip" is -52

    Scenario: A link that stays above the window with keyboard focus
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 400; height: 200
          fill: "white"
          Rectangle {
            x: 12; y: -52
            width: 160; height: 40
            fill: "white"
            border.color: "black"; border.width: 2
            activeFocusOnTab: true
            Accessible.role: Accessible.Link
            Accessible.name: "Skip to content"
            Text { anchors.centerIn: parent; text: "Skip to content"; color: "black"; Accessible.ignored: true }
          }
        }
        """
      Then the design audit reports "layout-offscreen" on the "link" named "Skip to content"

  Rule: Content, as the window says it

    Scenario: An identifier shown as it is stored
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 500; height: 100
          color: "white"
          Label { anchors.centerIn: parent; text: "Closed 3f2c8a1e-9b7d-4c1e-8f2a-5d6e7f8091a2" }
        }
        """
      Then the design audit reports "content-raw-identifier" at line 6

    Scenario: A name shown for what it is
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 500; height: 100
          color: "white"
          Label { anchors.centerIn: parent; text: "Closed “Quarterly report”" }
        }
        """
      Then the design audit does not report "content-raw-identifier"

    Scenario: Markdown marks in plain text
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 360; height: 100
          color: "white"
          Text {
            anchors.centerIn: parent
            textFormat: Text.PlainText
            text: "Run `make build` before **continuing**"
          }
        }
        """
      Then the design audit reports "text-raw-markup" at line 6

    Scenario: The same marks in text that renders them
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 360; height: 100
          color: "white"
          Text {
            anchors.centerIn: parent
            textFormat: Text.MarkdownText
            text: "Run `make build` before **continuing**"
          }
        }
        """
      Then the design audit does not report "text-raw-markup"

    Scenario: A placeholder in angle brackets in plain prose
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 640; height: 100
          color: "white"
          Label {
            x: 16; y: 16
            color: "black"
            text: "Fix works on a maintenance/<date> branch in a new worktree."
          }
        }
        """
      Then the design audit does not report "text-raw-markup"

    Scenario: A tag that rich text drops after one it knows
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 640; height: 100
          color: "white"
          Label {
            x: 16; y: 16
            color: "black"
            text: "<b>Fixed</b> on the branch for <date>"
          }
        }
        """
      Then the design audit reports "text-raw-markup" at line 6

    Scenario: A program's own tag shown as written
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 640; height: 100
          color: "white"
          Label {
            x: 16; y: 16
            color: "black"
            text: "<task-result id=\"7\">Done</task-result>"
          }
        }
        """
      Then the design audit reports "text-raw-markup" at line 6

    Scenario: Rich text that says so in Ljós's own names
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 400; height: 200
          fill: "white"
          Text {
            x: 20; y: 80
            format: Text.RichText
            text: "<b>Bold</b> and <i>italic</i>"
            color: "black"
          }
        }
        """
      Then the design audit does not report "text-raw-markup"

    Scenario: Plain text in Ljós's own names that shows its tags
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 400; height: 200
          fill: "white"
          Text {
            x: 20; y: 80
            format: Text.PlainText
            text: "<b>Bold</b> and <i>italic</i>"
            color: "black"
          }
        }
        """
      Then the design audit reports "text-raw-markup" at line 5

    Scenario: An empty list that shows only its heading
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 300; height: 200
          color: "white"
          ListView {
            anchors.fill: parent
            model: 0
            header: Label { text: "Recent files"; font.bold: true }
            delegate: ItemDelegate { text: "Row" }
          }
        }
        """
      Then the design audit reports "content-empty-state" at line 6

    Scenario: An empty list that says it is empty
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 300; height: 200
          color: "white"
          ListView {
            id: files
            anchors.fill: parent
            model: 0
            delegate: ItemDelegate { text: "Row" }
          }
          Label { anchors.centerIn: files; visible: files.count === 0; text: "No recent files yet" }
        }
        """
      Then the design audit does not report "content-empty-state"

    Scenario: An error that says its title again
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 400; height: 160
          color: "white"
          Column {
            spacing: 4
            Label { text: "The export could not be finished." }
            Label { text: "The export could not be finished." }
          }
        }
        """
      Then the design audit reports "content-repeated-text" at line 9

    Scenario: Rows a user cannot tell apart
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 300; height: 200
          color: "white"
          ListView {
            anchors.fill: parent
            model: 5
            delegate: ItemDelegate { width: ListView.view.width; text: "Run command" }
          }
        }
        """
      Then the design audit reports "content-identical-rows" at line 6

    Scenario: Rows named for what they are
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 300; height: 200
          color: "white"
          ListView {
            anchors.fill: parent
            model: ["Build", "Test", "Deploy", "Clean", "Lint"]
            delegate: ItemDelegate { width: ListView.view.width; text: "Run " + modelData }
          }
        }
        """
      Then the design audit does not report "content-identical-rows"

    Scenario: One action named two ways
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 400; height: 200
          color: "white"
          Column {
            spacing: 8
            Button { text: "Try again" }
            Button { text: "Retry" }
          }
        }
        """
      Then the design audit reports "content-inconsistent-words" at line 8
      And the design audit reports "content-inconsistent-words" at line 9

    Scenario: A menu item switched off with nothing to say why
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 300; height: 200
          color: "white"
          Menu {
            Component.onCompleted: open()
            MenuItem { text: "Copy" }
            MenuItem { text: "Paste"; enabled: false }
          }
        }
        """
      Then the design audit reports "content-disabled-no-reason" at line 9

    Scenario: A menu item switched off that says what turns it on
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 300; height: 200
          color: "white"
          Menu {
            Component.onCompleted: open()
            MenuItem { text: "Copy" }
            MenuItem {
              text: "Paste"; enabled: false
              Accessible.description: "Copy something first"
            }
          }
        }
        """
      Then the design audit does not report "content-disabled-no-reason"

    Scenario: A caption drawn too small to read
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 300; height: 100
          color: "white"
          Label { x: 20; y: 20; text: "Updated just now"; font.pixelSize: 8 }
        }
        """
      Then the design audit reports "text-too-small" at line 6

    Scenario: A paragraph as wide as a wide window
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 1000; height: 400
          color: "white"
          Label {
            x: 20; width: 960; wrapMode: Text.Wrap
            text: "Each line of this paragraph runs the whole width of the window. ".repeat(12)
          }
        }
        """
      Then the design audit reports "text-line-length" at line 6

    Scenario: A paragraph with a measure of its own
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 1000; height: 400
          color: "white"
          Label {
            x: 20; width: 360; wrapMode: Text.Wrap
            text: "Each line of this paragraph runs the whole width of the window. ".repeat(12)
          }
        }
        """
      Then the design audit does not report "text-line-length"

    Scenario: A paragraph as wide as a wide window, wrapped in Ljós's own names
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          width: 1000; height: 400
          fill: "white"
          Text {
            x: 20; width: 960; wrap: Text.Wrap
            text: "Each line of this paragraph runs the whole width of the window. ".repeat(12)
          }
        }
        """
      Then the design audit reports "text-line-length" at line 5
