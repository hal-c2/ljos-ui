# Sources:
#   https://doc.qt.io/qt-6/qtquickcontrols-fusion.html
#   docs/DIALECT.md §4.16 (a file changes look by its import alone)
#   https://github.com/hal-c2/ljos-ui/issues/1260 (one Appearance, each look an adapter)
# Ljos.Controls.Fusion has no Qt counterpart: `@ljos-only`.
@ljos-only
Feature: The Fusion style in Ljós's API
  Ljos.Controls.Fusion is Qt's Fusion look in Ljós's own API: every name
  Ljos.Controls has, drawn by Qt's Fusion files where the style has one
  and by Basic's where it has none, with Appearance as every look has.

  Rule: Ljos.Controls.Fusion has every name Ljos.Controls has

    Scenario Outline: Ljos.Controls.Fusion has a <name>, as Ljos.Controls has
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Fusion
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

    Scenario: A Fusion tab button takes an icon by name, as Ljos.Controls' does
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Fusion
        TabBar { TabButton { objectName: "t"; text: "Files"; iconName: "folder" } }
        """
      Then the property "iconName" of "t" is "folder"

    Scenario: What is in an item reads the appearance it is in
      Given the system setting "color scheme" is "light"
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Fusion
        Item {
          Item { objectName: "outside"; property bool dark: Appearance.dark }
          Pane {
            Appearance.dark: true
            Item { objectName: "inside"; property bool dark: Appearance.dark }
          }
        }
        """
      Then the property "dark" of "outside" is false
      And the property "dark" of "inside" is true
