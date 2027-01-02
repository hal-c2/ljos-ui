# Sources:
#   https://doc.qt.io/qt-6/qtqml-modules-qmldir.html (Declaring an object type, an internal type and a singleton)
#   https://doc.qt.io/qt-6/qtqml-syntax-directoryimports.html#directory-listing-qmldir-files
#   https://doc.qt.io/qt-6/qtqml-documents-topic.html (the types of a document's own directory)
#   https://github.com/hal-c2/ljos-ui/issues/2157
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A type a qmldir lists is known by the name it is listed under
  A line `Badge 1.0 parts/Tag.qml` of the `qmldir` of a directory gives each
  file that imports the directory by its path, and each file in it, the type
  `Badge`, beside the types its files are by their own names. The `qmldir`
  needs no `module` line for that. A name an `internal` line lists is for the
  files of the directory, or of the module, alone.

  Background:
    Given the file "kit/qmldir":
      """
      Badge 1.0 Tag.qml
      Far 1.0 ../elsewhere/Thing.qml
      Taken 1.0 Tag.qml
      singleton Look 1.0 LookFile.qml
      internal Bare Bare.qml
      internal Hidden HiddenFile.qml
      internal Shadow Shadow.qml
      Asks 1.0 Asks.qml
      """
    And the file "kit/Tag.qml":
      """qml
      import QtQuick
      Item { enum Kind { Calm, Loud = 5 } property string tag: "tag" }
      """
    And the file "kit/Taken.qml":
      """qml
      import QtQuick
      Item { property string tag: "the file of the name" }
      """
    And the file "kit/Unlisted.qml":
      """qml
      import QtQuick
      Item { property string tag: "unlisted" }
      """
    And the file "kit/LookFile.qml":
      """qml
      pragma Singleton
      import QtQuick
      QtObject { enum Mode { Light, Dark } property string tag: "look" }
      """
    And the file "kit/Bare.qml":
      """qml
      import QtQuick
      Item { enum Kind { Calm, Loud = 5 } property string tag: "bare" }
      """
    And the file "kit/HiddenFile.qml":
      """qml
      import QtQuick
      Item { enum Kind { Calm, Loud = 5 } property string tag: "hidden" }
      """
    And the file "kit/Shadow.qml":
      """qml
      import QtQuick
      Item { property string tag: "the kit's" }
      """
    And the file "kit/Asks.qml":
      """qml
      import QtQuick
      Item {
        id: asks
        property string part: "Ba"
        property var tags: [badge.tag, taken.tag, hidden.tag, bare.tag, Look.tag]
        property var keys: [Badge.Loud, asks["Badge"].Loud, asks[part + "dge"].Loud]
        Badge { id: badge }
        Taken { id: taken }
        Hidden { id: hidden }
        Bare { id: bare }
      }
      """
    And the file "elsewhere/Thing.qml":
      """qml
      import QtQuick
      Item { property string tag: "thing" }
      """

  Rule: A file that imports the directory has the names of the lines

    Scenario Outline: The type <what>
      Given the QML:
        """qml
        import QtQuick
        import "kit"
        import "kit" as Kit
        Item {
          objectName: "root"
          property string plain: first.tag
          property string behind: second.tag
          <type> { id: first }
          Kit.<type> { id: second }
        }
        """
      Then the property "plain" of "root" is "<tag>"
      And the property "behind" of "root" is "<tag>"

      Examples:
        | what                                              | type       | tag      |
        | is the file the line gives it                     | Badge      | tag      |
        | may be a file of another directory                | Far        | thing    |
        | is the line's, not the file's of the name         | Taken      | tag      |
        | is still known by the name of its file            | Tag        | tag      |
        | is that of a file no line lists                   | Unlisted   | unlisted |
        | is an internal one, by another name than the line | HiddenFile | hidden   |

    Scenario: Enums and a singleton are read by the names of the lines
      Given the QML:
        """qml
        import QtQuick
        import "kit"
        import "kit" as Kit
        Item {
          objectName: "root"
          property var keys: [Badge.Loud, Kit.Badge.Loud, Taken.Kind.Loud]
          property var look: [Look.tag, Kit.Look.tag, LookFile.tag, Look.Dark]
        }
        """
      Then the property "keys" of "root" is [5, 5, 5]
      And the property "look" of "root" is ["look", "look", "look", 1]

    Scenario: A name put together as the program runs is one of a line too
      Given the QML:
        """qml
        import QtQuick
        import "kit"
        import "kit" as Kit
        Item {
          objectName: "root"
          property string part: "Ba"
          property var keys: [first["Badge"].Loud, first[part + "dge"].Loud, first.Kit[part + "dge"].Loud]
          property string hidden: typeof first[part + "re"]
          Item { id: first }
        }
        """
      Then the property "keys" of "root" is [5, 5, 5]
      And the property "hidden" of "root" is "undefined"

    Scenario: The later of two directories has the name
      Given the file "other/qmldir":
        """
        Badge 1.0 ../elsewhere/Thing.qml
        """
      And the QML:
        """qml
        import QtQuick
        import "kit"
        import "other"
        Item {
          objectName: "root"
          property string tag: badge.tag
          Badge { id: badge }
        }
        """
      Then the property "tag" of "root" is "thing"

  Rule: An internal type is for the files beside the qmldir alone

    Scenario: What imports the directory does not have it
      Given the QML:
        """qml
        import QtQuick
        import "kit"
        import "kit" as Kit
        Item {
          objectName: "root"
          property var plain: [typeof Hidden, typeof Bare]
          property bool behind: (Kit.Hidden || {}).Loud === undefined
        }
        """
      Then the property "plain" of "root" is ["undefined", "undefined"]
      And the property "behind" of "root" is true

    # Behind the alias of a directory Qt 6.11 gives an object for every name,
    # `Kit.Nonsense` too, and reads its enums from the file of that name, so an
    # internal type a line names after its file shows its enums there, though
    # `Kit.Bare {}` is an error. In Ljós an internal type is hidden in both.
    @qt-diverges
    Scenario: Its enums are not read behind an alias either
      Given the QML:
        """qml
        import QtQuick
        import "kit" as Kit
        Item {
          objectName: "root"
          property bool behind: (Kit.Bare || {}).Loud === undefined
        }
        """
      Then the property "behind" of "root" is true

    Scenario: The name goes on to a file of the importer's own
      Given the file "Shadow.qml":
        """qml
        import QtQuick
        Item { property string tag: "mine" }
        """
      And the QML:
        """qml
        import QtQuick
        import "kit"
        Item {
          objectName: "root"
          property string tag: shadow.tag
          Shadow { id: shadow }
        }
        """
      Then the property "tag" of "root" is "mine"

    Scenario: The files beside the qmldir have every name with no import
      Given the QML:
        """qml
        import QtQuick
        import "kit"
        Item {
          objectName: "root"
          property var tags: asks.tags
          property var keys: asks.keys
          Asks { id: asks }
        }
        """
      Then the property "tags" of "root" is ["tag", "tag", "hidden", "bare", "look"]
      And the property "keys" of "root" is [5, 5, 5]

  Rule: An internal type of a module is for the module's files alone

    Background:
      Given the file "My/Parts/qmldir":
        """
        module My.Parts
        Outer 1.0 Outer.qml
        Again 1.0 sub/Again.qml
        internal Inner Inner.qml
        """
      And the file "My/Parts/Inner.qml":
        """qml
        import QtQuick
        Item { enum Kind { Calm, Loud = 5 } property string tag: "inner" }
        """
      And the file "My/Parts/Outer.qml":
        """qml
        import QtQuick
        Item { property string tag: "outer " + inner.tag; Inner { id: inner } }
        """
      And the file "My/Parts/sub/Again.qml":
        """qml
        import QtQuick
        import My.Parts
        import My.Parts as Mine
        Item {
          property string tag: "again " + inner.tag + " " + mine.tag
          Inner { id: inner }
          Mine.Inner { id: mine }
        }
        """

    Scenario: Its own files have it, beside it and by the module's import
      Given the QML:
        """qml
        import QtQuick
        import My.Parts
        Item {
          objectName: "root"
          property var tags: [outer.tag, again.tag]
          Outer { id: outer }
          Again { id: again }
        }
        """
      Then the property "tags" of "root" is ["outer inner", "again inner inner"]

    Scenario: What imports the module does not have it, however it is named
      Given the QML:
        """qml
        import QtQuick
        import My.Parts
        import My.Parts as Mine
        Item {
          objectName: "root"
          property string part: "In"
          property var named: [typeof Inner, typeof Mine.Inner]
          property var read: [typeof first["Inner"], typeof first[part + "ner"], typeof first.Mine[part + "ner"]]
          Item { id: first }
        }
        """
      Then the property "named" of "root" is ["undefined", "undefined"]
      And the property "read" of "root" is ["undefined", "undefined", "undefined"]

  Rule: A file that says pragma Singleton is one object, listed or not

    # Qt makes it one only by a `singleton` line of a qmldir (or a call of
    # qmlRegisterSingletonType): without one `Lone.tag` is undefined and
    # `Lone {}` an error. No program is written for that, so Ljós reads the
    # pragma, and `ljos check` names the line Qt needs
    # (features/tooling/check-codes.feature).
    @qt-diverges
    Scenario: One no line lists has its object
      Given the file "Lone.qml":
        """qml
        pragma Singleton
        import QtQuick
        QtObject { enum Mode { Light, Dark } property string tag: "lone" }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property var lone: [Lone.tag, Lone.Dark]
        }
        """
      Then the property "lone" of "root" is ["lone", 1]

  Rule: Migrating reads the names of the lines

    # `color` is `fill` on a Rectangle and stays `color` on a type nobody
    # knows, so what is written says whether the line was read.
    @ljos-only @headless
    Scenario: A property is renamed on the type of the file the line gives
      Given the file "plates/qmldir" without its indentation:
        """
        Plate 1.0 PlateFile.qml
        """
      And the file "plates/PlateFile.qml" without its indentation:
        """qml
        import QtQuick
        Rectangle { }
        """
      And the file "app/Main.qml" without its indentation:
        """qml
        import QtQuick
        import "../plates"
        Item { Plate { color: "blue" } }
        """
      When the author runs "ljos migrate --write ."
      Then the file "app/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import "../plates"
        Item { Plate { fill: "blue" } }
        """

  Rule: A `.ljos` file imports the names of the lines

    # Qt reads no `.ljos` file, so there is nothing to compare this with.
    @ljos-only @headless
    Scenario Outline: <what>
      Given the file "plates/qmldir":
        """
        Plate 1.0 PlateFile.ljos
        """
      And the file "plates/PlateFile.ljos":
        """ljos
        Item { property string tag: "plate" }
        """
      And the file "Main.ljos":
        """ljos
        <import>
        Item {
          objectName: "root"
          property string out: plate.tag
          <type> { id: plate }
        }
        """
      When "Main.ljos" is loaded
      Then the property "out" of "root" is "plate"
      And the log has no warnings

      Examples:
        | what                              | import                                 | type         |
        | By the name the line gives        | import { Plate } from "./plates/"      | Plate        |
        | Under another name                | import { Plate as P } from "./plates/" | P            |
        | Through the name of the directory | import * as Plates from "./plates/"    | Plates.Plate |
        | By the name of the file           | import { PlateFile } from "./plates/"  | PlateFile    |
