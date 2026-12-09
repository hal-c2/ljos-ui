# Sources:
#   https://doc.qt.io/qt-6/qtquickcontrols-ios.html
#   https://doc.qt.io/qt-6/qtquickcontrols-styles.html#using-styles-in-qt-quick-controls
#   https://doc.qt.io/qt-6/qtquickcontrols-environment.html
#   https://doc.qt.io/qt-6/qtquickcontrols-configuration.html
#   https://developer.apple.com/design/human-interface-guidelines/toggles
#   https://developer.apple.com/design/human-interface-guidelines/sliders
#   https://developer.apple.com/design/human-interface-guidelines/buttons
#   https://developer.apple.com/design/human-interface-guidelines/lists-and-tables
#   https://developer.apple.com/design/human-interface-guidelines/accessibility
#   https://developer.apple.com/design/human-interface-guidelines/color
#   docs/research/native-styles.md
#   docs/DIALECT.md §4.16
# Qt ships the iOS style only on macOS and iOS, so there is no Qt on this
# platform to hold these scenarios to; Ljós has the style everywhere the
# `styles-ios` feature is built. The sizes are the guidelines' (44 points
# for anything touched, a 51 by 31 switch, a 28 point slider thumb), not
# measured from Qt.

@ljos-only
Feature: The iOS style
  `import QtQuick.Controls.iOS` gives the controls of Qt's iOS style,
  drawn as UIKit draws its own: a switch that is a UISwitch, a slider
  with a round thumb, a tab bar that is a segmented control, rows of an
  inset grouped list, alerts and sheets for dialogs and drawers. It
  follows the system's light or dark appearance, and its palette's text
  roles change its text, as the documentation says only they do. The
  documentation lists Tumbler as the one control the style does not
  have: a Tumbler there is Basic's. `import Ljos.Controls.iOS` gives the
  same look with the API of Ljós's own controls, so a file moves between
  Ljós's look and iOS's by its import alone.

  Rule: The style is chosen as any style is

    Scenario: Importing the style's module chooses it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.iOS
        Item {
          Switch { objectName: "toggle" }
        }
        """
      Then the property "indicator.width" of "toggle" is 51
      And the property "indicator.height" of "toggle" is 31

    Scenario: QT_QUICK_CONTROLS_STYLE chooses it by name
      Given the application starts with the controls style "iOS"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Item {
          Switch { objectName: "toggle" }
        }
        """
      When 100 milliseconds pass
      Then the property "indicator.width" of "toggle" is 51

    Scenario: The configuration file chooses it
      Given the application starts with the controls configuration:
        """
        [Controls]
        Style=iOS
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Item {
          Switch { objectName: "toggle" }
        }
        """
      When 100 milliseconds pass
      Then the property "indicator.width" of "toggle" is 51

  Rule: The sizes are the guidelines'

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.iOS
        Column {
          Button { objectName: "button"; text: "Save" }
          RoundButton { objectName: "round"; text: "+" }
          Switch { objectName: "toggle" }
          Slider { objectName: "slider"; width: 200 }
          RadioButton { objectName: "radio"; text: "Small" }
          CheckBox { objectName: "check"; text: "Bold" }
          ItemDelegate { objectName: "row"; text: "Wi-Fi"; width: 320 }
          TextField { objectName: "field" }
          SpinBox { objectName: "stepper" }
        }
        """

    Scenario Outline: Anything touched is at least 44 points tall
      Then the property "implicitHeight" of "<control>" is at least 44

      Examples:
        | control |
        | button  |
        | round   |
        | toggle  |
        | slider  |
        | radio   |
        | check   |
        | row     |
        | stepper |

    Scenario: A grouped row is 44 points tall
      Then the property "implicitHeight" of "row" is 44

    Scenario: The slider's thumb is a 28 point circle
      Then the property "handle.width" of "slider" is 28
      And the property "handle.height" of "slider" is 28

    Scenario: A radio button and a check box are 22 point circles
      Then the property "indicator.width" of "radio" is 22
      And the property "indicator.width" of "check" is 22
      And the property "indicator.radius" of "check" is 11

  Rule: The palette's text roles change the text

    Scenario: A button's text takes the palette's button text
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.iOS
        Button {
          objectName: "button"
          text: "Save"
          flat: true
          palette.buttonText: "#ff2d55"
        }
        """
      Then the property "contentItem.color" of "button" is "#ff2d55"

    Scenario: A label takes the palette's window text
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.iOS
        Label {
          objectName: "label"
          text: "Font size"
          palette.windowText: "#5856d6"
        }
        """
      Then the property "color" of "label" is "#5856d6"

  Rule: It follows the system's appearance

    Scenario: A light page is the grouped background
      Given the system setting "color scheme" is "light"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.iOS
        Page { objectName: "page"; width: 320; height: 480 }
        """
      Then the property "background.color" of "page" is "#f2f2f7"

    Scenario: A dark page is black
      Given the system setting "color scheme" is "dark"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.iOS
        Page { objectName: "page"; width: 320; height: 480 }
        """
      Then the property "background.color" of "page" is "#000000"

  Rule: Tumbler is Basic's

    Scenario: A Tumbler of the iOS style is Basic's
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.iOS
        Tumbler { objectName: "tumbler"; model: 5 }
        """
      Then the property "implicitWidth" of "tumbler" is 60
      And the property "implicitHeight" of "tumbler" is 200

  Rule: Ljos.Controls.iOS has Ljós's controls

    Scenario Outline: Every name of Ljos.Controls is in Ljos.Controls.iOS
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.iOS
        Item {
          <name> { objectName: "it" }
        }
        """
      Then the property "objectName" of "it" is "it"

      Examples:
        | name              |
        | ApplicationWindow |
        | BusyIndicator     |
        | Button            |
        | Card              |
        | CheckBox          |
        | ComboBox          |
        | Control           |
        | DayOfWeekRow      |
        | DelayButton       |
        | Dialog            |
        | DialogButtonBox   |
        | EmptyState        |
        | Frame             |
        | GroupBox          |
        | Icon              |
        | ItemDelegate      |
        | Label             |
        | Menu              |
        | MenuBar           |
        | MenuBarItem       |
        | MenuItem          |
        | MenuSeparator     |
        | MonthGrid         |
        | Page              |
        | Pane              |
        | Popover           |
        | Popup             |
        | ProgressBar       |
        | RadioButton       |
        | RangeSlider       |
        | RoundButton       |
        | ScrollBar         |
        | ScrollView        |
        | Slider            |
        | SpinBox           |
        | SplitButton       |
        | SplitView         |
        | SwipeView         |
        | Switch            |
        | TabBar            |
        | TabButton         |
        | TextArea          |
        | TextField         |
        | ToolBar           |
        | ToolButton        |
        | ToolTip           |
        | WeekNumberColumn  |

    Scenario: A primary button is filled, as in Ljos.Controls
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.iOS
        Column {
          Button { objectName: "save"; text: "Save"; primary: true }
          Button { objectName: "plain"; text: "More" }
        }
        """
      Then the property "filled" of "save" is true
      And the property "filled" of "plain" is false

    Scenario: The style's settings are a typed singleton
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.iOS
        Item {
          objectName: "probe"
          property int row: IOSTheme.rowHeight
          property int target: IOSTheme.minimumTarget
          property int body: IOSTheme.fontSize
        }
        """
      Then the property "row" of "probe" is 44
      And the property "target" of "probe" is 44
      And the property "body" of "probe" is 17

    Scenario: An app's tint reaches the controls
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.iOS
        Item {
          objectName: "probe"
          Component.onCompleted: IOSTheme.tint = "#ff9500"
          property color tint: IOSTheme.tint
        }
        """
      Then the property "tint" of "probe" is "#ff9500"

  Rule: A switch's label comes first and the switch after it

    # HIG "Toggles": a labelled switch sits at the end of its row, after
    # the text, as a Settings row draws it; mirrored, the two swap. A
    # 200-point Ljos.Controls.iOS switch pads 4, so its 51-point switch
    # starts at 145 and, mirrored, its label after the switch and an
    # 8-point gap at 59; the compat style pads 6 with a 10-point gap.

    Scenario Outline: A <module> switch puts its label first, <direction>
      Given the QML:
        """qml
        import QtQuick
        import <module>
        Switch {
          objectName: "toggle"; text: "Wi-Fi"; width: 200
          LayoutMirroring.enabled: <mirrored>
        }
        """
      Then the property "indicator.x" of "toggle" is <switch>
      And the property "x" of "label" is <label>

      Examples:
        | module                | direction     | mirrored | switch | label |
        | Ljos.Controls.iOS     | left to right | false    | 145    | 0     |
        | Ljos.Controls.iOS     | right to left | true     | 4      | 59    |
        | QtQuick.Controls.iOS  | left to right | false    | 143    | 0     |
        | QtQuick.Controls.iOS  | right to left | true     | 6      | 61    |
