# Sources:
#   https://doc.qt.io/qt-6/qtquickcontrols-windows.html
#   https://doc.qt.io/qt-6/qtquickcontrols-styles.html
#   https://doc.qt.io/qt-6/qtquickcontrols-environment.html
#   https://doc.qt.io/qt-6/qtquickcontrols-configuration.html
#   https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout
#   https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-fonts
#   docs/research/native-styles.md
#   docs/DIALECT.md (§4.16 the controls)
# Qt ships the Windows style only on Windows, so nothing here can be held
# to qml6 on Linux; Ljós draws the style everywhere. Nothing here runs
# yet: the style is written, its registration is not.

@backlog
Feature: The Windows style
  `import QtQuick.Controls.Windows` gives the controls of Qt's Windows
  style: the classic look of Windows' own common controls, square, with
  1-pixel edges, sized as Microsoft's guidelines size them at 96 dpi. It
  follows the light or dark scheme the system has and has no API of its
  own: no attached properties, no variables, no settings in the
  configuration file. Qt's Windows style does not support BusyIndicator,
  PageIndicator, TabBar or Tumbler; those are Fusion's. The style can be
  chosen as any built-in one is: by its import, by
  QT_QUICK_CONTROLS_STYLE, or by the configuration file.
  `import Ljos.Controls.Windows` is the same look with Ljós's own API: it
  has every control `Ljos.Controls` has, under the same names and with
  the same members, so a file moves between the two by its import alone.

  Rule: The style is chosen as every built-in style is

    Scenario: A program that imports the style has it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Windows
        Button { objectName: "button"; text: "OK" }
        """
      When 100 milliseconds pass
      Then the property "implicitWidth" of "button" is 75
      And the property "implicitHeight" of "button" is 23

    Scenario Outline: The style chosen by <how>
      Given <choice>
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Button { objectName: "button"; text: "OK" }
        """
      When 100 milliseconds pass
      Then the property "implicitWidth" of "button" is 75
      And the property "implicitHeight" of "button" is 23

      Examples:
        | how              | choice                                                                  |
        | name             | the application starts with the controls style "Windows"                |
        | the variable     | the application starts with "QT_QUICK_CONTROLS_STYLE" set to "Windows"  |
        | the command line | the application starts with "-style Windows" on its command line        |

    Scenario: The style chosen by the configuration file
      Given the application starts with the controls configuration:
        """
        [Controls]
        Style=Windows
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Button { objectName: "button"; text: "OK" }
        """
      When 100 milliseconds pass
      Then the property "implicitHeight" of "button" is 23

  Rule: The controls the style lacks are Fusion's

    # Fusion's busy indicator draws a 28-pixel ring; Basic's is larger.
    Scenario: A busy indicator of the Windows style is Fusion's
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Windows
        BusyIndicator { objectName: "busy" }
        """
      When 100 milliseconds pass
      Then the property "contentItem.implicitWidth" of "busy" is 28
      And the log has no warnings

    Scenario: A tab bar of the Windows style holds its tabs as Fusion's does
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Windows
        TabBar {
          objectName: "tabs"
          TabButton { text: "General" }
          TabButton { text: "Sharing" }
        }
        """
      When 100 milliseconds pass
      Then the property "count" of "tabs" is 2
      And the log has no warnings

  Rule: The controls have the sizes Microsoft's guidelines give at 96 dpi

    Scenario Outline: <control> is <size> pixels <dimension>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Windows
        Item {
          width: 400; height: 300
          <control> { objectName: "control" }
        }
        """
      When 100 milliseconds pass
      Then the property "<property>" of "control" is <size>

      Examples:
        | control     | property                 | dimension | size |
        | Button      | implicitWidth            | wide      | 75   |
        | Button      | implicitHeight           | high      | 23   |
        | TextField   | implicitHeight           | high      | 23   |
        | ComboBox    | implicitHeight           | high      | 23   |
        | SpinBox     | implicitHeight           | high      | 23   |
        | ProgressBar | implicitHeight           | high      | 15   |
        | Slider      | implicitHeight           | high      | 24   |
        | CheckBox    | indicator.implicitWidth  | wide      | 13   |
        | RadioButton | indicator.implicitHeight | high      | 13   |
        | ScrollBar   | implicitWidth            | wide      | 17   |

    Scenario: The style's text is 9 points, 12 pixels
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Windows
        Label { objectName: "label"; text: "Font size" }
        """
      When 100 milliseconds pass
      Then the property "font.pixelSize" of "label" is 12

    Scenario: Corners are square
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Windows
        TextField { objectName: "field" }
        """
      When 100 milliseconds pass
      Then the property "background.radius" of "field" is 0

  Rule: The style follows the system's scheme

    Scenario: A dark system gives a dark window
      Given the system setting "color scheme" is "dark"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Windows
        Pane {
          objectName: "pane"
          property bool darkGround: background.color.hslLightness < 0.5
        }
        """
      When 100 milliseconds pass
      Then the property "darkGround" of "pane" is true

  Rule: Ljos.Controls.Windows is the same look with Ljós's API

    @ljos-only
    Scenario: A file finds Ljos.Controls' controls under the same names
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Windows
        Column {
          Button { objectName: "save"; text: "Save"; primary: true }
          Button { objectName: "more"; text: "More"; chevron: true }
          SplitButton { objectName: "split"; text: "Send" }
          Card { objectName: "card" }
          Popover { objectName: "pop" }
          EmptyState { objectName: "empty" }
          BusyIndicator { objectName: "busy" }
          TabBar { objectName: "tabs"; TabButton { text: "One" } }
        }
        """
      When 100 milliseconds pass
      Then the property "implicitHeight" of "save" is 23
      And the property "primary" of "save" is true
      And the property "chevron" of "more" is true
      And the property "visible" of "pop" is false
      And the property "count" of "tabs" is 1
      And the log has no warnings

    @ljos-only
    Scenario Outline: A file moves from Ljos.Controls by its import: <name>
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Windows
        Item { <name> { objectName: "control" } }
        """
      When 100 milliseconds pass
      Then the log has no warnings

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

    @ljos-only
    Scenario: A primary button is the default button, with a doubled edge
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Windows
        Button { objectName: "save"; text: "Save"; primary: true }
        """
      When 100 milliseconds pass
      Then the property "background.isDefault" of "save" is true

    @ljos-only
    Scenario: A subtle button is flat until the pointer is over it
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Windows
        Button { objectName: "find"; text: "Find"; subtle: true }
        """
      When 100 milliseconds pass
      Then the property "background.flat" of "find" is true

    @ljos-only
    Scenario: With reduced motion an indeterminate bar does not move
      Given the system setting "reduced motion" is true
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Windows
        Item {
          objectName: "root"
          property string first
          property string seen
          ProgressBar { id: bar; width: 200; indeterminate: true }
          function place() { return bar.contentItem.children.map(c => c.x).join(",") }
          function look() { if (first === "") first = place(); else seen = place() === first ? "still" : "moved" }
        }
        """
      When the method "look" of "root" is called
      And 500 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "still"
