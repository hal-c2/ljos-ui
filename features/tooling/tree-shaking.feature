# Sources:
#   docs/research/14-tree-shaking.md (the design, the measurements and the plan)
#   docs/ARCHITECTURE.md goal 1 (malleable software) and crate rule 1 (the parser is the app's choice)
#   docs/ARCHITECTURE.md §12.2 (production bundles: an update is checked against what the program kept)
#   docs/DIALECT.md section 4.4 (a module's top level is not an effect to rely on), 4.11 (creation)
#   and 4.26 (descriptions are metadata)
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
  styles it does not use, files and pictures no file names, the inline
  components nothing makes and the exports nothing reads, and the
  descriptions only an author's tools read. A program that carries the
  compiler keeps everything, because its users may name anything.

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
        Main.qml:4:28: warning: this Loader's source is computed; a shaken build cannot see which files it names. Name the component (`sourceComponent: Page`) or keep the files it may load (`--keep "*.qml"`) [dynamic-reach]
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
        Main.qml:4:27: warning: this Image's source is computed; a shaken build cannot see which files it names. Write the path out or keep the files it may load (`--keep "*.png"`); if it may be an `http:` or `https:` address, build `--with network` [dynamic-reach]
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
        Main.ljos:3:27: warning: this Image's source is computed; a shaken build cannot see which files it names. Write the path out or keep the files it may load (`--keep "*.png"`); if it may be an `http:` or `https:` address, build `--with network` [dynamic-reach]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A text format that is computed is a warning that says how to build Markdown in
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property int format: Text.PlainText
          Text { text: "Hello"; textFormat: format }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:4:45: warning: this Text's textFormat is computed; a shaken build cannot see whether it is Markdown. Write the formats out (`textFormat: rich ? Text.MarkdownText : Text.PlainText`) or build Markdown in (`--with markdown`) [dynamic-reach]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A text format chosen between written ones is seen
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property bool rich
          Text { text: "Hello"; textFormat: rich ? Text.MarkdownText : Text.PlainText }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors, 0 warnings"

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

    Scenario: The build says which modules it reaches, and needs no list of parts
      When the author runs "mise-tasks/bundle . --dry --js"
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

    Scenario: A program with Ljós's motion and no control links no control
      Given the file "Main.qml":
        """qml
        import QtQuick
        import Ljos.Design
        Rectangle {
          NumberAnimation on opacity { duration: Motion.enterSmall }
        }
        """
      When the author runs "mise-tasks/bundle . --dry --list-parts"
      Then the command exits with status 0
      And the command's output mentions "links controls::DESIGN for Ljos.Design.Motion"
      And the command's output does not mention "controls::CONTROLS"
      And the command's output does not mention "styles::STYLES"

    Scenario Outline: What a program reads of its <what> links no control
      Given the file "Main.qml":
        """qml
        import QtQuick
        <import>
        <root> {
          <reads>
        }
        """
      When the author runs "mise-tasks/bundle . --dry --list-parts"
      Then the command exits with status 0
      And the command's output does not mention "controls::CONTROLS"

      Examples:
        | what         | import                  | root   | reads                                          |
        | window       | import QtQuick.Window   | Window | title: "Clock"                                 |
        | screen       | import QtQuick.Window   | Item   | width: Screen.width                            |
        | application  | import QtQuick.Window   | Item   | visible: Application.state === Qt.ApplicationActive |
        | system menus | import Qt.labs.platform | Item   | MenuBar { Menu { title: "File" } }             |

    Scenario: A build says which parts it links, and what asked for each
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import Ljos.Design
        ApplicationWindow {
          Button { text: "Click"; width: Motion.enterSmall }
        }
        """
      When the author runs "mise-tasks/bundle . --dry --list-parts"
      Then the command exits with status 0
      And the command's output mentions "links controls::CONTROLS for QtQuick.Controls.Basic.ApplicationWindow, QtQuick.Controls.Basic.Button"
      And the command's output mentions "links controls::DESIGN for Ljos.Design.Motion"

    Scenario: The parts linked are counted when no list is asked for
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "of the toolkit its QML reaches (--list-parts lists them)"
      And the command's output does not mention "controls::CONTROLS"

    Scenario: A large part linked for one of its types is named without being asked
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          Label { text: "Click" }
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "links controls::CONTROLS for QtQuick.Controls.Basic.Label alone, of its"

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

  Rule: A shaken build carries only the style it was built for

    A program's style is chosen as its QML compiles (QT_QUICK_CONTROLS_STYLE,
    else the configuration file QT_QUICK_CONTROLS_CONF names, else the
    program's own qtquickcontrols2.conf, which a Qt build compiles in, else
    the platform's), so a shaken build carries that style, its fallback,
    and of them only the files its controls reach. Qt's Material draws with
    parts of Ljós's own that live in Ljos.Controls.Material.impl, so those
    come with it; Ljós's styled controls do not.

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        ApplicationWindow {
          Button { text: "Click" }
        }
        """
      And the author's environment has no "QT_QUICK_CONTROLS_CONF"
      And the author's environment has no "QT_QUICK_CONTROLS_FALLBACK_STYLE"

    Scenario: Only the style the program uses is carried
      Given the author's environment has "QT_QUICK_CONTROLS_STYLE" set to "Basic"
      When the author runs "mise-tasks/bundle . --dry --list-styles"
      Then the command exits with status 0
      And the command's output mentions "style: Basic"
      And the command's output mentions "QtQuick/Controls/Basic/Button"
      And the command's output does not mention "QtQuick/Controls/Fusion"
      And the command's output does not mention "QtQuick/Controls/Material"
      And the command's output does not mention "QtQuick/Controls/Universal"
      And the command's output does not mention "Ljos/Controls"

    Scenario: A style chosen by the configuration file is carried with its fallback, and no other
      Given the text file "qtquickcontrols2.conf":
        """
        [Controls]
        Style=Material
        """
      And the author's environment has no "QT_QUICK_CONTROLS_STYLE"
      And the author's environment has "QT_QUICK_CONTROLS_CONF" set to "{project}/qtquickcontrols2.conf"
      When the author runs "mise-tasks/bundle . --dry --list-styles"
      Then the command exits with status 0
      And the command's output mentions "style: Material, falling back to Basic"
      And the command's output mentions "QtQuick/Controls/Material/Button"
      And the command's output mentions "Ljos/Controls/Material/impl/M3"
      And the command's output does not mention "QtQuick/Controls/Fusion"
      And the command's output does not mention "QtQuick/Controls/Universal"
      And the command's output does not mention "Ljos/Controls/Button"

    Scenario: A shaken build of an app whose qtquickcontrols2.conf names Material keeps Material and leaves out the style the conf does not name
      Given the text file "qtquickcontrols2.conf":
        """
        [Controls]
        Style=Material
        """
      And the author's environment has no "QT_QUICK_CONTROLS_STYLE"
      When the author runs "mise-tasks/bundle . --dry --list-styles"
      Then the command exits with status 0
      And the command's output mentions "style: Material, falling back to Basic"
      And the command's output mentions "QtQuick/Controls/Material/Button"
      And the command's output does not mention "QtQuick/Controls/Fusion"
      And the command's output does not mention "QtQuick/Controls/Universal"

    Scenario: A style the program imports by name is its style, whatever the environment says
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Universal
        ApplicationWindow {
          Button { text: "Click" }
        }
        """
      And the author's environment has "QT_QUICK_CONTROLS_STYLE" set to "Fusion"
      When the author runs "mise-tasks/bundle . --dry --list-styles"
      Then the command exits with status 0
      And the command's output mentions "style: Universal, falling back to Basic"
      And the command's output mentions "QtQuick/Controls/Universal/Button"
      And the command's output does not mention "QtQuick/Controls/Fusion"

    Scenario: A program in Ljós's dialect carries none of QtQuick.Controls' styles
      Given the file "App.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          Button { text: "Click" }
        }
        """
      And the author's environment has "QT_QUICK_CONTROLS_STYLE" set to "Basic"
      When the author runs "mise-tasks/bundle . --dry --list-styles --root App"
      Then the command exits with status 0
      And the command's output mentions "style: none"
      And the command's output mentions "Ljos/Controls/Button"
      And the command's output does not mention "QtQuick/Controls/"

    Scenario Outline: A program that writes or only names the types controls are made from carries their files: <how>
      Given the file "Main.qml":
        """qml
        import QtQuick
        <import>
        Item {
          <uses>
        }
        """
      And the author's environment has "QT_QUICK_CONTROLS_STYLE" set to "<style>"
      When the author runs "mise-tasks/bundle . --dry --list-styles"
      Then the command exits with status 0
      And the command's output mentions "QtQuick/Controls/Basic/AbstractButton"
      And the command's output mentions "QtQuick/Controls/Basic/Container"

      Examples:
        | how                                 | style    | import                                                               | uses                                                                                            |
        | written                             | Basic    | import QtQuick.Controls                                              | AbstractButton { } Container { }                                                                |
        | written, in a style with a fallback | Material | import QtQuick.Controls                                              | AbstractButton { } Container { }                                                                |
        | a property's type                   | Basic    | import QtQuick.Controls                                              | property AbstractButton button; property Container holder                                       |
        | instanceof                          | Basic    | import QtQuick.Controls                                              | property bool a: parent instanceof AbstractButton; property bool b: parent instanceof Container |
        | through another style's import      | Basic    | import QtQuick.Controls.Material; import QtQuick.Controls.Basic as B | property B.AbstractButton button; property bool b: parent instanceof B.Container                |

    Scenario: A type only a script names, by the module it imports, is carried
      Given the text file "kinds.js":
        """
        .import QtQuick.Controls as C
        function kind(o) {
          return o instanceof C.AbstractButton ? "button" : o instanceof C.Container ? "container" : ""
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import "kinds.js" as Kinds
        ApplicationWindow {
          Button { text: Kinds.kind(this) }
        }
        """
      And the author's environment has "QT_QUICK_CONTROLS_STYLE" set to "Basic"
      When the author runs "mise-tasks/bundle . --dry --list-styles"
      Then the command exits with status 0
      And the command's output mentions "QtQuick/Controls/Basic/AbstractButton"
      And the command's output mentions "QtQuick/Controls/Basic/Container"

    Scenario: A type only a script names, by the imports of the file that imports it, is carried
      Given the text file "kinds.js":
        """
        function kind(o) {
          return o instanceof AbstractButton ? "button" : o instanceof C.Container ? "container" : ""
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQuick.Controls as C
        import "kinds.js" as Kinds
        ApplicationWindow {
          Button { text: Kinds.kind(this) }
        }
        """
      And the author's environment has "QT_QUICK_CONTROLS_STYLE" set to "Basic"
      When the author runs "mise-tasks/bundle . --dry --list-styles"
      Then the command exits with status 0
      And the command's output mentions "QtQuick/Controls/Basic/AbstractButton"
      And the command's output mentions "QtQuick/Controls/Basic/Container"

    Scenario: A program started with a style its build left out says how to keep it
      Given the author's environment has "QT_QUICK_CONTROLS_STYLE" set to "Universal"
      When the shaken program built for the style "Basic" starts
      Then the shaken program's errors mention "QT_QUICK_CONTROLS_STYLE names Universal, which this build left out"
      And the shaken program's errors mention "--keep-style Universal"

    Scenario: A program started with the style it was built for says nothing of it
      Given the author's environment has "QT_QUICK_CONTROLS_STYLE" set to "Basic"
      When the shaken program built for the style "Basic" starts
      Then the shaken program's errors do not mention "left out"

  Rule: A shaken build links only the dependencies its QML reaches

    The network client, the validator's regular expressions, the
    Markdown reader, the locale's collator, the WOFF reader, the
    bundled fixed-pitch face, the workers and the readers of SVG, JPEG,
    WebP, GIF and TIFF pictures are features of `ljos` (`network`,
    `regex`, `markdown`, `collation`, `woff`, `monospace`, `worker`,
    `svg`, `jpeg`, `webp`, `gif`, `tiff`). A shaken build turns one on
    only when a file it reaches needs it: a network address or a request
    a script sends, a `RegularExpressionValidator`, Markdown text,
    `localeCompare`, a `.woff` or `.woff2` font, the `monospace` family,
    a `WorkerScript` or a `Worker`, a picture of that format named or
    packed (a `.svg` path, a `data:image/jpeg` address, a packed file
    whose bytes are a GIF). A picture whose address is computed while
    the program runs may be of any format, so it keeps every picture
    reader unless the address writes its extension out, and so does a
    part that decodes pictures it chooses itself (a Lottie animation, a
    texture a script hands a 3D model). PNG is always read.
    `--with` turns one on by name, for what a value computed while the
    program runs needs.

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        ApplicationWindow {
          Button { text: "Click" }
        }
        """

    Scenario: A program with no network source carries no network client
      When the author runs "mise-tasks/bundle . --dry --report"
      Then the command exits with status 0
      And the command's output mentions "needs nothing"
      And the command's output does not mention "http"
      And the command's output does not mention "network"

    Scenario: A picture from the network links the network client
      Given the file "Main.qml":
        """qml
        import QtQuick
        Image { source: "https://example.com/logo.png"; Accessible.ignored: true }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs network"
      And the command's output mentions "--features network"

    Scenario: A request a script sends links the network client
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property string address
          Component.onCompleted: {
            const request = new XMLHttpRequest()
            request.open("GET", address)
            request.send()
          }
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs network"

    Scenario: A validator's pattern links the regular expressions
      Given the file "Main.qml":
        """qml
        import QtQuick
        TextInput {
          validator: RegularExpressionValidator { regularExpression: /[0-9]+/ }
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs regex"
      And the command's output mentions "--features regex"

    Scenario: A validator of numbers links no regular expressions
      Given the file "Main.qml":
        """qml
        import QtQuick
        TextInput {
          validator: IntValidator { bottom: 0 }
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs nothing"
      And the command's output does not mention "regex"

    Scenario: Markdown text links the Markdown reader
      Given the file "Main.qml":
        """qml
        import QtQuick
        Text { text: "Hello"; textFormat: Text.MarkdownText }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs markdown"
      And the command's output mentions "--features markdown"

    Scenario: A dependency is built in by name
      When the author runs "mise-tasks/bundle . --dry --with network"
      Then the command exits with status 0
      And the command's output mentions "needs nothing"
      And the command's output mentions "--features network"

    Scenario: Text set in the fixed-pitch face links the bundled face
      Given the file "Main.qml":
        """qml
        import QtQuick
        Text { text: "ls -l"; font.family: "monospace" }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs monospace"
      And the command's output mentions "--features monospace"

    Scenario: Text ordered by the locale's alphabet links the collator
      Given the file "Main.qml":
        """qml
        import QtQuick
        ListView {
          property var names: ["Örn", "Anna"]
          model: names.slice().sort((a, b) => a.localeCompare(b))
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs collation"
      And the command's output mentions "--features collation"

    Scenario: A font packed as WOFF links its reader
      Given the font file "LjosSymbolsTest-Regular.woff2"
      And the file "Main.qml":
        """qml
        import QtQuick
        FontLoader { source: "LjosSymbolsTest-Regular.woff2" }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs woff"
      And the command's output mentions "--features woff"

    Scenario: A picture packed as SVG links its reader
      Given the file "img/logo.svg":
        """xml
        <svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4" fill="red"/></svg>
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Image { source: "img/logo.svg"; Accessible.ignored: true }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs svg"
      And the command's output mentions "--features svg"

    Scenario: A photo packed as JPEG links only the JPEG reader
      Given the file "Main.qml":
        """qml
        import QtQuick
        Image { source: "photos/Beach.JPG?size=small"; Accessible.ignored: true }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs jpeg"
      And the command's output does not mention "svg"
      And the command's output does not mention "gif"

    Scenario: A QML with no picture links no picture reader
      When the author runs "mise-tasks/bundle . --dry --report"
      Then the command exits with status 0
      And the command's output mentions "needs nothing"
      And the command's output does not mention "svg"
      And the command's output does not mention "jpeg"
      And the command's output does not mention "webp"
      And the command's output does not mention "gif"
      And the command's output does not mention "tiff"

    Scenario: A computed picture source keeps every reader
      Given the file "Main.qml":
        """qml
        import QtQuick
        Image {
          property string name
          source: name
          Accessible.ignored: true
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs gif, jpeg, svg, tiff, webp"
      And the command's output mentions "computed: Main.qml:4:11 may show a picture of any format"

    Scenario: A type that decodes its own pictures keeps every reader without asking for an extension
      Given the file "Main.qml":
        """qml
        import QtQuick
        import Ljos.Lottie
        LottieAnimation {
          source: "dance.json"
          Accessible.ignored: true
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs gif, jpeg, svg, tiff, webp"
      And the command's output mentions "decodes its own: Main.qml:3:1 may decode a picture of any format"
      And the command's output does not mention "write its extension out"

    # A set loads a module's library the first time any file imports it,
    # so the runtime it shares links what the module's types need whether
    # or not this program's QML reaches them.
    Scenario: A module asked for by name keeps the readers its types need
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {}
        """
      When the author runs "mise-tasks/bundle . --dry --with lottie"
      Then the command exits with status 0
      And the command's output mentions "needs gif, jpeg, svg, tiff, webp"

    Scenario: A picture chosen by a match keeps the readers its arms name
      Given the file "Picked.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        Image {
          id: root
          property int kind: 0
          source: match (root.kind) { when 0: "sun.svg"; default: "moon.svg"; }
          Accessible.ignored: true
        }
        """
      When the author runs "mise-tasks/bundle . --dry --root Picked"
      Then the command exits with status 0
      And the command's output mentions "needs svg"
      And the command's output does not mention "may show a picture of any format"

    Scenario: A computed picture source with its extension written out keeps that reader
      Given the file "Main.qml":
        """qml
        import QtQuick
        Image {
          property string name
          source: "icons/" + name + ".svg"
          Accessible.ignored: true
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs svg"
      And the command's output does not mention "jpeg"
      And the command's output does not mention "may show a picture of any format"

    Scenario: A picture from the network whose address names no format keeps every reader
      Given the file "Main.qml":
        """qml
        import QtQuick
        Image {
          source: "https://example.com/photo.php?id=7"
          Accessible.ignored: true
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs gif, jpeg, network, svg, tiff, webp"
      And the command's output mentions "from the network: Main.qml:3:11 may show a picture of any format"
      And the command's output does not mention "write its extension out"

    Scenario: A computed address on the network whose extension is no picture format keeps every reader
      Given the file "Main.qml":
        """qml
        import QtQuick
        Image {
          property string name
          source: "https://example.com/" + name + ".php?id=7"
          Accessible.ignored: true
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs gif, jpeg, network, svg, tiff, webp"
      And the command's output mentions "from the network: Main.qml:4"
      And the command's output does not mention "write its extension out"

    Scenario: A WorkerScript links the workers
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQml.WorkerScript
        Item {
          WorkerScript { source: "work.js" }
        }
        """
      And the file "work.js":
        """js
        WorkerScript.onMessage = function (message) { WorkerScript.sendMessage(message) }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs worker"
      And the command's output mentions "--features worker"

    Scenario: A Worker of Ljos.Core links the workers
      Given the file "Main.qml":
        """qml
        import QtQuick
        import Ljos.Core
        Item {
          Worker { module: "./work.lts" }
        }
        """
      And the file "work.lts":
        """ts
        export function onMessage(value: number): number { return value * 2 }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs worker"
      And the command's output mentions "--features worker"

  Rule: A shaken build takes only the pictures its QML reaches

    A file beside the QML (a picture, a font, a model, a shader) is
    carried when a file the program reaches names it: a path written out
    in a property, `Qt.resolvedUrl` or `new URL(…, import.meta.url)`, or
    one in a string a binding or a script holds, wherever it is read. A
    path computed while the program runs keeps the files the parts of it
    written out bound (`"img/" + name + ".png"` keeps `img/*.png`). One
    with nothing written out names nothing the build can see: the build
    says where it is, `--keep` keeps the files it may name, and a
    program that asks for a picture the build left out is told so.

    Background:
      Given a 4 by 4 image file "img/used.png" filled with "#ff0000"
      And a 4 by 4 image file "img/unused.png" filled with "#00ff00"

    Scenario: A picture no file names is left out
      Given the file "Main.qml":
        """qml
        import QtQuick
        Image { source: "img/used.png" }
        """
      When the project is packed shaken
      Then the pack carries the files:
        | file         |
        | img/used.png |

    Scenario: A picture kept by name stays
      Given the file "Main.qml":
        """qml
        import QtQuick
        Image { source: "img/used.png" }
        """
      When the project is packed shaken keeping "img/unused.png"
      Then the pack carries the files:
        | file           |
        | img/unused.png |
        | img/used.png   |

    Scenario: A picture named in a string the program holds is carried
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property var icons: ["img/used.png"]
          Image { source: icons[0] }
        }
        """
      When the project is packed shaken
      Then the pack carries the files:
        | file         |
        | img/used.png |

    Scenario: A picture named in a script the program imports is carried
      Given the file "Main.qml":
        """qml
        import QtQuick
        import "icons.js" as Icons
        Image { source: Icons.used }
        """
      And the file "icons.js":
        """
        var used = "img/used.png"
        """
      When the project is packed shaken
      Then the pack carries the files:
        | file         |
        | img/used.png |

    Scenario: A picture named in a script a module's `qmldir` lists is carried
      Given the file "Shop/qmldir":
        """
        module Shop
        Icons 1.0 icons.js
        Spare 1.0 spare.js
        """
      And the file "Shop/icons.js":
        """
        var used = "img/used.png"
        """
      And the file "Shop/spare.js":
        """
        var unused = "img/unused.png"
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import Shop
        Image { source: Icons.used }
        """
      When the project is packed shaken
      Then the pack carries the files:
        | file         |
        | img/used.png |

    Scenario: A picture whose path is computed is carried by the pattern its written parts make
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property string name: "unused"
          Image { source: "img/" + name + ".png" }
        }
        """
      When the project is packed shaken
      Then the pack carries the files:
        | file           |
        | img/unused.png |
        | img/used.png   |

    Scenario: A picture whose path is all computed is carried only when kept
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property string name: ["img", "unused"].join("/") + ".png"
          Image { source: name }
        }
        """
      When the project is packed shaken
      Then the pack carries no files besides its QML

    Scenario: A pattern keeps every picture a computed path may name
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property string name: ["img", "unused"].join("/") + ".png"
          Image { source: name }
        }
        """
      When the project is packed shaken keeping "img/*.png"
      Then the pack carries the files:
        | file           |
        | img/unused.png |
        | img/used.png   |

    Scenario: A picture a shaken build left out says how to keep it
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property string name: ["img", "unused"].join("/") + ".png"
          Image {
            source: name
            onStatusChanged: if (status !== Image.Loading) Qt.quit()
          }
        }
        """
      When the project is packed shaken
      And the packed application runs
      Then the packed application's errors mention "img/unused.png was left out of this build: nothing reached it. Keep it with --keep"

    Scenario: A program its users may change carries every picture
      Given the file "Main.qml":
        """qml
        import QtQuick
        Image { source: "img/used.png" }
        """
      When the project is packed for a program its users may change
      Then the pack carries the files:
        | file           |
        | img/unused.png |
        | img/used.png   |

    Scenario: The build's report names the files it leaves out
      Given the file "Main.qml":
        """qml
        import QtQuick
        Image { source: "img/used.png" }
        """
      When the author runs "mise-tasks/bundle . --dry --list-files"
      Then the command exits with status 0
      And the command's output mentions "leaves out img/unused.png"
      And the command's output does not mention "img/used.png"

    Scenario: The build's report says where a path it cannot see is computed
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property string name: ["img", "unused"].join("/") + ".png"
          Image { source: name }
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "computed: Main.qml:4:19 may name a file the build leaves out (--keep keeps it)"

  Rule: A shaken build leaves out the code nothing reaches, and the descriptions

    In the files it carries, a shaken build leaves out the inline
    components nothing makes, the exports of a module nothing reads, and
    the functions only they called. A module nothing reads anything of is
    not run: its top level is no effect a program may rely on. The `///`
    descriptions go too, as nothing that runs reads them, unless the
    build is told to keep them. What it drops is named in its report.

    Background:
      Given the file "logic.lts":
        """ts
        export function square(n: number): number {
          return n * n
        }
        export function cube(n: number): number {
          return n * n * n
        }
        """

    Scenario: An inline component nothing makes is left out, and the program runs
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          component Card: Rectangle { width: 10 }
          component Old: Rectangle {
            color: "red"
            Text { text: "old" }
          }
          Card { id: card }
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("card", card.width)
              Qt.quit()
            }
          }
        }
        """
      When the project is packed shaken
      Then the pack's file "Main" carries the inline component "Card"
      And the pack's file "Main" leaves out the inline component "Old"
      When the packed application runs
      Then the packed application's errors mention "debug: card 10"

    Scenario Outline: A script a module's `qmldir` lists is there for the <where> that reads it
      Given the file "Shop/qmldir":
        """
        module Shop
        Prices 1.0 prices.js
        """
      And the file "Shop/prices.js":
        """
        function vat(n) { return n * 2 }
        """
      And the file "total.js":
        """
        function read(shop) { return shop.Prices.vat(3) }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import Shop
        import Shop as S
        import "total.js" as Total
        Item {
          id: root
          property int bound: <bound>
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("total", <read>)
              Qt.quit()
            }
          }
        }
        """
      When the project is packed shaken
      And the packed application runs
      Then the packed application's errors mention "debug: total 6"

      Examples:
        | where                          | bound           | read            |
        | binding                        | Prices.vat(3)   | root.bound      |
        | binding, by the import's name  | S.Prices.vat(3) | root.bound      |
        | handler                        | 0               | Prices.vat(3)   |
        | handler, by the import's name  | 0               | S.Prices.vat(3) |
        | function handed the import     | 0               | Total.read(S)   |

    Scenario: An export nothing reads is left out of its module, and the one read stays
      Given the file "Main.qml":
        """qml
        import QtQuick
        import "logic.lts" as Logic
        Item {
          Item { id: box; width: Logic.square(3) }
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("width", box.width)
              Qt.quit()
            }
          }
        }
        """
      When the project is packed shaken
      Then the pack's module "logic.lts" exports "square"
      When the packed application runs
      Then the packed application's errors mention "debug: width 9"

    Scenario Outline: An export nothing reads is left out of a module a `qmldir` lists, read <how>
      Given the file "Maths/qmldir":
        """
        module Maths
        Logic 1.0 ../logic.lts
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import Maths
        import Maths as M
        Item { width: <read> }
        """
      When the project is packed shaken
      Then the pack's module "logic.lts" exports "<exports>"

      Examples:
        | how                         | read                                          | exports      |
        | by its name                 | Logic.square(3)                               | square       |
        | by the import's name        | M.Logic.square(3)                             | square       |
        | by a name in a string       | M.Logic["square"](3)                          | square       |
        | in brackets                 | (M.Logic).square(3)                           | square       |
        | both ways                   | Logic.square(3) + M.Logic.cube(3)             | cube, square |
        | as a whole                  | { const l = M.Logic; return l.square(3) }     | cube, square |

    Scenario: An export imported under another name is read
      Given the file "Main.ljos":
        """ljos
        import { cube as volume } from "./logic.lts"
        Item {
          width: volume(2)
        }
        """
      When the project is packed shaken
      Then the pack's module "logic.lts" exports "cube"

    Scenario: A module nothing reads is not run
      Given the file "unread.lts":
        """ts
        console.log("unread ran")
        export const answer: number = 42
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "unread.lts" as Unread
        Item {
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("done")
              Qt.quit()
            }
          }
        }
        """
      When the project is packed shaken
      Then the pack's module "unread.lts" is not run
      When the packed application runs
      Then the packed application's errors mention "debug: done"
      And the packed application's errors do not mention "unread ran"

    Scenario: A program built without shaking keeps every component and export
      Given the file "Main.qml":
        """qml
        import QtQuick
        import "logic.lts" as Logic
        Item {
          component Old: Rectangle {
            Text { text: "old" }
          }
          width: Logic.square(3)
        }
        """
      When the project is packed
      Then the pack's file "Main" carries the inline component "Old"
      And the pack's module "logic.lts" exports "cube, square"

    Scenario: The build's report names what it drops
      Given the file "Main.qml":
        """qml
        import QtQuick
        import "logic.lts" as Logic
        Item {
          component Old: Rectangle {
            Text { text: "old" }
          }
          width: Logic.square(3)
        }
        """
      When the author runs "mise-tasks/bundle . --dry --list-code"
      Then the command exits with status 0
      And the command's output mentions "drops Main.qml Old, logic.lts cube"
      And the command's output mentions "drops descriptions"

    Scenario: Unless asked to list it, the build counts what it drops
      Given the file "Main.qml":
        """qml
        import QtQuick
        import "logic.lts" as Logic
        Item {
          component Old: Rectangle {
            Text { text: "old" }
          }
          width: Logic.square(3)
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "drops 2 components and exports nothing uses (--list-code lists them)"
      And the command's output does not mention "Main.qml Old"

    Scenario: A shaken build drops the descriptions
      Given the file "Main.ljos":
        """ljos
        /// The program's one page.
        Item {
          /// How wide it starts.
          property real start: 10
        }
        """
      When the project is packed shaken
      Then the pack leaves out the descriptions

    Scenario: A shaken build told to keep the descriptions carries them
      Given the file "Main.ljos":
        """ljos
        /// The program's one page.
        Item {
          /// How wide it starts.
          property real start: 10
        }
        """
      When the project is packed shaken keeping its descriptions
      Then the pack carries the descriptions

    Scenario: A build that keeps the descriptions says so
      Given the file "Main.ljos":
        """ljos
        Item { }
        """
      When the author runs "mise-tasks/bundle . --dry --keep-docs"
      Then the command exits with status 0
      And the command's output mentions "keeps descriptions"
      And the command's output mentions "LJOS_APP_DOCS=keep"

  Rule: A shaken build carries only the messages its QML writes out, for the locales it ships

    The catalogues in `i18n` beside the QML (`.po`, `.ts` or `.ljl`) go
    into the pack as one `.ljl` file a language, which the program
    installs as it starts. A shaken build writes of each only the
    messages its files reach, and every one when a script or a computed
    key translates a text it cannot name. Told the locales it ships
    (`--locale`), it carries their catalogues alone; the program says so
    when its UI language would use one left out, and how to keep it.

    Background:
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          Text { text: t`Open` }
        }
        """
      And the file "i18n/is.po":
        """po
        msgid ""
        msgstr ""
        "Language: is\n"

        msgid "Open"
        msgstr "Opna"

        msgid "Close"
        msgstr "Loka"
        """
      And the file "i18n/de.po":
        """po
        msgid ""
        msgstr ""
        "Language: de\n"

        msgid "Open"
        msgstr "Öffnen"
        """

    Scenario: A catalogue keeps only the messages the program writes
      When the project is packed shaken
      Then the pack carries the files:
        | file        |
        | i18n/de.ljl |
        | i18n/is.ljl |
      And the pack's catalogue "is" carries the messages:
        | message |
        | Open    |

    Scenario: A file that takes t from the prelude keeps its messages
      Given the file "Main.ljos":
        """ljos
        Item {
          property bool shut: false
          Text { text: shut ? t`Close` : "" }
        }
        """
      When the project is packed shaken
      Then the pack's catalogue "is" carries the messages:
        | message |
        | Close   |

    Scenario: A build that does not shake keeps every message
      When the project is packed
      Then the pack's catalogue "is" carries the messages:
        | message |
        | Close   |
        | Open    |

    Scenario: A text a script translates keeps every message
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          property string name: "Close"
          Text { text: t(name) }
        }
        """
      When the project is packed shaken
      Then the pack's catalogue "is" carries the messages:
        | message |
        | Close   |
        | Open    |

    Scenario: A build for some locales leaves the others' catalogues out
      When the project is packed shaken for the locale "is_IS"
      Then the pack carries the files:
        | file        |
        | i18n/is.ljl |
      And the pack lists as left out the files:
        | file        |
        | i18n/de.ljl |

    Scenario: A catalogue that names no language is carried for any locale
      Given the file "i18n/app.ts":
        """xml
        <?xml version="1.0" encoding="utf-8"?>
        <!DOCTYPE TS>
        <TS version="2.1">
        <context><name>Main</name>
          <message><source>Open</source><translation>Opna</translation></message>
        </context>
        </TS>
        """
      When the project is packed shaken for the locale "is"
      Then the pack carries the files:
        | file         |
        | i18n/app.ljl |
        | i18n/is.ljl  |
      And the pack lists as left out the files:
        | file        |
        | i18n/de.ljl |

    Scenario: The bundle says what it carries of the catalogues
      When the author runs "mise-tasks/bundle . --dry --locale is"
      Then the command exits with status 0
      And the command's output mentions "carries catalogues is (1 of 2 messages), leaves out catalogues de"
      And the command's output mentions "LJOS_APP_LOCALES=is"

  Rule: A font named to be cut keeps only the glyphs its texts draw

    A font named with `--subset-font` (an icon font, say) is cut to the
    glyphs of the characters the QML and the catalogues write out, with
    printable ASCII. The glyphs keep their numbers, so a character left
    out falls back to another face. A font whose glyphs are drawn other
    than by their characters is kept whole, and so is every one when the
    program makes a character from its number: the build cannot see which
    glyph that draws. Fonts not named are kept whole, and so are the
    faces the platform's text path draws the UI with.

    Background:
      Given the font file "LjosEvenTest-Regular.ttf"

    Scenario: An icon font is cut to the glyphs its text draws
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          FontLoader { id: icons; source: "LjosEvenTest-Regular.ttf" }
          Text { font.family: icons.name; text: "\uF8F0" }
        }
        """
      When the project is packed shaken cutting the font "*.ttf"
      Then the pack's font "LjosEvenTest-Regular.ttf" draws 1 of its 3 glyphs

    Scenario: The bundle says what it cut
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          FontLoader { id: icons; source: "LjosEvenTest-Regular.ttf" }
          Text { font.family: icons.name; text: "\uF8F0" }
        }
        """
      When the author runs "mise-tasks/bundle . --dry --subset-font LjosEvenTest-Regular.ttf"
      Then the command exits with status 0
      And the command's output mentions "subsets LjosEvenTest-Regular.ttf (2 of 3 glyphs)"
      And the command's output mentions "LJOS_APP_SUBSET_FONTS=LjosEvenTest-Regular.ttf"

    Scenario: A character made from its number keeps the font whole
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          FontLoader { id: icons; source: "LjosEvenTest-Regular.ttf" }
          Text { font.family: icons.name; text: String.fromCodePoint(0xF8F0) }
        }
        """
      When the project is packed shaken cutting the font "*.ttf"
      Then the pack's font "LjosEvenTest-Regular.ttf" draws 2 of its 3 glyphs

    Scenario: The checker names a character made from its number where a font is named
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          FontLoader { id: icons; source: "LjosEvenTest-Regular.ttf" }
          Text { font.family: icons.name; text: String.fromCodePoint(0xF8F0) }
        }
        """
      When the author runs "ljos check ."
      Then the command's output mentions "cannot see which glyph it draws, so it keeps the font whole"
      And the command's output mentions "[dynamic-reach]"

    Scenario: A font with colour glyphs is kept whole, and the bundle says why
      Given the font file "LjosColrTest-Regular.ttf"
      And the file "Main.qml":
        """qml
        import QtQuick
        FontLoader { source: "LjosColrTest-Regular.ttf" }
        """
      When the author runs "mise-tasks/bundle . --dry --subset-font LjosColrTest-Regular.ttf"
      Then the command exits with status 0
      And the command's output mentions "keeps LjosColrTest-Regular.ttf whole (it has colour glyphs)"

  Rule: A program its users may change keeps everything

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { }
        """

    Scenario: Asking for the compiler turns shaking off
      When the author runs "mise-tasks/bundle . --dry --inspector"
      Then the command exits with status 0
      And the command's output mentions "malleable: keeps every standard module"
      And the command's output mentions "carries every style"
      And the command's output mentions "carries every file"
      And the command's output mentions "keeps every component and export"
      And the command's output mentions "keeps descriptions"
      And the command's output mentions "needs collation, gif, jpeg, markdown, monospace, network, regex, svg, tiff, webp, woff, worker"

    Scenario: Shaking is turned off by name
      When the author runs "mise-tasks/bundle . --dry --shake none"
      Then the command exits with status 0
      And the command's output mentions "--shake none"
      And the command's output mentions "carries every style"
      And the command's output mentions "carries every file"
      And the command's output mentions "keeps every component and export"
      And the command's output mentions "keeps descriptions"
      And the command's output mentions "needs collation, gif, jpeg, markdown, monospace, network, regex, svg, tiff, webp, woff, worker"
      And the command's output mentions "--features collation,gif,jpeg,markdown,monospace,network,regex,svg,tiff,webp,woff,worker"

    Scenario: A build that does not shake keeps every catalogue and font whole
      Given the file "i18n/is.po":
        """po
        msgid ""
        msgstr ""
        "Language: is\n"

        msgid "Open"
        msgstr "Opna"
        """
      And the file "i18n/de.po":
        """po
        msgid ""
        msgstr ""
        "Language: de\n"

        msgid "Open"
        msgstr "Öffnen"
        """
      When the author runs "mise-tasks/bundle . --dry --shake none --locale is --subset-font LjosEvenTest-Regular.ttf"
      Then the command exits with status 0
      And the command's output mentions "carries catalogues de (1 of 1 messages), is (1 of 1 messages)"
      And the command's output mentions "keeps every font whole"

  Rule: A shaken program takes only an update that reaches what it kept

    A shaken program says what it was built with and what it left out: in
    its binary, and in the `kept.json` its build writes beside the pack.
    An update of its QML is made for it as it was built, and carries what
    it reaches. The program checks an update before it runs it: one that
    reaches a type, a style file or a dependency it was built without is
    refused with an error naming what is missing, and the program runs
    the pack it was built with. `ljos update` and `mise run bundle
    --update-for` say up front whether a program takes an update, from
    the program itself or its `kept.json`; `ljos check --kept` writes one
    for a directory as its build would (`--with` for the dependencies it
    is built with besides, `--sources` for a program its users may
    change). A program its users may change takes an update reaching any
    type. An update made by another release of Ljós, whose pack or
    compiled form the program does not read, is refused saying so.

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          Text { text: "first" }
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("ran the first")
              Qt.quit()
            }
          }
        }
        """
      And the file "shapes/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Shapes
        Item {
          Shape { }
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("ran the shapes")
              Qt.quit()
            }
          }
        }
        """

    Scenario: An update reaching only what the program kept runs in place of its pack
      Given the file "second/Main.qml":
        """qml
        import QtQuick
        Item {
          Text { text: "second" }
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("ran the second")
              Qt.quit()
            }
          }
        }
        """
      When the shaken program runs with the update in "second"
      Then the packed application's errors mention "debug: ran the second"
      And the packed application's errors do not mention "was not applied"

    Scenario: An update reaching a type the program left out is refused, and the program runs its own pack
      When the shaken program runs with the update in "shapes"
      Then the packed application's errors mention "was not applied"
      And the packed application's errors mention "QtQuick.Shapes.Shape"
      And the packed application's errors mention "--keep QtQuick.Shapes.Shape"
      And the packed application's errors mention "debug: ran the first"
      And the packed application's errors do not mention "ran the shapes"

    Scenario: The author is told up front that an update fits
      Given the file "second/Main.qml":
        """qml
        import QtQuick
        Item {
          Text { text: "second" }
        }
        """
      When the author runs "ljos check . --reaches --shake types --kept app.kept.json"
      And the author runs "ljos update second --for app.kept.json --out second.pack"
      Then the command exits with status 0
      And the command's output mentions "fits app.kept.json (shaken as types)"
      And the command's output mentions "wrote second.pack"

    Scenario: The author is told up front what an update lacks, and nothing is written
      When the author runs "ljos check . --reaches --shake types --kept app.kept.json"
      And the author runs "ljos update shapes --for app.kept.json --out shapes.pack"
      Then the command exits with status 2
      And the command's output mentions "does not fit app.kept.json"
      And the command's output mentions "QtQuick.Shapes.Shape"
      And the command's output mentions "--keep QtQuick.Shapes.Shape"
      And the command's output does not mention "wrote"

    Scenario: A kept.json that names a file called after the binary form's mark is read as JSON
      Given the file "second/Main.qml":
        """qml
        import QtQuick
        Item {
          Text { text: "second" }
        }
        """
      When the author runs "ljos check . --reaches --shake types --keep assets/LJOSKEPT.png --kept app.kept.json"
      And the author runs "ljos update second --for app.kept.json"
      Then the command exits with status 0
      And the command's output mentions "fits app.kept.json (shaken as types)"

    Scenario: The bundle says whether a program takes an update
      When the author runs "ljos check . --reaches --shake types --kept app.kept.json"
      And the author runs "mise-tasks/bundle shapes --update-for app.kept.json --dry"
      Then the command exits with status 2
      And the command's output mentions "does not fit"
      And the command's output mentions "QtQuick.Shapes.Shape"

    Scenario: A program built without shaking takes an update reaching any type
      When the author runs "ljos check . --reaches --shake none --keep * --kept app.kept.json"
      And the author runs "ljos update shapes --for app.kept.json"
      Then the command exits with status 0
      And the command's output mentions "fits app.kept.json (which keeps everything)"

    Scenario: A program its users may change takes an update reaching any type, carrying the sources
      When the author runs "ljos check . --reaches --shake types --sources --kept app.kept.json"
      And the author runs "ljos update shapes --for app.kept.json --out shapes.pack"
      Then the command exits with status 0
      And the command's output mentions "fits app.kept.json (which keeps everything)"
      And the command's output mentions "wrote shapes.pack"

    Scenario: An update that needs a dependency the program was built without is refused, naming it
      Given the file "notes/Main.qml":
        """qml
        import QtQuick
        Text { text: "**bold**"; textFormat: Text.MarkdownText }
        """
      When the author runs "ljos check . --reaches --shake types --kept app.kept.json"
      And the author runs "ljos update notes --for app.kept.json"
      Then the command exits with status 2
      And the command's output mentions "the dependency markdown"
      And the command's output mentions "--with markdown,monospace"

    Scenario: A program built with a dependency its QML does not reach takes an update that needs it
      Given the file "notes/Main.qml":
        """qml
        import QtQuick
        Text { text: "**bold**"; textFormat: Text.MarkdownText }
        """
      When the author runs "ljos check . --reaches --shake types --with markdown,monospace --kept app.kept.json"
      And the author runs "ljos update notes --for app.kept.json"
      Then the command exits with status 0
      And the command's output mentions "fits app.kept.json (shaken as types)"

    # The one scenario of this file that links a program, as the bundle
    # ships it (its small profile: LTO, stripped): that the kept set
    # survives the linker, which `ljos update --for` reads out of the
    # program, is what no dry run or unit test shows. The link takes
    # minutes, which do not count against the scenario's deadline; CI's
    # features-build runs this scenario where cargo is and keeps the
    # program for the shards, which have no Rust (features/README.md, "A
    # packed application").
    Scenario: An update is checked against the shaken program itself
      Given the file "second/Main.qml":
        """qml
        import QtQuick
        Item {
          Text { text: "second" }
        }
        """
      When the author runs "mise-tasks/bundle . --out app"
      And the author runs "ljos update second --for app --out second.pack"
      Then the command exits with status 0
      And the command's output mentions "fits app (shaken as types)"
      And the command's output mentions "wrote second.pack"
      When the author runs "ljos update shapes --for app"
      Then the command exits with status 2
      And the command's output mentions "does not fit app"
      And the command's output mentions "QtQuick.Shapes.Shape"

  Rule: A program built with an update key takes only updates signed with it

    An update travels to programs already installed, so a program can be
    built to run only the updates its author signed (ARCHITECTURE §12.2):
    `ljos update --new-key` makes a key, its public half goes into the
    program's kept set (`ljos check --kept --update-key`, `mise run bundle
    --update-key`), and `ljos update --sign` signs an update with it. The
    program checks the signature before it reads anything else of the
    update: one that is unsigned, signed with another key, or changed
    after it was signed is refused with an error saying which, and the
    program runs the pack it was built with. `ljos update` refuses up
    front, writing nothing, an update for such a program that it is not
    given the key to sign.

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("ran the first")
              Qt.quit()
            }
          }
        }
        """
      And the file "second/Main.qml":
        """qml
        import QtQuick
        Item {
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("ran the second")
              Qt.quit()
            }
          }
        }
        """

    Scenario: An update signed with the program's key runs
      Given the shaken program takes only updates signed with its key
      When the shaken program runs with the update in "second" signed with its key
      Then the packed application's errors mention "debug: ran the second"
      And the packed application's errors do not mention "was not applied"

    Scenario: An unsigned update is refused, and the program runs its own pack
      Given the shaken program takes only updates signed with its key
      When the shaken program runs with the update in "second"
      Then the packed application's errors mention "was not applied"
      And the packed application's errors mention "is not signed"
      And the packed application's errors mention "ljos update --sign"
      And the packed application's errors mention "debug: ran the first"
      And the packed application's errors do not mention "ran the second"

    Scenario: An update signed with another key is refused, naming both keys
      Given the shaken program takes only updates signed with its key
      When the shaken program runs with the update in "second" signed with another key
      Then the packed application's errors mention "was not applied"
      And the packed application's errors mention "signed with the key"
      And the packed application's errors mention "debug: ran the first"

    Scenario: An update changed after it was signed is refused before it is read
      Given the shaken program takes only updates signed with its key
      When the shaken program runs with the update in "second" signed with its key and changed after
      Then the packed application's errors mention "was not applied"
      And the packed application's errors mention "its signature does not match"
      And the packed application's errors mention "debug: ran the first"

    Scenario: A program with no update key checks a signed update against the key it carries
      When the shaken program runs with the update in "second" signed with its key and changed after
      Then the packed application's errors mention "its signature does not match"
      And the packed application's errors mention "debug: ran the first"

    Scenario: A program with no update key takes an unsigned update
      When the shaken program runs with the update in "second"
      Then the packed application's errors mention "debug: ran the second"

    Scenario: The author makes a key, and the update the key signs fits
      When the author runs "ljos update --new-key app.key"
      Then the command exits with status 0
      And the command's output mentions "wrote app.key and app.key.pub"
      When the author runs "ljos check . --reaches --shake types --update-key app.key.pub --kept app.kept.json"
      And the author runs "ljos update second --for app.kept.json --sign app.key --out second.pack"
      Then the command exits with status 0
      And the command's output mentions "fits app.kept.json (shaken as types)"
      And the command's output mentions "wrote second.pack"
      And the command's output mentions "signed with"

    Scenario: A key is never written over
      When the author runs "ljos update --new-key app.key"
      And the author runs "ljos update --new-key app.key"
      Then the command exits with status 1
      And the command's output mentions "app.key already exists"

    Scenario: An update for a program with a key is refused up front unless it is signed
      When the author runs "ljos update --new-key app.key"
      And the author runs "ljos check . --reaches --shake types --update-key app.key.pub --kept app.kept.json"
      And the author runs "ljos update second --for app.kept.json --out second.pack"
      Then the command exits with status 2
      And the command's output mentions "takes only updates signed with its key"
      And the command's output mentions "--sign"
      And the command's output does not mention "wrote"

    Scenario: An update signed with a key that is not the program's is refused up front
      When the author runs "ljos update --new-key app.key"
      And the author runs "ljos update --new-key other.key"
      And the author runs "ljos check . --reaches --shake types --update-key app.key.pub --kept app.kept.json"
      And the author runs "ljos update second --for app.kept.json --sign other.key --out second.pack"
      Then the command exits with status 2
      And the command's output mentions "is not the key app.kept.json takes updates signed with"
      And the command's output does not mention "wrote"

    Scenario: The bundle signs an update with the key it is given
      When the author runs "ljos update --new-key app.key"
      And the author runs "ljos check . --reaches --shake types --update-key app.key.pub --kept app.kept.json"
      And the author runs "mise-tasks/bundle second --update-for app.kept.json --sign app.key --dry"
      Then the command exits with status 0
      And the command's output mentions "app.kept.json (shaken as types)"
      And the command's output mentions "signed with"

    Scenario: The bundle refuses a program's key given with an update
      When the author runs "ljos update --new-key app.key"
      And the author runs "ljos check . --reaches --shake types --update-key app.key.pub --kept app.kept.json"
      And the author runs "mise-tasks/bundle second --update-for app.kept.json --update-key app.key.pub --dry"
      Then the command exits with status 1
      And the command's output mentions "an update is signed with --sign"
      And the command's output does not mention "fits"

  Rule: An update runs on trial and is kept only after a healthy start

    A program that takes updates into slots (`ljos::App::update_slots`)
    keeps two: the update it runs, and the one before it. A new update
    goes into the other slot and runs on trial at the next start
    (ARCHITECTURE §12.2). It is kept, promoted, once the program has run
    it for a quiet while (30 seconds; `LJOS_UPDATE_TRIAL_MS` sets another)
    with no supervisor given up and no fault that reached the
    application. A trial whose program ends before then,
    by crashing or otherwise, is rolled back at the next start, which runs
    the update before it, or the pack the program was built with. The
    program, or its server through it, can also roll back an update: the
    one on trial, else the one it runs, to the one before.

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("ran the first")
              Qt.quit()
            }
          }
        }
        """
      And the file "second/Main.qml":
        """qml
        import QtQuick
        Item {
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("ran the second")
              Qt.quit()
            }
          }
        }
        """
      And the file "third/Main.qml":
        """qml
        import QtQuick
        Item {
          Timer {
            interval: 10; running: true
            onTriggered: {
              console.log("ran the third")
              Qt.quit()
            }
          }
        }
        """

    Scenario: A new update runs on trial at the next start
      When the shaken program receives the update in "second" and starts
      Then the packed application's errors mention "on trial"
      And the packed application's errors mention "debug: ran the second"

    Scenario: A trial that ends before it is promoted is rolled back at the next start
      When the shaken program receives the update in "second" and starts
      And the shaken program starts again
      Then the packed application's errors mention "rolled back"
      And the packed application's errors mention "debug: ran the first"
      And the packed application's errors do not mention "ran the second"

    Scenario: A trial that runs a quiet while is promoted, and runs at every start after
      Given an update on trial is promoted after 0 milliseconds of quiet
      When the shaken program receives the update in "second" and starts
      Then the packed application's errors mention "promoted"
      When the shaken program starts again
      Then the packed application's errors mention "debug: ran the second"
      And the packed application's errors do not mention "on trial"
      And the packed application's errors do not mention "rolled back"

    Scenario: A forced roll back returns to the update before, then to the program's own pack
      Given an update on trial is promoted after 0 milliseconds of quiet
      When the shaken program receives the update in "second" and starts
      And the shaken program receives the update in "third" and starts
      And the shaken program is told to roll back and starts
      Then the packed application's errors mention "debug: ran the second"
      When the shaken program is told to roll back and starts
      Then the packed application's errors mention "debug: ran the first"

    Scenario: A trial the program refuses is rolled back at once
      Given the shaken program takes only updates signed with its key
      When the shaken program receives the update in "second" and starts
      Then the packed application's errors mention "is not signed"
      And the packed application's errors mention "rolled back"
      And the packed application's errors mention "debug: ran the first"

    Scenario: A signed trial is checked at every start
      Given the shaken program takes only updates signed with its key
      And an update on trial is promoted after 0 milliseconds of quiet
      When the shaken program receives the update in "second" signed with its key and starts
      And the shaken program starts again
      Then the packed application's errors mention "debug: ran the second"
      And the packed application's errors do not mention "was not applied"
