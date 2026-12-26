# Sources:
#   https://doc.qt.io/qt-6/qtqml-modules-qmldir.html (Declaring a JavaScript resource; Versioned object type)
#   https://doc.qt.io/qt-6/qtqml-syntax-imports.html (Module (namespace) imports)
#   https://doc.qt.io/qt-6/qtqml-javascript-imports.html
#   https://github.com/hal-c2/ljos-ui/issues/2073
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: The version an import asks for says which script of a qmldir it reads
  A `qmldir` may list one name several times, a line for each version of the
  module. `import Shop 1.4` reads the newest script of major version 1 that
  is no newer than 1.4. What asks for no version reads the line with none,
  else the one with the highest minor number. A script's own `.import` reads
  the last line, whatever version it asks for.

  Background:
    Given the file "first.js":
      """js
      function which() { return "first" }
      """
    And the file "second.js":
      """js
      function which() { return "second" }
      """
    And the file "third.js":
      """js
      function which() { return "third" }
      """
    And the file "Badge.qml":
      """qml
      import QtQuick
      Item { }
      """

  Rule: An import reads the script its version is given

    Scenario Outline: Of <lines>, an import that asks for <asked>
      Given the file "Shop/qmldir":
        """
        module Shop
        Badge 1.0 ../Badge.qml
        Badge 2.0 ../Badge.qml
        Prices <one> ../first.js
        Prices <two> ../second.js
        Prices <three> ../third.js
        """
      And the QML:
        """qml
        import QtQuick
        import Shop <version>
        import Shop <version> as S
        Item {
          objectName: "root"
          property string bare: typeof Prices === "undefined" ? "none" : Prices.which()
          property string through: S.Prices.which()
        }
        """
      Then the property "bare" of "root" is "<bare>"
      And the property "through" of "root" is "<through>"

      Examples:
        | lines           | asked           | version | one | two | three | bare   | through |
        | 1.0, 1.5 and 2.0 | no version      |         | 1.0 | 1.5 | 2.0   | second | second  |
        | 2.3, 1.5 and 1.0 | no version      |         | 2.3 | 1.5 | 1.0   | second | second  |
        | 2.3, 1.3 and 1.0 | no version      |         | 2.3 | 1.3 | 1.0   | first  | first   |
        | 1.0, 1.5 and 2.0 | one in between  | 1.4     | 1.0 | 1.5 | 2.0   | first  | first   |
        | 1.0, 1.5 and 2.0 | one of them     | 1.5     | 1.0 | 1.5 | 2.0   | second | second  |
        | 1.0, 1.5 and 2.0 | a major version | 1       | 1.0 | 1.5 | 2.0   | second | second  |
        | 1.0, 1.5 and 2.0 | the newest      | 2.0     | 1.0 | 1.5 | 2.0   | third  | third   |
        | 1.5, 1.4 and 1.3 | an older one    | 1.0     | 1.5 | 1.4 | 1.3   | none   | third   |

    Scenario Outline: Of a line with no version among others, <asked>
      Given the file "Shop/qmldir":
        """
        module Shop
        Badge 1.0 ../Badge.qml
        Prices 1.0 ../first.js
        Prices ../second.js
        Prices 1.5 ../third.js
        """
      And the QML:
        """qml
        import QtQuick
        import Shop <version>
        import Shop <version> as S
        Item {
          objectName: "root"
          property string bare: Prices.which()
          property string through: S.Prices.which()
        }
        """
      Then the property "bare" of "root" is "<out>"
      And the property "through" of "root" is "<out>"

      Examples:
        | asked                                        | version | out    |
        | an import that asks for no version reads it  |         | second |
        | an import that asks for a version reads none | 1.0     | first  |

    Scenario Outline: A directory imported by its path, <asked>
      Given the file "kit/qmldir":
        """
        Badge 1.0 ../Badge.qml
        Prices 1.0 ../first.js
        Prices 1.5 ../second.js
        """
      And the QML:
        """qml
        import QtQuick
        import "kit" <version>
        import "kit" <version> as K
        Item {
          objectName: "root"
          property string bare: Prices.which()
          property string through: K.Prices.which()
        }
        """
      Then the property "bare" of "root" is "<out>"
      And the property "through" of "root" is "<out>"

      Examples:
        | asked            | version | out    |
        | with no version  |         | second |
        | with an old one  | 1.0     | first  |
        | with a newer one | 1.5     | second |

  Rule: What imports nothing reads the line with the highest minor number

    Scenario: A file of the module
      Given the file "Shop/qmldir":
        """
        module Shop
        Sign 1.0 Sign.qml
        Prices 1.0 ../first.js
        Prices 1.5 ../second.js
        Prices 2.0 ../third.js
        """
      And the file "Shop/Sign.qml":
        """qml
        import QtQuick
        Item { property string text: Prices.which() }
        """
      And the QML:
        """qml
        import QtQuick
        import Shop 1.0
        Sign { objectName: "sign" }
        """
      Then the property "text" of "sign" is "second"

  Rule: A script's own import reads the last line

    Scenario Outline: It asks for <asked>
      Given the file "Shop/qmldir":
        """
        module Shop
        Badge 1.0 ../Badge.qml
        Prices 1.0 ../first.js
        Prices 1.5 ../second.js
        Prices 1.2 ../third.js
        """
      And the file "reader.js":
        """js
        .import Shop <version> as S
        function which() { return S.Prices.which() }
        """
      And the QML:
        """qml
        import QtQuick
        import "reader.js" as Reader
        Item {
          objectName: "root"
          property string out: Reader.which()
        }
        """
      Then the property "out" of "root" is "third"

      Examples:
        | asked      | version |
        | no version |         |
        | an old one | 1.0     |
