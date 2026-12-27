# Sources:
#   docs/DIALECT.md (§4.24: imports of a `.ljos` file; §4.25: modules and `qmldir`; §8: `ljos migrate`)
#   https://doc.qt.io/qt-6/qtqml-modules-qmldir.html (Declaring a JavaScript resource)
#   https://github.com/hal-c2/ljos-ui/issues/2072
#   https://github.com/hal-c2/ljos-ui/issues/2073
# What a `.qml` file reads of a `qmldir` is compared with Qt in qmldir-scripts.feature and
# qmldir-script-versions.feature. Qt reads no `.ljos` file, so there is nothing to compare these with.
# A scenario that needs TypeScript passes where the machine has none, as in check-typescript.feature.

@ljos-only @headless
Feature: A `.ljos` file reads the scripts a qmldir lists wherever it finds the types it lists
  A `qmldir` lists a script by a name as it lists a type by one. A `.ljos`
  file imports that name from the directory, or reads it through the name of
  the whole import, and `ljos check` knows what the script exports either
  way.

  Background:
    Given the file "kit/prices.lts":
      """ts
      export function label(n: number): string { return `${n} kr` }
      """
    And the file "kit/ages.lts":
      """ts
      export function oldest(): number { return 9 }
      """
    And the file "kit/Badge.ljos":
      """ljos
      Item { property int count: 3 }
      """
    And the file "kit/qmldir":
      """
      module Kit
      Badge 1.0 Badge.ljos
      Prices 1.0 prices.lts
      Map 1.0 ages.lts
      """

  Rule: A listed script is imported by its name

    Scenario Outline: <what>
      Given the file "Main.ljos":
        """ljos
        <import>
        Item {
          objectName: "root"
          property string out: `${<expression>}`
        }
        """
      When "Main.ljos" is loaded
      Then the property "out" of "root" is "<out>"
      And the log has no warnings

      Examples:
        | what                                              | import                                      | expression            | out  |
        | By the name the qmldir lists                      | import { Prices } from "./kit/"             | Prices.label(6)       | 6 kr |
        | Under another name                                | import { Prices as Costs } from "./kit/"    | Costs.label(6)        | 6 kr |
        | Beside a type of the directory                    | import { Badge, Prices } from "./kit/"      | Prices.label(6)       | 6 kr |
        | Through the name of the directory                 | import * as Kit from "./kit/"               | Kit.Prices.label(6)   | 6 kr |
        | Through the name of a module                      | import Kit as K                             | K.Prices.label(6)     | 6 kr |
        | By the name of a JavaScript global, which it hides | import { Map } from "./kit/"                | Map.oldest()          | 9    |
        | By the name of a global, under another name       | import { Map as Ages } from "./kit/"        | Ages.oldest()         | 9    |

    # In Qt the name is not defined there: qmldir-scripts.feature has what comes before it.
    Scenario: A file in another directory than its module's qmldir reads the module's scripts
      Given the file "Far/qmldir":
        """
        module Far
        View 1.0 views/View.ljos
        Costs 1.0 ../kit/prices.lts
        """
      And the file "Far/views/View.ljos":
        """ljos
        Item { property string out: Costs.label(2) }
        """
      And the file "Main.ljos":
        """ljos
        import Far
        View { objectName: "root" }
        """
      When "Main.ljos" is loaded
      Then the property "out" of "root" is "2 kr"
      And the log has no warnings

  Rule: TypeScript is told what a script behind a name exports

    Scenario Outline: What <import> gives is accepted
      Given the file "Main.ljos":
        """ljos
        <import>
        Item {
          property string said: <name>.Prices.label(6)
          function count(badge: <name>.Badge): number { return badge.count }
          <name>.Badge { }
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports nothing

      Examples:
        | import                        | name |
        | import Kit as K               | K    |
        | import * as All from "./kit/" | All  |

    Scenario Outline: A wrong argument to what <import> gives is reported
      Given the file "Main.ljos":
        """ljos
        <import>
        Item {
          property string said: <call>
        }
        """
      When the files are checked with TypeScript
      Then TypeScript reports the lines:
        """
        Main.ljos:3:<column>: error: Argument of type 'string' is not assignable to parameter of type 'number'. [TS2345]
        """

      Examples:
        | import                          | call                  | column |
        | import Kit as K                 | K.Prices.label("6")   | 48     |
        | import * as All from "./kit/"   | All.Prices.label("6") | 50     |
        | import { Prices } from "./kit/" | Prices.label("6")     | 46     |

  Rule: Migrating a file keeps the script its import's version gives it

    Scenario: The migrated program reads what the one of `.qml` files read
      Given the file "app/first.js":
        """js
        function which() { return "first" }
        """
      And the file "app/second.js":
        """js
        function which() { return "second" }
        """
      And the file "app/Badge.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "app/Shop/qmldir":
        """
        module Shop
        Badge 1.0 ../Badge.qml
        Prices 1.0 ../first.js
        Prices 1.5 ../second.js
        """
      And the file "app/parts/qmldir":
        """
        Badge 1.0 ../Badge.qml
        Costs 1.5 ../second.js
        Costs 1.0 ../first.js
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        import Shop 1.0
        import "parts" 1.0 as P
        Item {
          Component.onCompleted: {
            console.log("read", Prices.which(), P.Costs.which())
            Qt.quit()
          }
        }
        """
      When the author runs "ljos run app/Main.qml --headless"
      Then the command's output mentions "read first first"
      When the author runs "ljos migrate --write app"
      And the author runs "ljos run app/Main.ljos --headless"
      Then the command's output mentions "read first first"
