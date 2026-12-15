# Sources:
#   https://doc.qt.io/qt-6/qtquickcontrols-universal.html
#   docs/DIALECT.md §4.16 (a file changes look by its import alone)
#   https://github.com/hal-c2/ljos-ui/issues/1260 (one Appearance, each look an adapter)
#   https://github.com/hal-c2/ljos-ui/issues/1242 (Ljós has no Universal style)
# The colours are Qt's Universal style's: black on white in the light
# theme, white on black in the dark one, and Cobalt (#3e65ff) for accent.
# Ljos.Controls.Universal has no Qt counterpart: `@ljos-only`.
@ljos-only
Feature: The Universal style in Ljós's API
  Ljos.Controls.Universal is Qt's Universal look in Ljós's own API: every
  name Ljos.Controls has, drawn by Qt's Universal files where the style
  has one and by Basic's where it has none. What an app asks of a
  subtree is said with Appearance, as in every look, and the look draws
  it: dark is Universal's dark theme, the accent its accent, the surface
  its background and the colour on it its foreground.

  Rule: Ljos.Controls.Universal has every name Ljos.Controls has

    Scenario Outline: Ljos.Controls.Universal has a <name>, as Ljos.Controls has
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Universal
        Item { <name> { objectName: "c" } }
        """
      Then the property "objectName" of "c" is "c"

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

    Scenario: A Universal tab button takes an icon by name, as Ljos.Controls' does
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Universal
        TabBar { TabButton { objectName: "t"; text: "Files"; iconName: "folder" } }
        """
      Then the property "iconName" of "t" is "folder"

  Rule: Universal draws the Appearance it is in

    Scenario: A dark pane in a light window draws what is in it dark
      Given the system setting "color scheme" is "light"
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Universal
        Item {
          Label { objectName: "outside"; text: "Ag" }
          Pane {
            objectName: "pane"
            Appearance.dark: true
            Label { objectName: "inside"; text: "Ag" }
          }
        }
        """
      Then the property "color" of "outside" is "#000000"
      And the property "color" of "inside" is "#ffffff"
      And the property "background.color" of "pane" is "#000000"

    Scenario: An appearance an item changes reaches what is in it
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Universal
        Item {
          id: root
          objectName: "root"
          property bool night: false
          Pane {
            Appearance.dark: root.night
            Pane { Label { objectName: "inside"; text: "Ag" } }
          }
        }
        """
      Then the property "color" of "inside" is "#000000"
      When the property "night" of "root" is set to true
      Then the property "color" of "inside" is "#ffffff"

    Scenario: The accent, surface and colour on it an item sets are Universal's
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Universal
        Pane {
          Appearance.accent: "#e51400"
          Appearance.surface: "#202020"
          Appearance.onSurface: "#f0f0f0"
          Item {
            objectName: "inside"
            property unknown accent: Universal.accent
            property unknown background: Universal.background
            property unknown foreground: Universal.foreground
          }
        }
        """
      Then the property "accent" of "inside" is "#e51400"
      And the property "background" of "inside" is "#202020"
      And the property "foreground" of "inside" is "#f0f0f0"

    Scenario: Universal's theme colours follow the appearance they are in
      Given the system setting "color scheme" is "light"
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Universal
        Item {
          Item { objectName: "outside"; property color alt: Universal.altHighColor }
          Item {
            Appearance.dark: true
            Item { objectName: "inside"; property color alt: Universal.altHighColor }
          }
        }
        """
      Then the property "alt" of "outside" is "#ffffff"
      And the property "alt" of "inside" is "#000000"

    Scenario: A Universal window follows the platform's colour scheme
      Given the system setting "color scheme" is "light"
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Universal
        ApplicationWindow {
          objectName: "window"
          Label { objectName: "label"; text: "Ag" }
        }
        """
      When the system setting "color scheme" changes to "dark"
      Then the property "color" of "window" is "#000000"
      And the property "color" of "label" is "#ffffff"

  Rule: Qt's Universal style is as Qt draws it

    Scenario: Qt's Universal style stays light where no item sets its theme
      Given the system setting "color scheme" is "dark"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Universal
        Item { Label { objectName: "label"; text: "Ag" } }
        """
      Then the property "color" of "label" is "#000000"

  # `ljos migrate` takes Qt's Universal style by name to
  # Ljos.Controls.Universal, and its attached theme to the appearance an
  # item sets, as Material's is (#1260). Its read-only colours are read
  # through Universal there.
  @headless
  Rule: Qt's Universal style by name is migrated to Ljos.Controls.Universal

    Scenario: A dark pane with a cobalt accent is migrated
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Universal
        Pane {
          Universal.theme: Universal.Dark
          Universal.accent: Universal.Cobalt
          Universal.background: Universal.Steel
          Label { text: "Ag"; color: Universal.baseHighColor }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output does not mention "kept ./Main.qml"
      And the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Universal
        Pane {
          Appearance.dark: true
          Appearance.accent: "#3e65ff"
          Appearance.surface: "#647687"
          Label { text: "Ag"; color: Universal.baseHighColor }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0

    Scenario: A theme that follows the platform keeps the file
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Universal
        Pane { Universal.theme: Universal.System }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:3:25: it reads `Universal.System`, which Ljos.Controls.Universal's theme has nothing like yet
        1 files, 0 lowered, 1 kept
        """
