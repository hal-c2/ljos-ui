# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-imports.html
#   https://doc.qt.io/qt-6/qtqml-syntax-directoryimports.html
#   https://doc.qt.io/qt-6/qtqml-modules-qmldir.html
#   https://doc.qt.io/qt-6/qtquickcontrols-styles.html
#   docs/DIALECT.md (§4.24: where a name is looked for)
#   https://github.com/hal-c2/ljos-ui/issues/1726
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: The type a name means when more than one import has it
  A file may import two directories or modules that both have a type of
  one name. Qt asks first the imports that have the type themselves, from
  the last written to the first. Then it asks those that only bring it
  from another module, as `QtQuick.Controls` brings its style's types and
  `QtQuick` brings `QtQml`'s. The files beside the document come last.

  Background:
    Given the file "kit/Button.qml":
      """qml
      import QtQuick as Q
      Q.Item {
        property bool fromKit: true
        enum Tone { Plain, Loud }
      }
      """
    And the file "kit/Rectangle.qml":
      """qml
      import QtQuick as Q
      Q.Item { property bool fromKit: true }
      """
    And the file "kit/Timer.qml":
      """qml
      import QtQuick as Q
      Q.Item { property bool fromKit: true }
      """
    And the file "kit/ListModel.qml":
      """qml
      import QtQuick as Q
      Q.Item { property bool fromKit: true }
      """
    And the file "Look/qmldir":
      """
      module Look
      Button 1.0 Button.qml
      Timer 1.0 Button.qml
      """
    And the file "Look/Button.qml":
      """qml
      import QtQuick as Q
      Q.Item { property bool fromKit: true }
      """

  @qt-parity
  Rule: The last of the imports that have the type themselves is asked first

    Scenario Outline: "import <first>" and then "import <second>" for a <type>
      Given the QML:
        """qml
        import QtQuick as Q
        import <first>
        import <second>
        Q.Item {
          objectName: "root"
          property bool fromKit: "fromKit" in made
          <type> { id: made }
        }
        """
      Then the property "fromKit" of "root" is <kit>

      Examples:
        | first                   | second                  | type      | kit   |
        | QtQuick                 | "kit"                   | Rectangle | true  |
        | "kit"                   | QtQuick                 | Rectangle | false |
        | "kit"                   | QtQuick 2.15            | Rectangle | false |
        | QtQuick.Controls.Basic  | "kit"                   | Button    | true  |
        | "kit"                   | QtQuick.Controls.Basic  | Button    | false |
        | QtQuick.Controls.Fusion | Look                    | Button    | true  |
        | Look                    | QtQuick.Controls.Fusion | Button    | false |
        | QtQuick.Templates       | Look 1.0                | Button    | true  |
        | Look 1.0                | QtQuick.Templates       | Button    | false |
        | QtQml                   | "kit"                   | Timer     | true  |
        | "kit"                   | QtQml                   | Timer     | false |
        | QtQml.Models            | "kit"                   | ListModel | true  |
        | "kit"                   | QtQml.Models            | ListModel | false |

    Scenario: An import written twice is asked where it is written last
      Given the QML:
        """qml
        import QtQuick
        import "kit"
        import QtQuick
        Item {
          objectName: "root"
          property bool fromKit: "fromKit" in made
          Rectangle { id: made }
        }
        """
      Then the property "fromKit" of "root" is false

  @qt-parity
  Rule: An import that only brings the type gives way to one that has it, in either order

    Scenario Outline: "import <first>" and then "import <second>" for a <type>
      Given the QML:
        """qml
        import QtQuick as Q
        import <first>
        import <second>
        Q.Item {
          objectName: "root"
          property bool fromKit: "fromKit" in made
          <type> { id: made }
        }
        """
      Then the property "fromKit" of "root" is true

      Examples:
        | first                 | second                | type      |
        | QtQuick.Controls      | "kit"                 | Button    |
        | "kit"                 | QtQuick.Controls      | Button    |
        | "kit"                 | QtQuick.Controls 2.15 | Button    |
        | QtQuick.Controls      | Look                  | Button    |
        | Look                  | QtQuick.Controls      | Button    |
        | Look 1.0              | QtQuick.Controls 2.15 | Button    |
        | QtQuick               | "kit"                 | Timer     |
        | "kit"                 | QtQuick               | Timer     |
        | Look                  | QtQuick 2.15          | Timer     |
        | "kit"                 | QtQuick               | ListModel |
        | "kit"                 | QtQml                 | ListModel |
        | "kit"                 | QtQuick.Window        | Rectangle |

    # A template has no background: the style gives it.
    Scenario Outline: The controls of no named style give way to their templates, "import <first>" first
      Given the QML:
        """qml
        import QtQuick
        import <first>
        import <second>
        Item {
          objectName: "root"
          property bool bare: button.background === null
          Button { id: button }
        }
        """
      Then the property "bare" of "root" is true

      Examples:
        | first             | second            |
        | QtQuick.Controls  | QtQuick.Templates |
        | QtQuick.Templates | QtQuick.Controls  |

    Scenario: A name's enum and a property's type are found as an object's type is
      Given the QML:
        """qml
        import QtQuick
        import "kit"
        import QtQuick.Controls
        Item {
          objectName: "root"
          property int loud: Button.Loud
          property Button held: made
          property bool holds: held === made
          Button { id: made }
        }
        """
      Then the property "loud" of "root" is 1
      And the property "holds" of "root" is true

  @qt-parity
  Rule: Within one name for several imports the order is the same

    Scenario Outline: "import <first> as K" and then "import <second> as K" for a K.<type>
      Given the QML:
        """qml
        import QtQuick
        import <first> as K
        import <second> as K
        Item {
          objectName: "root"
          property bool fromKit: "fromKit" in made
          K.<type> { id: made }
        }
        """
      Then the property "fromKit" of "root" is <kit>

      Examples:
        | first            | second           | type      | kit   |
        | QtQuick.Controls | "kit"            | Button    | true  |
        | "kit"            | QtQuick.Controls | Button    | true  |
        | "kit"            | QtQuick          | Timer     | true  |
        | QtQuick          | "kit"            | Rectangle | true  |
        | "kit"            | QtQuick          | Rectangle | false |

    Scenario: An import with a name is not asked for a type without it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        import "kit" as K
        Item {
          objectName: "root"
          property bool fromKit: "fromKit" in made
          Button { id: made }
        }
        """
      Then the property "fromKit" of "root" is false

  @qt-parity
  Rule: The files beside the document are asked last

    Scenario Outline: A Button beside a file that imports <module>
      Given the file "Button.qml":
        """qml
        import QtQuick as Q
        Q.Item { property bool fromKit: true }
        """
      And the QML:
        """qml
        import QtQuick
        import <module>
        Item {
          objectName: "root"
          property bool beside: "fromKit" in made
          Button { id: made }
        }
        """
      Then the property "beside" of "root" is <beside>

      Examples:
        | module                 | beside |
        | QtQuick.Controls       | false  |
        | QtQuick.Controls.Basic | false  |
        | QtQuick.Layouts        | true   |

  # A file in Ljós's API finds a type in its last import that has it, however the import has it.
  @ljos-only
  Rule: A lowered file has the types Qt gives the file it is made from

    Scenario Outline: "import <first>" and then "import <second>" for a <type>, lowered as it loads
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        import <first>
        import <second>
        Item {
          objectName: "root"
          property bool fromKit: "fromKit" in made
          <type> { id: made }
        }
        """
      Then the property "fromKit" of "root" is <kit>

      Examples:
        | first                  | second                 | type      | kit   |
        | QtQuick.Controls       | "kit"                  | Button    | true  |
        | "kit"                  | QtQuick.Controls       | Button    | true  |
        | "kit"                  | QtQuick.Controls.Basic | Button    | false |
        | QtQuick.Window         | "kit"                  | Timer     | true  |
        | "kit"                  | QtQuick.Window         | Timer     | true  |
        | "kit"                  | QtQuick.Window         | Rectangle | true  |
        | "kit"                  | QtQuick                | Rectangle | false |

    @headless
    Scenario: A directory imported after the controls keeps its place
      Given the file "app/parts/Button.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import "parts"
        Item { Button { } }
        """
      When the author runs "ljos migrate --write --style Basic app"
      Then the file "app/Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Basic
        import "parts"
        Item { Button { } }
        """

    @headless
    Scenario Outline: A file whose <type> would be Ljós's once migrated is kept
      Given the file "app/parts/<type>.qml":
        """qml
        import QtQuick as Q
        Q.Item { }
        """
      And the file "app/Main.qml":
        """qml
        import QtQuick as Q
        import "parts"
        import <module>
        Q.Item { <type> { } }
        """
      When the author runs "ljos migrate --write --style Basic app"
      Then the command's output mentions "kept app/Main.qml:4:10: `<type>` is a file of the project, and <ljos>, which the lowered file imports, has a `<type>` that would be found first"
      And the file "app/Main.qml" mentions "import <module>"

      Examples:
        | module                | type   | ljos                |
        | QtQuick.Controls      | Button | Ljos.Controls.Basic |
        | QtQuick.Controls 2.15 | Button | Ljos.Controls.Basic |
        | QtQuick               | Timer  | Ljos.Core           |
