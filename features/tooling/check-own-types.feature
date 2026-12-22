# Sources:
#   https://doc.qt.io/qt-6/qml-qttest-testcase.html
#   https://doc.qt.io/qt-6/qml-qttest-signalspy.html
#   docs/ARCHITECTURE.md sections 5.5 (the type description feeds the compiler), 9.4 (ErrorBoundary) and 19.3
# `ljos check` is Ljós's own program, and `Ljos` its own module: Qt has nothing to compare them with.
# A reported column counts the characters of the line as it is in the file, and a file given here is
# written with the eight spaces it is indented by: the first visible column is 9.
# A member Ljós's own table does not list is a warning: the table may lack what Qt has. One of Qt's
# types is read against Qt's table where the build has it (`@qt-table`), where a member it does not
# list is an error, as Qt fails to load the file; a build without it runs `@no-qt-table`.

@ljos-only @headless
Feature: Checking files that use the modules Ljós adds
  `ljos check` reads a project without running it. It knows the types of
  `QtTest` and of `Ljos` as it knows Qt's: by the properties, signals and
  functions the types themselves declare, so a name that is none of them
  is found before anything runs.

  Rule: The types of QtTest are known with their members

    Scenario: A test case with a signal spy has nothing to report
      Given the file "tst_poke.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase {
          name: "Poke"
          when: windowShown
          Item { id: box; signal poked }
          SignalSpy { id: spy; target: box; signalName: "poked" }
          function test_poke() {
            box.poked()
            compare(spy.count, 1)
            spy.clear()
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A misspelt property of a test case is reported
      Given the file "tst_case.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase {
          name: "Case"
          wen: true
        }
        """
      When the files are checked
      Then the check reports:
        """
        tst_case.qml:5:11: warning: `wen` is not a property of `TestCase`; did you mean `when`? [unknown-property]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A misspelt property of a signal spy is reported
      Given the file "tst_spy.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase {
          name: "Spy"
          SignalSpy { signalNam: "poked" }
        }
        """
      When the files are checked
      Then the check reports:
        """
        tst_spy.qml:5:23: warning: `signalNam` is not a property of `SignalSpy`; did you mean `signalName`? [unknown-property]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A handler of a signal a signal spy does not have is reported
      Given the file "tst_spy.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase {
          name: "Spy"
          SignalSpy { onCountChange: console.log(count) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        tst_spy.qml:5:23: warning: `onCountChange` handles the signal `countChange`, which `SignalSpy` does not have; did you mean `onCountChanged`? [unknown-signal]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A function a test case does not have is not a name in sight
      Given the file "tst_case.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase {
          name: "Case"
          function test_sum() { compre(1 + 1, 2) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        tst_case.qml:5:33: warning: `compre` is not a name in sight: it is looked up when the program runs [unresolved-name]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A test case is no type of a file that does not import QtTest
      Given the file "tst_case.qml":
        """qml
        import QtQuick
        TestCase {
          name: "Case"
        }
        """
      When the files are checked
      Then the check reports:
        """
        tst_case.qml:2:9: error: `TestCase` is not a type of anything the file imports [unknown-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

  Rule: The types of Ljos are known with their members

    Scenario: An error boundary with a fallback has nothing to report
      Given the file "Main.qml":
        """qml
        import QtQuick
        import Ljos
        Item {
          ErrorBoundary {
            id: boundary
            maxRestarts: 2
            within: 1000
            catchExceptions: true
            onFailedChanged: console.log(failed, fault.kind, fault.line, restarts)
            fallback: Rectangle {
              Timer { interval: 500; running: true; onTriggered: boundary.retry() }
            }
            Rectangle { }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A misspelt property of an error boundary is reported
      Given the file "Main.qml":
        """qml
        import QtQuick
        import Ljos
        ErrorBoundary {
          maxRestart: 2
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:4:11: warning: `maxRestart` is not a property of `ErrorBoundary`; did you mean `maxRestarts`? [unknown-property]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A misspelt part of an error boundary's fault is reported
      Given the file "Main.qml":
        """qml
        import QtQuick
        import Ljos
        ErrorBoundary {
          fault.mesage: "none"
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:4:11: warning: `mesage` is not a property of `fault`; did you mean `message`? [unknown-property]
        1 files, 0 errors, 1 warnings
        """

    Scenario: An error boundary is no type of a file that does not import Ljos
      Given the file "Main.qml":
        """qml
        import QtQuick
        ErrorBoundary { }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:2:9: error: `ErrorBoundary` is not a type of anything the file imports [unknown-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

  Rule: A member written through a control's part is looked up on the part's type

    Scenario: Members of a combo box's popup and a button's background have nothing to report
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        Item {
          ComboBox {
            model: ["a", "b"]
            popup.scale: 0.5
            popup.transformOrigin: Item.TopLeft
            popup.modal: true
            indicator.opacity: 0.5
          }
          Button { background.implicitWidth: 40; contentItem.opacity: 0.5 }
          Popup { scale: 0.5; transformOrigin: Item.TopLeft }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

  Rule: A misspelt member of one of Qt's types is reported the same way

    @qt-table
    Scenario: A misspelt property of a rectangle is an error where Qt's table lists its members
      Given the file "Main.qml":
        """qml
        import QtQuick
        Rectangle {
          colr: "red"
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:3:11: error: `colr` is not a property of `Rectangle`; did you mean `color`? [unknown-property]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    @no-qt-table
    Scenario: A misspelt property of a rectangle is a warning where Ljós's own table describes it
      Given the file "Main.qml":
        """qml
        import QtQuick
        Rectangle {
          colr: "red"
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:3:11: warning: `colr` is not a property of `Rectangle`; did you mean `color`? [unknown-property]
        1 files, 0 errors, 1 warnings
        """

  Rule: A part of a style that Ljós's own table does not list is a warning

    A style's parts are QML files. Qt's table names them but does not say
    what they have; Ljós's own table says it of the parts Ljós has. A part
    it does not list has members nobody knows, so a name written bare in
    one of its bindings is looked up around it, and the program cannot
    make it.

    Scenario: A part Ljós's own table lists has nothing to report
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQuick.Controls.Fusion.impl
        Item {
          width: 300
          CheckBox {
            id: check
            indicator: CheckIndicator { control: check; x: (width - implicitWidth) / 2 }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    @qt-table
    Scenario: A part only Qt's table names is a warning where it is written
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Fusion.impl
        Item {
          width: 300
          CopyAction { objectName: "copy" }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:5:11: warning: `CopyAction` of QtQuick.Controls.Fusion.impl is a QML file of Qt's that Ljós's own table of types does not list: what it has is not known, so a name written bare in it is looked up around it, and Ljós cannot make it [unlisted-type]
        1 files, 0 errors, 1 warnings
        """

  Rule: A style Qt does not describe has what the style it is built on has where it draws nothing of its own

    Qt builds each style on Basic, macOS by way of Fusion, and a style's
    qmldir says so with an import. Where Qt's table has no row of a style
    (macOS off a Mac), Ljós's own table gives the style its own controls
    and that import, so the rest is what the table that describes the
    imported style has: Qt's where the build has it, with controls Ljós
    has not yet. What the style draws itself only Ljós describes.

    Scenario: A control a style has of its own and ones it does not draw have nothing to report
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Item {
          Button { text: "Go" }
          PageIndicator { count: 3 }
          Tumbler { model: 5 }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    # A control macOS draws none of its own of, as `qt_types`' test
    # `a_style_has_basic_from_the_table_that_describes_it` holds it to.
    @qt-table
    Scenario: A control a native style does not draw is the style's, with the members Qt's table describes
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Item {
          Tumbler { warp: true }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:4:21: error: `warp` is not a property of `Tumbler`; did you mean `wrap`? [unknown-property]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A misspelt property of a control a native style draws itself is a warning
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Item {
          SearchField { lvie: true }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:4:25: warning: `lvie` is not a property of `SearchField`; did you mean `live`? [unknown-property]
        1 files, 0 errors, 1 warnings
        """

  Rule: Ljos.Controls' Overlay is known, by its name and through a namespace

    A popup of Ljós's controls is put on its window's overlay and given its
    shades as Qt Quick Controls' is, so a file of Ljós's API that imports
    Ljos.Controls reads `Overlay` and its attached properties from there.

    Scenario: A popup on the overlay, with shades of its own, has nothing to report
      Given the file "Sheet.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Popup {
          modal: true
          parent: Overlay.overlay
          Overlay.modal: Rectangle { fill: "#80000000" }
          Overlay.modeless: Rectangle { fill: "transparent" }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: Overlay through a namespace has nothing to report
      Given the file "Drawer.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls as C
        C.Popup {
          parent: C.Overlay.overlay
          C.Overlay.modal: Rectangle { fill: "#80000000" }
          C.Overlay.modeless: Rectangle { fill: "transparent" }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

  Rule: Ljós's native styles are known as Ljos.Controls is

    Each native style is a module of Ljós's own, `Ljos.Controls.<style>`,
    that the runtime registers. Ljós's own table lists every one of them
    with its controls and their members, so a file that imports one checks
    as a file that imports Ljos.Controls does.

    Scenario Outline: The controls of the <style> style have nothing to report
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls.<style>
        Window {
          Button { text: "OK" }
          Switch { checked: true }
          Slider { value: 0.5 }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

      Examples:
        | style    |
        | macOS    |
        | iOS      |
        | Material |
        | Windows  |
        | Fluent   |

    Scenario: A misspelt property of a native style's control is reported
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls.macOS
        Window {
          Button { txt: "OK" }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:4:20: warning: `txt` is not a property of `Button`; did you mean `text`? [unknown-property]
        1 files, 0 errors, 1 warnings
        """

  Rule: A script-string property takes the expression itself, not its value

    A ScriptAction's `script` is run when the animation reaches it, so what
    is written there is the code to run, as a handler's is. Its value is
    never given to the property, and is not checked against the property's
    type. The code itself is still checked.

    Scenario: A script that assigns or calls has nothing to report
      Given the file "Fade.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: group
          property int reveal: 1
          function gone(): void {}
          SequentialAnimation {
            ScriptAction { script: group.reveal = 0 }
            ScriptAction { script: group.gone() }
            ScriptAction { script: { group.reveal = 2; group.gone() } }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: The code of a script is still checked
      Given the file "Fade.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: group
          property int reveal: 1
          SequentialAnimation {
            ScriptAction { script: group.reveal = "none" }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Fade.ljos:6:36: error: `reveal` is an int; this gives it a string [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """
