# Sources:
#   https://doc.qt.io/qt-6/qt.html#WindowType-enum
#   https://doc.qt.io/qt-6/qml-qtquick-window.html#flags-prop
#   https://developer.apple.com/design/human-interface-guidelines/windows (a settings window has no minimize or zoom button)
#   https://github.com/hal-c2/ljos-ui/issues/1354
# Which buttons a title bar shows cannot be read back from QML, in Qt or in
# Ljós, and qml6 offscreen has no title bar: the scenarios say what the
# window system is asked for, so they run on Ljós only. A window system
# that cannot leave a button out (Wayland, X11) keeps it.

@ljos-only
Feature: A window's flags say which buttons its title bar has
  A window keeps the platform's buttons (minimize, maximize and close)
  unless its flags have `Qt.CustomizeWindowHint`. With it, the title bar
  has only the buttons its flags ask for: `Qt.WindowMinimizeButtonHint`,
  `Qt.WindowMaximizeButtonHint` (both with `Qt.WindowMinMaxButtonsHint`)
  and `Qt.WindowCloseButtonHint`. On a Mac maximize is the zoom button.

  @api-QtQuick.Window.flags
  Scenario: A plain window has every button
    Given the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
      }
      """
    Then the window system is asked for the title bar buttons "minimize, maximize, close" on "w"

  @api-QtQuick.Window.flags
  Scenario: Button hints without customizing leave the platform's buttons
    Given the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        flags: Qt.Window | Qt.WindowCloseButtonHint
      }
      """
    Then the window system is asked for the title bar buttons "minimize, maximize, close" on "w"

  @api-QtQuick.Window.flags
  Scenario Outline: A customized title bar has only the buttons its flags ask for
    Given the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        flags: Qt.Window | Qt.CustomizeWindowHint | Qt.WindowTitleHint | <hints>
      }
      """
    Then the window system is asked for the title bar buttons "<buttons>" on "w"

    Examples:
      | hints                                                     | buttons                   |
      | Qt.WindowCloseButtonHint                                  | close                     |
      | Qt.WindowMinimizeButtonHint                               | minimize                  |
      | Qt.WindowMaximizeButtonHint                               | maximize                  |
      | Qt.WindowMinMaxButtonsHint                                | minimize, maximize        |
      | Qt.WindowMinimizeButtonHint \| Qt.WindowCloseButtonHint   | minimize, close           |
      | Qt.WindowMinMaxButtonsHint \| Qt.WindowCloseButtonHint    | minimize, maximize, close |
      | 0                                                         | none                      |

  @api-QtQuick.Window.flags
  Scenario: Flags written while the window is up change its buttons
    Given the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        visible: true
      }
      """
    When the property "flags" of "w" is set to 167776257
    Then the window system is asked for the title bar buttons "close" on "w"

  @api-QtQuick.Window.flags
  Scenario: Flags set back to a plain window while it is up give back every button
    Given the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        visible: true
        flags: Qt.Window | Qt.CustomizeWindowHint | Qt.WindowTitleHint | Qt.WindowCloseButtonHint
      }
      """
    When the property "flags" of "w" is set to 1
    Then the window system is asked for the title bar buttons "minimize, maximize, close" on "w"
