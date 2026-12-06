# Sources:
#   docs/research/14-tree-shaking.md (the design, the measurements and the plan)
#   docs/ARCHITECTURE.md goal 1 (malleable software) and crate rule 1 (the parser is the app's choice)
#   docs/DIALECT.md section 4.4 (a module's top level is not an effect to rely on) and 4.11 (creation)
#   https://docs.flutter.dev/deployment/flutter-build-release (tree-shake-icons, refused on a computed icon)
# `ljos check` and `mise run bundle` are Ljós's own programs: Qt has nothing to compare them with.
# A reported column counts the characters of the line as it is in the file, and a file given here is
# written with the eight spaces it is indented by: the first visible column is 9.

@ljos-only @headless
Feature: A program built from a directory carries only what its files reach
  A program that its users cannot change carries no compiler, so nothing
  it does at run time can name a type, a file or a picture its QML did
  not name when it was built. Such a build leaves out what nothing
  reaches: the types of the modules it imports that no file uses, the
  styles it does not use, files and pictures no file names. A program
  that carries the compiler keeps everything, because its users may name
  anything.

  `ljos check` says where a file reaches something in a way a build
  cannot see, wherever it is built, so an author learns it while writing
  and not when a shipped program cannot find a page.

  Rule: The checker names a reach a build cannot see

    Scenario: A Loader whose source is computed is a warning that says how to name it
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property string name: "home"
          Loader { source: "pages/" + name + ".qml" }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:4:28: warning: this Loader's source is computed; a shaken build cannot see which files it names. Name the component (`sourceComponent: Page`) or keep the files it may load (`--keep "pages/*.qml"`) [dynamic-reach]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A Loader whose source is written out is seen
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { Loader { source: "Page.qml" } }
        """
      And the file "Page.qml":
        """qml
        import QtQuick
        Item { }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output mentions "2 files, 0 errors, 0 warnings"

    Scenario: A file nothing reaches is a hint
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "Old.qml":
        """qml
        import QtQuick
        Item { }
        """
      When the author runs "ljos check ."
      Then the command's output mentions "Old.qml: hint: nothing reaches this file from Main [unreached-file]"

    Scenario: A project that does not compile says no file is unreached
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
        """
      And the file "Old.qml":
        """qml
        import QtQuick
        Item { }
        """
      When the author runs "ljos check ."
      Then the command exits with status 1
      And the command's output does not mention "unreached-file"

    Scenario: A project whose Main imports a module that does not compile says no file is unreached
      Given the file "Main.qml":
        """qml
        import QtQuick
        import "width.lts" as W
        Item { width: W.gap }
        """
      And the file "width.lts":
        """ts
        export const gap = [1].length
        """
      And the file "Old.qml":
        """qml
        import QtQuick
        Item { }
        """
      When the author runs "ljos check ."
      Then the command exits with status 1
      And the command's output does not mention "unreached-file"

    Scenario: A component made from a computed address is a warning that says how to name it
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property string page: "Page"
          Component.onCompleted: Qt.createComponent(page + ".qml")
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:4:53: warning: this `Qt.createComponent` address is computed; a shaken build cannot see which file it names. Name the component (`Page.createObject(parent)`) or keep the files it may load (`--keep "*.qml"`) [dynamic-reach]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A picture whose path is computed is a warning that names what to keep
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property string name: "sun"
          Image { source: "icons/" + name + ".png"; Accessible.ignored: true }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:4:27: warning: this Image's source is computed; a shaken build cannot see which files it names. Write the path out or keep the files it may load (`--keep "icons/*.png"`) [dynamic-reach]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A picture whose path is computed in a file of Ljós's API is a warning too
      Given the file "Main.ljos":
        """ljos
        Item {
          property string name: "sun"
          Image { source: `icons/${name}.png`; Accessible.ignored: true }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:3:27: warning: this Image's source is computed; a shaken build cannot see which files it names. Write the path out or keep the files it may load (`--keep "icons/*.png"`) [dynamic-reach]
        1 files, 0 errors, 1 warnings
        """

  Rule: A build writes down what its files reach, and one that does not shake leaves nothing out

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        Item {
          Button { text: "Click" }
          Loader { source: "Page.qml" }
        }
        """
      And the file "Page.qml":
        """qml
        import QtQuick
        Rectangle { }
        """
      And the file "Old.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        Slider { }
        """

    Scenario: The reach beside the pack names the types and files its QML reaches from Main
      When the project is packed
      Then the reach names the types "Button, Item, Loader, Rectangle"
      And the reach does not name the type "Slider"
      And the reach names the files:
        | file     |
        | Main.qml |
        | Page.qml |

    Scenario: A program its users may change still carries every file
      When the project is packed for a program its users may change
      Then the pack carries the QML files:
        | file |
        | Main |
        | Old  |
        | Page |
      And the reach names the files:
        | file     |
        | Main.qml |
        | Page.qml |

  Rule: A shaken build takes the modules and files its QML reaches

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        ApplicationWindow {
          Button { text: "Click" }
        }
        """
      And the author's environment has no "MISE_ORIGINAL_CWD"

    Scenario: The build says which modules it reaches, and needs no list of parts
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "reaches QtQuick, QtQuick.Controls"
      And the command's output does not mention "--features"

    Scenario: A module named only in a file nothing reaches is not built in
      Given the file "Old.qml":
        """qml
        import QtQuick
        import QtQuick.LocalStorage
        Item { }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output does not mention "localstorage"

    Scenario: What a shaken build left out is named when asked for
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property string page: "Page"
          Component.onCompleted: { Qt.createComponent(page + ".qml"); Qt.quit() }
        }
        """
      And the file "Page.qml":
        """qml
        import QtQuick
        Item { }
        """
      When the project is packed shaken
      And the packed application runs
      Then the packed application's errors mention "Page.qml was left out of this build: nothing reached it. Keep it with --keep"

  @backlog
  Rule: A shaken build takes only the client, styles and pictures its QML reaches

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        ApplicationWindow {
          Button { text: "Click" }
        }
        """
      And the author's environment has no "MISE_ORIGINAL_CWD"

    Scenario: A program with no network source carries no network client
      When the author runs "mise-tasks/bundle . --dry --report"
      Then the command exits with status 0
      And the command's output does not mention "http"

    Scenario: Only the style the program uses is carried
      When the project is packed shaken
      Then the shaken pack carries the style "Basic"
      And the shaken pack carries no style besides "Basic"

    Scenario: A picture no file names is left out, and a kept one stays
      Given a 4 by 4 image file "img/used.png" filled with "#ff0000"
      And a 4 by 4 image file "img/unused.png" filled with "#00ff00"
      And the file "Main.qml":
        """qml
        import QtQuick
        Image { source: "img/used.png" }
        """
      When the project is packed shaken keeping "img/unused.png"
      Then the pack carries the files:
        | file           |
        | img/used.png   |
        | img/unused.png |

  Rule: A program its users may change keeps everything

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the author's environment has no "MISE_ORIGINAL_CWD"

    Scenario: Asking for the compiler turns shaking off
      When the author runs "mise-tasks/bundle . --dry --inspector"
      Then the command exits with status 0
      And the command's output mentions "malleable: keeps every standard module"

    Scenario: Shaking is turned off by name
      When the author runs "mise-tasks/bundle . --dry --shake none"
      Then the command exits with status 0
      And the command's output mentions "--shake none"
