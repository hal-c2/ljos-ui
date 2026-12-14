# Sources:
#   docs/DIALECT.md (§4.3.1 no `Qt` in a file of Ljós's API, §5.1 `qt-global`, §6 the compat pass)
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html
#   https://doc.qt.io/qt-6/qml-qtqml-locale.html
#   https://doc.qt.io/qt-6/qt.html (the enums of the `Qt` namespace)
# Verified on Qt 6.11.2 (qml6, offscreen).
# A file in Qt's QML has the `Qt` global; a file in Ljós's API has none, and has each of its members
# somewhere of its own. The file as written in Qt's QML is the oracle, and the same file in Ljós's
# API, and the file lowered, are held to its numbers: `Qt.AlignLeft | Qt.AlignTop` is 1 | 32,
# `Qt.Key_0` is 0x30, `Qt.ControlModifier` is 0x04000000.

Feature: No Qt global in a file of Ljós's API
  A file in Qt's QML reaches a colour's shade, a locale, the application
  and the keys of Qt's enums through one global, `Qt`. A file that imports
  `Ljos.Ui` has no `Qt`: `ljos check` says where each member went, the
  compiled file is not handed it, and `ljos migrate` writes each member
  where it now is. A file whose every member has a home is lowered; one
  that keeps a member with none stays Qt's and says which.

  Rule: Each member of Qt has a home in Ljós's API

    @api-QtQml.Qt.Alignment @api-QtQml.Qt.MouseButtons @api-QtQml.Qt.KeyboardModifiers @api-QtQml.Qt.binding
    @api-QtQml.Qt.color @api-QtQml.Qt.colorEqual @api-QtQml.Qt.font @api-QtQml.Qt.fontFamilies
    @api-QtQml.Qt.formatDate @api-QtQml.Qt.inputMethod @api-QtQml.Qt.locale @api-QtQml.Qt.matrix4x4
    @api-QtQml.Qt.styleHints @api-QtQml.Qt.uiLanguage
    @qt-parity
    Scenario: Colours, fonts, a binding, the application, a locale and enum keys, as written in Qt's QML
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property color c: Qt.rgba(0.8, 0.4, 0.2, 1)
          property color dark: Qt.darker(c, 2)
          property bool same: Qt.colorEqual(Qt.color("red"), "#ff0000")
          property int px: Qt.font({ family: "Sans", pixelSize: 20 }).pixelSize
          property bool listed: Array.isArray(Qt.fontFamilies())
          property real m11: Qt.matrix4x4(2, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1).m11
          property string day: Qt.formatDate(new Date(2020, 0, 2), "yyyy-MM-dd")
          property string german: Qt.locale("de_DE").name
          property bool hinted: Qt.styleHints.mousePressAndHoldInterval > 0
          property bool typing: Qt.inputMethod.visible
          property int corner: Qt.AlignLeft | Qt.AlignTop
          property int digit: Qt.Key_0
          property int button: Qt.LeftButton
          property int control: Qt.ControlModifier
          property int base: 3; property int twice: 0
          property string language: Qt.uiLanguage
          Component.onCompleted: {
            twice = Qt.binding(() => base * 2)
            base = 4
            Qt.uiLanguage = "is_IS"
          }
        }
        """
      Then the property "dark" of "root" is "#66331a"
      And the property "same" of "root" is true
      And the property "px" of "root" is 20
      And the property "listed" of "root" is true
      And the property "m11" of "root" is 2
      And the property "day" of "root" is "2020-01-02"
      And the property "german" of "root" is "de_DE"
      And the property "hinted" of "root" is true
      And the property "typing" of "root" is false
      And the property "corner" of "root" is 33
      And the property "digit" of "root" is 48
      And the property "button" of "root" is 1
      And the property "control" of "root" is 67108864
      And the property "twice" of "root" is 8
      And the property "language" of "root" is "is_IS"

    @ljos-only
    Scenario: The same file in Ljós's API has them from Ljos.Core and Ljos.Ui
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          id: root; objectName: "root"
          property color c: rgba(0.8, 0.4, 0.2, 1)
          property color dark: Color.of(c).darker(2)
          property bool same: Color.of("red").equals("#ff0000")
          property int px: Font.of({ family: "Sans", pixelSize: 20 }).pixelSize
          property bool listed: Array.isArray(Font.families())
          property real m11: matrix4x4(2, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1).m11
          property string day: Locale.current.formatDate("2020-01-02T12:00", "yyyy-MM-dd")
          property string german: Locale.named("de_DE").name
          property bool hinted: App.hints.mousePressAndHoldInterval > 0
          property bool typing: App.inputMethod.visible
          property int corner: Align.Left | Align.Top
          property int digit: Key.Digit0; property int button: MouseButton.Left
          property int control: Modifier.Control
          property int base: 3; property int twice: 0
          property string language: App.language
          Component.onCompleted: {
            twice = bind(() => base * 2)
            base = 4
            App.language = "is_IS"
          }
        }
        """
      Then the property "dark" of "root" is "#66331a"
      And the property "same" of "root" is true
      And the property "px" of "root" is 20
      And the property "listed" of "root" is true
      And the property "m11" of "root" is 2
      And the property "day" of "root" is "2020-01-02"
      And the property "german" of "root" is "de_DE"
      And the property "hinted" of "root" is true
      And the property "typing" of "root" is false
      And the property "corner" of "root" is 33
      And the property "digit" of "root" is 48
      And the property "button" of "root" is 1
      And the property "control" of "root" is 67108864
      And the property "twice" of "root" is 8
      And the property "language" of "root" is "is_IS"

    @ljos-only @headless
    Scenario: The file in Ljós's API checks clean
      Given the file "Homes.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          property color c: rgba(0.8, 0.4, 0.2, 1)
          property color dark: Color.of(c).darker(2)
          property color light: c.lighter(1.5)
          property bool same: Color.of("red").equals("#ff0000")
          property int px: Font.of({ family: "Sans", pixelSize: 20 }).pixelSize
          property string when: "2020-01-02T12:00"
          property string day: Locale.current.formatDate(when, "yyyy-MM-dd")
          property string german: Locale.named("de_DE").name
          property string named: App.name
          property bool typing: App.inputMethod.visible
          property int corner: Align.Left | Align.Top
          property int base: 3; property int twice: 0
          function press(key: int): void { if (key === Key.Digit0) App.exit(0) }
          Component.onCompleted: {
            twice = bind(() => base * 2)
            App.language = "is_IS"
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

  Rule: A file of Ljós's API has no Qt

    @api-QtQml.Qt.createComponent
    @ljos-only @headless
    Scenario: Qt in a file of Ljós's API is an error that names the member's home
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          property int align: Qt.AlignLeft
          property int calls: 0
          function tick(): void { Qt.callLater(() => calls += 1) }
          function make(): void { Qt.include("lib.js") }
          function load(): void { Qt.createComponent("Page.qml") }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:4:31: error: `Qt.AlignLeft` is not in a Ljós file: use `Align.Left` (Ljos.Ui) [qt-global]
        Main.ljos:6:35: error: `Qt.callLater` is not in a Ljós file: use `later` (Ljos.Core) [qt-global]
        Main.ljos:7:35: error: `Qt.include` is not in a Ljós file, and Ljós's API has no home for it yet: write the file in Qt's QML [qt-global]
        Main.ljos:8:35: error: `Qt.createComponent` is not in a Ljós file: use `Component.load` (Ljos.Core) [qt-global]
        1 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    @ljos-only @headless
    Scenario: A file of Ljós's API whose scripts are JavaScript has no Qt either
      Given the file "Loose.ljos":
        """ljos
        pragma Scripts: JavaScript
        import Ljos.Ui
        Item {
          property string os: Qt.platform.os
        }
        """
      When the files are checked
      Then the check reports:
        """
        Loose.ljos:4:31: error: `Qt.platform` is not in a Ljós file: use `App.platform` (Ljos.Core) [qt-global]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    @ljos-only
    Scenario: A script of a file in Ljós's API that reaches Qt by a name it makes as it runs finds nothing
      Given the QML:
        """ljos
        pragma Scripts: JavaScript
        import Ljos.Ui
        Item {
          id: root; objectName: "root"
          property bool seesQt: eval("typeof " + "Qt") !== "undefined"
        }
        """
      Then the property "seesQt" of "root" is false

  Rule: A file of Qt's QML has Qt's members, not their homes

    @qt-parity
    Scenario: Locale and Font in a file of Qt's QML have none of what was Qt's
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string current: typeof Locale.current
          property string named: typeof Locale.named
          property string of: typeof Font.of
          property string families: typeof Font.families
          property string qtLocale: typeof Qt.locale
        }
        """
      Then the property "current" of "root" is "undefined"
      And the property "named" of "root" is "undefined"
      And the property "of" of "root" is "undefined"
      And the property "families" of "root" is "undefined"
      And the property "qtLocale" of "root" is "function"

  Rule: A script that imports Ljos.Ui under a name has the homes

    @ljos-only
    Scenario: Locale and Font reached through a script's import of Ljos.Ui have their homes
      Given the file "homes.js":
        """
        .pragma library
        .import Ljos.Ui as UI
        function named() { return typeof UI.Locale.named }
        function of() { return typeof UI.Font.of }
        function families() { return typeof UI.Font.families }
        """
      And the QML:
        """qml
        import QtQuick
        import "homes.js" as Homes
        Item {
          objectName: "root"
          property string named: Homes.named()
          property string of: Homes.of()
          property string families: Homes.families()
        }
        """
      Then the property "named" of "root" is "function"
      And the property "of" of "root" is "function"
      And the property "families" of "root" is "function"

  Rule: ljos migrate writes each member where it now is

    @api-QtQml.Qt.GlobalColor @api-QtQml.Qt.application @api-QtQml.Qt.quit
    @ljos-only @headless
    Scenario: A file whose every member of Qt has a home is lowered with the homes
      Given the file "Panel.qml":
        """qml
        import QtQuick
        Item {
          property color tone: Qt.rgba(0.8, 0.4, 0.2, 1)
          property color shade: Qt.darker(tone, 2)
          property bool same: Qt.colorEqual(tone, "#cc6633")
          property color fill: Qt.red
          property int across: Qt.AlignLeft | Qt.AlignTop
          property string day: Qt.formatDate(new Date(2020, 0, 2), "yyyy-MM-dd")
          property string german: Qt.locale("de_DE").name
          property string language: Qt.uiLanguage
          property string named: Qt.application.name
          property int twice: 0
          Component.onCompleted: twice = Qt.binding(() => across * 2)
          function press(key) { if (key === Qt.Key_0) Qt.quit() }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        lowered ./Panel.qml (16 edits)
        scripts of ./Panel.qml stay JavaScript: typed, ljos check finds 2
        renamed ./Panel.qml to Panel.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "Panel.ljos" is:
        """ljos
        pragma Scripts: JavaScript
        import Ljos.Ui
        import Ljos.Core
        Item {
          property color tone: rgba(0.8, 0.4, 0.2, 1)
          property color shade: Color.of(tone).darker(2)
          property bool same: Color.of(tone).equals("#cc6633")
          property color fill: "red"
          property int across: Align.Left | Align.Top
          property string day: Locale.current.formatDate(new Date(2020, 0, 2), "yyyy-MM-dd")
          property string german: Locale.named("de_DE").name
          property string language: App.language
          property string named: App.name
          property int twice: 0
          Component.onCompleted: twice = bind(() => across * 2)
          function press(key) { if (key === Key.Digit0) App.quit() }
        }
        """

    @ljos-only
    Scenario: The file as written in Qt's QML, lowered, runs with the homes
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property color c: Qt.rgba(0.8, 0.4, 0.2, 1)
          property color dark: Qt.darker(c, 2)
          property bool same: Qt.colorEqual(Qt.color("red"), "#ff0000")
          property color fill: Qt.red
          property int px: Qt.font({ family: "Sans", pixelSize: 20 }).pixelSize
          property real m11: Qt.matrix4x4(2, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1).m11
          property string day: Qt.formatDate(new Date(2020, 0, 2), "yyyy-MM-dd")
          property string german: Qt.locale("de_DE").name
          property int corner: Qt.AlignLeft | Qt.AlignTop
          property int digit: Qt.Key_0
          property int control: Qt.ControlModifier
          property int base: 3
          property int twice: 0
          property string language: Qt.uiLanguage
          Component.onCompleted: {
            twice = Qt.binding(() => base * 2)
            base = 4
            Qt.uiLanguage = "is_IS"
          }
        }
        """
      Then the property "dark" of "root" is "#66331a"
      And the property "same" of "root" is true
      And the property "fill" of "root" is "#ff0000"
      And the property "px" of "root" is 20
      And the property "m11" of "root" is 2
      And the property "day" of "root" is "2020-01-02"
      And the property "german" of "root" is "de_DE"
      And the property "corner" of "root" is 33
      And the property "digit" of "root" is 48
      And the property "control" of "root" is 67108864
      And the property "twice" of "root" is 8
      And the property "language" of "root" is "is_IS"

    @ljos-only @headless
    Scenario: A file that keeps a member with no home stays Qt's and says which
      Given the file "Maker.qml":
        """qml
        import QtQuick
        Item {
          property point at: Qt.point(3, 4)
          function make() { return Qt.include("lib.js") }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        kept ./Maker.qml:4:28: `Qt.include` has no home in Ljós's API yet
        1 files, 0 lowered, 1 kept
        """

    # Qt 6.11 reads a Locale.FormatType handed to Qt.formatDate and the rest
    # as the Qt.DateFormat of the same number: LongFormat writes a text date,
    # ShortFormat an ISO one. The lowered file writes the same with a pattern
    # in the C locale, whose names Qt's text dates use (#1296).
    @ljos-only @headless
    Scenario: A date written in a locale's long or short format is lowered to the pattern Qt writes
      Given the file "Stamp.qml":
        """qml
        import QtQuick
        Item {
          readonly property var day: new Date(2024, 0, 5, 14, 7, 9)
          property string time: Qt.formatTime(day, Locale.ShortFormat)
          property string date: Qt.formatDate(day, Locale.LongFormat)
          property string both: Qt.formatDateTime(day, Locale.ShortFormat)
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        lowered ./Stamp.qml (8 edits)
        scripts of ./Stamp.qml stay JavaScript: typed, ljos check finds 1
        renamed ./Stamp.qml to Stamp.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "Stamp.ljos" is:
        """ljos
        pragma Scripts: JavaScript
        import Ljos.Ui
        import Ljos.Core
        Item {
          readonly property unknown day: new Date(2024, 0, 5, 14, 7, 9)
          property string time: Locale.named("C").formatTime(day, "HH:mm:ss")
          property string date: Locale.named("C").formatDate(day, "ddd MMM d yyyy")
          property string both: Locale.named("C").formatDateTime(day, "yyyy-MM-dd'T'HH:mm:ss")
        }
        """

    @ljos-only
    Scenario: A date in a locale's format, lowered, writes what Qt writes
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          readonly property var day: new Date(2024, 0, 5, 14, 7, 9)
          property string shortTime: Qt.formatTime(day, Locale.ShortFormat)
          property string longTime: Qt.formatTime(day, Locale.LongFormat)
          property string shortDate: Qt.formatDate(day, Locale.ShortFormat)
          property string longDate: Qt.formatDate(day, Locale.LongFormat)
          property string shortBoth: Qt.formatDateTime(day, Locale.ShortFormat)
          property string longBoth: Qt.formatDateTime(day, Locale.LongFormat)
        }
        """
      Then the property "shortTime" of "root" is "14:07:09"
      And the property "longTime" of "root" is "14:07:09"
      And the property "shortDate" of "root" is "2024-01-05"
      And the property "longDate" of "root" is "Fri Jan 5 2024"
      And the property "shortBoth" of "root" is "2024-01-05T14:07:09"
      And the property "longBoth" of "root" is "Fri Jan 5 14:07:09 2024"

    # DECISION: NarrowFormat writes nothing in Qt 6.11; a file that asks for
    # it is kept rather than lowered to an empty string.
    @ljos-only @headless
    Scenario: A date in a locale's narrow format stays Qt's
      Given the file "Stamp.qml":
        """qml
        import QtQuick
        Item {
          property string time: Qt.formatTime(new Date(), Locale.NarrowFormat)
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Stamp.qml:3:25: `Qt.formatTime` given a format that is not a string has no home in Ljós's API yet
        1 files, 0 lowered, 1 kept
        """

    @ljos-only @headless
    Scenario: A file whose own property hides a home reaches it through Ljos.Core's name
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property int bind: 2
          property int twice: 0
          Component.onCompleted: twice = Qt.binding(() => bind * 2)
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Main.qml"
      And the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Core as LjosCore
        Item {
          property int bind: 2
          property int twice: 0
          Component.onCompleted: twice = LjosCore.bind(() => bind * 2)
        }
        """

    @ljos-only @headless
    Scenario: A colour named by Qt that does not go to a colour stays Qt's
      Given the file "Swatch.qml":
        """qml
        import QtQuick
        Item {
          property int which: Qt.red
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        kept ./Swatch.qml:3:23: `Qt.red` is a number here: Ljós's API names a colour only where it goes to a `color`
        1 files, 0 lowered, 1 kept
        """

    # `App` is the application read member by member: a target, or a value
    # handed to native code, is not the application object.
    @api-QtQml.Qt.application
    @ljos-only @headless
    Scenario: A file that hands Qt.application on whole stays Qt's
      Given the file "Quitting.qml":
        """qml
        import QtQuick
        Item {
          Connections {
            target: Qt.application
            function onAboutToQuit() {}
          }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        kept ./Quitting.qml:4:13: `Qt.application` handed on whole has no home in Ljós's API yet: `App` is read member by member
        1 files, 0 lowered, 1 kept
        """

    @api-QtQml.Qt.exit
    @ljos-only @headless
    Scenario: A file that exits with a code other than 0 stays Qt's
      Given the file "Failing.qml":
        """qml
        import QtQuick
        Item {
          function done() { Qt.exit(0) }
          function fail(code) { Qt.exit(code) }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        kept ./Failing.qml:4:25: `Qt.exit` with a code other than 0 has no home in Ljós's API yet: `App.exit` does not carry the code to the process
        1 files, 0 lowered, 1 kept
        """

    @ljos-only
    Scenario: App.exit with a code other than 0 says the code does not reach the process
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          Component.onCompleted: App.exit(3)
        }
        """
      Then the log has a warning matching "App\.exit\(3\): the code does not reach the process yet"

  Rule: A word of a string or a comment names nothing

    # https://github.com/hal-c2/ljos-ui/issues/1304
    @api-QtQml.Qt.alpha
    @ljos-only @headless
    Scenario: UI copy that says "Color" does not keep `Qt.alpha` from lowering
      Given the file "Settings.qml":
        """qml
        import QtQuick
        Rectangle {
          // Color, as the settings page calls it
          property string label: "Color scheme"
          color: Qt.alpha("red", 0.5)
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Settings.qml"
      And the command's output mentions "1 files, 1 lowered, 0 kept"
