# Sources:
#   docs/DIALECT.md (§4.24: a name of JavaScript's stays JavaScript's in an expression; §8: `ljos migrate`)
#   https://github.com/hal-c2/ljos-ui/issues/2074
# What the `.qml` files read is compared with Qt in types-before-globals.feature and
# qmldir-scripts.feature. Qt reads no `.ljos` file, so there is nothing to compare these with.

@ljos-only @headless
Feature: Migrating keeps what a script reads by the name of a JavaScript global
  In a `.qml` file a project's type comes before the JavaScript global of its
  name, as in Qt: with a `Map.qml`, `Map.Round` is that type's. In a `.ljos`
  file the bare name in a script is JavaScript's. So `ljos migrate` imports
  such a type under a name of its own, and writes that name all through the
  file, or keeps the file and says what to rename.

  Rule: A type a script reads is imported under a name of its own

    Scenario: A type of the file's directory
      Given the file "Map.qml" without its indentation:
        """qml
        import QtQuick
        Item { enum Kind { Flat = 7, Round = 9 } }
        """
      And the file "Main.qml" without its indentation:
        """qml
        import QtQuick
        Item {
            property int kind: Map.Round
            property Map shown: made
            Map { id: made }
        }
        """
      When the files are migrated and checked
      Then the check reports:
        """
        lowered Main.qml (4 edits)
        renamed Main.qml to Main.ljos; files outside . were not looked in
        lowered Map.qml (1 edits)
        renamed Map.qml to Map.ljos, and what names it in Main.ljos; files outside . were not looked in
        2 files, 2 lowered, 0 kept
        2 files, 0 errors, 0 warnings
        """
      And the migrated file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import { Map as MapItem } from "./Map.ljos"
        Item {
            property int kind: MapItem.Round
            property MapItem shown: made
            MapItem { id: made }
        }
        """

    Scenario: The migrated program does what the one of `.qml` files did
      Given the file "app/Map.qml":
        """qml
        import QtQuick
        Item { enum Kind { Flat = 7, Round = 9 } }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        Item {
          id: root
          property Item held: Map { }
          property bool isMap: held instanceof Map
          property Item same: held as Map
          Component.onCompleted: {
            console.log("map", root.isMap, root.same === root.held, Map.Round)
            Qt.quit()
          }
        }
        """
      When the author runs "ljos run app/Main.qml --headless"
      Then the command's output mentions "map true true 9"
      When the author runs "ljos migrate --write app"
      And the author runs "ljos run app/Main.ljos --headless"
      Then the command's output mentions "map true true 9"

    Scenario: A type of a directory the file imports
      Given the file "parts/Map.qml" without its indentation:
        """qml
        import QtQuick
        Item { enum Kind { Flat = 7, Round = 9 } }
        """
      And the file "Main.qml" without its indentation:
        """qml
        import QtQuick
        import "parts"
        Item { property int kind: Map.Round }
        """
      When the files are migrated and checked
      Then the migrated file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import { Map as MapItem } from "./parts/Map.ljos"
        import "parts"
        Item { property int kind: MapItem.Round }
        """

    Scenario: A form, whose file's name has a `.ui` the type's has not
      Given the file "Map.ui.qml" without its indentation:
        """qml
        import QtQuick
        Item { enum Kind { Flat = 7, Round = 9 } }
        """
      And the file "Main.qml" without its indentation:
        """qml
        import QtQuick
        Item {
            property int kind: Map.Round
            Map { }
        }
        """
      When the files are migrated and checked
      Then the migrated file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import { Map as MapItem } from "./Map.ui.ljos"
        Item {
            property int kind: MapItem.Round
            MapItem { }
        }
        """

    # Two of a module's types are read through one import of it.
    Scenario: Types of a module of the project's
      Given the file "Shop/qmldir" without its indentation:
        """
        module Shop
        Map 1.0 Map.qml
        Set 1.0 Set.qml
        """
      And the file "Shop/Map.qml" without its indentation:
        """qml
        import QtQuick
        Item { enum Kind { Flat = 7, Round = 9 } }
        """
      And the file "Shop/Set.qml" without its indentation:
        """qml
        import QtQuick
        Item { enum Size { Small = 1, Large = 2 } }
        """
      And the file "Main.qml" without its indentation:
        """qml
        import QtQuick
        import Shop
        Item {
            property int kind: Map.Round + Set.Large
            Map { }
        }
        """
      When the files are migrated and checked
      Then the migrated file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Shop as ShopTypes
        import Shop
        Item {
            property int kind: ShopTypes.Map.Round + ShopTypes.Set.Large
            ShopTypes.Map { }
        }
        """

    Scenario: A `.qml` file already in Ljós's API
      Given the file "Map.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        Item { enum Kind { Flat = 7, Round = 9 } }
        """
      And the file "Main.qml" without its indentation:
        """qml
        import Ljos.Ui

        Item { property int kind: Map.Round }
        """
      When the files are migrated and checked
      Then the check reports:
        """
        lowered Main.qml (2 edits)
        renamed Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        2 files, 0 errors, 0 warnings
        """
      And the migrated file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import { Map as MapItem } from "./Map.ljos"

        Item { property int kind: MapItem.Round }
        """

  Rule: A name no script reads as the project's stays

    # `Map { }` is the project's type in a `.ljos` file too, and `new Map()` with a `Map` of the
    # script's own was never the type.
    Scenario: A type only objects name
      Given the file "Map.qml" without its indentation:
        """qml
        import QtQuick
        Item { }
        """
      And the file "Main.qml" without its indentation:
        """qml
        import QtQuick
        Item {
            property Map shown: made
            Map { id: made }
        }
        """
      When the files are migrated and checked
      Then the migrated file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        Item {
            property Map shown: made
            Map { id: made }
        }
        """

    Scenario: A global the project has no type for
      Given the file "Main.qml" without its indentation:
        """qml
        import QtQuick
        Item { property int n: Math.max(1, 2) }
        """
      When the files are migrated and checked
      Then the migrated file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        Item { property int n: Math.max(1, 2) }
        """

  Rule: A file that reads what no import can name otherwise is kept

    Scenario Outline: A script that reads <what> keeps the file
      Given the file "app/map.js":
        """js
        var Round = 9
        """
      And the file "app/qmldir":
        """
        <listed> 1.0 map.js
        """
      And the file "app/Main.qml":
        """qml
        import <api>
        import "map.js" as <alias>
        Item {
          component <component>: Item { enum Kind { Round = 9 } }
          property int kind: Map.Round
        }
        """
      When the author runs "ljos migrate app/Main.qml"
      Then the command prints:
        """
        kept app/Main.qml:5:22: a script reads `Map`, which is <what> here and JavaScript's own in a `.ljos` file; give it another name first
        1 files, 0 lowered, 1 kept
        """

      Examples:
        | what                      | api     | listed | alias | component |
        | an inline component       | QtQuick | Plan   | Road  | Map       |
        | an inline component       | Ljos.Ui | Plan   | Road  | Map       |
        | the name of an import     | QtQuick | Plan   | Map   | Part      |
        | the name of an import     | Ljos.Ui | Plan   | Map   | Part      |
        | a script a `qmldir` lists | QtQuick | Map    | Road  | Part      |
        | a script a `qmldir` lists | Ljos.Ui | Map    | Road  | Part      |
