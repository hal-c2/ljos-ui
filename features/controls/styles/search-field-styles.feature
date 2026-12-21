# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html
#   https://doc.qt.io/qt-6/qtquickcontrols-material.html
#   https://doc.qt.io/qt-6/qtquickcontrols-macos.html
#   https://doc.qt.io/qt-6/qtquickcontrols-ios.html
#   https://doc.qt.io/qt-6/qtquickcontrols-windows.html
#   https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html
#   docs/research/native-styles.md
# Qt ships the macOS, iOS, Windows and FluentWinUI3 styles only on their
# platforms, so nothing here is held to qml6 on Linux; Ljós draws them
# everywhere.

@ljos-only
Feature: SearchField in the native-look styles
  Each native-look style's page on doc.qt.io lists SearchField among the
  controls the style draws. So `import QtQuick.Controls.<style>` gives a
  search field in that style's look, the same one `Ljos.Controls.<style>`
  draws: the field as tall as the style's text field, its search glyph and
  clear button each in a space of the style's size at the field's ends.

  Rule: The search field takes the style's own look

    Scenario Outline: A <style> search field is <height> pixels tall
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.<style>
        Item {
          width: 400; height: 300
          SearchField { objectName: "s" }
        }
        """
      When 100 milliseconds pass
      Then the property "background.implicitHeight" of "s" is <height>
      And the property "leftPadding" of "s" is <space>
      And the property "rightPadding" of "s" is <space>
      And the log has no warnings

      Examples:
        | style        | height | space |
        | Material     | 56     | 56    |
        | macOS        | 22     | 20    |
        | iOS          | 36     | 28    |
        | Windows      | 23     | 20    |
        | FluentWinUI3 | 32     | 32    |

    Scenario Outline: A <style> search field shows its clear button only while there is text
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.<style>
        Item {
          width: 400; height: 300
          SearchField { objectName: "s"; text: "<text>" }
        }
        """
      When 100 milliseconds pass
      Then the property "clearIndicator.indicator.visible" of "s" is <shown>
      And the property "searchIndicator.indicator.visible" of "s" is true

      Examples:
        | style        | text | shown |
        | Material     |      | false |
        | Material     | ab   | true  |
        | macOS        |      | false |
        | macOS        | ab   | true  |
        | iOS          |      | false |
        | iOS          | ab   | true  |
        | Windows      |      | false |
        | Windows      | ab   | true  |
        | FluentWinUI3 |      | false |
        | FluentWinUI3 | ab   | true  |
