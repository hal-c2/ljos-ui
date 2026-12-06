# Sources:
#   https://doc.qt.io/qt-6/qtquickcontrols-macos.html
#   https://doc.qt.io/qt-6/qtquickcontrols-styles.html
#   https://doc.qt.io/qt-6/qtquickcontrols-environment.html
#   https://doc.qt.io/qt-6/qtquickcontrols-configuration.html
#   https://developer.apple.com/design/human-interface-guidelines/buttons
#   https://developer.apple.com/design/human-interface-guidelines/toggles
#   https://developer.apple.com/design/human-interface-guidelines/sliders
#   https://developer.apple.com/design/human-interface-guidelines/steppers
#   https://developer.apple.com/design/human-interface-guidelines/text-fields
#   https://developer.apple.com/design/human-interface-guidelines/progress-indicators
#   https://developer.apple.com/design/human-interface-guidelines/color
#   https://developer.apple.com/design/human-interface-guidelines/dark-mode
#   https://developer.apple.com/design/human-interface-guidelines/focus-and-selection
#   https://developer.apple.com/design/human-interface-guidelines/motion
#   https://developer.apple.com/documentation/appkit/nscolor/controlaccentcolor
# Qt ships the macOS style only on macOS, so no Qt on the platforms the
# ledger runs on can be the oracle: the scenarios hold Ljós to Qt's
# documented behaviour (the supported set, the Fusion fallback, the ways
# to choose a style) and to the HIG's measures. The sizes are the regular
# control size. The controls Qt's style borrows from Fusion that Ljós
# draws itself are held to `Ljos.Controls.macOS`' measures; the ones it
# still borrows keep Fusion's, as fusion-more.feature and
# fusion-controls.feature measure them on qml6.

@ljos-only
Feature: The macOS style
  Qt's macOS style looks like the native controls of macOS and follows
  the system's light or dark appearance and its accent colour. It is
  not suited to customizing and has no API of its own. Some controls are
  not yet supported by it: BusyIndicator, DelayButton, PageIndicator,
  RangeSlider, Switch, TabBar and Tumbler come from the Fusion style.
  Ljós draws the style itself after Apple's Human Interface Guidelines,
  on every platform, and draws BusyIndicator, DelayButton, RangeSlider,
  Switch and TabBar as its own API does, so a file looks the same under
  either import; PageIndicator and Tumbler still come from Fusion. Ljós's
  own API has the same look as
  `Ljos.Controls.macOS`, with every control `Ljos.Controls` has and a
  `MacOSTheme` singleton of macOS's colour roles.

  Rule: The style is chosen as every style is

    Scenario: Importing the style's module gives its controls
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Button { objectName: "button"; text: "OK" }
        """
      Then the property "implicitHeight" of "button" is 21
      And the property "background.radius" of "button" is 6

    Scenario: The style is chosen by name when the application starts
      Given the application starts with the controls style "macOS"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Button { objectName: "button"; text: "OK" }
        """
      When 100 milliseconds pass
      Then the property "implicitHeight" of "button" is 21

    Scenario: The variable chooses the style
      Given the application starts with "QT_QUICK_CONTROLS_STYLE" set to "macOS"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Button { objectName: "button"; text: "OK" }
        """
      When 100 milliseconds pass
      Then the property "implicitHeight" of "button" is 21

    Scenario: The configuration file chooses the style
      Given the application starts with the controls configuration:
        """
        [Controls]
        Style=macOS
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Button { objectName: "button"; text: "OK" }
        """
      When 100 milliseconds pass
      Then the property "implicitHeight" of "button" is 21

    Scenario: The command line chooses the style
      Given the application starts with "-style macOS" on its command line
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Button { objectName: "button"; text: "OK" }
        """
      When 100 milliseconds pass
      Then the property "implicitHeight" of "button" is 21

  Rule: What Qt's style borrows, Ljós draws as its own API does

    Scenario Outline: The compat <control>'s <property> is <value>, as in Ljós's API
      # Qt's macOS style borrows these from Fusion; Ljós draws them as
      # `Ljos.Controls.macOS` does, so a file looks the same under either
      # import. The measures are the flat ones of Ljós's API.
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        <control> { objectName: "control"; <setup> }
        """
      Then the property "<property>" of "control" is <value>
      And the log has no warnings

      Examples:
        | control       | setup                                 | property                       | value |
        | Switch        | text: "On"                            | indicator.implicitWidth        | 38    |
        | Switch        | text: "On"                            | indicator.implicitHeight       | 22    |
        | Switch        | text: "On"                            | spacing                        | 6     |
        | TabBar        | TabButton { text: "One" }             | background.implicitHeight      | 22    |
        | TabBar        | TabButton { text: "One" }             | background.border.width        | 0.5   |
        | BusyIndicator | running: false                        | contentItem.size               | 32    |
        | BusyIndicator | running: false                        | implicitWidth                  | 40    |
        | DelayButton   | text: "Delay"                         | implicitWidth                  | 80    |
        | DelayButton   | text: "Delay"                         | implicitHeight                 | 21    |
        | RangeSlider   | first.value: 0.25; second.value: 0.75 | first.handle.implicitWidth     | 20    |
        | RangeSlider   | first.value: 0.25; second.value: 0.75 | implicitHeight                 | 28    |
        | RangeSlider   | first.value: 0.25; second.value: 0.75 | background.thickness           | 4     |

    Scenario: A compat tab in a tab bar draws its segment on the bar's strip
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        TabBar {
          objectName: "bar"
          currentIndex: 1
          TabButton { objectName: "first"; text: "One" }
          TabButton { objectName: "second"; text: "Two" }
        }
        """
      Then the property "implicitHeight" of "second" is 22
      And the property "background.accentFilled" of "second" is false
      And the property "leftPadding" of "second" is 10
      And the log has no warnings

  Rule: What the style does not support and Ljós does not draw comes from Fusion

    Scenario Outline: A <control> resolves
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Item { <control> { objectName: "control" } }
        """
      Then the property "visible" of "control" is true
      And the log has no warnings

      Examples:
        | control       |
        | PageIndicator |
        | Tumbler       |

  Rule: Controls have the HIG's regular size

    Scenario Outline: A <control>'s <property> is <value>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Item { width: 400; height: 300; <control> { objectName: "control"; <setup> } }
        """
      Then the property "<property>" of "control" is <value>

      Examples:
        | control     | setup                      | property                 | value |
        | Button      | text: "OK"                 | implicitHeight           | 21    |
        | Button      |                            | implicitWidth            | 64    |
        | Button      | text: "OK"                 | leftPadding              | 12    |
        | CheckBox    | text: "On"                 | indicator.implicitWidth  | 14    |
        | RadioButton | text: "On"                 | indicator.implicitWidth  | 14    |
        | TextField   |                            | implicitHeight           | 22    |
        | SpinBox     |                            | implicitHeight           | 22    |
        | Slider      |                            | handle.implicitWidth     | 20    |
        | ProgressBar | value: 0.5                 | background.implicitHeight | 6    |

  Rule: The default button takes the accent

    Scenario: A highlighted button is filled with the palette's accent
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Button {
          objectName: "button"; text: "OK"; highlighted: true
          palette.accent: "#ff2d55"
        }
        """
      Then the property "background.color" of "button" is "#ff2d55"

    Scenario: A plain button is not
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Button { objectName: "button"; text: "OK"; palette.accent: "#ff2d55" }
        """
      Then the property "background.color" of "button" is not "#ff2d55"

  Rule: Keyboard focus draws a ring outside the control

    Scenario: Tab shows the focus ring and leaves the plate's edge alone
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.macOS
        Item {
          width: 300; height: 200
          Button { objectName: "button"; text: "OK"; x: 20; y: 20 }
        }
        """
      When the user presses "Tab"
      Then the property "visualFocus" of "button" is true
      And the property "background.border.width" of "button" is 0.5

  Rule: Ljós's API has the same look

    Scenario: A primary button is the default push button
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Button { objectName: "button"; text: "OK"; primary: true }
        """
      Then the property "implicitHeight" of "button" is 21
      And the property "filled" of "button" is true

    Scenario Outline: Ljós's API has <control>
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Item { <control> { objectName: "control" } }
        """
      Then the log has no warnings

      Examples:
        | control     |
        | Switch      |
        | TabBar      |
        | RangeSlider |
        | DelayButton |
        | BusyIndicator |
        | SplitButton |
        | Card        |
        | EmptyState  |
        | Icon        |

    Scenario Outline: The theme follows the appearance
      Given the system setting "color scheme" is "<scheme>"
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Item { objectName: "root"; property color window: MacOSTheme.windowBackground }
        """
      Then the property "window" of "root" is "<colour>"

      Examples:
        | scheme | colour  |
        | light  | #ececec |
        | dark   | #323232 |

    Scenario: The accent is the system blue while the system names none
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Item { objectName: "root"; property color accent: MacOSTheme.accent }
        """
      Then the property "accent" of "root" is "#007aff"

    Scenario Outline: The accent follows the one the user picks
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Item { objectName: "root"; property color accent: MacOSTheme.accent }
        """
      When the system setting "accent color" changes to "#af52de"
      And the system setting "accent color" changes to <then>
      Then the property "accent" of "root" is "<read>"

      Examples:
        | then      | read    |
        | "#ff9500" | #ff9500 |
        | "none"    | #007aff |

    Scenario: An accent the app sets stays when the user picks another
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Item {
          objectName: "root"
          property color accent: MacOSTheme.accent
          Component.onCompleted: MacOSTheme.accent = "#ff2d55"
        }
        """
      When the system setting "accent color" changes to "#af52de"
      Then the property "accent" of "root" is "#ff2d55"

  Rule: Reduced motion moves nothing

    Scenario: A switch's knob is where it goes at once
      Given the system setting "reduced motion" is true
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls.macOS
        Item {
          width: 200; height: 100
          Switch { objectName: "toggle" }
        }
        """
      When the user presses the pointer at 19, 11
      And the user releases the pointer at 19, 11
      Then the property "checked" of "toggle" is true
      And the property "position" of "toggle" is 1
