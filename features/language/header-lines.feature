# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-imports.html
#   https://doc.qt.io/qt-6/qtqml-documents-structure.html
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html#createQmlObject-method
#   https://github.com/hal-c2/ljos-ui/issues/1711
# Qt's pages show one statement to a line and do not say where a line may
# break or what a missing `;` does. The rows were measured on Qt 6.12.1.

@qt-parity @headless
Feature: Where the statements at the top of a file end
  An import or a pragma ends with a `;` or with its line, and may go on over
  several lines where it is not done: what is left of it is taken from the
  line below. Two on one line need a `;` between them.

  Rule: A statement goes on with the line below

    Scenario: A file whose imports are broken over lines loads
      Given the QML:
        """qml
        import QtQuick
          2.15
        import QtQuick // for the item below
          2.15
          as
          Q
        import QtQuick.
          Layouts 1.15
        Q.Item {
          id: root
          objectName: "root"
          property real gap: row.spacing
          RowLayout {
            id: row
            spacing: 7
          }
        }
        """
      Then the property "gap" of "root" is 7

    Scenario Outline: <what> may stand on the next line
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int made: -1
          Component.onCompleted: made = Qt.createQmlObject("<text>", root).width
        }
        """
      Then the property "made" of "root" is 3

      Examples:
        | what                        | text                                                        |
        | An import's version         | import QtQuick\n2.15\nItem { width: 3 }                     |
        | A version after a comment   | import QtQuick /* c */ // d\n2.15\nItem { width: 3 }        |
        | A version's second number   | import QtQuick 2.\n15\nItem { width: 3 }                    |
        | The name after a version    | import QtQuick 2.15\nas Q\nQ.Item { width: 3 }              |
        | The name with no version    | import QtQuick\nas Q\nQ.Item { width: 3 }                   |
        | The name after `as`         | import QtQuick as\nQ\nQ.Item { width: 3 }                   |
        | The rest of a module's name | import QtQuick.\nLayouts\nimport QtQuick\nItem { width: 3 } |
        | A pragma's name             | pragma\nStrict\nimport QtQuick\nItem { width: 3 }           |
        | The `;` itself              | import QtQuick\n; Item { width: 3 }                         |

    Scenario: A version may have space around its dot
      Given the QML:
        """qml
        import QtQuick 2 . 15
        Item {
          objectName: "root"
          width: 3
        }
        """
      Then the property "width" of "root" is 3

  Rule: A `;` or a line break ends a statement

    Scenario Outline: <what> loads
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int made: -1
          Component.onCompleted: made = Qt.createQmlObject("<text>", root).width
        }
        """
      Then the property "made" of "root" is 3

      Examples:
        | what                                 | text                                                                    |
        | Two imports with a `;` between       | import QtQuick; import QtQml\nItem { width: 3 }                         |
        | An object after an import's `;`      | import QtQuick 2.15; Item { width: 3 }                                  |
        | An import after a pragma's `;`       | pragma ComponentBehavior: Bound; import QtQuick\nItem { width: 3 }      |
        | Two pragmas with a `;` between       | pragma Strict; pragma ComponentBehavior: Bound\nimport QtQuick\nItem { width: 3 } |
        | An object below a comment            | import QtQuick // c\nItem { width: 3 }                                  |
        | An object after a comment on its line | import QtQuick\n/* c */ Item { width: 3 }                              |

    Scenario Outline: <what> is refused
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string made
          Component.onCompleted: {
            try {
              Qt.createQmlObject("<text>", root)
              made = "made"
            } catch (error) {
              made = "refused on line " + error.qmlErrors[0].lineNumber
            }
          }
        }
        """
      Then the property "made" of "root" is "refused on line <line>"

      Examples:
        | what                                  | text                                                               | line |
        | Two imports with nothing between      | import QtQuick import QtQml\nItem {}                               | 1    |
        | Two imports with versions             | import QtQuick 2.15 import QtQml 2.15\nItem {}                     | 1    |
        | Two imports with a comment between    | import QtQuick /* c */ import QtQml\nItem {}                       | 1    |
        | An object on the import's line        | import QtQuick Item {}                                             | 1    |
        | An object after a named import        | import QtQuick as Q Q.Item {}                                      | 1    |
        | An object after a comment's own break | import QtQuick /* c\n */ Item {}                                   | 2    |
        | An import on a pragma's line          | pragma ComponentBehavior: Bound import QtQuick\nItem {}            | 1    |
        | An import after a pragma of no value  | pragma Strict import QtQuick\nItem {}                              | 1    |
        | Two pragmas with nothing between      | pragma Strict pragma ComponentBehavior: Bound\nimport QtQuick\nItem {} | 1 |
        | A second `;`                          | import QtQuick;; Item {}                                           | 1    |

  Rule: A behavior is said in one pragma

    Scenario Outline: A second pragma <behavior> is refused, as <first> and then <second>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string made
          Component.onCompleted: {
            try {
              Qt.createQmlObject("pragma <behavior>: <first>\npragma <behavior>: <second>\nimport QtQuick\nItem {}", root)
              made = "made"
            } catch (error) {
              const said = error.qmlErrors[0]
              made = "line " + said.lineNumber + ": " + said.message
            }
          }
        }
        """
      Then the property "made" of "root" is "line 2: Multiple <what> pragmas found"

      Examples:
        | behavior                   | first            | second           | what                          |
        | ValueTypeBehavior          | Addressable      | Inaddressable    | value type behavior           |
        | ValueTypeBehavior          | Inaddressable    | Addressable      | value type behavior           |
        | ValueTypeBehavior          | Copy             | Addressable      | value type behavior           |
        | ValueTypeBehavior          | Addressable      | Copy             | value type behavior           |
        | ValueTypeBehavior          | Addressable      | Addressable      | value type behavior           |
        | ComponentBehavior          | Unbound          | Bound            | component behavior            |
        | FunctionSignatureBehavior  | Ignored          | Enforced         | function signature behavior   |
        | ListPropertyAssignBehavior | Append           | Replace          | list property assign behavior |
        | NativeMethodBehavior       | AcceptThisObject | RejectThisObject | native method behavior        |

    Scenario: Another pragma may be said twice
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int made: Qt.createQmlObject("pragma Strict\npragma Strict\npragma Translator: A\npragma Translator: B\nimport QtQuick\nItem { width: 3 }", root).width
        }
        """
      Then the property "made" of "root" is 3

  Rule: A version is one number or two, each below 255

    Scenario Outline: The version <version> is refused
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string made
          Component.onCompleted: {
            try {
              Qt.createQmlObject("import QtQuick <version>\nItem {}", root)
              made = "made"
            } catch (error) {
              made = "refused on line " + error.qmlErrors[0].lineNumber
            }
          }
        }
        """
      Then the property "made" of "root" is "refused on line 1"

      Examples:
        | version |
        | 2.15.1  |
        | 2.015   |
        | 02      |
        | .15     |
        | 0x2     |
        | 1e1     |
        | 2n      |
        | 2 2     |
        | 2,15    |
        | 2.255   |
        | 255     |
