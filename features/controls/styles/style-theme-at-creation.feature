# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/1370
#   https://github.com/hal-c2/ljos-ui/issues/1371
#   docs/DIALECT.md §4.16 (Material's attached scheme)
#   crates/ljos_styles/qml/Ljos/Controls/*/ (each style's theme singleton)

Feature: A style's control reads its theme however it is made
  Every control of a style reads the style's theme while it is made: the
  theme singleton of a style written in Ljós's API (MaterialTheme,
  FluentTheme, IOSTheme, MacOSTheme, WindowsTheme), the attached
  `Material` scheme, or the attached style objects of Qt's API. A control
  a Repeater makes, and one whose file sets a member of its font, reads
  them as a plain child does: no binding of the style's own runs while
  the theme is still missing.

  @ljos-only
  Rule: Ljós's styles' controls read their theme in a Repeater and with a font member set

    Scenario Outline: A Repeater makes <control>s of Ljos.Controls.<style>
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        import Ljos.Controls.<style> as S
        Item {
          width: 300; height: 120
          Row {
            Repeater {
              model: 2
              S.<control> { objectName: "c" + index; text: "x" }
            }
          }
        }
        """
      When 100 milliseconds pass
      Then the log has no warnings
      And the property "text" of "c1" is "x"

      Examples:
        | style    | control   |
        | Material | TabButton |
        | Material | Label     |
        | Material | Button    |
        | Material | TextField |
        | Fluent   | TabButton |
        | Fluent   | Label     |
        | Fluent   | Button    |
        | Fluent   | TextField |
        | iOS      | TabButton |
        | iOS      | Label     |
        | iOS      | Button    |
        | iOS      | TextField |
        | macOS    | TabButton |
        | macOS    | Label     |
        | macOS    | Button    |
        | macOS    | TextField |
        | Windows  | TabButton |
        | Windows  | Label     |
        | Windows  | Button    |
        | Windows  | TextField |

    Scenario Outline: A <control> of Ljos.Controls.<style> whose file sets <member> keeps it
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.<style> as S
        Item {
          width: 300; height: 120
          S.<control> { objectName: "c"; text: "big"; <member>: <value> }
        }
        """
      When 100 milliseconds pass
      Then the log has no warnings
      And the property "<member>" of "c" is <value>

      Examples:
        | style    | control   | member         | value |
        | Material | Label     | font.pixelSize | 20    |
        | Material | Label     | font.weight    | 700   |
        | Material | Button    | font.pixelSize | 20    |
        | Material | TextField | font.pixelSize | 20    |
        | Material | TabButton | font.pixelSize | 20    |
        | Fluent   | Label     | font.pixelSize | 20    |
        | Fluent   | TabButton | font.pixelSize | 20    |
        | Fluent   | TextField | font.pixelSize | 20    |
        | iOS      | Label     | font.pixelSize | 20    |
        | iOS      | Button    | font.pixelSize | 20    |
        | macOS    | Label     | font.pixelSize | 20    |
        | macOS    | Button    | font.pixelSize | 20    |
        | Windows  | Label     | font.pixelSize | 20    |
        | Windows  | Button    | font.pixelSize | 20    |

    Scenario: A Material label's font group keeps what its file sets
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material as M
        Item {
          width: 300; height: 120
          M.Label { objectName: "c"; text: "big"; font { pixelSize: 20; weight: 700 } }
        }
        """
      When 100 milliseconds pass
      Then the log has no warnings
      And the property "font.pixelSize" of "c" is 20
      And the property "font.weight" of "c" is 700

    Scenario: A Repeater's Material label whose file sets its font
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        import Ljos.Controls.Material as M
        Column {
          Repeater {
            model: 2
            M.Label { objectName: "c" + index; text: "x"; font.pixelSize: 20 }
          }
        }
        """
      When 100 milliseconds pass
      Then the log has no warnings
      And the property "font.pixelSize" of "c1" is 20

  Rule: Qt's styles' controls read their attached style in a Repeater and with a font member set

    Scenario Outline: A Repeater makes <control>s of QtQuick.Controls.<style>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.<style>
        Item {
          width: 300; height: 120
          Row {
            Repeater {
              model: 2
              <control> { objectName: "c" + index; text: "x"; font.pixelSize: 20 }
            }
          }
        }
        """
      When 100 milliseconds pass
      Then the log has no warnings
      And the property "font.pixelSize" of "c1" is 20

      Examples:
        | style     | control   |
        | Material  | TabButton |
        | Material  | Label     |
        | Universal | TabButton |
        | Universal | Label     |
        | Fusion    | TabButton |
        | Fusion    | Label     |
