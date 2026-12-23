# Sources:
#   docs/DIALECT.md §4.1 (modules) and §4.14 (every Qt construct, and where it goes)
#   https://github.com/hal-c2/ljos-ui/issues/1688
#   https://doc.qt.io/qt-6/qml-qtquick-matrix4x4.html
#   https://doc.qt.io/qt-6/qml-qtquick-mouseevent.html
#   https://doc.qt.io/qt-6/qml-qtquick-closeevent.html
#   https://doc.qt.io/qt-6/qml-qtquick-palette.html
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html#application-prop
#   https://doc.qt.io/qt-6/qml-qt-labs-platform-menubar.html
# Measured on Qt 6.12.1 (qml6, offscreen).
# `Ljos.Ui` is Ljós's own module, so a scenario that lowers is `@ljos-only`. In those a Rectangle's
# `fill` is what says that the file was lowered: a file the pass kept would still have its `color`.

Feature: Types Ljós has under Qt's names have a name in its own API
  A file is not kept as Qt's QML because Ljós's API only never named a
  type Ljós has. What Qt Quick says the same is `Ljos.Ui`'s as it is; the
  system's menus, which share the controls' names, are a module of their
  own, `Ljos.Platform.Menus`.

  Rule: Qt Quick's types are Ljos.Ui's under the same names

    @qt-parity
    Scenario: A handler's parameter and a property name their types
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"; width: 100; height: 100
          property real at: -1
          property MouseEvent last: null
          property PaintedItem painted: null
          function place(mouse: MouseEvent): real { return mouse.x }
          MouseArea {
            anchors.fill: parent
            onClicked: function (mouse: MouseEvent) { root.at = root.place(mouse) }
          }
        }
        """
      When the user presses the pointer at 40, 50
      And the user releases the pointer at 40, 50
      Then the property "at" of "root" is 40
      And the property "last" of "root" is null
      And the property "painted" of "root" is null

    @ljos-only
    Scenario: Lowered, a handler's parameter and a property name their types
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Rectangle {
          id: root; objectName: "root"; width: 100; height: 100; color: "#204060"
          property real at: -1
          property MouseEvent last: null
          property PaintedItem painted: null
          function place(mouse: MouseEvent): real { return mouse.x }
          MouseArea {
            anchors.fill: parent
            onClicked: function (mouse: MouseEvent) { root.at = root.place(mouse) }
          }
        }
        """
      When the user presses the pointer at 40, 50
      And the user releases the pointer at 40, 50
      Then the property "fill" of "root" is "#204060"
      And the property "at" of "root" is 40
      And the property "last" of "root" is null
      And the property "painted" of "root" is null

    @ljos-only
    Scenario: Lowered, an item is placed by a matrix
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Rectangle {
          objectName: "back"; width: 100; height: 100; color: "#ffffff"
          Rectangle {
            width: 10; height: 10; color: "#000000"
            transform: Matrix4x4 { matrix: Qt.matrix4x4(1, 0, 0, 30, 0, 1, 0, 20, 0, 0, 1, 0, 0, 0, 0, 1) }
          }
        }
        """
      Then the property "fill" of "back" is "#ffffff"
      And the pixel at 5, 5 of the window is "#ffffff"
      And the pixel at 35, 25 of the window is "#000000"

    @ljos-only
    Scenario: Lowered, a control takes a whole palette
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          objectName: "back"; width: 100; height: 100; color: "#204060"
          Button {
            objectName: "b"
            palette: Palette { button: "#ff0000"; disabled.button: "#0000ff" }
          }
        }
        """
      Then the property "fill" of "back" is "#204060"
      And the property "palette.button" of "b" is "#ff0000"
      And the property "palette.disabled.button" of "b" is "#0000ff"

    @qt-parity
    Scenario: A property holds a display, and a window's handler names what it is given
      Given the QML:
        """qml
        import QtQuick
        Window {
          objectName: "window"; width: 100; height: 100; visible: true
          property ScreenInfo shown: Qt.application.screens[0]
          property bool wide: shown.width > 0
          property int asked: 0
          onClosing: function (close: CloseEvent) { asked += 1; close.accepted = asked > 1 }
        }
        """
      Then the property "wide" of "window" is true
      When the method "close" of "window" is called
      Then the property "asked" of "window" is 1
      And the property "visible" of "window" is true

    @ljos-only
    Scenario: Lowered, a property holds a display, and a window's handler names what it is given
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Window {
          objectName: "window"; width: 100; height: 100; visible: true
          property ScreenInfo shown: Qt.application.screens[0]
          property bool wide: shown.width > 0
          property int asked: 0
          onClosing: function (close: CloseEvent) { asked += 1; close.accepted = asked > 1 }
          Rectangle { objectName: "back"; color: "#204060" }
        }
        """
      Then the property "fill" of "back" is "#204060"
      And the property "wide" of "window" is true
      When the method "close" of "window" is called
      Then the property "asked" of "window" is 1
      And the property "visible" of "window" is true

    @ljos-only @headless
    Scenario: A file migrated with its handlers' parameters typed passes the check
      Given the file "Pad.qml":
        """qml
        import QtQuick
        Rectangle {
          id: root; width: 100; height: 100
          property real at: 0
          MouseArea {
            anchors.fill: parent; hoverEnabled: true
            onPositionChanged: function (mouse: MouseEvent) { root.at = mouse.x }
            onWheel: function (wheel: WheelEvent) { root.at += wheel.angleDelta.y }
          }
          DropArea {
            anchors.fill: parent
            onEntered: function (drag: DragEvent) { drag.accepted = false }
          }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Pad.qml"
      And the file "Pad.ljos" mentions "(mouse: MouseEvent)"
      And the file "Pad.ljos" mentions "(wheel: WheelEvent)"
      And the file "Pad.ljos" mentions "(drag: DragEvent)"
      When the author runs "ljos check ."
      Then the command exits with status 0

  Rule: The parts of a family are in a module of the family's

    @ljos-only
    Scenario: Lowered, Fusion's shades are Ljos.Controls.Fusion's
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Fusion
        Rectangle {
          objectName: "edge"; width: 100; height: 100; color: Fusion.outline(b.palette)
          Button { id: b; palette.button: "#808080"; palette.window: "#808080" }
        }
        """
      Then the property "fill" of "edge" is "#5b5b5b"

    @ljos-only
    Scenario: Lowered, the system's menu bar is the same
      Given the system shows menu bars of its own
      And Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        import Qt.labs.platform
        Window {
          id: window; objectName: "window"; width: 200; height: 100; visible: true
          property int made: 0
          Rectangle { objectName: "back"; color: "#204060" }
          MenuBar {
            Menu {
              title: "&File"
              MenuItem { text: "&New"; shortcut: "Ctrl+N"; onTriggered: window.made++ }
              MenuSeparator { }
              MenuItem { text: "Beenden"; role: MenuItem.QuitRole }
            }
          }
        }
        """
      Then the property "fill" of "back" is "#204060"
      And the system's menu bar is:
        """
        Application
          Beenden
        File
          New  ⌘N
        """
      When the user chooses "File > New" in the system's menu bar
      Then the property "made" of "window" is 1

    @qt-parity
    Scenario: The menu is the one of the last import that has it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import Qt.labs.platform
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"
          property bool drawn: "popupType" in menu
          Menu { id: menu }
        }
        """
      Then the property "drawn" of "root" is true

    @ljos-only @headless
    Scenario: A file whose menu would be the system's once migrated is kept
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import Qt.labs.platform
        import QtQuick.Controls.Basic
        Item { Menu { } }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "kept ./Main.qml:5:8"
      And the command's output mentions "Ljos.Platform.Menus, which the lowered file imports later, has a `Menu` that would be found first"
      And the file "Main.qml" mentions "import Qt.labs.platform"

    @ljos-only
    Scenario: A file of Ljós's API has the settings and the controls' menu beside the system's
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Platform
        import Ljos.Controls.Basic
        import Ljos.Platform.Menus as System
        Item {
          width: 100; height: 100
          Settings { category: "window" }
          Menu { objectName: "controls"; title: "Edit"; MenuItem { text: "Copy" } }
          System.MenuBar { System.Menu { objectName: "system"; title: "File"; System.MenuItem { text: "New" } } }
        }
        """
      Then the property "count" of "controls" is 1
      And the property "title" of "system" is "File"

    @ljos-only
    Scenario: Lowered, a 3D scene's ready-made effects are the same
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Effects
        Rectangle {
          objectName: "back"; width: 200; height: 200; color: "black"
          View3D {
            anchors.fill: parent
            environment: SceneEnvironment {
              clearColor: "black"; backgroundMode: SceneEnvironment.Color
              effects: HDRBloomTonemap { exposure: -1 }
            }
            OrthographicCamera { z: 600 }
            Model {
              source: "#Rectangle"
              materials: DefaultMaterial { lighting: DefaultMaterial.NoLighting; diffuseColor: "red" }
            }
          }
        }
        """
      Then the property "fill" of "back" is "#000000"
      And the pixel at 100, 100 of the window is within 3 of "#bc0000"
