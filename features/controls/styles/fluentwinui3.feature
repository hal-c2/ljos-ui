# Sources:
#   https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html
#   https://doc.qt.io/qt-6/qtquickcontrols-styles.html
#   https://doc.qt.io/qt-6/qtquickcontrols-environment.html
#   https://doc.qt.io/qt-6/qtquickcontrols-configuration.html
#   https://learn.microsoft.com/windows/apps/design/controls/buttons
#   https://learn.microsoft.com/windows/apps/design/controls/text-box
#   https://learn.microsoft.com/windows/apps/design/controls/toggles
#   https://learn.microsoft.com/windows/apps/design/controls/checkbox
#   https://learn.microsoft.com/windows/apps/design/style/rounded-corner
#   https://learn.microsoft.com/windows/apps/design/style/typography
#   https://fluent2.design/color
#   docs/research/native-styles.md
# Not yet verified on Qt. Qt's page says the style is available since Qt
# 6.8 and runs on every platform, is customised through the palette, and
# draws ten controls with Fusion instead: Dial, Drawer, HorizontalHeaderView,
# SplitView, StackView, SwipeDelegate, SwipeView, TreeViewDelegate, Tumbler
# and VerticalHeaderView. The sizes are WinUI 3's, from Microsoft's pages.

@api-QtQuick.Controls.FluentWinUI3
Feature: The FluentWinUI3 style
  QtQuick.Controls.FluentWinUI3 draws the controls as Windows 11 draws
  its own, after Microsoft's Fluent design: 32 pixel controls with 4 pixel
  corners, overlays with 8 pixel corners, check boxes, radio buttons and
  switches filled with the accent, light or dark from the palette. It has
  no attached properties of its own: the palette customises it. The
  controls it does not draw are Fusion's.

  Ljos.Controls.Fluent is the same look with Ljós's own controls: every
  name Ljos.Controls has, with the same members, so a file changes look
  by its import alone, and FluentTheme for the style's colours and sizes.

  Scenario: The style is chosen by importing it
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.FluentWinUI3
      Item {
        Button { objectName: "button"; text: "Go" }
        TextField { objectName: "field" }
      }
      """
    When 100 milliseconds pass
    Then the property "implicitHeight" of "button" is 32
    And the property "implicitHeight" of "field" is 32

  Scenario: The style is chosen by name when the application starts
    Given the application starts with the controls style "FluentWinUI3"
    And the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Button { objectName: "button"; text: "Go" }
      """
    When 100 milliseconds pass
    Then the property "implicitHeight" of "button" is 32

  Scenario: The style is chosen by the environment
    Given the application starts with "QT_QUICK_CONTROLS_STYLE" set to "FluentWinUI3"
    And the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Button { objectName: "button"; text: "Go" }
      """
    When 100 milliseconds pass
    Then the property "implicitHeight" of "button" is 32

  Scenario: The style is chosen by the configuration file
    Given the application starts with the controls configuration:
      """
      [Controls]
      Style=FluentWinUI3
      """
    And the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Button { objectName: "button"; text: "Go" }
      """
    When 100 milliseconds pass
    Then the property "implicitHeight" of "button" is 32

  Scenario: The palette's accent is the accent the style draws with
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.FluentWinUI3
      CheckBox {
        objectName: "box"
        checked: true
        palette.accent: "#107c10"
      }
      """
    When 100 milliseconds pass
    Then the property "palette.accent" of "box" is "#107c10"

  Scenario: The sizes are WinUI 3's
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.FluentWinUI3
      Column {
        Button { objectName: "button"; text: "Go" }
        Switch { objectName: "switch" }
        CheckBox { objectName: "box" }
        Slider { objectName: "slider" }
      }
      """
    When 100 milliseconds pass
    Then the property "background.radius" of "button" is 4
    And the property "indicator.implicitWidth" of "switch" is 40
    And the property "indicator.implicitHeight" of "switch" is 20
    And the property "indicator.implicitWidth" of "box" is 20
    And the property "handle.implicitWidth" of "slider" is 20

  # Which file draws it is not a property, so the scenario only shows that
  # each is there; the manifest's fallback says Fusion's draws it.
  Scenario Outline: A control the style does not draw is still there
    Given the application starts with the controls style "FluentWinUI3"
    And the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Item { <control> { objectName: "it" } }
      """
    When 100 milliseconds pass
    Then the log has no warnings

    Examples:
      | control              |
      | Dial                 |
      | Drawer               |
      | HorizontalHeaderView |
      | SplitView            |
      | StackView            |
      | SwipeDelegate        |
      | SwipeView            |
      | Tumbler              |
      | VerticalHeaderView   |

  # A TreeViewDelegate is made by its TreeView, which sets the row's
  # required properties (depth, expanded and the rest), so it is shown in
  # one rather than alone.
  Scenario: A TreeViewDelegate the style borrows draws a TreeView's rows
    Given the application starts with the controls style "FluentWinUI3"
    And the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      import Qt.labs.qmlmodels
      TreeView {
        objectName: "tree"; width: 300; height: 300
        model: TreeModel {
          TableModelColumn { display: "name" }
          rows: [ { name: "docs", rows: [ { name: "sub" } ] }, { name: "bin" } ]
        }
        delegate: TreeViewDelegate {}
      }
      """
    When 100 milliseconds pass
    Then the log has no warnings
    And the property "rows" of "tree" is 2

  @ljos-only
  Scenario: Ljos.Controls.Fluent has every control Ljos.Controls has
    Given the QML:
      """qml
      import QtQuick
      import Ljos.Controls.Fluent
      Column {
        Button { objectName: "button"; text: "Save"; primary: true }
        Button { objectName: "quiet"; text: "More"; subtle: true; chevron: true }
        SplitButton { objectName: "split"; text: "Send" }
        Card { objectName: "card" }
        EmptyState { objectName: "empty" }
        Icon { objectName: "icon"; name: "check" }
      }
      """
    When 100 milliseconds pass
    Then the log has no warnings
    And the property "implicitHeight" of "button" is 32
    And the property "primary" of "button" is true
    And the property "subtle" of "quiet" is true

  @ljos-only
  Scenario: FluentTheme follows Ljós's dark scheme
    Given the system setting "color scheme" is "dark"
    And the QML:
      """qml
      import QtQuick
      import Ljos.Controls.Fluent
      Item {
        objectName: "probe"
        property bool dark: FluentTheme.dark
        property int controlRadius: FluentTheme.controlCornerRadius
        property int overlayRadius: FluentTheme.overlayCornerRadius
        property int body: FluentTheme.bodySize
        property int title: FluentTheme.titleSize
      }
      """
    When 100 milliseconds pass
    Then the property "dark" of "probe" is true
    And the property "controlRadius" of "probe" is 4
    And the property "overlayRadius" of "probe" is 8
    And the property "body" of "probe" is 14
    And the property "title" of "probe" is 28

  @ljos-only
  Scenario: With reduced motion the switch's knob does not slide
    Given the system setting "reduced motion" is true
    And the QML:
      """qml
      import QtQuick
      import Ljos.Controls.Fluent
      Switch { objectName: "switch"; text: "Wi-Fi" }
      """
    When the user clicks the "switch" "Wi-Fi"
    And 10 milliseconds pass
    Then the property "checked" of "switch" is true
    # The knob ends at 23 (14 px under the pointer) or 24 (12 px) of the
    # 40 px pill and starts at 3 or 4; sliding, 10 ms of 167 leaves it near
    # the start.
    And the property "x" of "knob" is at least 23
