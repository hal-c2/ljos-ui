# Sources:
#   docs/DIALECT.md (§4.3 Ljos.Core, §4.15 `Locale.current.formatDate(i, Locale.Format.Short)`)
#   https://doc.qt.io/qt-6/qml-qtqml-locale.html (FormatType)
# Locale.Format is Ljós's scoped spelling of Qt's flat LongFormat, ShortFormat and NarrowFormat:
# Qt has no such enum to compare with.

@ljos-only
Feature: A locale's formats named by Locale.Format
  A file in Ljós's API names a locale's format as `Locale.Format.Long`,
  `Locale.Format.Short` or `Locale.Format.Narrow`. They are the same
  values Qt's flat `Locale.LongFormat` and its family are, so either
  spelling picks the same format, and the checker takes both.

  Scenario: Locale.Format names the formats Qt's flat keys do
    Given the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
        objectName: "root"
        property int long: Locale.Format.Long
        property int short: Locale.Format.Short
        property int narrow: Locale.Format.Narrow
        property bool same: Locale.named("en_US").dateFormat(Locale.Format.Long)
                            === Locale.named("en_US").dateFormat(Locale.LongFormat)
        property string pattern: Locale.named("en_US").dateFormat(Locale.Format.Long)
      }
      """
    Then the property "long" of "root" is 0
    And the property "short" of "root" is 1
    And the property "narrow" of "root" is 2
    And the property "same" of "root" is true
    And the property "pattern" of "root" is "dddd, MMMM d, yyyy"

  @headless
  Scenario: A file that writes a date in a format of Locale.Format checks
    Given the file "Today.ljos":
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Text {
        text: Locale.current.dateFormat(Locale.Format.Long) + " "
              + Locale.current.formatDate(Clock.now(Clock.Resolution.Day), Locale.Format.Short)
      }
      """
    When the files are checked
    Then the check reports:
      """
      1 files, 0 errors, 0 warnings
      """
