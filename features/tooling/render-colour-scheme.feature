# Sources:
#   https://doc.qt.io/qt-6/qstylehints.html#colorScheme-prop
#   docs/DIALECT.md §4.3.1 (`App.hints.colorScheme` and `ColorScheme`)
#   https://github.com/hal-c2/ljos-ui/issues/1180
# `ljos render` is Ljós's own tool: Qt's launcher has no such option. A system in dark mode says
# so before the program starts, so the root is made, and completes, already in the dark scheme.

@ljos-only @headless
Feature: ljos render pictures a program in the colour scheme it is asked for
  `ljos render --color-scheme dark` pictures a program as a system in dark
  mode shows it, and `--color-scheme light` as one in light mode: the
  scheme is the system's before the program starts, so what the root
  reads of it when it completes is already that scheme, and no binding
  has to follow a change.

  Background:
    Given the file "Main.ljos":
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Rectangle {
        id: root
        width: 100; height: 100
        property bool darkAtStart: false
        fill: App.hints.colorScheme === ColorScheme.Dark ? "#000000" : "#ffffff"
        Component.onCompleted: darkAtStart = App.hints.colorScheme === ColorScheme.Dark
        Rectangle {
          x: 50; y: 50; width: 50; height: 50
          fill: root.darkAtStart ? "#000000" : "#ffffff"
        }
      }
      """

  Scenario Outline: Rendered in the <scheme> scheme, the program reads <scheme> from its start
    When the author runs "ljos render . --entry Main.ljos --size 100x100 --settle 0 --color-scheme <scheme> --out shot.png"
    Then the pixel at 5, 5 of the picture "shot.png" is "<colour>"
    And the pixel at 75, 75 of the picture "shot.png" is "<colour>"

    Examples:
      | scheme | colour  |
      | dark   | #000000 |
      | light  | #ffffff |

  Scenario: A colour scheme that is neither dark nor light is refused
    When the author runs "ljos render . --entry Main.ljos --size 100x100 --settle 0 --color-scheme blue --out shot.png"
    Then the command exits with status 2
    And the command's output mentions "[possible values: dark, light]"
