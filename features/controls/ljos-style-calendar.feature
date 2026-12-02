# Sources:
#   docs/DIALECT.md (§4.16 the controls)
#   docs/design/color.md
#   https://doc.qt.io/qt-6/qml-qtquick-controls-monthgrid.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-dayofweekrow.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-weeknumbercolumn.html
# Ljós's own style is Ljós's: Qt has no Ljos.Controls to compare it with, so
# every scenario is `@ljos-only`. The colours expected are those the
# design's colour roles (docs/design/color.md) derive from white, black
# and #0066cc.

@ljos-only
Feature: Ljós's own style: a month, its days' names and its weeks' numbers
  Ljos.Controls has a MonthGrid, a DayOfWeekRow and a WeekNumberColumn of
  its own, so a date picker written in Ljós's API needs no import of
  Qt's controls. The days of the month shown are in the theme's text,
  those of the months beside it muted, and today in the colour of a link
  and bold, so it is marked by more than its colour. The days' names and
  the weeks' numbers are muted. Ljos.Controls.Basic has the three as
  Basic draws them, so a file moves between the two by its import alone.

  Rule: Ljos.Controls draws them in the theme's colours

    Background:
      Given the system clock reads "2024-02-14T12:00:00Z"
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Layout
        import Ljos.Controls
        Column {
          width: 280
          Component.onCompleted: { Theme.canvas = "#ffffff"; Theme.text = "#000000"; Theme.accent = "#0066cc" }
          DayOfWeekRow { objectName: "names"; width: 280; locale: Locale.named("en_US") }
          Row {
            WeekNumberColumn { objectName: "weeks"; height: 180; month: 1; year: 2024; locale: Locale.named("en_US") }
            MonthGrid { objectName: "grid"; width: 240; height: 180; month: 1; year: 2024; locale: Locale.named("en_US") }
          }
        }
        """

    Scenario: The month's days are in the text colour and the days beside it muted
      Then the property "contentItem.children.4.text" of "grid" is "1"
      And the property "contentItem.children.4.color" of "grid" is "#000000"
      And the property "contentItem.children.0.text" of "grid" is "28"
      And the property "contentItem.children.0.color" of "grid" is "#575757"

    Scenario: Today is a link's colour and bold
      Then the property "contentItem.children.17.text" of "grid" is "14"
      And the property "contentItem.children.17.color" of "grid" is "#0063c7"
      And the property "contentItem.children.17.font.bold" of "grid" is true
      And the property "contentItem.children.4.font.bold" of "grid" is false

    Scenario: The days' names and the weeks' numbers are muted
      Then the property "contentItem.children.0.text" of "names" is "Sun"
      And the property "contentItem.children.0.color" of "names" is "#575757"
      And the property "contentItem.children.0.color" of "weeks" is "#575757"

  Rule: Ljos.Controls.Basic has the three as Basic draws them

    Scenario: The month, its days' names and its weeks' numbers are spaced as Basic spaces them
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        import Ljos.Controls.Basic
        Column {
          DayOfWeekRow { objectName: "names"; width: 280 }
          WeekNumberColumn { objectName: "weeks"; height: 180; month: 1; year: 2024 }
          MonthGrid { objectName: "grid"; width: 240; height: 180; month: 1; year: 2024 }
        }
        """
      Then the property "spacing" of "grid" is 6
      And the property "topPadding" of "names" is 6
      And the property "leftPadding" of "weeks" is 6
