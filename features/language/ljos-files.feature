# Sources:
#   docs/DIALECT.md (§4.23: `.ljos` and `.qml` files; §5.1: qml-ljos-syntax, ljos-qt-import, file-clash)
# `.ljos` files are Ljós's own: Qt reads none, so there is nothing to compare with.

@ljos-only @headless
Feature: A file of Ljós's API ends in `.ljos`
  The extension, not what a file imports, says which API a file is
  written in: a `.ljos` file is Ljós's API, a `.qml` file is Qt's QML.
  A highlighter, a language server, GitHub and a coding model can then
  tell from the name alone how to read it. A `.ljos` file's type is its
  name without the extension, as a `.qml` file's is. A `.qml` file that
  imports `Ljos.Ui`, or uses `match`, `is` or `|>`, is written for Ljós in
  a file Qt's tools read: that is an error, `qml-ljos-syntax`, whose fix
  renames the file to `.ljos`. The import does not make such a file one
  of Ljós's API, so it does not run until it is renamed.

  Scenario: A `.ljos` file runs
    Given the QML:
      """ljos
      import Ljos.Ui
      Item {
        objectName: "root"
        property int n: 3
      }
      """
    Then the property "n" of "root" is 3

  Scenario: A `.ljos` file's type is its name without the extension
    Given the file "Badge.ljos":
      """ljos
      import Ljos.Ui
      Item { property int count: 7 }
      """
    And the QML:
      """ljos
      import Ljos.Ui
      Item {
        objectName: "root"
        Badge { id: badge }
        property int count: badge.count
      }
      """
    Then the property "count" of "root" is 7

  Scenario: A directory imported by path gives its `.ljos` files
    Given the file "parts/Badge.ljos":
      """ljos
      import Ljos.Ui
      Item { property int count: 4 }
      """
    And the QML:
      """ljos
      import Ljos.Ui
      import "parts"
      Item {
        objectName: "root"
        Badge { id: badge }
        property int count: badge.count
      }
      """
    Then the property "count" of "root" is 4

  Scenario: A `.qml` file and a `.ljos` file use each other by name, each in its own API
    Given the file "Badge.ljos":
      """ljos
      import Ljos.Ui
      Item { property int count: 5 }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Badge { id: badge }
        property int count: badge.count
      }
      """
    Then the property "count" of "root" is 5

  Scenario: A finding in a `.ljos` file names the file as it is on disk
    Given the file "Pad.ljos":
      """ljos
      import Ljos.Ui
      Item {
        property real gap: 4
        function grow() { gap = "8" }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Pad.ljos:4:27: error: `gap` is a real; this gives it a string [ts-assign-type]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: A `.qml` file that imports `Ljos.Ui` is an error that names the `.ljos` file
    Given the file "Pad.qml":
      """qml
      import Ljos.Ui
      Item {
        property real gap: 4
      }
      """
    When the files are checked
    Then the check reports:
      """
      Pad.qml:1:7: error: `import Ljos.Ui` is Ljós's API, which Qt's tools cannot read in a `.qml` file; rename `Pad.qml` to `Pad.ljos` [qml-ljos-syntax]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: A `.qml` file that uses `match` is an error that names the `.ljos` file
    Given the file "Pad.qml":
      """qml
      import QtQuick
      Item {
        property int level: 1
        property bool on: match (level) { when 0: false; default: true }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Pad.qml:4:27: error: this is Ljós syntax, which Qt's tools cannot read in a `.qml` file; rename `Pad.qml` to `Pad.ljos` [qml-ljos-syntax]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: Importing `Ljos.Ui` does not put a `.qml` file in Ljós's API
    # In Ljós's API the checker holds the script to its types, and would
    # find a string given to a real (`ts-assign-type`, as `Pad.ljos` above
    # shows). The `.qml` file is Qt's QML, so the one finding is its name.
    Given the file "Pad.qml":
      """qml
      import Ljos.Ui
      Item {
        property real gap: 4
        function grow() { gap = "8" }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Pad.qml:1:7: error: `import Ljos.Ui` is Ljós's API, which Qt's tools cannot read in a `.qml` file; rename `Pad.qml` to `Pad.ljos` [qml-ljos-syntax]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: A `.qml` file written for Ljós does not run until it is renamed
    Given the file "Pad.qml":
      """qml
      import Ljos.Ui
      Item {
        objectName: "root"
        property int n: 3
      }
      """
    Then loading "Pad.qml" is rejected

  # The error names the module of Ljós's that takes the import's place, which is not always `Ljos.Ui`.
  Scenario Outline: A `.ljos` file does not import a Qt module Ljós's API takes the place of
    Given the file "Pad.ljos":
      """ljos
      import Ljos.Ui
      import <module>
      Item {
        property real gap: 4
      }
      """
    When the files are checked
    Then the check reports:
      """
      Pad.ljos:2:7: error: a `.ljos` file is written in Ljós's API, which takes the place of `<module>`; import `<ljos>`, or name the file `Pad.qml` [ljos-qt-import]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

    Examples:
      | module                | ljos                   |
      | QtQuick               | Ljos.Ui                |
      | QtQuick.Layouts       | Ljos.Layout            |
      | QtMultimedia          | Ljos.Media             |
      | QtNetwork             | Ljos.Net               |
      | QtWebSockets          | Ljos.Net               |
      | QtSensors             | Ljos.Sensors           |
      | QtQuick.Pdf           | Ljos.Pdf               |
      | QtQuick.Timeline      | Ljos.Timeline          |
      | QtQuick.LocalStorage  | Ljos.LocalStorage      |
      | Qt.labs.lottieqt      | Ljos.Lottie            |
      | QtPositioning         | Ljos.Positioning       |
      | QtQuick.Particles     | Ljos.Particles         |
      | QtCore                | Ljos.Platform          |
      | QtQuick3D             | Ljos.Scene3D           |
      | QtQuick3D.Helpers     | Ljos.Scene3D.Helpers   |
      | QtQuick3D.Particles3D | Ljos.Scene3D.Particles |
      | QtQuick3D.Physics     | Ljos.Scene3D.Physics   |
      | QtQuick3D.Effects     | Ljos.Scene3D.Effects   |
      | Qt.labs.platform      | Ljos.Platform.Menus    |

  Scenario: One type name in two files is an error
    Given the file "Pad.qml":
      """qml
      import QtQuick
      Item { }
      """
    And the file "Pad.ljos":
      """ljos
      import Ljos.Ui
      Item { }
      """
    When the files are checked
    Then the check reports:
      """
      Pad.ljos:1:1: error: `Pad.qml` and `Pad.ljos` are one type name; keep one file [file-clash]
      Pad.qml:1:1: error: `Pad.qml` and `Pad.ljos` are one type name; keep one file [file-clash]
      2 files, 2 errors, 0 warnings
      ljos: 2 errors
      """

  Scenario: A `.ljos` file that cannot be read is said to be, and is one type name with the `.qml` one all the same
    Given the file "Pad.qml":
      """qml
      import QtQuick
      Item { }
      """
    And the file "Pad.ljos" with bytes that are not text
    When the files are checked
    Then the check reports:
      """
      Pad.qml:1:1: error: `Pad.qml` and `Pad.ljos` are one type name; keep one file [file-clash]
      Pad.ljos:1:1: error: `Pad.qml` and `Pad.ljos` are one type name; keep one file [file-clash]
      Pad.ljos:0:0: warning: not UTF-8 [left-out]
      2 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  Scenario Outline: A run reads the `.ljos` file of two of one name and says it left the `.qml` one out
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item { width: 40; height: 40; Pad { } Component.onCompleted: Qt.quit() }
      """
    And the file "Pad.qml":
      """qml
      import QtQuick
      Rectangle { width: 40; height: 40; color: "red"; Component.onCompleted: console.warn("made of the qml file") }
      """
    And the file "Pad.ljos":
      """ljos
      import Ljos.Ui
      Rectangle { width: 40; height: 40; color: "blue"; Component.onCompleted: console.warn("made of the ljos file") }
      """
    When the author runs "<command>"
    Then the command exits with status 0
    And the command's output mentions "made of the ljos file"
    And the command's output does not mention "made of the qml file"
    And the command's output mentions "Pad.qml"
    And the command's output mentions "`Pad.ljos` is read in its place"

    Examples:
      | command                                 |
      | ljos render . --out shot.png --settle 0 |
      | ljos run Main.qml --headless            |

  Scenario Outline: A run says that a `.ljos` file cannot be read, and does not read the `.qml` one for it
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item { width: 40; height: 40; Pad { } Component.onCompleted: Qt.quit() }
      """
    And the file "Pad.qml":
      """qml
      import QtQuick
      Rectangle { width: 40; height: 40; color: "red"; Component.onCompleted: console.warn("made of the qml file") }
      """
    And the file "Pad.ljos" with bytes that are not text
    When the author runs "<command>"
    Then the command exits with status 1
    And the command's output does not mention "made of the qml file"
    And the command's output mentions "Pad.ljos"
    And the command's output mentions "not UTF-8"
    And the command's output mentions "`Pad.ljos` has its name, and cannot be read"

    Examples:
      | command                                 |
      | ljos render . --out shot.png --settle 0 |
      | ljos run Main.qml --headless            |

  Scenario: A `.ljos` file that is a link is said to be, and is one type name with the `.qml` one all the same
    Given the file "Pad.ljos" outside the project:
      """ljos
      import Ljos.Ui
      Item { }
      """
    And the file "Pad.qml":
      """qml
      import QtQuick
      Item { }
      """
    And the project's "Pad.ljos" is a link to "Pad.ljos" outside the project
    When the author runs "ljos check ."
    Then the command exits with status 1
    And the command's output mentions "Pad.qml:1:1: error: `Pad.qml` and `Pad.ljos` are one type name; keep one file [file-clash]"
    And the command's output mentions "Pad.ljos:1:1: error: `Pad.qml` and `Pad.ljos` are one type name; keep one file [file-clash]"
    And the command's output mentions "Pad.ljos:0:0: warning: a link, which the compile does not follow [left-out]"

  Scenario Outline: A run says that a `.ljos` file is a link, and does not read the `.qml` one for it
    Given the file "Pad.ljos" outside the project:
      """ljos
      import Ljos.Ui
      Rectangle { width: 40; height: 40; Component.onCompleted: console.warn("made of the linked file") }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      Item { width: 40; height: 40; Pad { } Component.onCompleted: Qt.quit() }
      """
    And the file "Pad.qml":
      """qml
      import QtQuick
      Rectangle { width: 40; height: 40; Component.onCompleted: console.warn("made of the qml file") }
      """
    And the project's "Pad.ljos" is a link to "Pad.ljos" outside the project
    When the author runs "<command>"
    Then the command exits with status 1
    And the command's output does not mention "made of the qml file"
    And the command's output does not mention "made of the linked file"
    And the command's output mentions "a link, which the compile does not follow"
    And the command's output mentions "`Pad.ljos` has its name, and is a link, which is not followed"

    Examples:
      | command                                 |
      | ljos render . --out shot.png --settle 0 |
      | ljos run Main.qml --headless            |

  Scenario: A script that cannot be read is said to be, and is an error where it is imported
    Given the file "Main.qml":
      """qml
      import QtQuick
      import "calc.js" as Calc
      Item { width: Calc.side() }
      """
    And the file "calc.js" with bytes that are not text
    And the file "stray.ts" with bytes that are not text
    When the files are checked
    Then the check reports:
      """
      Main.qml:2:7: error: the script "calc.js" is unavailable: it is not UTF-8 [script-unavailable]
      calc.js:0:0: warning: not UTF-8 [left-out]
      stray.ts:0:0: warning: not UTF-8 [left-out]
      3 files, 3 errors, 0 warnings
      ljos: 3 errors
      """

  Scenario Outline: A run says that a script nothing imports cannot be read, and runs
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item { width: 40; height: 40; Component.onCompleted: { console.warn("it ran"); Qt.quit() } }
      """
    And the file "parts/stray.js" with bytes that are not text
    When the author runs "<command>"
    Then the command exits with status 0
    And the command's output mentions "it ran"
    And the command's output mentions "parts/stray.js"
    And the command's output mentions "not UTF-8"

    Examples:
      | command                                 |
      | ljos render . --out shot.png --settle 0 |
      | ljos run Main.qml --headless            |

  Scenario Outline: A run of a file whose script cannot be read says so
    Given the file "Main.qml":
      """qml
      import QtQuick
      import "calc.js" as Calc
      Item { width: Calc.side(); height: 40; Component.onCompleted: Qt.quit() }
      """
    And the file "calc.js" with bytes that are not text
    When the author runs "<command>"
    Then the command exits with status 1
    And the command's output mentions "the script "calc.js" is unavailable: it is not UTF-8"

    Examples:
      | command                                 |
      | ljos render . --out shot.png --settle 0 |
      | ljos run Main.qml --headless            |

  Scenario: Migrating renames a file in Ljós's API to `.ljos`, and what names it by its file name
    Given the file "qmldir" without its indentation:
      """
      Gauge 1.0 Gauge.qml
      """
    And the file "Gauge.qml" without its indentation:
      """qml
      import Ljos.Ui
      Item {
          property real level: 1
      }
      """
    And the file "Main.qml" without its indentation:
      """qml
      import Ljos.Ui
      Item {
          Loader { source: "Gauge.qml" }
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      renamed Gauge.qml to Gauge.ljos, and what names it in Main.qml, qmldir; files outside . were not looked in
      renamed Main.qml to Main.ljos; files outside . were not looked in
      2 files, 0 lowered, 0 kept
      2 files, 0 errors, 0 warnings
      """
    And the migrated file "qmldir" is:
      """
      Gauge 1.0 Gauge.ljos
      """
    And the migrated file "Main.ljos" is:
      """ljos
      import Ljos.Ui
      Item {
          Loader { source: "Gauge.ljos" }
      }
      """

  Scenario: Migrating a file in Ljós's API drops the import of a Qt module whose types `Ljos.Ui` has as they are
    Given the file "Glow.qml" without its indentation:
      """qml
      import Ljos.Ui
      import QtQuick.Effects

      Item {
          MultiEffect { shadowEnabled: true }
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      lowered Glow.qml (1 edits)
      renamed Glow.qml to Glow.ljos; files outside . were not looked in
      1 files, 1 lowered, 0 kept
      1 files, 0 errors, 0 warnings
      """
    And the migrated file "Glow.ljos" is:
      """ljos
      import Ljos.Ui

      Item {
          MultiEffect { shadowEnabled: true }
      }
      """

  Scenario: Migrating a file in Ljós's API that imports a Qt module a module of Ljós's has as it is imports that module
    Given the file "Clip.qml" without its indentation:
      """qml
      import Ljos.Ui
      import QtMultimedia

      Item {
          MediaPlayer { audioOutput: AudioOutput { } }
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      lowered Clip.qml (1 edits)
      renamed Clip.qml to Clip.ljos; files outside . were not looked in
      1 files, 1 lowered, 0 kept
      1 files, 0 errors, 0 warnings
      """
    And the migrated file "Clip.ljos" is:
      """ljos
      import Ljos.Ui
      import Ljos.Media

      Item {
          MediaPlayer { audioOutput: AudioOutput { } }
      }
      """

  # Each of Qt's 3D modules is a module of the `Ljos.Scene3D` family, which has its types as they are.
  Scenario: Migrating a file in Ljós's API that imports Qt's 3D modules imports the Ljos.Scene3D family
    Given the file "Stage.qml" without its indentation:
      """qml
      import Ljos.Ui
      import QtQuick3D
      import QtQuick3D.Helpers

      Item {
          View3D { Model { geometry: GridGeometry { } } }
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      lowered Stage.qml (2 edits)
      renamed Stage.qml to Stage.ljos; files outside . were not looked in
      1 files, 1 lowered, 0 kept
      1 files, 0 errors, 0 warnings
      """
    And the migrated file "Stage.ljos" is:
      """ljos
      import Ljos.Ui
      import Ljos.Scene3D
      import Ljos.Scene3D.Helpers

      Item {
          View3D { Model { geometry: GridGeometry { } } }
      }
      """

  # `Ljos.Media` has not built `MediaRecorder`: with the import rewritten nothing would name it.
  # Without Qt's table the check cannot tell `MediaRecorder` is Qt's.
  @no-qt-table
  Scenario: Migrating a file in Ljós's API that names a type the module of Ljós's does not have yet keeps the Qt import
    Given the file "Clip.qml" without its indentation:
      """qml
      import Ljos.Ui
      import QtMultimedia

      Item {
          MediaRecorder { }
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      kept Clip.qml:5:5: `MediaRecorder` is not in Ljos.Media yet, so the file keeps importing `QtMultimedia`
      1 files, 0 lowered, 1 kept
      Clip.qml:1:1: error: `import Ljos.Ui` is Ljós's API, which Qt's tools cannot read in a `.qml` file; rename `Clip.qml` to `Clip.ljos` [qml-ljos-syntax]
      Clip.qml:5:5: error: `MediaRecorder` is not a type of anything the file imports (this build knows Ljós's own types only: with a table of Qt's types it could tell whether Qt has it) [unknown-type]
      1 files, 2 errors, 0 warnings
      ljos: 2 errors
      """
    And the migrated file "Clip.qml" is:
      """qml
      import Ljos.Ui
      import QtMultimedia

      Item {
          MediaRecorder { }
      }
      """

  # A property's type is named as much as an object's.
  @no-qt-table
  Scenario: Migrating a file in Ljós's API whose property has a type the module of Ljós's does not have yet keeps the Qt import
    Given the file "Clip.qml" without its indentation:
      """qml
      import Ljos.Ui
      import QtMultimedia

      Item {
          property MediaRecorder recorder
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      kept Clip.qml:5:14: `MediaRecorder` is not in Ljos.Media yet, so the file keeps importing `QtMultimedia`
      1 files, 0 lowered, 1 kept
      Clip.qml:1:1: error: `import Ljos.Ui` is Ljós's API, which Qt's tools cannot read in a `.qml` file; rename `Clip.qml` to `Clip.ljos` [qml-ljos-syntax]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """
    And the migrated file "Clip.qml" is:
      """qml
      import Ljos.Ui
      import QtMultimedia

      Item {
          property MediaRecorder recorder
      }
      """

  # A directory it imports stands in for a type only where it has one.
  @no-qt-table
  Scenario: Migrating a file in Ljós's API keeps the Qt import when the directory it imports does not have the type the module of Ljós's lacks
    Given the file "parts/Gauge.ljos" without its indentation:
      """ljos
      import Ljos.Ui
      Rectangle { }
      """
    And the file "Main.qml" without its indentation:
      """qml
      import Ljos.Ui
      import QtMultimedia
      import "parts"

      Item {
          property MediaRecorder recorder
          Gauge { }
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      kept Main.qml:6:14: `MediaRecorder` is not in Ljos.Media yet, so the file keeps importing `QtMultimedia`
      1 files, 0 lowered, 1 kept
      Main.qml:1:1: error: `import Ljos.Ui` is Ljós's API, which Qt's tools cannot read in a `.qml` file; rename `Main.qml` to `Main.ljos` [qml-ljos-syntax]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: Migrating a file in Ljós's API that does not import `Ljos.Ui` makes the first such Qt import `Ljos.Ui`'s
    Given the file "Halo.qml" without its indentation:
      """qml
      import QtQuick.Effects
      import QtQuick.Shapes

      MultiEffect {
          property int level: 1
          shadowEnabled: match (level) { when 0: false; default: true }
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      lowered Halo.qml (2 edits)
      renamed Halo.qml to Halo.ljos; files outside . were not looked in
      1 files, 1 lowered, 0 kept
      1 files, 0 errors, 0 warnings
      """
    And the migrated file "Halo.ljos" is:
      """ljos
      import Ljos.Ui

      MultiEffect {
          property int level: 1
          shadowEnabled: match (level) { when 0: false; default: true }
      }
      """

  Scenario: Migrating keeps a file in Ljós's API that imports a Qt module `Ljos.Ui` names differently
    Given the file "Pad.qml" without its indentation:
      """qml
      import Ljos.Ui
      import QtQuick

      Item {
          property real gap: 4
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      kept Pad.qml:2:1: it imports `QtQuick` beside Ljós's API, which a `.ljos` file does not: `Ljos.Ui` takes its place, under names of its own; write what it names in Ljós's API, then migrate it
      1 files, 0 lowered, 1 kept
      Pad.qml:1:1: error: `import Ljos.Ui` is Ljós's API, which Qt's tools cannot read in a `.qml` file; rename `Pad.qml` to `Pad.ljos` [qml-ljos-syntax]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  # QtLocation, Qt's module for maps, is one the runtime has nothing of (docs/ARCHITECTURE.md),
  # so its types stand in as empty Items and the check says so.
  Scenario Outline: Migrating renames a file in Ljós's API that imports a Qt module Ljós's API has nothing of, and keeps the import
    Given the file "Stage.qml" without its indentation:
      """qml
      import Ljos.Ui
      import <module>

      Item {
          <type> { }
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      renamed Stage.qml to Stage.ljos; files outside . were not looked in
      1 files, 0 lowered, 0 kept
      Stage.ljos:2:1: warning: module "<module>" is not part of Ljós: its types stand in as empty Items, and what only they have is left out [stand-in]
      1 files, 0 errors, 1 warnings
      """
    And the migrated file "Stage.ljos" is:
      """ljos
      import Ljos.Ui
      import <module>

      Item {
          <type> { }
      }
      """

    Examples:
      | module     | type |
      | QtLocation | Map  |

  Scenario: Migrating finds the program's own modules on the import path it is given
    Given the file "lib/Parts/qmldir":
      """
      module Parts
      Gauge 1.0 Gauge.ljos
      """
    And the file "lib/Parts/Gauge.ljos":
      """ljos
      import Ljos.Ui
      Item { }
      """
    And the file "app/Main.qml":
      """qml
      import Ljos.Ui
      import Parts
      Item { Gauge { } }
      """
    When the author runs "ljos migrate --write -I lib app"
    Then the command prints:
      """
      renamed app/Main.qml to Main.ljos; files outside . were not looked in
      1 files, 0 lowered, 0 kept
      """
    And the file "app/Main.ljos" is:
      """ljos
      import Ljos.Ui
      import Parts
      Item { Gauge { } }
      """

  Scenario: Migrating a file in Ljós's API drops a Qt import under a name when `Ljos.Ui` has each type it names
    Given the file "Turn.qml" without its indentation:
      """qml
      import Ljos.Ui
      import QtQuick as Q

      Item {
          transformOrigin: Q.Item.TopLeft
          Rectangle { }
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      lowered Turn.qml (2 edits)
      renamed Turn.qml to Turn.ljos; files outside . were not looked in
      1 files, 1 lowered, 0 kept
      1 files, 0 errors, 0 warnings
      """
    And the migrated file "Turn.ljos" is:
      """ljos
      import Ljos.Ui

      Item {
          transformOrigin: Item.TopLeft
          Rectangle { }
      }
      """

  Scenario: Migrating keeps a file in Ljós's API that names a Qt type under a name, saying why Ljós's API has no name for it
    Given the file "Wave.qml" without its indentation:
      """qml
      import Ljos.Ui
      import QtQuick as Q

      Item {
          Rectangle { }
          Q.WorkerScript { }
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      kept Wave.qml:6:5: it names `Q.WorkerScript`, which has no name in Ljós's API: a `Worker` takes its place, whose module answers with what its `onMessage` returns, so the script is ported by hand; a `.qml` file of Qt's API of its own can hold it, for this file to name
      1 files, 0 lowered, 1 kept
      Wave.qml:1:1: error: `import Ljos.Ui` is Ljós's API, which Qt's tools cannot read in a `.qml` file; rename `Wave.qml` to `Wave.ljos` [qml-ljos-syntax]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: Migrating keeps a file in Ljós's API whose directory imported after `Ljos.Ui` has a type of the name it writes under a Qt name
    Given the file "parts/Item.qml" without its indentation:
      """qml
      import Ljos.Ui
      Rectangle { }
      """
    And the file "Main.qml" without its indentation:
      """qml
      import Ljos.Ui
      import "parts"
      import QtQuick as Q

      Q.Item { }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      kept Main.qml:5:1: `Q.Item` written as `Item` would be another type of the file's
      renamed parts/Item.qml to Item.ljos; files outside . were not looked in
      2 files, 0 lowered, 1 kept
      Main.qml:1:1: error: `import Ljos.Ui` is Ljós's API, which Qt's tools cannot read in a `.qml` file; rename `Main.qml` to `Main.ljos` [qml-ljos-syntax]
      2 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: Migrating drops a Qt import under a name where the directory imported after `Ljos.Ui` has no type of the name
    Given the file "parts/Gauge.qml" without its indentation:
      """qml
      import Ljos.Ui
      Rectangle { }
      """
    And the file "Main.qml" without its indentation:
      """qml
      import Ljos.Ui
      import "parts"
      import QtQuick as Q

      Q.Item { Gauge { } }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      lowered Main.qml (2 edits)
      renamed Main.qml to Main.ljos; files outside . were not looked in
      renamed parts/Gauge.qml to Gauge.ljos; files outside . were not looked in
      2 files, 1 lowered, 0 kept
      2 files, 0 errors, 0 warnings
      """
    And the migrated file "Main.ljos" is:
      """ljos
      import Ljos.Ui
      import "parts"

      Item { Gauge { } }
      """

  Scenario: Migrating lowers a file that imports `Ljos.Core` beside Qt's modules into one import of it
    Given the file "Toggle.qml" without its indentation:
      """qml
      import QtQuick
      import Ljos.Core

      Item {
          property string label: t`Motion`
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      lowered Toggle.qml (1 edits)
      renamed Toggle.qml to Toggle.ljos; files outside . were not looked in
      1 files, 1 lowered, 0 kept
      1 files, 0 errors, 0 warnings
      """
    And the migrated file "Toggle.ljos" is:
      """ljos
      import Ljos.Ui
      import Ljos.Core

      Item {
          property string label: t`Motion`
      }
      """

  Scenario: Migrating renames a file that imports only `Ljos.Core`, and counts it
    Given the file "Store.qml" without its indentation:
      """qml
      pragma Singleton
      import Ljos.Core

      Object {
          property int count: 0
      }
      """
    And the file "Reach.qml" without its indentation:
      """qml
      pragma Scripts: JavaScript
      import Ljos.Core

      Object {
          property var seen: ({})
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      renamed Reach.qml to Reach.ljos; files outside . were not looked in
      renamed Store.qml to Store.ljos; files outside . were not looked in
      2 files, 0 lowered, 0 kept
      2 files, 0 errors, 0 warnings
      """

  Scenario: Migrating renames the file a `# block` line of a qmldir names
    Given the file "qmldir" without its indentation:
      """
      Gauge 1.0 Gauge.qml
      # block Gauge 1.0 Gauge.qml Parts "A level from empty to full"
      """
    And the file "Gauge.qml" without its indentation:
      """qml
      import Ljos.Ui
      Item {
          property real level: 1
      }
      """
    When the files are migrated and checked
    Then the check reports:
      """
      renamed Gauge.qml to Gauge.ljos, and what names it in qmldir; files outside . were not looked in
      1 files, 0 lowered, 0 kept
      1 files, 0 errors, 0 warnings
      """
    And the migrated file "qmldir" is:
      """
      Gauge 1.0 Gauge.ljos
      # block Gauge 1.0 Gauge.ljos Parts "A level from empty to full"
      """

  Scenario: The language server offers the rename to `.ljos`
    Given the file "Pad.qml":
      """qml
      import Ljos.Ui
      Item {
          property real gap: 4
      }
      """
    When the language server is asked for the actions on "Pad.qml"
    Then the language server offers the action "Rename Pad.qml to Pad.ljos"
    And the action "Rename Pad.qml to Pad.ljos" renames "Pad.qml" to "Pad.ljos"

  Rule: An agent renames a file with `file_rename_ljos`

    Background:
      Given the authoring tools are connected with the capabilities "fs"

    Scenario: The rename is made with what names the file
      Given the file "Gauge.qml":
        """qml
        import Ljos.Ui
        Item { }
        """
      And the file "qmldir":
        """
        Gauge 1.0 Gauge.qml
        """
      When the agent calls the tool "file_rename_ljos" with:
        """json
        {"path": "Gauge.qml", "write": true}
        """
      Then the answer's "/to" is "Gauge.ljos"
      And the answer's "/importers" has 1 entries
      And the answer's "/importers/0" is "qmldir"
      And the answer's "/written" is true
      And the file "qmldir" is:
        """
        Gauge 1.0 Gauge.ljos
        """

    Scenario: Qt's QML stays `.qml`
      Given the file "Gauge.qml":
        """qml
        import QtQuick
        Item { }
        """
      When the agent calls the tool "file_rename_ljos" with:
        """json
        {"path": "Gauge.qml", "write": true}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "runs in compat mode as it is"
