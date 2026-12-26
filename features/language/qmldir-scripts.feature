# Sources:
#   https://doc.qt.io/qt-6/qtqml-modules-qmldir.html (Declaring a JavaScript resource)
#   https://doc.qt.io/qt-6/qtqml-javascript-imports.html
#   https://github.com/hal-c2/ljos-ui/issues/1892
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A script a qmldir lists is known by the name it is listed under
  A line `Prices 1.0 prices.js` of a module's `qmldir` gives each file that
  imports the module the script as `Prices`, as `import "prices.js" as
  Prices` would, and the module's own files have it with no import at all.
  So does the `qmldir` of a directory that is imported by its path.

  Background:
    Given the file "Shop/qmldir":
      """
      module Shop
      Badge 1.0 Badge.qml
      Counter 1.0 Counter.qml
      Prices 1.0 prices.js
      Count 1.0 count.js
      Rates 1.0 rates.mjs
      low 1.0 low.js
      Both 1.0 Both.qml
      Both 1.0 both.js
      """
    And the file "Shop/prices.js":
      """js
      .pragma library
      var kind = 7
      function label(n) { return n + " kr" }
      """
    And the file "Shop/count.js":
      """js
      let count = 0
      function next() { count += 1; return count }
      """
    And the file "Shop/rates.mjs":
      """js
      export function rate() { return 9 }
      """
    And the file "Shop/low.js":
      """js
      function f() { return 1 }
      """
    And the file "Shop/both.js":
      """js
      function f() { return "the script" }
      """
    And the file "Shop/Both.qml":
      """qml
      import QtQuick
      Item { property string made: "the type" }
      """
    And the file "Shop/Badge.qml":
      """qml
      import QtQuick
      Item { property string text: Prices.label(1) }
      """
    And the file "Shop/Counter.qml":
      """qml
      import QtQuick
      Item { function next() { return Count.next() } }
      """

  Rule: What imports the module reads the script

    Scenario Outline: A binding and a handler read <what>
      Given the QML:
        """qml
        import QtQuick
        import Shop
        import Shop as S
        Item {
          objectName: "root"
          property string bound: String(<expression>)
          property string handled
          Component.onCompleted: handled = String(<expression>)
        }
        """
      Then the property "bound" of "root" is "<out>"
      And the property "handled" of "root" is "<out>"

      Examples:
        | what                                              | expression                                                 | out             |
        | what a function of it returns                     | Prices.label(3)                                            | 3 kr            |
        | a variable of it                                  | Prices.kind                                                | 7               |
        | what typeof says of it                            | typeof Prices                                              | object          |
        | what typeof says of a function of it              | typeof Prices.label                                        | function        |
        | nothing where it has no such member               | Prices.nope                                                | undefined       |
        | the text of it                                    | Prices                                                     | [object Object] |
        | an export, where it is a module                   | Rates.rate()                                               | 9               |
        | it through the name of an import                  | S.Prices.label(3)                                          | 3 kr            |
        | a module through the name of an import            | S.Rates.rate()                                             | 9               |
        | it through an import, by a key written out        | S["Prices"].label(3)                                       | 3 kr            |
        | it through an import, by a computed key           | S["Pri" + "ces"].label(3)                                  | 3 kr            |
        | it taken out of an import                         | (() => { const { Prices } = S; return Prices.label(3) })() | 3 kr            |
        | it off an import handed on to a function          | ((shop) => shop.Prices.label(3))(S)                        | 3 kr            |
        | whether an import has it                          | "Prices" in S                                              | true            |
        | whether an import has what it does not            | "Nope" in S                                                | false           |
        | a parameter of its name before it                 | ((Prices) => Prices)(4)                                    | 4               |
        | one of a lower-case name through an import        | S.low.f()                                                  | 1               |
        | no name where it is lower-case and alone          | typeof low                                                 | undefined       |
        | the script where a type is listed by the name too | Both.f()                                                   | the script      |

    Scenario: The type listed by the script's name is what an object is made of
      Given the QML:
        """qml
        import QtQuick
        import Shop
        Item {
          objectName: "root"
          property string made: both.made
          Both { id: both }
        }
        """
      Then the property "made" of "root" is "the type"

    Scenario: Under the name of an import alone, the script's own name is not in sight
      Given the QML:
        """qml
        import QtQuick
        import Shop as S
        Item {
          objectName: "root"
          property string bare: typeof Prices
          property string through: typeof S.Prices
        }
        """
      Then the property "bare" of "root" is "undefined"
      And the property "through" of "root" is "object"

    Scenario: What a library holds is one for the files that read it
      Given the QML:
        """qml
        import QtQuick
        import Shop
        Item {
          objectName: "root"
          property string out
          Loader { id: loader; active: false; sourceComponent: Badge { text: Prices.kind } }
          Component.onCompleted: { Prices.kind = 8; loader.active = true; out = loader.item.text }
        }
        """
      Then the property "out" of "root" is "8"

    Scenario: A script that is no library is a copy for each file that reads it
      Given the QML:
        """qml
        import QtQuick
        import Shop
        Item {
          objectName: "root"
          property string out
          Counter { id: counter }
          Component.onCompleted: out = [Count.next(), Count.next(), counter.next()].join()
        }
        """
      Then the property "out" of "root" is "1,2,1"

    Scenario Outline: The importing file's own script reads <what>
      Given the file "shopping.js":
        """js
        function read() { return <expression> }
        """
      And the QML:
        """qml
        import QtQuick
        import Shop
        import Shop as S
        import "shopping.js" as Shopping
        Item {
          objectName: "root"
          property string out: Shopping.read()
        }
        """
      Then the property "out" of "root" is "<out>"

      Examples:
        | what                                    | expression                | out  |
        | it by its name                          | Prices.label(6)           | 6 kr |
        | it through the name of an import        | S.Prices.label(6)         | 6 kr |
        | it through an import, by a computed key | S["Pri" + "ces"].label(6) | 6 kr |

    Scenario Outline: A file that reads a listed script <what> does not load
      Given the file "Shop/prices.js":
        """js
        function label(n<type>) { return <value> }
        """
      And the file "Broken.qml":
        """qml
        import QtQuick
        import Shop
        Item { property string text: Prices.label(1) }
        """
      Then loading "Broken.qml" is rejected

      Examples:
        | what                   | type     | value |
        | with a type annotation | : number | n     |
        | that does not parse    |          | n +   |

  Rule: The files beside the qmldir read it with no import

    Scenario: A file of the module reads it
      Given the QML:
        """qml
        import QtQuick
        import Shop
        Badge { objectName: "badge" }
        """
      Then the property "text" of "badge" is "1 kr"

    Scenario Outline: A directory imported by its path, whose qmldir names <module>
      Given the file "kit/qmldir":
        """
        <line>
        Sign 1.0 Sign.qml
        Tools 1.0 tools.js
        """
      And the file "kit/tools.js":
        """js
        function name() { return "tools" }
        """
      And the file "kit/Sign.qml":
        """qml
        import QtQuick
        Item {
          property string text: Tools.name()
          property string beside: unlisted.text
          Unlisted { id: unlisted }
        }
        """
      And the file "kit/Unlisted.qml":
        """qml
        import QtQuick
        Item { property string text: Tools.name() }
        """
      And the QML:
        """qml
        import QtQuick
        import "kit"
        import "kit" as K
        Sign {
          objectName: "sign"
          property string imported: Tools.name()
          property string through: K.Tools.name()
        }
        """
      Then the property "imported" of "sign" is "tools"
      And the property "through" of "sign" is "tools"
      And the property "text" of "sign" is "tools"
      And the property "beside" of "sign" is "tools"

      Examples:
        | module    | line            |
        | no module | # A plain list. |
        | a module  | module Kit      |

  Rule: A name more than one import has is the script's

    Background:
      Given the file "Other/qmldir":
        """
        module Other
        Sum 1.0 Sum.qml
        Prices 1.0 prices.js
        """
      And the file "Other/prices.js":
        """js
        function label(n) { return n + " eur" }
        """
      And the file "Types/qmldir":
        """
        module Types
        Prices 1.0 Prices.qml
        """
      And the file "Types/Prices.qml":
        """qml
        import QtQuick
        Item { enum Kind { Low, High } }
        """

    Scenario Outline: <what>
      Given the QML:
        """qml
        import QtQuick
        <first>
        <second>
        Item {
          objectName: "root"
          property string bound: <read>.label(2)
          property string handled
          Component.onCompleted: handled = <read>.label(2)
        }
        """
      Then the property "bound" of "root" is "<out>"
      And the property "handled" of "root" is "<out>"

      Examples:
        | what                                                 | first                              | second                             | read     | out   |
        | Of two modules that list it, the first imported wins | import Shop                        | import Other                       | Prices   | 2 kr  |
        | And so the other way round                           | import Other                       | import Shop                        | Prices   | 2 eur |
        | The last of two under one import name wins           | import Shop as S                   | import Other as S                  | S.Prices | 2 eur |
        | And so of those the other way round                  | import Other as S                  | import Shop as S                   | S.Prices | 2 kr  |
        | A directory imported first wins                      | import "Other"                     | import Shop                        | Prices   | 2 eur |
        | One imported last does not                           | import Shop                        | import "Other"                     | Prices   | 2 kr  |
        | The name written after "as" wins                     | import "Other/prices.js" as Prices | import Shop                        | Prices   | 2 eur |
        | And so when it is written last                       | import Shop                        | import "Other/prices.js" as Prices | Prices   | 2 eur |
        | A type of the name imported last does not win        | import Shop                        | import Types                       | Prices   | 2 kr  |
        | Nor one imported first                               | import Types                       | import Shop                        | Prices   | 2 kr  |

    Scenario Outline: A file of a module that lists it reads that one, though it imports <module>
      Given the file "Other/Sum.qml":
        """qml
        import QtQuick
        import <module>
        Item { property string out: Prices.label(2) }
        """
      And the QML:
        """qml
        import QtQuick
        import "Other"
        Sum { objectName: "sum" }
        """
      Then the property "out" of "sum" is "<out>"

      Examples:
        | module | out   |
        | Shop   | 2 eur |
        | Types  | 2 eur |

    Scenario: An inline component of the name does not win
      Given the QML:
        """qml
        import QtQuick
        import Shop
        Item {
          objectName: "root"
          component Prices: Item { }
          property string out: Prices.label(2)
        }
        """
      Then the property "out" of "root" is "2 kr"
