# Sources:
#   docs/DIALECT.md (Ljós's own API, the compat pass)
#   docs/adr/0004-compat-lowering-before-the-ir.md
#   https://doc.qt.io/qt-6/qml-qtquick-rectangle.html
#   https://doc.qt.io/qt-6/qml-qtquick-mousearea.html
#   https://doc.qt.io/qt-6/qml-qtquick-propertychanges.html
# Verified on Qt 6.11.2 (qml6, offscreen).
# `Ljos.Ui` is Ljós's own module, and lowering a file to it is Ljós's: the scenarios that lower are
# `@ljos-only`. The button as written is Qt's QML and runs on both, so it is what the lowered one is
# held to: the same states, the same handlers and the same pixels. Its colour changes three times:
# once as the first state is entered after the binding, and once for each half of the click.

Feature: Qt's QML lowered to Ljós's API
  Ljós's own API renames what Qt's names for one thing of several:
  a Rectangle's `color` is its `fill`, and a MouseArea, which takes a
  pen and a finger too, is a PointerArea. A file written for Qt Quick
  is lowered to it as it loads, every name at once, and makes the same
  objects; a file the pass cannot lower whole runs as it is written.

  Background:
    Given the file "Button.qml":
      """qml
      import QtQuick
      Item {
        id: button
        property color tint: "#2060c0"
        property int clicks: 0
        property int repaints: 0
        state: "NORMAL"
        Rectangle {
          id: face; objectName: "face"; anchors.fill: parent; color: button.tint
          onColorChanged: button.repaints += 1
        }
        MouseArea {
          anchors.fill: parent
          onPressed: button.state = "PRESSED"
          onReleased: button.state = "NORMAL"
          onClicked: button.clicks += 1
        }
        states: [
          State { name: "NORMAL"; PropertyChanges { target: face; color: button.tint } },
          State { name: "PRESSED"; PropertyChanges { target: face; color: "#ffffff" } }
        ]
      }
      """

  Rule: A file lowered whole does what it did as written

    @qt-parity
    Scenario: The button as written takes a click
      Given the QML:
        """qml
        import QtQuick
        Item { width: 100; height: 60; Button { objectName: "button"; anchors.fill: parent } }
        """
      When the user presses the pointer at 50, 30
      Then the property "state" of "button" is "PRESSED"
      And the pixel at 50, 30 of the window is "#ffffff"
      When the user releases the pointer at 50, 30
      Then the property "state" of "button" is "NORMAL"
      And the property "clicks" of "button" is 1
      And the property "repaints" of "button" is 3
      And the pixel at 50, 30 of the window is "#2060c0"

    @ljos-only
    Scenario: The button lowered takes the same click
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Item { width: 100; height: 60; Button { objectName: "button"; anchors.fill: parent } }
        """
      Then the property "fill" of "face" is "#2060c0"
      When the user presses the pointer at 50, 30
      Then the property "state" of "button" is "PRESSED"
      And the pixel at 50, 30 of the window is "#ffffff"
      When the user releases the pointer at 50, 30
      Then the property "state" of "button" is "NORMAL"
      And the property "clicks" of "button" is 1
      And the property "repaints" of "button" is 3
      And the pixel at 50, 30 of the window is "#2060c0"

  Rule: A file the pass cannot lower whole is run as it is written

    @ljos-only
    Scenario: A type Ljós's API has no name for keeps its file as written
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Rectangle {
          objectName: "swatch"; width: 40; height: 40; color: "#336699"
          WorkerScript { }
        }
        """
      Then the property "color" of "swatch" is "#336699"
      And the pixel at 20, 20 of the window is "#336699"

    # Ljós's Column places a child across it too, where Qt's leaves it.
    @ljos-only
    Scenario Outline: A Column's child moved across it by <source> stays where that put it
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Column {
          objectName: "root"
          Rectangle { id: box; objectName: "box"; width: 10; height: 10; <source> { <values> } }
          Rectangle { objectName: "other"; width: 10; height: 10; visible: false }
          function move() { box.x = 40 }
        }
        """
      When the method "<call>" of "root" is called
      And 200 milliseconds pass
      And the property "visible" of "other" is set to true
      And 100 milliseconds pass
      Then the property "x" of "box" is 40

      Examples:
        | source               | values                             | call        |
        | NumberAnimation on x | from: 0; to: 40; duration: 50      | forceLayout |
        | Behavior on x        | NumberAnimation { duration: 50 }   | move        |

  Rule: `ljos run --compat lower` runs an application lowered, to be driven

    # As `ljos render --compat lower` renders it: the files are lowered as they
    # load, and the program the lowered files make is the one that runs.
    @ljos-only @headless
    Scenario: A lowered application runs and takes a click
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { width: 100; height: 60; Button { objectName: "button"; anchors.fill: parent } }
        """
      When the author starts "ljos run Main.qml --headless --compat lower --mcp=inspect,input,eval"
      And the agent calls the tool "app_eval" with:
        """json
        {"target": "#face", "source": "String(fill)"}
        """
      Then the answer's "/value" is "#2060c0"
      When the agent calls the tool "app_click" with:
        """json
        {"target": "#button"}
        """
      And the agent calls the tool "app_eval" with:
        """json
        {"target": "#button", "source": "clicks"}
        """
      Then the answer's "/value" is 1

    @ljos-only @headless
    Scenario: An application run as written keeps Qt's names
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { width: 100; height: 60; Button { objectName: "button"; anchors.fill: parent } }
        """
      When the author starts "ljos run Main.qml --headless --compat keep --mcp=inspect,eval"
      And the agent calls the tool "app_eval" with:
        """json
        {"target": "#face", "source": "String(color)"}
        """
      Then the answer's "/value" is "#2060c0"
  Rule: A module of the project is lowered with the files that import it

    # A module's types are files of the project, as the loader finds them on its import path: the
    # pass reads what each one's root is, as it does for a file beside the one it lowers, and the
    # module is lowered with its importers or kept with them.
    @ljos-only @headless
    Scenario: An application and the module of components it imports are lowered whole
      Given the file "app/Gauges/qmldir":
        """
        module Gauges
        Dial 1.0 Dial.qml
        singleton Tones 1.0 Tones.qml
        """
      And the file "app/Gauges/Tones.qml":
        """qml
        pragma Singleton
        import QtQml
        QtObject { property color color: "#30a050" }
        """
      And the file "app/Gauges/Dial.qml":
        """qml
        import QtQuick
        Rectangle {
          width: 60; height: 60; radius: 30; color: "#203040"
          Rectangle { anchors.centerIn: parent; width: 20; height: 20; color: Tones.color }
        }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        import Gauges
        Rectangle {
          width: 200; height: 100; color: "white"
          Dial { x: 20; y: 20; color: "#c03030" }
          Dial { x: 120; y: 20; color: Tones.color }
        }
        """
      When the author runs "ljos migrate app"
      Then the command prints:
        """
        would lower app/Gauges/Dial.qml (3 edits)
        would rename app/Gauges/Dial.qml to Dial.ljos, and what names it in app/Gauges/qmldir; files outside . were not looked in
        would lower app/Gauges/Tones.qml (2 edits)
        would rename app/Gauges/Tones.qml to Tones.ljos, and what names it in app/Gauges/qmldir; files outside . were not looked in
        would lower app/Main.qml (4 edits)
        would rename app/Main.qml to Main.ljos; files outside . were not looked in
        3 files, 3 lowered, 0 kept
        """
      When the author runs "ljos render app --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render app --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

    # A file named alone is lowered against the files around it. One it uses that was not named stays
    # Qt's, and the named file keeps Qt's names on that one's type, so it is written: a Ljós file reads
    # a kept type's names as its file declares them. That one, named later, stays Qt's while a file in
    # Ljós's API binds on it a name its lowering renames, and the command says which and to what.
    @ljos-only @headless
    Scenario: A file named alone is lowered against a file it uses that stays Qt's
      Given the file "app/Gauges/qmldir":
        """
        module Gauges
        Dial 1.0 Dial.qml
        """
      And the file "app/Gauges/Dial.qml":
        """qml
        import QtQuick
        Rectangle { width: 60; height: 60; color: "#203040" }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        import Gauges
        Rectangle { width: 200; height: 100; Dial { color: "#c03030" } }
        """
      When the author runs "ljos render app --out kept.png --settle 0 --compat keep"
      And the author runs "ljos migrate --write app/Main.qml"
      Then the command prints:
        """
        lowered app/Main.qml (1 edits)
        renamed app/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "app/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Gauges
        Rectangle { width: 200; height: 100; Dial { color: "#c03030" } }
        """
      When the author runs "ljos check app"
      Then the command exits with status 0
      When the author runs "ljos render app --out migrated.png --settle 0 --compat keep"
      Then the pictures "kept.png" and "migrated.png" have the same pixels
      When the author runs "ljos migrate --write app/Gauges/Dial.qml"
      Then the command prints:
        """
        kept app/Gauges/Dial.qml:1:1: `Main.ljos` is left as it is and binds `color` on it, which Ljós's `Rectangle` calls `fill`: rename it there as this file is lowered
        1 files, 0 lowered, 1 kept
        """
      And the file "app/Gauges/Dial.qml" is:
        """qml
        import QtQuick
        Rectangle { width: 60; height: 60; color: "#203040" }
        """

    # A file in Ljós's API that binds on a Qt file's type only names Ljós calls as Qt does holds nothing
    # back: that file is lowered under it.
    @ljos-only @headless
    Scenario: A file in Ljós's API lets the Qt file it uses be lowered
      Given the file "app/Gauges/qmldir":
        """
        module Gauges
        Dial 1.0 Dial.qml
        """
      And the file "app/Gauges/Dial.qml":
        """qml
        import QtQuick
        Rectangle { width: 60; height: 60; color: "#203040" }
        """
      And the file "app/Main.ljos":
        """ljos
        import Ljos.Ui
        import Gauges
        Rectangle { width: 200; height: 100; Dial { width: 80 } }
        """
      When the author runs "ljos render app --out kept.png --settle 0 --compat keep"
      And the author runs "ljos migrate --write app/Gauges/Dial.qml"
      Then the command prints:
        """
        lowered app/Gauges/Dial.qml (2 edits)
        renamed app/Gauges/Dial.qml to Dial.ljos, and what names it in app/Gauges/qmldir; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "app/Gauges/Dial.ljos" is:
        """ljos
        import Ljos.Ui
        Rectangle { width: 60; height: 60; fill: "#203040" }
        """
      When the author runs "ljos check app"
      Then the command exits with status 0
      When the author runs "ljos render app --out migrated.png --settle 0 --compat keep"
      Then the pictures "kept.png" and "migrated.png" have the same pixels

    # A file the pass cannot lower keeps the files it uses, and only those: the application that uses
    # it is lowered around it, so an application is migrated a file at a time.
    @ljos-only @headless
    Scenario: A kept component keeps the files it uses, not the application that uses it
      Given the file "app/Gauges/qmldir":
        """
        module Gauges
        Dial 1.0 Dial.qml
        Needle 1.0 Needle.qml
        """
      And the file "app/Gauges/Needle.qml":
        """qml
        import QtQuick
        Rectangle { width: 4; height: 24; color: "#e0e0e0" }
        """
      And the file "app/Gauges/Dial.qml":
        """qml
        import QtQuick
        Rectangle {
          width: 60; height: 60; color: "#203040"
          function copy(q) { return q.createQmlObject("import QtQuick; Item {}", this) }
          Needle { x: 28; y: 6 }
        }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        import Gauges
        Rectangle {
          width: 200; height: 100; color: "white"
          Dial { x: 20; y: 20; color: "#c03030" }
          Rectangle { x: 120; y: 20; width: 60; height: 60; color: "#30a050" }
        }
        """
      When the author runs "ljos migrate app"
      Then the command prints:
        """
        kept app/Gauges/Dial.qml:4:31: it makes objects from QML text through an object other than `Qt`, which the pass cannot follow
        kept app/Gauges/Needle.qml:1:1: it is used by `Dial.qml`, which is kept: it makes objects from QML text through an object other than `Qt`, which the pass cannot follow
        would lower app/Main.qml (3 edits)
        would rename app/Main.qml to Main.ljos; files outside . were not looked in
        3 files, 1 lowered, 2 kept
        """
      When the author runs "ljos render app --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render app --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels
      When the author runs "ljos migrate --write app"
      And the author runs "ljos check app"
      Then the command exits with status 0
      When the author runs "ljos render app --out migrated.png --settle 0 --compat keep"
      Then the pictures "kept.png" and "migrated.png" have the same pixels

    # A directory below a module's that a qmldir describes is a module of its own, as a style's
    # directory below its controls' is: a file kept that imports the module above does not keep it.
    @ljos-only @headless
    Scenario: A module below a kept one is lowered without it
      Given the file "app/Gauges/qmldir":
        """
        module Gauges
        Dial 1.0 Dial.qml
        """
      And the file "app/Gauges/Dial.qml":
        """qml
        import QtQuick
        Rectangle { width: 60; height: 60; color: "#203040" }
        """
      And the file "app/Gauges/Dark/qmldir":
        """
        module Gauges.Dark
        Face 1.0 Face.qml
        """
      And the file "app/Gauges/Dark/Face.qml":
        """qml
        import QtQuick
        Rectangle { width: 60; height: 60; color: "#101010" }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        import Gauges
        Rectangle {
          width: 200; height: 100; color: "white"
          function copy(q) { return q.createQmlObject("import QtQuick; Item {}", this) }
          Dial { x: 20; y: 20; color: "#c03030" }
        }
        """
      When the author runs "ljos migrate app"
      Then the command prints:
        """
        would lower app/Gauges/Dark/Face.qml (2 edits)
        would rename app/Gauges/Dark/Face.qml to Face.ljos, and what names it in app/Gauges/Dark/qmldir; files outside . were not looked in
        kept app/Gauges/Dial.qml:1:1: it is used by `Main.qml`, which is kept: it makes objects from QML text through an object other than `Qt`, which the pass cannot follow
        kept app/Main.qml:5:31: it makes objects from QML text through an object other than `Qt`, which the pass cannot follow
        3 files, 1 lowered, 2 kept
        """

    # A member a file of the project declares is its type's own: `property color color` on an Item
    # is set as written where the type is used, not taken for a Rectangle's `color`, which is `fill`.
    @ljos-only @headless
    Scenario: A member a component declares is set as written where it is used
      Given the file "app/Arrow.qml":
        """qml
        import QtQuick
        Item {
          id: arrow
          property color color: "black"
          width: 20; height: 20
          Rectangle { anchors.fill: parent; color: arrow.color }
        }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        Rectangle {
          width: 100; height: 60; color: "white"
          Arrow { x: 10; y: 10; color: "#c03030" }
        }
        """
      When the author runs "ljos migrate app"
      Then the command prints:
        """
        would lower app/Arrow.qml (2 edits)
        would rename app/Arrow.qml to Arrow.ljos; files outside . were not looked in
        would lower app/Main.qml (2 edits)
        would rename app/Main.qml to Main.ljos; files outside . were not looked in
        2 files, 2 lowered, 0 kept
        """
      When the author runs "ljos render app --out kept.png --settle 0 --compat keep"
      And the author runs "ljos migrate --write app"
      And the author runs "ljos check app"
      Then the command exits with status 0
      When the author runs "ljos render app --out migrated.png --settle 0 --compat keep"
      Then the pictures "kept.png" and "migrated.png" have the same pixels

    # A directory imported by its path has no qmldir to say where it is imported from: the file that
    # imports it is found below the directory the command runs in.
    @ljos-only @headless
    Scenario: A file of a directory imported by its path is not written without the file that imports it
      Given the file "app/parts/Dial.qml":
        """qml
        import QtQuick
        Rectangle { width: 60; height: 60; color: "#203040" }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        import "parts"
        Rectangle { width: 200; height: 100; Dial { color: "#c03030" } }
        """
      When the author runs "ljos migrate --write app/parts/Dial.qml"
      Then the command prints:
        """
        kept app/parts/Dial.qml:1:1: it is used by `Main.qml`, which is kept: it is not named: name it too
        1 files, 0 lowered, 1 kept
        """
      And the file "app/parts/Dial.qml" is:
        """qml
        import QtQuick
        Rectangle { width: 60; height: 60; color: "#203040" }
        """

    @ljos-only @headless
    Scenario: A module with native types only keeps the files that import it
      Given the file "app/Sensors/qmldir":
        """
        module Sensors
        plugin sensorsplugin
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        import Sensors
        Rectangle { width: 40; height: 40; color: "#336699" }
        """
      When the author runs "ljos migrate app"
      Then the command prints:
        """
        kept app/Main.qml:2:1: it imports `Sensors`, a module of the project whose types are native: they are not lowered
        1 files, 0 lowered, 1 kept
        """

  Rule: Every Qt import is lowered, and none is left as Qt's

    # A Qt module imported twice is one Ljós module's line, the last import's: the other import's
    # line is emptied, as a module whose types are another's is, so the lowered file has no import
    # of Qt's that a file of Ljós's API could not load.
    @ljos-only @headless
    Scenario: A module imported twice is imported once lowered
      Given the file "twice/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        import QtQuick.Layouts
        Rectangle {
          width: 80; height: 40; color: "#202020"
          RowLayout {
            Rectangle { implicitWidth: 20; implicitHeight: 20; color: "#c03030" }
            Rectangle { implicitWidth: 20; implicitHeight: 20; color: "#30a050" }
          }
        }
        """
      When the author runs "ljos render twice --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render twice --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels
      When the author runs "ljos migrate --write twice"
      Then the file "twice/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Rectangle {
          width: 80; height: 40; fill: "#202020"
          Row {
            spacing: 5
            Rectangle { Layout.alignment: Align.VCenter; implicitWidth: 20; implicitHeight: 20; fill: "#c03030" }
            Rectangle { Layout.alignment: Align.VCenter; implicitWidth: 20; implicitHeight: 20; fill: "#30a050" }
          }
        }
        """

    # `Ljos.Media` has QtMultimedia's types under their own names, so the import is all that changes,
    # and it keeps a line of its own: Ljós's API has the player beside the items, not among them. The
    # handler's script checks as it is, so the file is typed (§8).
    @ljos-only @headless
    Scenario: QtMultimedia is lowered to Ljos.Media
      Given the file "media/Main.qml":
        """qml
        import QtQuick
        import QtMultimedia
        Item {
          property string title: ""
          MediaPlayer {
            source: "clip.webm"
            audioOutput: AudioOutput { }
            videoOutput: output
            onMetaDataChanged: title = metaData.stringValue(MediaMetaData.Title)
          }
          VideoOutput { id: output; anchors.fill: parent }
          SoundEffect { source: "beep.wav" }
        }
        """
      When the author runs "ljos migrate --write media"
      Then the command prints:
        """
        lowered media/Main.qml (2 edits)
        renamed media/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "media/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Media
        Item {
          property string title: ""
          MediaPlayer {
            source: "clip.webm"
            audioOutput: AudioOutput { }
            videoOutput: output
            onMetaDataChanged: title = metaData.stringValue(MediaMetaData.Title)
          }
          VideoOutput { id: output; anchors.fill: parent }
          SoundEffect { source: "beep.wav" }
        }
        """
      When the author runs "ljos check media"
      Then the command exits with status 0

    @ljos-only @headless
    Scenario: QtNetwork and QtWebSockets are lowered to Ljos.Net, on one line
      Given the file "net/Main.qml":
        """qml
        import QtQuick
        import QtNetwork
        import QtWebSockets
        Item {
          property bool online: NetworkInformation.reachability === NetworkInformation.Reachability.Online
          WebSocket { url: "ws://localhost:1"; active: online }
        }
        """
      When the author runs "ljos migrate --write net"
      Then the command prints:
        """
        lowered net/Main.qml (3 edits)
        renamed net/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "net/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Net
        Item {
          property bool online: NetworkInformation.reachability === NetworkInformation.Reachability.Online
          WebSocket { url: "ws://localhost:1"; active: online }
        }
        """
      When the author runs "ljos check net"
      Then the command exits with status 0

    # The accelerometer's `reading` is an AccelerometerReading, so its `x`
    # checks; testing the reading itself as a `?:` condition is what keeps
    # the scripts JavaScript, as typed scripts compare a value to null.
    @ljos-only @headless
    Scenario: QtSensors is lowered to Ljos.Sensors
      Given the file "sensors/Main.qml":
        """qml
        import QtQuick
        import QtSensors
        Item {
          property real tilt: acc.reading ? acc.reading.x : 0
          Accelerometer { id: acc; active: true }
        }
        """
      When the author runs "ljos migrate --write sensors"
      Then the command prints:
        """
        lowered sensors/Main.qml (2 edits)
        scripts of sensors/Main.qml stay JavaScript: typed, ljos check finds 1
        renamed sensors/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "sensors/Main.ljos" is:
        """ljos
        pragma Scripts: JavaScript
        import Ljos.Ui
        import Ljos.Sensors
        Item {
          property real tilt: acc.reading ? acc.reading.x : 0
          Accelerometer { id: acc; active: true }
        }
        """
      When the author runs "ljos check sensors"
      Then the command exits with status 0

    # The document and its viewers keep Qt's names in Ljos.Pdf (#788).
    @ljos-only @headless
    Scenario: QtQuick.Pdf is lowered to Ljos.Pdf
      Given the file "pdf/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Pdf
        Item {
          PdfDocument { id: doc; source: "manual.pdf" }
          PdfMultiPageView { anchors.fill: parent; document: doc }
        }
        """
      When the author runs "ljos migrate --write pdf"
      Then the command prints:
        """
        lowered pdf/Main.qml (2 edits)
        renamed pdf/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "pdf/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Pdf
        Item {
          PdfDocument { id: doc; source: "manual.pdf" }
          PdfMultiPageView { anchors.fill: parent; document: doc }
        }
        """
      When the author runs "ljos check pdf"
      Then the command exits with status 0

    @ljos-only @headless
    Scenario: QtQuick.Timeline is lowered to Ljos.Timeline
      Given the file "timeline/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Timeline
        Item {
          Timeline { startFrame: 0; endFrame: 100; currentFrame: 50; enabled: true }
        }
        """
      When the author runs "ljos migrate --write timeline"
      Then the command prints:
        """
        lowered timeline/Main.qml (2 edits)
        renamed timeline/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "timeline/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Timeline
        Item {
          Timeline { startFrame: 0; endFrame: 100; currentFrame: 50; enabled: true }
        }
        """
      When the author runs "ljos check timeline"
      Then the command exits with status 0

    @ljos-only @headless
    Scenario: QtQuick.Particles is lowered to Ljos.Particles
      Given the file "particles/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Particles
        Item {
          ParticleSystem { id: sys }
          Emitter { system: sys; emitRate: 10; lifeSpan: 1000 }
          ImageParticle { system: sys; source: "dot.png" }
        }
        """
      When the author runs "ljos migrate --write particles"
      Then the command prints:
        """
        lowered particles/Main.qml (2 edits)
        renamed particles/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "particles/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Particles
        Item {
          ParticleSystem { id: sys }
          Emitter { system: sys; emitRate: 10; lifeSpan: 1000 }
          ImageParticle { system: sys; source: "dot.png" }
        }
        """
      When the author runs "ljos check particles"
      Then the command exits with status 0

    @ljos-only @headless
    Scenario: Qt.labs.lottieqt is lowered to Ljos.Lottie
      Given the file "lottie/Main.qml":
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {
          LottieAnimation { source: "wave.json"; loops: LottieAnimation.Infinite }
        }
        """
      When the author runs "ljos migrate --write lottie"
      Then the command prints:
        """
        lowered lottie/Main.qml (2 edits)
        renamed lottie/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "lottie/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Lottie
        Item {
          LottieAnimation { source: "wave.json"; loops: LottieAnimation.Infinite }
        }
        """
      When the author runs "ljos check lottie"
      Then the command exits with status 0

    @ljos-only @headless
    Scenario: QtPositioning is lowered to Ljos.Positioning
      Given the file "positioning/Main.qml":
        """qml
        import QtQuick
        import QtPositioning
        Item {
          PositionSource { active: false; updateInterval: 1000 }
        }
        """
      When the author runs "ljos migrate --write positioning"
      Then the command prints:
        """
        lowered positioning/Main.qml (2 edits)
        renamed positioning/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "positioning/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Positioning
        Item {
          PositionSource { active: false; updateInterval: 1000 }
        }
        """
      When the author runs "ljos check positioning"
      Then the command exits with status 0

    @ljos-only @headless
    Scenario: QtCore is lowered to Ljos.Platform
      Given the file "core/Main.qml":
        """qml
        import QtQuick
        import QtCore
        Item {
          Settings { category: "ui"; property string theme: "dark" }
        }
        """
      When the author runs "ljos migrate --write core"
      Then the command prints:
        """
        lowered core/Main.qml (2 edits)
        renamed core/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "core/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Platform
        Item {
          Settings { category: "ui"; property string theme: "dark" }
        }
        """
      When the author runs "ljos check core"
      Then the command exits with status 0

    # The `var` the property is declared with is the third edit: Ljós writes it `unknown`.
    @ljos-only @headless
    Scenario: QtQuick.LocalStorage is lowered to Ljos.LocalStorage
      Given the file "storage/Main.qml":
        """qml
        import QtQuick
        import QtQuick.LocalStorage
        Item {
          property var db: LocalStorage.openDatabaseSync("notes", "1.0", "Notes", 1000)
        }
        """
      When the author runs "ljos migrate --write storage"
      Then the command prints:
        """
        lowered storage/Main.qml (3 edits)
        renamed storage/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "storage/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.LocalStorage
        Item {
          property unknown db: LocalStorage.openDatabaseSync("notes", "1.0", "Notes", 1000)
        }
        """
      When the author runs "ljos check storage"
      Then the command exits with status 0

    # The `Ljos.Scene3D` family has the types of QtQuick3D, its helpers, its particles and its
    # physics under their own names: each import is all that changes, on a line of its own, in
    # the order written. An enum read through its type's name (`Material.NoCulling`) is as it was.
    @ljos-only @headless
    Scenario: QtQuick3D and its helpers, particles and physics are lowered to the Ljos.Scene3D family
      Given the file "scene/Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Helpers
        import QtQuick3D.Particles3D
        import QtQuick3D.Physics
        Item {
          width: 200; height: 200
          View3D {
            anchors.fill: parent
            PerspectiveCamera { z: 300 }
            DirectionalLight { }
            AxisHelper { }
            Model {
              source: "#Cube"
              materials: DefaultMaterial { cullMode: Material.NoCulling }
            }
            ParticleSystem3D { ParticleEmitter3D { } }
          }
          PhysicsWorld { running: false }
        }
        """
      When the author runs "ljos migrate --write scene"
      Then the command prints:
        """
        lowered scene/Main.qml (5 edits)
        renamed scene/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "scene/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Scene3D
        import Ljos.Scene3D.Helpers
        import Ljos.Scene3D.Particles
        import Ljos.Scene3D.Physics
        Item {
          width: 200; height: 200
          View3D {
            anchors.fill: parent
            PerspectiveCamera { z: 300 }
            DirectionalLight { }
            AxisHelper { }
            Model {
              source: "#Cube"
              materials: DefaultMaterial { cullMode: Material.NoCulling }
            }
            ParticleSystem3D { ParticleEmitter3D { } }
          }
          PhysicsWorld { running: false }
        }
        """
      When the author runs "ljos check scene"
      Then the command exits with status 0

  Rule: A module of Qt's imported under a name is lowered as imported without it

    # Ljós's import under a name holds one module, and Qt's `QtQuick` is Ljos.Ui, Ljos.Core and
    # Ljos.Layout: the pass takes the name away, from the import and from each use, as
    # `import QtQuick` with `Rectangle` says what `import QtQuick as Q` with `Q.Rectangle` does.
    # Verified on Qt 6.11.2: `parent instanceof Q.Item` is true, so the square is at 30.
    @ljos-only @headless
    Scenario: QtQuick under a name is lowered as without it
      Given the file "named/Main.qml":
        """qml
        import QtQuick as Q
        Q.Rectangle {
          width: 80; height: 40; color: "#202020"
          Q.Rectangle {
            width: 20; height: 20
            color: "#c03030"
            x: parent instanceof Q.Item ? 30 : 0
          }
        }
        """
      When the author runs "ljos render named --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render named --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels
      When the author runs "ljos migrate --write named"
      Then the command prints:
        """
        lowered named/Main.qml (6 edits)
        scripts of named/Main.qml stay JavaScript: typed, ljos check finds 1
        renamed named/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "named/Main.ljos" is:
        """ljos
        pragma Scripts: JavaScript
        import Ljos.Ui
        Rectangle {
          width: 80; height: 40; fill: "#202020"
          Rectangle {
            width: 20; height: 20
            fill: "#c03030"
            x: parent instanceof Item ? 30 : 0
          }
        }
        """

    # Qt finds `Item` only as `Q.Item` there (6.11.2: "Item is not a type"): written without the
    # name, the import would give the bare one a type, so the file is kept, and says where.
    @ljos-only @headless
    Scenario: A type named without the name keeps the file
      Given the file "bare/Main.qml":
        """qml
        import QtQuick as Q
        Q.Item { Item { } }
        """
      When the author runs "ljos migrate bare"
      Then the command prints:
        """
        kept bare/Main.qml:2:10: it names `Item` without `Q.`, which Qt does not find: written without its name, the import would give it
        1 files, 0 lowered, 1 kept
        """

    # The comment right above the import taken away says why the name is there: it goes with the
    # import rather than sit on top of the next one. A comment above the first import is the file's
    # own (a licence, say), and stays.
    @ljos-only @headless
    Scenario: The comment above an import taken away goes with it
      Given the file "app/Main.qml":
        """qml
        import QtQuick
        // Q is for the animations below
        import QtQuick as Q

        Rectangle {
            width: 100; height: 100
            Behavior on x { Q.NumberAnimation { duration: 200 } }
        }
        """
      When the author runs "ljos migrate --write app"
      Then the command prints:
        """
        lowered app/Main.qml (4 edits)
        renamed app/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "app/Main.ljos" is:
        """ljos
        import Ljos.Ui

        Rectangle {
            width: 100; height: 100
            Behavior on x { NumberAnimation { duration: 200 } }
        }
        """

  Rule: Qt's controls imported under a name keep it

    # Qt's controls (`QtQuick.Controls`, its styles, `QtQuick.Dialogs`) are one Ljós module, so the
    # name holds what it held: `import QtQuick.Controls as Controls` with `Controls.Button` is
    # `import Ljos.Controls.Basic as Controls` with `Controls.Button`, as a person writes it. A name
    # that holds more than the controls is taken away as the rule above says.
    @ljos-only @headless
    Scenario: The controls under a name are lowered keeping it
      Given the file "app/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls as Controls

        Item {
            width: 200; height: 80
            Controls.Button { text: "Apply" }
        }
        """
      When the author runs "ljos migrate --write --style Basic app"
      Then the command prints:
        """
        lowered app/Main.qml (2 edits)
        renamed app/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "app/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Basic as Controls

        Item {
            width: 200; height: 80
            Controls.Button { text: "Apply" }
        }
        """
      When the author runs "ljos check app"
      Then the command exits with status 0

  Rule: A control the Basic style draws is Ljos.Controls.Basic's

    # `Ljos.Controls.Basic` has the Basic style's `Dial` under its own name, with its enums, so the
    # import is all that changes (docs/DIALECT.md §4.16).
    @ljos-only @headless
    Scenario: A dial is lowered with its enums
      Given the file "dial/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 200; height: 200
          Dial {
            from: 0; to: 1; value: 0.5
            snapMode: Dial.SnapAlways; stepSize: 0.1
            inputMode: Dial.Circular
          }
        }
        """
      When the author runs "ljos migrate --write dial"
      Then the command prints:
        """
        lowered dial/Main.qml (2 edits)
        renamed dial/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "dial/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Basic
        Item {
          width: 200; height: 200
          Dial {
            from: 0; to: 1; value: 0.5
            snapMode: Dial.SnapAlways; stepSize: 0.1
            inputMode: Dial.Circular
          }
        }
        """
      When the author runs "ljos check dial"
      Then the command exits with status 0

  Rule: A migrated file is written in Ljós's API, typed where its scripts already are

    # The pass keeps each line where it was, so a lowered run's findings point at the file as
    # written; migrate writes the file a person reads from then on, so its imports are laid out one
    # to a line, a binding the pass writes out after an object's `{` or a list's `]` goes on a line
    # of its own, and a line the pass empties goes. `pragma Scripts: JavaScript` only turns the checker's rules off, and the program is
    # the same without it: migrate leaves it out where the checker finds nothing more without it.
    @ljos-only @headless
    Scenario: A file whose scripts keep the checker's rules is migrated typed
      Given the file "app/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts

        Rectangle {
          width: 120; height: 60; color: "#202020"
          property int taps: 0
          function bump(by: int) { taps += by }
          ColumnLayout {
            Rectangle { implicitWidth: 20; implicitHeight: 20; color: taps === 2 ? "#c03030" : "#30a050" }
          }
        }
        """
      When the author runs "ljos migrate --write app"
      Then the command prints:
        """
        lowered app/Main.qml (6 edits)
        renamed app/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "app/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Layout

        Rectangle {
          width: 120; height: 60; fill: "#202020"
          property int taps: 0
          function bump(by: int) { taps += by }
          Column {
            spacing: 5
            Rectangle { implicitWidth: 20; implicitHeight: 20; fill: taps === 2 ? "#c03030" : "#30a050" }
          }
        }
        """
      When the author runs "ljos check app"
      Then the command exits with status 0
      When the author runs "ljos migrate --write app"
      Then the command prints:
        """
        0 files, 0 lowered, 0 kept
        """

    @ljos-only @headless
    Scenario: A file whose scripts break the checker's rules keeps its scripts JavaScript
      Given the file "app/Main.qml":
        """qml
        import QtQuick
        Rectangle {
          width: 120; height: 60; color: "#202020"
          property int taps: 0
          function bump(by) { taps += by }
          Rectangle { width: 20; height: 20; color: taps == 2 ? "#c03030" : "#30a050" }
        }
        """
      When the author runs "ljos migrate --write app"
      Then the command prints:
        """
        lowered app/Main.qml (3 edits)
        scripts of app/Main.qml stay JavaScript: typed, ljos check finds 2
        renamed app/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "app/Main.ljos" is:
        """ljos
        pragma Scripts: JavaScript
        import Ljos.Ui
        Rectangle {
          width: 120; height: 60; fill: "#202020"
          property int taps: 0
          function bump(by) { taps += by }
          Rectangle { width: 20; height: 20; fill: taps == 2 ? "#c03030" : "#30a050" }
        }
        """
      When the author runs "ljos check app"
      Then the command exits with status 0

  Rule: A module of Qt's whose types Ljós's API has as they are lowers to that module of Ljós's

    # `Ljos.Models` has the chooser, the table and tree models, the XML model and the folder model
    # under Qt's names (docs/DIALECT.md §4.8), until `XmlModel` and `FolderModel` take the last two's
    # place. So the three imports become one of `Ljos.Models`, and nothing else of the file
    # changes.
    @ljos-only @headless
    Scenario: The models of Qt's labs and of XML are lowered to Ljos.Models
      Given the file "models/Main.qml":
        """qml
        import QtQuick
        import Qt.labs.qmlmodels
        import QtQml.XmlListModel
        import Qt.labs.folderlistmodel
        Item {
          TableModel {
            id: table
            TableModelColumn { display: "name" }
            rows: [ { name: "a.txt" } ]
          }
          XmlListModel {
            id: feed
            query: "/rss/channel/item"
            XmlListModelRole { name: "title"; elementName: "title" }
          }
          FolderListModel { id: files; showDirs: false }
        }
        """
      When the author runs "ljos migrate --write models"
      Then the command prints:
        """
        lowered models/Main.qml (4 edits)
        renamed models/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "models/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Models
        Item {
          TableModel {
            id: table
            TableModelColumn { display: "name" }
            rows: [ { name: "a.txt" } ]
          }
          XmlListModel {
            id: feed
            query: "/rss/channel/item"
            XmlListModelRole { name: "title"; elementName: "title" }
          }
          FolderListModel { id: files; showDirs: false }
        }
        """
      When the author runs "ljos check models"
      Then the command exits with status 0

    # `Ljos.Ui` has Qt's `TableView` and `TreeView` as they are (docs/DIALECT.md §4.14), as it has
    # `PathView`, so a table or tree of `Qt.labs.qmlmodels`' models lowers with nothing renamed.
    @ljos-only @headless
    Scenario: A table view and a tree view are lowered as they are
      Given the file "tables/Main.qml":
        """qml
        import QtQuick
        import Qt.labs.qmlmodels
        Item {
          TableView {
            width: 200; height: 60
            model: TableModel {
              TableModelColumn { display: "name" }
              rows: [ { name: "a.txt" }, { name: "b.txt" } ]
            }
            delegate: Text { required property string display; text: display; width: 100; height: 20 }
          }
          TreeView {
            y: 60; width: 200; height: 60
            model: TreeModel {
              TableModelColumn { display: "name" }
              rows: [ { name: "docs", rows: [ { name: "a" } ] } ]
            }
            delegate: Text { required property string display; text: display; width: 100; height: 20 }
          }
        }
        """
      When the author runs "ljos migrate --write tables"
      Then the command prints:
        """
        lowered tables/Main.qml (2 edits)
        renamed tables/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "tables/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Models
        Item {
          TableView {
            width: 200; height: 60
            model: TableModel {
              TableModelColumn { display: "name" }
              rows: [ { name: "a.txt" }, { name: "b.txt" } ]
            }
            delegate: Text { required property string display; text: display; width: 100; height: 20 }
          }
          TreeView {
            y: 60; width: 200; height: 60
            model: TreeModel {
              TableModelColumn { display: "name" }
              rows: [ { name: "docs", rows: [ { name: "a" } ] } ]
            }
            delegate: Text { required property string display; text: display; width: 100; height: 20 }
          }
        }
        """
      When the author runs "ljos check tables"
      Then the command exits with status 0

    # `Ljos.Ui` has Qt's `VectorImage` as it is (docs/DIALECT.md §4.14), as it has the shapes: the
    # import goes, and `QtQuick`'s line names `Ljos.Ui`.
    @ljos-only @headless
    Scenario: A vector image is lowered as it is
      Given the file "vector/Main.qml":
        """qml
        import QtQuick
        import QtQuick.VectorImage
        Item {
          width: 200; height: 120
          VectorImage {
            width: 120; height: 120
            source: "logo.svg"
            fillMode: VectorImage.PreserveAspectFit
          }
        }
        """
      When the author runs "ljos migrate --write vector"
      Then the command prints:
        """
        lowered vector/Main.qml (2 edits)
        renamed vector/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "vector/Main.ljos" is:
        """ljos
        import Ljos.Ui
        Item {
          width: 200; height: 120
          VectorImage {
            width: 120; height: 120
            source: "logo.svg"
            fillMode: VectorImage.PreserveAspectFit
          }
        }
        """
      When the author runs "ljos check vector"
      Then the command exits with status 0

    # `Ljos.Core` has Qt's `Synchronizer` as it is: the properties it keeps in step keep their
    # bindings, as in Qt. Its import becomes `Ljos.Core`'s, on its own line.
    @ljos-only @headless
    Scenario: A synchronizer is lowered to Ljos.Core as it is
      Given the file "sync/Main.qml":
        """qml
        import QtQuick
        import Qt.labs.synchronizer
        Item {
          id: root
          property int base: 3
          property int a: base * 2
          property int b: 1
          Synchronizer {
            sourceObject: root
            sourceProperty: "a"
            targetObject: root
            targetProperty: "b"
          }
        }
        """
      When the author runs "ljos migrate --write sync"
      Then the command prints:
        """
        lowered sync/Main.qml (2 edits)
        renamed sync/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "sync/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          id: root
          property int base: 3
          property int a: base * 2
          property int b: 1
          Synchronizer {
            sourceObject: root
            sourceProperty: "a"
            targetObject: root
            targetProperty: "b"
          }
        }
        """
      When the author runs "ljos check sync"
      Then the command exits with status 0

    # `sourceProperty` and `targetProperty` name members as strings, which the synchronizer looks
    # up on its objects by the names those have: a `Rectangle`'s `color` is `fill` in Ljós, so the
    # string is renamed with it. A `Text`'s `color` keeps its name.
    @ljos-only @headless
    Scenario: A synchronizer's property names are renamed as its objects rename them
      Given the file "named/Main.qml":
        """qml
        import QtQuick
        import Qt.labs.synchronizer
        Rectangle {
          id: root
          color: "red"
          property color other: "blue"
          Text { id: label }
          Synchronizer {
            sourceObject: root
            sourceProperty: "color"
            targetObject: label
            targetProperty: "color"
          }
        }
        """
      When the author runs "ljos migrate --write named"
      Then the command prints:
        """
        lowered named/Main.qml (4 edits)
        renamed named/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "named/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Rectangle {
          id: root
          fill: "red"
          property color other: "blue"
          Text { id: label }
          Synchronizer {
            sourceObject: root
            sourceProperty: "fill"
            targetObject: label
            targetProperty: "color"
          }
        }
        """
      When the author runs "ljos check named"
      Then the command exits with status 0

    # A name made as it runs could be any member, renamed or not: the file is left as it is.
    @ljos-only @headless
    Scenario: A synchronizer whose property name is made as it runs keeps the file
      Given the file "made/Main.qml":
        """qml
        import QtQuick
        import Qt.labs.synchronizer
        Rectangle {
          id: root
          property string which: "color"
          property color other
          Synchronizer {
            sourceObject: root
            sourceProperty: which
            targetObject: root
            targetProperty: "other"
          }
        }
        """
      When the author runs "ljos migrate made"
      Then the command prints:
        """
        kept made/Main.qml:9:5: a synchronizer's `sourceProperty` is made as it runs, so the member it names is not known
        1 files, 0 lowered, 1 kept
        """

    # `Ljos.Core` has a `Task`. Qt finds the project's `Task.qml` for `Task`; the lowered file
    # imports `Ljos.Core` for its synchronizer, which would find `Ljos.Core`'s first.
    @ljos-only @headless
    Scenario: A type of the project whose name Ljos.Core has keeps a file that imports it
      Given the file "tasks/Task.qml":
        """qml
        import QtQuick
        Item { property int done: 0 }
        """
      And the file "tasks/Main.qml":
        """qml
        import QtQuick
        import Qt.labs.synchronizer
        Item {
          id: root
          property int count: 0
          Task { id: task }
          Synchronizer {
            sourceObject: task
            sourceProperty: "done"
            targetObject: root
            targetProperty: "count"
          }
        }
        """
      When the author runs "ljos migrate tasks"
      Then the command prints:
        """
        kept tasks/Main.qml:6:3: `Task` is a file of the project, and Ljos.Core, which the lowered file imports, has a `Task` that would be found first
        would lower tasks/Task.qml (1 edits)
        would rename tasks/Task.qml to Task.ljos; files outside . were not looked in
        2 files, 1 lowered, 1 kept
        """

    # A file that imports only QtQuick has `Ljos.Core` once lowered only if it names one of its
    # types, which is known once the whole file is read: a `Timer` after the `Clock`, or a
    # `Qt.darker(…)`, whose lowering Core has, bring it in all the same.
    @ljos-only @headless
    Scenario Outline: A type of the project whose name Ljos.Core has keeps a file that names Core after it
      Given the file "clocks/Clock.qml":
        """qml
        import QtQuick
        Item { property int hour: 0 }
        """
      And the file "clocks/Main.qml":
        """qml
        import QtQuick
        Rectangle {
          <before>
          Clock { }
          <after>
        }
        """
      When the author runs "ljos migrate clocks"
      Then the command prints:
        """
        would lower clocks/Clock.qml (1 edits)
        would rename clocks/Clock.qml to Clock.ljos; files outside . were not looked in
        kept clocks/Main.qml:4:3: `Clock` is a file of the project, and Ljos.Core, which the lowered file imports, has a `Clock` that would be found first
        2 files, 1 lowered, 1 kept
        """

      Examples:
        | before                  | after                     |
        | width: 10               | Timer { interval: 100 }   |
        | color: Qt.darker("red") | width: 10                 |

  Rule: A name of Ljós's that the file has for something else keeps it

    # `component Row: RowLayout` lowered to `component Row: Row` is based on itself. Any type
    # that is renamed can meet it, on the component's own root or on another object.
    @ljos-only @headless
    Scenario Outline: An inline component with the name a type is lowered to keeps the file
      Given the file "names/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          <component>
          <object> { }
        }
        """
      When the author runs "ljos migrate names"
      Then the command prints:
        """
        kept names/Main.qml:<at>: lowered, it names Ljós's `<name>` here, and `<name>` is an inline component of the file: give that another name
        1 files, 0 lowered, 1 kept
        """

      Examples:
        | component                                                           | object     | at   | name   |
        | component Row: RowLayout { Item { Layout.fillWidth: true } }        | Row        | 4:18 | Row    |
        | component Column: ColumnLayout { Item { Layout.fillHeight: true } } | Item       | 4:21 | Column |
        | component Tap: TapHandler { }                                       | Item       | 4:18 | Tap    |
        | component Grid: Item { }                                            | GridLayout | 5:3  | Grid   |

    @ljos-only @headless
    Scenario: Such a file draws what it did
      Given the file "names/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Rectangle {
          width: 200; height: 100
          component Row: RowLayout {
            Rectangle { implicitWidth: 20; implicitHeight: 20; color: "red" }
            Rectangle { implicitHeight: 20; color: "blue"; Layout.fillWidth: true }
          }
          Row { width: parent.width }
        }
        """
      When the author runs "ljos render names --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render names --out lowered.png --settle 0 --compat lower"
      Then the command exits with status 0
      And the pictures "kept.png" and "lowered.png" have the same pixels

    # Qt finds the inline component before any import's type, so this `MouseArea` is no area of Qt's.
    @ljos-only @headless
    Scenario: An inline component named as a type of Qt's is not lowered as that type
      Given the file "names/Main.qml":
        """qml
        import QtQuick
        Item {
          component MouseArea: Item { property int presses: 0 }
          MouseArea { presses: 2 }
        }
        """
      When the author runs "ljos migrate --write names"
      Then the command exits with status 0
      And the file "names/Main.ljos" is:
        """ljos
        import Ljos.Ui
        Item {
          component MouseArea: Item { property int presses: 0 }
          MouseArea { presses: 2 }
        }
        """

  Rule: Ljós's own modules are Ljós's API already

    # A file of Ljós's API has nothing to lower. One that imports a module of Ljós's beside Qt's has
    # its Qt imports and what they name lowered, and the import of Ljós's module kept as it is.
    @ljos-only @headless
    Scenario: A file in Ljós's API is left as it is
      Given the file "app/Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Rectangle { fill: "red"; Column { } }
        """
      When the author runs "ljos migrate --write app"
      Then the command prints:
        """
        0 files, 0 lowered, 0 kept
        """

    # A `.ljos` file is migrated already, and may import a module Ljós's API has none for yet
    # (`QtLocation`, for maps): what it imports is its own, and keeps none of the `.qml` files it uses.
    @ljos-only @headless
    Scenario: A file of Qt's used by a `.ljos` file that imports QtLocation is lowered
      Given the file "app/Toggle.qml":
        """qml
        import QtQuick

        Rectangle {
            width: 40; height: 20
            color: "steelblue"
        }
        """
      And the file "app/Watch.ljos":
        """ljos
        import Ljos.Ui
        import QtLocation

        Item {
            width: 200; height: 200
            Map { anchors.fill: parent }
            Toggle { }
        }
        """
      When the author runs "ljos migrate --write app"
      Then the command prints:
        """
        lowered app/Toggle.qml (2 edits)
        renamed app/Toggle.qml to Toggle.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "app/Toggle.ljos" is:
        """ljos
        import Ljos.Ui

        Rectangle {
            width: 40; height: 20
            fill: "steelblue"
        }
        """

    @ljos-only @headless
    Scenario: A module of Ljós's beside Qt's stays, and the rest is lowered
      Given the file "app/Main.qml":
        """qml
        import QtQuick
        import Ljos.Design
        Rectangle { color: Colors.canvas }
        """
      When the author runs "ljos migrate --write app"
      Then the command prints:
        """
        lowered app/Main.qml (2 edits)
        renamed app/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "app/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Design
        Rectangle { fill: Colors.canvas }
        """
      When the author runs "ljos check app"
      Then the command exits with status 0

    # `Ljos.Blocks`, what a shell is built of, is a module of Ljós's like `Ljos.Design`: a shell
    # written against QtQuick beside it has its Qt half lowered, and its slots and contributions are
    # carried over as written. Lowered or not, it places the contributions the same way.
    @ljos-only @headless
    Scenario: A shell of blocks beside Qt's is lowered, its slots as they are written
      Given the file "shell/Main.qml":
        """qml
        import QtQuick
        import Ljos.Blocks
        Rectangle {
          width: 60; height: 20; color: "#202020"
          Row { Slot { name: "tools" } }
          Contribution { slot: "tools"; order: 2
            Rectangle { width: 10; height: 10; color: "#c03030" } }
          Contribution { slot: "tools"; order: 1
            Rectangle { width: 10; height: 10; color: "#30a050" } }
        }
        """
      When the author runs "ljos render shell --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render shell --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels
      When the author runs "ljos migrate --write shell"
      Then the command prints:
        """
        lowered shell/Main.qml (4 edits)
        renamed shell/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "shell/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        import Ljos.Blocks
        Rectangle {
          width: 60; height: 20; fill: "#202020"
          Row { Slot { name: "tools" } }
          Contribution { slot: "tools"; order: 2
            Rectangle { width: 10; height: 10; fill: "#c03030" } }
          Contribution { slot: "tools"; order: 1
            Rectangle { width: 10; height: 10; fill: "#30a050" } }
        }
        """
      When the author runs "ljos check shell"
      Then the command exits with status 0

    # The modules the pass writes for Qt's are not carried over beside them: `Ljos.Ui`'s `Rectangle`
    # would stand for QtQuick's, its Qt-named `color` would be left as it is, and the lowered file
    # would import `Ljos.Ui` twice. Such a file is kept, and says which import keeps it.
    @ljos-only @headless
    Scenario: A file that imports Ljos.Ui beside QtQuick is kept
      Given the file "app/Main.qml":
        """qml
        import QtQuick
        import Ljos.Ui
        Rectangle { color: "red" }
        """
      When the author runs "ljos migrate --write app"
      Then the command prints:
        """
        kept app/Main.qml:1:1: it imports `QtQuick` beside Ljós's API, which a `.ljos` file does not: `Ljos.Ui` takes its place, under names of its own; write what it names in Ljós's API, then migrate it
        1 files, 0 lowered, 1 kept
        """
      And the file "app/Main.qml" is:
        """qml
        import QtQuick
        import Ljos.Ui
        Rectangle { color: "red" }
        """

  Rule: A style is built on the modules Qt's styles are built from, as they are written

    # `QtQuick.Templates` and the controls' `impl` modules are what a style is built from, not a
    # program's API: Ljós's own styles import them as Qt's do (DIALECT.md §4.14). A file built on
    # them is lowered around them: their import stays as written and so do the names of their
    # types, under a qualifier (`T.Button`) or not (`IconLabel`), while QtQuick's types inside are
    # Ljós's API like any other file's.
    @ljos-only @headless
    Scenario: A control built on the templates is lowered, the templates as they are written
      Given the file "style/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Templates as T
        T.Button {
          id: control
          width: 40; height: 20
          text: "Go"
          contentItem: Text { text: control.text; color: "#ffffff" }
          background: Rectangle { color: control.down ? "#c03030" : "#30a050" }
        }
        """
      When the author runs "ljos render style --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render style --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels
      When the author runs "ljos migrate --write style"
      Then the command prints:
        """
        lowered style/Main.qml (2 edits)
        renamed style/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "style/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import QtQuick.Templates as T
        T.Button {
          id: control
          width: 40; height: 20
          text: "Go"
          contentItem: Text { text: control.text; color: "#ffffff" }
          background: Rectangle { fill: control.down ? "#c03030" : "#30a050" }
        }
        """
      When the author runs "ljos check style"
      Then the command exits with status 0

    @ljos-only @headless
    Scenario: A template's members keep Qt's names where a QtQuick type's are lowered
      Given the file "style/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Templates as T
        T.Label {
          text: "Go"
          font.pixelSize: 14
          Text { text: "Inside"; font.pixelSize: 12 }
        }
        """
      When the author runs "ljos migrate --write style"
      Then the command prints:
        """
        lowered style/Main.qml (2 edits)
        renamed style/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "style/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import QtQuick.Templates as T
        T.Label {
          text: "Go"
          font.pixelSize: 14
          Text { text: "Inside"; font.size: 12 }
        }
        """
      When the author runs "ljos check style"
      Then the command exits with status 0

    @ljos-only @headless
    Scenario: A type of the controls' impl module, named without a qualifier, stays as written
      Given the file "style/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.impl
        Item {
          width: 60; height: 20
          IconLabel { text: "Go"; color: "#202020" }
          Rectangle { width: 4; height: 4; color: "red" }
        }
        """
      When the author runs "ljos migrate --write style"
      Then the command prints:
        """
        lowered style/Main.qml (2 edits)
        renamed style/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "style/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import QtQuick.Controls.impl
        Item {
          width: 60; height: 20
          IconLabel { text: "Go"; color: "#202020" }
          Rectangle { width: 4; height: 4; fill: "red" }
        }
        """
      When the author runs "ljos check style"
      Then the command exits with status 0

    @ljos-only
    Scenario: A layout keeps a template that takes a control's name, whose size no style gives
      Given the file "style/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        import QtQuick.Controls.Basic
        import QtQuick.Templates
        RowLayout {
          Button { Layout.fillWidth: true; implicitHeight: 10 }
        }
        """
      When the author runs "ljos migrate style"
      Then the command prints:
        """
        kept style/Main.qml:6:3: `Button` is a type of `QtQuick.Templates`, which stays as written, whose size in a `RowLayout` the pass does not know
        1 files, 0 lowered, 1 kept
        """

  Rule: Qt's font enums are read off the font type `Qt.font` is lowered to

    # `Qt.font({...})` becomes `Font.of({...})`, and the `Font` it is read off has Qt's font enums:
    # `Font.DemiBold` beside it names the same weight, so the file is lowered. A script that binds
    # `Font` itself still keeps the file, since `Font.of` would then be the script's.
    @ljos-only @headless
    Scenario: A font weight beside Qt.font is lowered with it
      Given the file "heading/Main.qml":
        """qml
        import QtQuick
        Text {
          objectName: "heading"
          text: "Title"
          font: Qt.font({ pixelSize: 20, weight: Font.DemiBold })
          property int weight: font.weight
        }
        """
      When the author runs "ljos migrate --write heading"
      Then the command prints:
        """
        lowered heading/Main.qml (2 edits)
        renamed heading/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "heading/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Text {
          objectName: "heading"
          text: "Title"
          font: Font.of({ pixelSize: 20, weight: Font.DemiBold })
          property int weight: font.weight
        }
        """
      When the author runs "ljos check heading"
      Then the command exits with status 0

  Rule: A name a script binds is the script's wherever the script reads it

    # A loop's, a `catch`'s or a function's name is found before an id and before the members of the
    # objects around the script, in Qt as once lowered: what is read off it is not the id's, and it is
    # no member a rename would give the object. The pass asks one question for every name a script
    # reads, so a member read off the name and the name itself are told the same.
    @qt-parity
    Scenario: A loop's name is the loop's, not an id or a member of the same name
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          id: swatch; objectName: "swatch"; width: 40; height: 40; color: "#336699"
          property string painted: {
            let c = ""
            for (const swatch of [{ color: "#ffffff" }]) c = swatch.color
            return c
          }
          property int total: { let t = 0; for (const fill of [1, 2]) t += fill; return t }
        }
        """
      Then the property "painted" of "swatch" is "#ffffff"
      And the property "total" of "swatch" is 3

    # What is read off a loop's name is not known, and `color` is a member Ljós renames: the file is
    # kept rather than lowered as if the loop's object were the Rectangle the id names.
    @ljos-only
    Scenario: A member read off a loop's name is not renamed as the id's
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Rectangle {
          id: swatch; objectName: "swatch"; width: 40; height: 40; color: "#336699"
          property string painted: {
            let c = ""
            for (const swatch of [{ color: "#ffffff" }]) c = swatch.color
            return c
          }
        }
        """
      Then the property "painted" of "swatch" is "#ffffff"

    @ljos-only
    Scenario: A loop's name that a lowered type has as a member keeps no file
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Rectangle {
          objectName: "swatch"; width: 40; height: 40; color: "#336699"
          property int total: { let t = 0; for (const fill of [1, 2]) t += fill; return t }
        }
        """
      Then the property "fill" of "swatch" is "#336699"
      And the property "total" of "swatch" is 3

  Rule: A key read through a type that has none of that name keeps the file

    # Qt's QML reads `Button.ClickFocus` as `undefined`: `ClickFocus` is a key of `Qt`'s focus
    # policy, and neither `Button` nor a type it is built on has a key or an enum of that name.
    # Lowering it to `FocusPolicy.Click` would make a binding work that does not, so the file is
    # kept, saying whose key it is.
    @ljos-only @headless
    Scenario: A focus-policy key read through a control keeps the file
      Given the file "app/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 200; height: 80
            Button { text: "Apply"; focusPolicy: Button.ClickFocus }
        }
        """
      When the author runs "ljos migrate --write --style Basic app"
      Then the command prints:
        """
        kept app/Main.qml:6:49: it reads `Button.ClickFocus`, and `ClickFocus` is a key of `Qt`, not of `Button`: Qt reads it as `undefined`
        1 files, 0 lowered, 1 kept
        """
      And the file "app/Main.qml" is:
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 200; height: 80
            Button { text: "Apply"; focusPolicy: Button.ClickFocus }
        }
        """

  Rule: A file whose `.ljos` name another file has is left as it is

    # Lowering it would leave Ljós's API in a `.qml` file, which does not run (docs/DIALECT.md
    # §4.23), beside the `.ljos` file it could not become.
    @ljos-only @headless
    Scenario: A file the pass lowers is kept, untouched, where its `.ljos` name is taken
      Given the file "app/Main.qml":
        """qml
        import QtQuick
        Rectangle { color: "steelblue" }
        """
      And the file "app/Main.ljos":
        """ljos
        import Ljos.Ui
        Item { }
        """
      When the author runs "ljos migrate app/Main.qml"
      Then the command prints:
        """
        kept app/Main.qml: it would be renamed to Main.ljos, but Main.ljos is in the way
        1 files, 0 lowered, 1 kept
        """
      And the command exits with status 2
      When the author runs "ljos migrate --write app/Main.qml"
      Then the command prints:
        """
        kept app/Main.qml: it would be renamed to Main.ljos, but Main.ljos is in the way
        1 files, 0 lowered, 1 kept
        """
      And the command exits with status 2
      And the file "app/Main.qml" is:
        """qml
        import QtQuick
        Rectangle { color: "steelblue" }
        """
      And the file "app/Main.ljos" is:
        """ljos
        import Ljos.Ui
        Item { }
        """

    # Lowered and renamed, a file it binds on would be Ljós's API that the file left as Qt's reads:
    # `color` bound on a `Rectangle` that calls it `fill`.
    @ljos-only @headless
    Scenario: A file kept for its taken `.ljos` name keeps the files it binds a renamed name on
      Given the file "app/Main.qml":
        """qml
        import QtQuick
        Item { Swatch { color: "red" } }
        """
      And the file "app/Swatch.qml":
        """qml
        import QtQuick
        Rectangle { }
        """
      And the file "app/Main.ljos":
        """ljos
        import Ljos.Ui
        Item { }
        """
      When the author runs "ljos migrate --write app"
      Then the command prints:
        """
        kept app/Main.qml: it would be renamed to Main.ljos, but Main.ljos is in the way
        kept app/Swatch.qml:1:1: `Main.qml` is left as it is and binds `color` on it, which Ljós's `Rectangle` calls `fill`: rename it there as this file is lowered
        2 files, 0 lowered, 2 kept
        """
      And the command exits with status 2
      And the file "app/Main.qml" is:
        """qml
        import QtQuick
        Item { Swatch { color: "red" } }
        """
      And the file "app/Swatch.qml" is:
        """qml
        import QtQuick
        Rectangle { }
        """

    @ljos-only @headless
    Scenario: A file in Ljós's API whose `.ljos` name is taken is kept, untouched
      Given the file "app/Main.qml":
        """qml
        import Ljos.Ui
        import QtQuick.Effects
        MultiEffect { shadowEnabled: true }
        """
      And the file "app/Main.ljos":
        """ljos
        import Ljos.Ui
        Item { }
        """
      When the author runs "ljos migrate --write app/Main.qml"
      Then the command prints:
        """
        kept app/Main.qml: it would be renamed to Main.ljos, but Main.ljos is in the way
        1 files, 0 lowered, 1 kept
        """
      And the command exits with status 2
      And the file "app/Main.qml" is:
        """qml
        import Ljos.Ui
        import QtQuick.Effects
        MultiEffect { shadowEnabled: true }
        """

    # A file renamed has its new name written where another gives it. One the author is told is
    # kept is not written for that either, so the file it names stays, name and all.
    @ljos-only @headless
    Scenario: A file named in one kept for its taken `.ljos` name keeps its name
      Given the file "app/Main.qml":
        """qml
        import QtQuick
        Item { property url at: "Swatch.qml" }
        """
      And the file "app/Main.ljos":
        """ljos
        import Ljos.Ui
        Item { }
        """
      And the file "app/Swatch.qml":
        """qml
        import QtQuick
        Rectangle { color: "red" }
        """
      When the author runs "ljos migrate --write app"
      Then the command's output mentions "app/Main.qml: it is not written, as Main.ljos is in the way; app/Swatch.qml, which it names, is left as it is"
      And the command's output mentions "2 files, 0 lowered, 1 kept"
      And the command exits with status 2
      And the file "app/Main.qml" is:
        """qml
        import QtQuick
        Item { property url at: "Swatch.qml" }
        """
      And the file "app/Swatch.qml" is:
        """qml
        import QtQuick
        Rectangle { color: "red" }
        """

  Rule: Files are written together, or not at all

    # Written and not renamed, the file would be Ljós's API in a `.qml` file, which does not run
    # (docs/DIALECT.md §4.23), and a file that cannot be read may give its name.
    @ljos-only @headless
    Scenario: A file whose new name cannot be written where it is given is left as it is
      Given the file "app/Swatch.qml":
        """qml
        import QtQuick
        Rectangle { color: "red" }
        """
      And the file "app/odd.js" with bytes that are not text
      When the author runs "ljos migrate --write app"
      Then the command's output mentions "1 files, 0 lowered, 0 kept"
      And the command's output mentions "app/Swatch.qml is left as it is, as what cannot be read may name it"
      And the command exits with status 2
      And the file "app/Swatch.qml" is:
        """qml
        import QtQuick
        Rectangle { color: "red" }
        """

    # `Card.qml` is renamed while `Main.qml` is still to be written: its new name is in the text
    # written.
    @ljos-only @headless
    Scenario: The new name of a file is in the lowered file that gives it as a URL
      Given the file "app/Card.qml":
        """qml
        import QtQuick
        Rectangle { width: 20; height: 20; color: "red" }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        Item {
          property url at: "Card.qml"
          Card { x: 4 }
        }
        """
      When the author runs "ljos migrate --write app"
      Then the command exits with status 0
      And the file "app/Main.ljos" is:
        """ljos
        import Ljos.Ui
        Item {
          property url at: "Card.ljos"
          Card { x: 4 }
        }
        """

    # `Shadow.qml` is in Ljós's API but for one import, which is taken out before `Tile.qml`, after
    # it, is renamed.
    @ljos-only @headless
    Scenario: The new name of a file is in the file whose import of Qt is taken out
      Given the file "app/Shadow.qml":
        """qml
        import Ljos.Ui
        import QtQuick.Effects
        MultiEffect {
          shadowEnabled: true
          property url at: "Tile.qml"
        }
        """
      And the file "app/Tile.qml":
        """qml
        import QtQuick
        Rectangle { width: 20; height: 20; color: "red" }
        """
      When the author runs "ljos migrate --write app"
      Then the command exits with status 0
      And the file "app/Shadow.ljos" is:
        """ljos
        import Ljos.Ui
        MultiEffect {
          shadowEnabled: true
          property url at: "Tile.ljos"
        }
        """

  Rule: A property Ljós's type has as a final member keeps the file

    # Ljós's `Item` holds its geometry, its anchor lines, its focus and its layer as final members, and
    # a `.ljos` file may not declare a property of such a name on an item (`ljos check`: "Cannot
    # override FINAL property"). Qt's QML may, where Qt's type does not hold the name as final. Renamed,
    # the property would have to be renamed in every file that sets or reads it, which the pass cannot
    # see whole; lowered as written, the file would not compile. So the file stays Qt's and says which
    # member its declaration meets.
    @ljos-only @headless
    Scenario Outline: A property named as a final member of Ljós's Item is not lowered
      Given the file "app/Facets.qml":
        """qml
        import QtQuick
        Item { property int <name>: 0 }
        """
      When the author runs "ljos migrate --write app/Facets.qml"
      Then the command prints:
        """
        kept app/Facets.qml:2:8: it declares `<name>`, which Ljós's `Item` has as a final member: give it another name
        1 files, 0 lowered, 1 kept
        """
      And the file "app/Facets.qml" is:
        """qml
        import QtQuick
        Item { property int <name>: 0 }
        """

      Examples:
        | name             |
        | x                |
        | y                |
        | z                |
        | width            |
        | height           |
        | visible          |
        | opacity          |
        | parent           |
        | childrenRect     |
        | anchors          |
        | left             |
        | right            |
        | top              |
        | bottom           |
        | horizontalCenter |
        | verticalCenter   |
        | baseline         |
        | focus            |
        | activeFocus      |
        | activeFocusOnTab |
        | transform        |
        | layer            |

    # The member is final on every type built on `Item`, whether Ljós's (`Rectangle`) or a file of the
    # project's, and on an object inside the file as on its root.
    @ljos-only @headless
    Scenario: A type built on Item keeps the file that declares one of its final members
      Given the file "app/Facets.qml":
        """qml
        import QtQuick
        Item { property int count: 0 }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        Rectangle {
          width: 100; height: 100
          Facets { property real top: 4 }
        }
        """
      When the author runs "ljos migrate --write app/Main.qml"
      Then the command prints:
        """
        kept app/Main.qml:4:12: it declares `top`, which Ljós's `Item` has as a final member: give it another name
        1 files, 0 lowered, 1 kept
        """

    # A control lowers to `Ljos.Controls.Basic`'s, built on `Item` too.
    @ljos-only @headless
    Scenario: A control that declares a final member of Item keeps the file
      Given the file "app/Panel.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Button { property int x: 0 }
        """
      When the author runs "ljos migrate --write app/Panel.qml"
      Then the command prints:
        """
        kept app/Panel.qml:3:10: it declares `x`, which Ljós's `Item` has as a final member: give it another name
        1 files, 0 lowered, 1 kept
        """

    # A file that meets no final member is lowered as before, and `ljos check` takes what it wrote.
    @ljos-only @headless
    Scenario: A property of a name no final member has is lowered
      Given the file "app/Facets.qml":
        """qml
        import QtQuick
        Item { property int rightEdge: 0 }
        """
      When the author runs "ljos migrate --write app/Facets.qml"
      Then the command prints:
        """
        lowered app/Facets.qml (1 edits)
        renamed app/Facets.qml to Facets.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      When the author runs "ljos check app"
      Then the command exits with status 0

  Rule: What Ljós's API keeps of Qt Quick as it is is lowered under its own name

    # `Ljos.Ui` has Qt's touch areas as they are until the gestures replace them (docs/DIALECT.md
    # §4.14): a `PinchArea` with its grouped `pinch`, and a `MultiPointTouchArea` with its
    # `TouchPoint`s. So the import is all that changes, and `ljos check` takes the file.
    @ljos-only @headless
    Scenario: The touch areas are lowered as they are
      Given the file "touch/Main.qml":
        """qml
        import QtQuick
        Item {
          width: 300; height: 300
          Item { id: box; x: 100; y: 100; width: 100; height: 100 }
          PinchArea {
            anchors.fill: parent
            pinch.target: box
            pinch.minimumScale: 0.5
            pinch.maximumScale: 2
          }
          MultiPointTouchArea {
            anchors.fill: parent
            touchPoints: [ TouchPoint { id: finger } ]
          }
          Item { visible: finger.pressed; x: finger.x; y: finger.y }
        }
        """
      When the author runs "ljos migrate --write touch"
      Then the command prints:
        """
        lowered touch/Main.qml (1 edits)
        renamed touch/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "touch/Main.ljos" is:
        """ljos
        import Ljos.Ui
        Item {
          width: 300; height: 300
          Item { id: box; x: 100; y: 100; width: 100; height: 100 }
          PinchArea {
            anchors.fill: parent
            pinch.target: box
            pinch.minimumScale: 0.5
            pinch.maximumScale: 2
          }
          MultiPointTouchArea {
            anchors.fill: parent
            touchPoints: [ TouchPoint { id: finger } ]
          }
          Item { visible: finger.pressed; x: finger.x; y: finger.y }
        }
        """
      When the author runs "ljos check touch"
      Then the command exits with status 0

    # What a state holds besides `PropertyChanges` is Qt's in `Ljos.Ui` too (§4.9): an
    # `AnchorChanges` for an item its parent does not arrange, a `ParentChange`, a
    # `StateChangeScript`, a `StateGroup` for states no item has, and the animations that move
    # what the first two change.
    @ljos-only @headless
    Scenario: What a state changes besides properties is lowered as it is
      Given the file "states/Main.qml":
        """qml
        import QtQuick
        Item {
          id: root
          width: 200; height: 200
          property string log: ""
          Item { id: dock; x: 100; y: 100; width: 80; height: 80 }
          Item { id: badge; width: 20; height: 20; anchors.left: parent.left }
          Item { id: card; width: 20; height: 20 }
          StateGroup { states: State { name: "busy" } }
          states: [
            State {
              name: "corner"
              AnchorChanges { target: badge; anchors.left: undefined; anchors.right: root.right }
            },
            State {
              name: "docked"
              ParentChange { target: card; parent: dock; x: 0; y: 0 }
              StateChangeScript { script: root.log += "docked " }
            }
          ]
          transitions: Transition {
            AnchorAnimation { duration: 100 }
            ParentAnimation { NumberAnimation { properties: "x,y"; duration: 100 } }
          }
        }
        """
      When the author runs "ljos migrate --write states"
      Then the command prints:
        """
        lowered states/Main.qml (1 edits)
        renamed states/Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "states/Main.ljos" is:
        """ljos
        import Ljos.Ui
        Item {
          id: root
          width: 200; height: 200
          property string log: ""
          Item { id: dock; x: 100; y: 100; width: 80; height: 80 }
          Item { id: badge; width: 20; height: 20; anchors.left: parent.left }
          Item { id: card; width: 20; height: 20 }
          StateGroup { states: State { name: "busy" } }
          states: [
            State {
              name: "corner"
              AnchorChanges { target: badge; anchors.left: undefined; anchors.right: root.right }
            },
            State {
              name: "docked"
              ParentChange { target: card; parent: dock; x: 0; y: 0 }
              StateChangeScript { script: root.log += "docked " }
            }
          ]
          transitions: Transition {
            AnchorAnimation { duration: 100 }
            ParentAnimation { NumberAnimation { properties: "x,y"; duration: 100 } }
          }
        }
        """
      When the author runs "ljos check states"
      Then the command exits with status 0
