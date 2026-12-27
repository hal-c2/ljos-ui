# Sources:
#   docs/DIALECT.md §4.3 (Screen.points), §4.14 (the items whose lowering is "none")
#   https://doc.qt.io/qt-6/qml-qtquick-textinput.html
#   https://doc.qt.io/qt-6/qml-qtquick-keys.html
#   https://doc.qt.io/qt-6/qml-qtquick-shortcut.html
#   https://doc.qt.io/qt-6/qml-qtquick-focusscope.html
#   https://doc.qt.io/qt-6/qml-qtquick-application.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-overlay.html
#   https://doc.qt.io/qt-6/qml-qtquick-screen.html
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
#   https://doc.qt.io/qt-6/qml-qtquick-gridview.html
#   https://doc.qt.io/qt-6/qml-qtquick-pathview.html
#   https://doc.qt.io/qt-6/qml-qtquick-canvas.html
#   https://doc.qt.io/qt-6/qml-qtquick-keynavigation.html
#   https://doc.qt.io/qt-6/qml-qtquick-translate.html
#   https://doc.qt.io/qt-6/qml-qtquick-rotation.html
#   https://doc.qt.io/qt-6/qml-qtquick-scale.html
#   https://doc.qt.io/qt-6/qml-qtquick-layoutmirroring.html
#   https://doc.qt.io/qt-6/qml-qtquick-frameanimation.html
#   https://doc.qt.io/qt-6/qml-qtquick-effects-rectangularshadow.html
#   https://doc.qt.io/qt-6/qml-qtquick-effects-multieffect.html
#   https://doc.qt.io/qt-6/qstylehints.html (accessibility, motionPreference: Qt 6.12)
# Verified on Qt 6.11.2 (qml6, offscreen).
# `Ljos.Ui` is Ljós's own module. The items here are Qt Quick's as they are, under the same names,
# so each Ljós file below is the Qt file with its import changed, and holds the numbers the Qt file
# holds in the feature that pins the item. `Screen.points` is Ljós's own: Qt has a `pointSize` in
# the place of it.

Feature: The items Ljós's API has as Qt Quick has them
  An image, a flickable, a text field, its keys, its shortcuts and the
  platform's standard keys, a focus scope, the application, what it
  says to assistive technology, the window and screen it is shown on, a
  grid, a path view, a canvas, key navigation, an item's transforms,
  mirroring, an animation run on every update of the window, a shadow, an effect and the motion
  the user prefers say the one thing they are in Qt Quick, so Ljós's API has them under
  the same names. A file written for Qt Quick that uses them is lowered
  with nothing changed for them.

  Rule: A file in Ljós's API has them

    @ljos-only
    Scenario: A field takes text, its keys and a shortcut, and says its name
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          id: root
          objectName: "root"
          width: 200; height: 100
          property int escapes: 0
          property int finds: 0
          TextInput {
            objectName: "field"
            width: 200; height: 20
            focus: true
            Accessible.name: "Search"
            Keys.onEscapePressed: root.escapes += 1
          }
          Shortcut { sequence: "Ctrl+F"; onActivated: root.finds += 1 }
        }
        """
      When the user types "abc"
      Then the property "text" of "field" is "abc"
      When the user presses "Escape"
      Then the property "escapes" of "root" is 1
      When the user presses "Ctrl+F"
      Then the property "finds" of "root" is 1
      And the accessibility tree has a "textinput" named "Search"

    @ljos-only
    Scenario: A flickable of an image, an editor, metrics and a drop area
      Given the QML:
        """ljos
        import Ljos.Ui
        Flickable {
          objectName: "list"
          width: 100; height: 100
          contentHeight: 300
          contentY: 40
          Image { objectName: "picture"; width: 20; height: 20; fillMode: Image.PreserveAspectFit }
          TextEdit { id: editor; objectName: "editor"; y: 30; text: "one\ntwo" }
          TextMetrics { id: metrics; objectName: "metrics"; font: editor.font; text: "one" }
          FontMetrics { id: fontMetrics; objectName: "fontMetrics"; font: editor.font }
          DropArea { objectName: "drop"; width: 100; height: 100 }
          property bool measured: metrics.width > 0 && fontMetrics.height > 0
        }
        """
      Then the property "contentY" of "list" is 40
      And the property "fillMode" of "picture" is 1
      And the property "lineCount" of "editor" is 2
      And the property "measured" of "list" is true
      And the property "containsDrag" of "drop" is false

    @ljos-only
    Scenario: A window of Ljós's API shows its colour
      Given the QML:
        """ljos
        import Ljos.Ui
        Window {
          objectName: "window"
          width: 120; height: 80
          visible: true
          color: "#336699"
        }
        """
      Then the pixel at 60, 40 of the window is "#336699"

    # The views and the canvas are Qt's (§4.8, §4.14): each says in Ljós's API the one thing it says
    # in Qt Quick. The numbers are those the views' features pin, in Qt's QML.
    @ljos-only
    Scenario: A grid, a path view and a canvas
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          id: root
          objectName: "root"
          width: 200; height: 200
          property int paints: 0
          GridView {
            objectName: "grid"
            width: 100; height: 100; cellWidth: 50; cellHeight: 50
            model: 6
            delegate: Item { width: 50; height: 50 }
          }
          PathView {
            objectName: "ring"
            width: 100; height: 100
            model: 3
            delegate: Item { width: 10; height: 10 }
            path: Path { startX: 0; startY: 50; PathLine { x: 100; y: 50 } }
          }
          Canvas { width: 10; height: 10; onPaint: root.paints++ }
        }
        """
      When 200 milliseconds pass
      Then the property "count" of "grid" is 6
      And the property "count" of "ring" is 3
      And the property "paints" of "root" is 1

    # An item's key navigation (§4.10) and the transforms of its list are Qt's too. The numbers are
    # those features/items/transform.feature pins, in Qt's QML. What `mapToItem` gives has no type
    # yet, so the file's scripts are JavaScript.
    @ljos-only
    Scenario: Key navigation and transforms
      Given the QML:
        """ljos
        pragma Scripts: JavaScript
        import Ljos.Ui
        Item {
          id: root
          objectName: "root"
          width: 200; height: 200
          property string active: Window.activeFocusItem?.objectName ?? ""
          property real atX: -1
          property real atY: -1
          function probe() { const at = box.mapToItem(root, 0, 0); atX = at.x; atY = at.y }
          Item { id: a; objectName: "a"; focus: true; KeyNavigation.right: b }
          Item { id: b; objectName: "b" }
          Item {
            id: box; x: 10; y: 20; width: 100; height: 50
            transform: [Translate { x: 5 }, Scale { xScale: 2 }, Rotation { angle: 180 }]
          }
        }
        """
      When the method "probe" of "root" is called
      And the user presses "Right"
      Then the property "atX" of "root" is within 0.001 of 0
      And the property "atY" of "root" is within 0.001 of 20
      And the property "active" of "root" is "b"

    # The size is features/window/application.feature's: the application's font, which text has
    # when nothing sets one, read from Ljos.Ui as from Qt Quick.
    @ljos-only
    Scenario: A focus scope, a shortcut on a standard key and the application's font
      Given the QML:
        """ljos
        import Ljos.Ui
        FocusScope {
          id: root
          objectName: "root"
          width: 200; height: 100
          focus: true
          property int finds: 0
          property int size: Application.font.pixelSize
          TextInput { objectName: "field"; width: 200; height: 20; focus: true }
          Shortcut { sequences: [StandardKey.Find]; onActivated: root.finds += 1 }
        }
        """
      Then the property "activeFocus" of "field" is true
      And the property "size" of "root" is 12
      When the user presses "Ctrl+F"
      Then the property "finds" of "root" is 1

    # The key's kind is Ljos.Ui's EnterKeyType, whose values are Qt.EnterKeyType's.
    @ljos-only @api-QtQuick.EnterKey.type
    Scenario: The kind of Enter key a text input asks for
      Given the QML:
        """ljos
        import Ljos.Ui
        TextInput {
          objectName: "root"
          property bool searches: EnterKey.type === EnterKeyType.Search
          EnterKey.type: EnterKeyType.Search
        }
        """
      Then the property "searches" of "root" is true

  Rule: Mirroring, per-update animations, shadows, effects and the motion preference are Ljos.Ui's

    # The numbers are features/layouts/layout-mirroring.feature's: 200 wide, less 40, less 7.
    @ljos-only
    Scenario: A file in Ljós's API mirrors its children's anchors and reads that it does
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          objectName: "root"
          width: 200; height: 100
          LayoutMirroring.enabled: true
          LayoutMirroring.childrenInherit: true
          readonly property bool mirrored: LayoutMirroring.enabled
          Item { objectName: "child"; width: 40; height: 10; anchors.left: parent.left; anchors.leftMargin: 7 }
        }
        """
      Then the property "mirrored" of "root" is true
      And the property "x" of "child" is 153

    @ljos-only
    Scenario: A FrameAnimation of Ljós's API counts the updates it runs on
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          id: root
          objectName: "root"
          property int ticks: 0
          FrameAnimation { id: updates; running: true; onTriggered: root.ticks++ }
          readonly property bool counted: root.ticks > 0 && root.ticks === updates.currentFrame
        }
        """
      When 300 milliseconds pass
      Then the property "counted" of "root" is true

    # The defaults are features/items/rectangular-shadow.feature's.
    @ljos-only
    Scenario: A shadow and an effect of Ljós's API are made
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          width: 200; height: 200
          Rectangle { id: card; width: 100; height: 100; fill: "white" }
          RectangularShadow { objectName: "shadow"; anchors.fill: card; offset.y: 4 }
          MultiEffect { objectName: "effect"; source: card; anchors.fill: card; shadowEnabled: true }
        }
        """
      Then the property "blur" of "shadow" is 10
      And the property "offset.y" of "shadow" is 4
      And the property "shadowEnabled" of "effect" is true

    # Qt 6.11's description of `Qt` has no MotionPreference (6.12 documents it), so Ljós writes
    # it by hand; its keys are named as ContrastPreference's are (docs/DIALECT.md §4.3.1).
    @ljos-only
    Scenario: The motion the user prefers is one of Ljos.Ui's MotionPreference
      Given the system setting "reduced motion" is true
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          objectName: "root"
          readonly property bool calm: App.hints.accessibility.motionPreference === MotionPreference.Reduced
          readonly property int none: MotionPreference.None
          readonly property int reduced: MotionPreference.Reduced
        }
        """
      Then the property "calm" of "root" is true
      And the property "none" of "root" is 0
      And the property "reduced" of "root" is 1

    @ljos-only @headless
    Scenario: A file of them has nothing for the check to report
      Given the file "Card.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          width: 200; height: 200
          LayoutMirroring.enabled: App.layoutDirection === Direction.RightToLeft
          LayoutMirroring.childrenInherit: true
          property int ticks: 0
          readonly property bool calm: App.hints.accessibility.motionPreference === MotionPreference.Reduced
          readonly property bool high: App.hints.accessibility.contrastPreference === ContrastPreference.High
          readonly property bool mirrored: LayoutMirroring.enabled
          Item { id: card; width: 100; height: 100 }
          RectangularShadow { anchors.fill: card; blur: calm ? 4 : 12 }
          MultiEffect { source: card; anchors.fill: card; shadowEnabled: !calm }
          FrameAnimation { running: !calm; onTriggered: ticks = ticks + 1 }
          readonly property string pace: match (App.hints.accessibility.motionPreference) {
            when MotionPreference.None: "any"; when MotionPreference.Reduced: "calm";
          }
          function follow() { ticks = 0 }
          function paint(scheme: ColorScheme): void {}
          Component.onCompleted: {
            App.hints.colorSchemeChanged.connect(follow)
            paint(App.hints.colorScheme)
            paint(ColorScheme.Dark)
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    # A type a file writes, a property's or another component's parameter, names the enum of
    # that name, however the import names it, so the component's callers are checked against it
    # as well.
    @ljos-only @headless
    Scenario: A property or parameter typed as a preference takes its values from another file
      Given the file "Painter.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          property ColorScheme scheme: App.hints.colorScheme
          function paint(next: ColorScheme): void { scheme = next }
        }
        """
      And the file "Swatch.ljos":
        """ljos
        import Ljos.Ui as Ui
        import Ljos.Core
        Ui.Item {
          property Ui.ColorScheme scheme: App.hints.colorScheme
          function paint(next: Ui.ColorScheme): void { scheme = next }
          Component.onCompleted: paint(Ui.ColorScheme.Dark)
        }
        """
      And the file "Card.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          Painter { id: painter }
          Swatch { id: swatch }
          Component.onCompleted: {
            painter.paint(ColorScheme.Dark); painter.scheme = App.hints.colorScheme
            swatch.scheme = ColorScheme.Light
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        3 files, 0 errors, 0 warnings
        """

    # Only a type that holds nothing but enums is its enum where it is written: an item that also
    # declares an enum of its own name stays the item.
    @ljos-only @headless
    Scenario: A parameter typed as an item that has an enum of its name is the item
      Given the file "Card.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Item {
          readonly property real gap: arrange(row)
          function arrange(next: Flow): real { return next.spacing }
          Flow { id: row; flow: Flow.TopToBottom }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    # `App.hints` is the engine's style hints, member by member, so what a file reads off it is
    # checked as what it holds.
    @ljos-only @headless
    Scenario: What a file reads off the hints is checked
      Given the file "Card.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          readonly property string calm: App.hints.accessibility.motionPreference
          readonly property bool missing: App.hints.nothing
          function still() { App.hints.accessibility.motionPreference = MotionPreference.None }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Card.ljos:4:42: error: `calm` is a string; this gives it a MotionPreference [ts-assign-type]
        Card.ljos:5:53: error: `nothing` has no type: an object has no member of that name [ts-no-any]
        Card.ljos:6:54: error: `motionPreference` is readonly: build a new object with the value it should have [ts-readonly]
        1 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

  Rule: Screen.points gives the pixels of a size in points on the item's screen

    # Points to pixels is the screen's logical dots per inch over 72. The screen of the tests has
    # 96 to the inch (features/window/screen-attached.feature), so 12 points are 16 pixels. The type
    # table says the method gives a number, so a TypeScript file binds it to a `real` as it is.
    @ljos-only
    Scenario: Twelve points are sixteen pixels on a screen of 96 to the inch
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          objectName: "root"
          readonly property real twelve: Screen.points(12)
          readonly property real half: Screen.points(1.5)
        }
        """
      Then the property "twelve" of "root" is 16
      And the property "half" of "root" is 2

  Rule: A file that uses them is lowered with nothing kept for them

    @ljos-only @headless
    Scenario: A Qt Quick file of these items would be lowered whole
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Window
        Window {
          width: 160; height: 100; visible: true; color: "#202020"
          Flickable {
            anchors.fill: parent
            contentHeight: 200
            Image { width: 16; height: 16; fillMode: Image.PreserveAspectFit }
            Rectangle { y: 20; width: 80; height: 20; color: "#c03030" }
            TextInput {
              y: 50; width: 80; text: "abc"; color: "white"
              Accessible.name: "Name"
              Keys.onReturnPressed: accepted()
            }
            TextEdit { y: 70; text: "one" }
            TextMetrics { text: "abc" }
            FontMetrics { }
            DropArea { anchors.fill: parent }
          }
          Shortcut { sequence: "Ctrl+Q"; onActivated: close() }
          readonly property real wide: Screen.width
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        would lower ./Main.qml (3 edits)
        would rename ./Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

    # What `getContext` gives is not typed yet, so the canvas's script keeps the file's scripts
    # JavaScript: the write to `fillStyle` and the call of `fillRect` are each refused. The file
    # itself is lowered.
    @ljos-only @headless
    Scenario: A Qt Quick file of a grid, a path view, a canvas and key navigation would be lowered whole
      Given the file "Main.qml":
        """qml
        import QtQuick
        Rectangle {
          width: 200; height: 120; color: "#202020"
          GridView {
            width: 100; height: 100; cellWidth: 50; cellHeight: 50
            model: 4
            delegate: Rectangle { width: 40; height: 40; color: "#c03030" }
          }
          PathView {
            x: 100; width: 100; height: 100
            model: 3
            delegate: Rectangle { width: 10; height: 10; color: "#30c030" }
            path: Path { startX: 0; startY: 50; PathLine { x: 100; y: 50 } }
          }
          Rectangle {
            id: a; y: 100; width: 20; height: 20; color: "#3030c0"; focus: true
            KeyNavigation.right: b
            transform: [Translate { x: 5 }, Rotation { angle: 10 }, Scale { xScale: 2 }]
          }
          Rectangle { id: b; x: 60; y: 100; width: 20; height: 20 }
          Canvas {
            x: 100; y: 100; width: 20; height: 20
            onPaint: { const ctx = getContext("2d"); ctx.fillStyle = "#c0c030"; ctx.fillRect(0, 0, 20, 20) }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        would lower ./Main.qml (5 edits)
        scripts of ./Main.qml stay JavaScript: typed, ljos check finds 2
        would rename ./Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

    # A popup's usual parent is its window's overlay, which Ljos.Controls.Basic has as every style
    # does.
    @ljos-only @headless
    Scenario: A focus scope, standard keys, the application and a popup on the overlay are lowered
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        FocusScope {
          width: 160; height: 100
          property string face: Application.font.family
          Shortcut { sequences: [StandardKey.Find]; onActivated: finder.open() }
          Popup { id: finder; parent: Overlay.overlay; modal: true; Label { text: "Find" } }
        }
        """
      When the author runs "ljos migrate --style Basic --write ."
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
        FocusScope {
          width: 160; height: 100
          property string face: Application.font.family
          Shortcut { sequences: [StandardKey.Find]; onActivated: finder.open() }
          Popup { id: finder; parent: Overlay.overlay; modal: true; Label { text: "Find" } }
        }
        """

    @ljos-only @headless
    Scenario: The lowered file is the Qt file with its imports changed
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Window
        Window {
          width: 160; height: 100
          Image { fillMode: Image.Stretch }
          Keys.onPressed: (event) => event.accepted = true
        }
        """
      When the author runs "ljos migrate --write ."
      Then the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        Window {
          width: 160; height: 100
          Image { fillMode: Image.Stretch }
          Keys.onPressed: (event) => event.accepted = true
        }
        """
