# Sources:
#   docs/ARCHITECTURE.md section 19.3
# `ljos check` is Ljós's own program: Qt has nothing to compare it with.
# A reported column counts the characters of the line as it is in the file, and a file given here is
# written with the eight spaces it is indented by: the first visible column is 9.

@ljos-only @headless
Feature: Each thing `ljos check` finds names its kind
  Every line `ljos check` writes about a file ends with the kind of what
  it found, in brackets: a word that stays the same when the message is
  reworded, so a program reading the lines tells kinds apart by it.

  Scenario: What the compiler finds names its kind
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        Text { horizontalAlignment: "left" }
        height: "tall"
        property real r: nowhere
      }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:3:37: error: Invalid property assignment: unknown enumeration [invalid-assignment]
      Main.qml:4:17: error: Invalid property assignment: number expected [invalid-assignment]
      Main.qml:5:26: warning: `nowhere` is not a name in sight: it is looked up when the program runs [unresolved-name]
      1 files, 2 errors, 1 warnings
      ljos: 2 errors
      """

  # Qt refuses each of these values too: "Invalid property assignment: number
  # expected", "unknown enumeration" for the policy.
  Scenario: A value what a type attaches cannot hold is found however deep it is
    Given the file "Main.qml":
      """qml
      import QtQuick
      import QtQuick as Q
      import QtQuick.Controls
      ScrollView {
        Drag.active: "abc"
        Drag.hotSpot.x: "abc"
        Q.Drag.hotSpot.y: "abc"
        ScrollBar.vertical.size: "abc"
        ScrollBar.vertical.policy: "abc"
        ScrollBar.horizontal { size: "abc" }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:5:22: error: Invalid property assignment: boolean expected [invalid-assignment]
      Main.qml:6:25: error: Invalid property assignment: number expected [invalid-assignment]
      Main.qml:7:27: error: Invalid property assignment: number expected [invalid-assignment]
      Main.qml:8:34: error: Invalid property assignment: number expected [invalid-assignment]
      Main.qml:9:36: error: Invalid property assignment: unknown enumeration [invalid-assignment]
      Main.qml:10:38: error: Invalid property assignment: number expected [invalid-assignment]
      1 files, 6 errors, 0 warnings
      ljos: 6 errors
      """

  # Qt: Cannot assign to non-existent property "onPresed".
  @qt-table
  Scenario: A handler of a signal nothing attaches is told once
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        Keys.onPresed: console.log("never")
      }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:3:9: error: `Keys.onPresed` handles the signal `presed`, which `Keys` does not have; did you mean `onPressed`? [unknown-signal]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # Qt refuses such a file too ("Inline components form a cycle!"), and names no line.
  Scenario: An inline component based on itself is refused where its base is written
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        component Tile: Tile { }
        component Left: Right { }
        component Right: Left { }
        Tile { }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:3:25: error: the inline component `Tile` is based on itself [semantic]
      Main.qml:4:25: error: the inline component `Left` is based on itself, through `Right` [semantic]
      Main.qml:5:26: error: the inline component `Right` is based on itself, through `Left` [semantic]
      1 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # How a type nobody has is worded depends on whether the build knows Qt's
  # types; its kind does not.
  @qt-table
  Scenario: A type nobody has names its kind
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item { NoSuchThing { } }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:2:14: error: `NoSuchThing` is not a type of anything the file imports [unknown-type]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  @no-qt-table
  Scenario: A type nobody has names its kind without Qt's table
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item { NoSuchThing { } }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:2:14: error: `NoSuchThing` is not a type of anything the file imports (this build knows Ljós's own types only: with a table of Qt's types it could tell whether Qt has it) [unknown-type]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # Qt reads a member an object does not have as undefined and says
  # nothing, so arithmetic on it is NaN with no word of where. The program
  # runs as it does on Qt, so this is a warning. A member the object
  # declares, and one its type has, are not reported.
  @qt-table
  Scenario: A member an id's object does not have names its kind
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        Column { id: list; property real extra: 2 }
        width: list.cell + list.spacing + list.extra
      }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:4:16: warning: `list.cell`: `list` has no member `cell`, so it reads as undefined [unknown-member]
      1 files, 0 errors, 1 warnings
      """

  @no-qt-table
  Scenario: A member an id's object does not have names its kind without Qt's table
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        Column { id: list; property real extra: 2 }
        width: list.cell + list.spacing + list.extra
      }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:4:16: warning: `list.cell`: `list` has no member `cell`, so it reads as undefined (in Ljós's table of types) [unknown-member]
      1 files, 0 errors, 1 warnings
      """

  # What every object made from QML has, and no table of types lists:
  # `destroy()`, and what JavaScript gives any object. Each is there at run
  # time, on Qt as on Ljós, so none reads as undefined.
  # https://doc.qt.io/qt-6/qtqml-javascript-dynamicobjectcreation.html#deleting-objects-dynamically
  Scenario: A member every object has is not an unknown member of an id's object
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        id: root
        Item { id: shown }
        function drop() { shown.destroy(); shown.destroy(1000) }
        function dropByName() { shown["destroy"](); const { destroy } = shown; destroy() }
        function tell() { return shown.toString() + shown.toLocaleString() + shown.valueOf() }
        function ask() { return shown.hasOwnProperty("x") || shown.propertyIsEnumerable("x") || shown.isPrototypeOf(root) }
      }
      """
    When the files are checked
    Then the check reports:
      """
      1 files, 0 errors, 0 warnings
      """

  Scenario: A file whose scripts are still JavaScript may destroy an id's object
    Given the file "Main.ljos":
      """ljos
      pragma Scripts: JavaScript
      import Ljos.Ui
      Item {
        Item { id: shown }
        function drop() { shown.destroy(); return shown.toString() }
        function dropByName() { shown["destroy"](); const { destroy } = shown; destroy() }
      }
      """
    When the files are checked
    Then the check reports:
      """
      1 files, 0 errors, 0 warnings
      """

  # A module's C++ does not run on Ljós. What it would have provided is an
  # unknown name like any other, so the report says where it was to come from.
  Scenario: A name a module's C++ may have provided says so
    Given the file "Main.qml":
      """qml
      import QtQuick
      import Stocks
      Item {
        property real r: Engine.price
      }
      """
    And the file "Chart2.qml":
      """qml
      import QtQuick
      Item { }
      """
    And the file "CMakeLists.txt":
      """
      qt_add_qml_module(app
          URI Stocks
          QML_FILES Chart2.qml
          SOURCES engine.cpp engine.h
      )
      """
    When the files are checked
    Then the check reports the lines:
      """
      Main.qml:4:26: warning: `Engine` is not a name in sight: it is looked up when the program runs; module Stocks is built with C++ that does not run here (engine.cpp, engine.h): give it a stand-in with --alias Stocks=DIR, or a Rust module [unresolved-name]
      """

  # qml6 refuses to load an object that declares a member twice; `ljos check`
  # says so before anything runs it.
  Scenario: A member declared twice names its kind
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        property int p
        property real p
        signal pChanged()
        function f() { return 1 }
        function f() { return 2 }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:4:23: error: Duplicate property name: the object declares `p` twice [duplicate-name]
      Main.qml:5:16: error: Duplicate signal name: `pChanged` is the change signal of property `p` [duplicate-name]
      Main.qml:7:18: error: Duplicate method name: the object declares `f` twice [duplicate-name]
      1 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  # In Qt a `.qml` file is a singleton by a line of a qmldir, and not by its
  # pragma alone (features/language/qmldir-types.feature).
  Scenario: A singleton no qmldir lists names the line it needs in Qt
    Given the file "Lone.qml" without its indentation:
      """qml
      pragma Singleton
      import QtQuick
      QtObject { property string tag: "lone" }
      """
    And the file "Main.qml" without its indentation:
      """qml
      import QtQuick
      Item { property string tag: Lone.tag }
      """
    When the files are checked
    Then the check reports:
      """
      Lone.qml:1:1: warning: no qmldir says Lone.qml is a singleton, so in Qt Lone has no object and what is read off it is undefined: add the line `singleton Lone 1.0 Lone.qml` to the qmldir beside it, unless the program registers it [unlisted-singleton]
      2 files, 0 errors, 1 warnings
      """
