# Sources:
#   https://doc.qt.io/qt-6/qtquickcontrols-material.html
#   https://doc.qt.io/qt-6/qtquickcontrols-material.html#variant
# The names the page does not list are in Qt's type table; every value here
# is measured on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: Every colour and size the Material style attaches
  A control of one's own is drawn like the Material style's with the colours and the sizes the
  style itself draws with, all of them attached to every item.

  @api-QtQuick.Controls.Material.primaryColor @api-QtQuick.Controls.Material.accentColor
  @api-QtQuick.Controls.Material.backgroundColor @api-QtQuick.Controls.Material.primaryTextColor
  @api-QtQuick.Controls.Material.primaryHighlightedTextColor @api-QtQuick.Controls.Material.secondaryTextColor
  @api-QtQuick.Controls.Material.hintTextColor @api-QtQuick.Controls.Material.textSelectionColor
  @api-QtQuick.Controls.Material.dropShadowColor @api-QtQuick.Controls.Material.dividerColor
  @api-QtQuick.Controls.Material.iconColor @api-QtQuick.Controls.Material.iconDisabledColor
  @api-QtQuick.Controls.Material.frameColor @api-QtQuick.Controls.Material.rippleColor
  @api-QtQuick.Controls.Material.highlightedRippleColor
  @api-QtQuick.Controls.Material.switchUncheckedTrackColor
  @api-QtQuick.Controls.Material.switchCheckedTrackColor
  @api-QtQuick.Controls.Material.switchUncheckedHandleColor
  @api-QtQuick.Controls.Material.switchUncheckedHoveredHandleColor
  @api-QtQuick.Controls.Material.switchDisabledUncheckedTrackColor
  @api-QtQuick.Controls.Material.switchDisabledCheckedTrackColor
  @api-QtQuick.Controls.Material.switchDisabledUncheckedTrackBorderColor
  @api-QtQuick.Controls.Material.switchCheckedHandleColor
  @api-QtQuick.Controls.Material.switchDisabledUncheckedHandleColor
  @api-QtQuick.Controls.Material.switchDisabledCheckedHandleColor
  @api-QtQuick.Controls.Material.switchDisabledCheckedIconColor
  @api-QtQuick.Controls.Material.switchDisabledUncheckedIconColor
  @api-QtQuick.Controls.Material.scrollBarColor @api-QtQuick.Controls.Material.scrollBarHoveredColor
  @api-QtQuick.Controls.Material.scrollBarPressedColor @api-QtQuick.Controls.Material.dialogColor
  @api-QtQuick.Controls.Material.backgroundDimColor @api-QtQuick.Controls.Material.listHighlightColor
  @api-QtQuick.Controls.Material.tooltipColor @api-QtQuick.Controls.Material.toolBarColor
  @api-QtQuick.Controls.Material.toolTextColor @api-QtQuick.Controls.Material.spinBoxDisabledIconColor
  @api-QtQuick.Controls.Material.sliderDisabledColor
  @api-QtQuick.Controls.Material.textFieldFilledContainerColor
  Scenario Outline: <name> is <light> in the light theme and <dark> in the dark
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Material
      Item {
        objectName: "root"
        property string light: String(day.Material.<name>)
        property string dark: String(night.Material.<name>)
        Item { id: day; Material.theme: Material.Light }
        Item { id: night; Material.theme: Material.Dark }
      }
      """
    Then the property "light" of "root" is "<light>"
    And the property "dark" of "root" is "<dark>"

    Examples:
      | name                                    | light     | dark      |
      | primaryColor                            | #3f51b5   | #3f51b5   |
      | accentColor                             | #e91e63   | #f48fb1   |
      | backgroundColor                         | #fffbfe   | #1c1b1f   |
      | primaryTextColor                        | #dd000000 | #ffffff   |
      | primaryHighlightedTextColor             | #ffffff   | #ffffff   |
      | secondaryTextColor                      | #89000000 | #b2ffffff |
      | hintTextColor                           | #60000000 | #4cffffff |
      | textSelectionColor                      | #66e91e63 | #66f48fb1 |
      | dropShadowColor                         | #40000000 | #40000000 |
      | dividerColor                            | #1e000000 | #1effffff |
      | iconColor                               | #89000000 | #ffffff   |
      | iconDisabledColor                       | #42000000 | #4cffffff |
      | frameColor                              | #60000000 | #4cffffff |
      | rippleColor                             | #10000000 | #20ffffff |
      | highlightedRippleColor                  | #1ee91e63 | #32f48fb1 |
      | switchUncheckedTrackColor               | #e7e0ec   | #0049454f |
      | switchCheckedTrackColor                 | #e91e63   | #f8bbd0   |
      | switchUncheckedHandleColor              | #757575   | #bdbdbd   |
      | switchUncheckedHoveredHandleColor       | #545454   | #e3e3e3   |
      | switchDisabledUncheckedTrackColor       | #1ee7e0ec | #1e49454f |
      | switchDisabledCheckedTrackColor         | #1e1c1b1f | #1ee6e1e5 |
      | switchDisabledUncheckedTrackBorderColor | #1e1c1b1f | #1ee6e1e5 |
      | switchCheckedHandleColor                | #ffffff   | #ad1457   |
      | switchDisabledUncheckedHandleColor      | #611c1b1f | #61424242 |
      | switchDisabledCheckedHandleColor        | #fffbfe   | #1c1b1f   |
      | switchDisabledCheckedIconColor          | #611c1b1f | #61e6e1e5 |
      | switchDisabledUncheckedIconColor        | #611c1b1f | #61e6e1e5 |
      | scrollBarColor                          | #40000000 | #40ffffff |
      | scrollBarHoveredColor                   | #60000000 | #60ffffff |
      | scrollBarPressedColor                   | #80000000 | #80ffffff |
      | dialogColor                             | #ffffff   | #424242   |
      | backgroundDimColor                      | #99303030 | #99fafafa |
      | listHighlightColor                      | #1e000000 | #1effffff |
      | tooltipColor                            | #616161   | #616161   |
      | toolBarColor                            | #3f51b5   | #3f51b5   |
      | toolTextColor                           | #ffffff   | #ffffff   |
      | spinBoxDisabledIconColor                | #cccccc   | #666666   |
      | sliderDisabledColor                     | #9e9e9e   | #616161   |
      | textFieldFilledContainerColor           | #e7e0ec   | #49454f   |

  Scenario Outline: With <what>, <name> is <value>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Material
      Item {
        objectName: "root"
        <given>
        property string value: String(Material.<name>)
      }
      """
    Then the property "value" of "root" is "<value>"

    Examples:
      | what                           | given                                                          | name                        | value     |
      | an accent of the palette       | Material.accent: Material.Green                                | textSelectionColor          | #664caf50 |
      | an accent of the palette       | Material.accent: Material.Green                                | highlightedRippleColor      | #1e4caf50 |
      | an accent of the palette       | Material.accent: Material.Green                                | switchCheckedTrackColor     | #4caf50   |
      | the same in the dark theme     | Material.theme: Material.Dark; Material.accent: Material.Green | textSelectionColor          | #66a5d6a7 |
      | the same in the dark theme     | Material.theme: Material.Dark; Material.accent: Material.Green | highlightedRippleColor      | #32a5d6a7 |
      | the same in the dark theme     | Material.theme: Material.Dark; Material.accent: Material.Green | switchCheckedTrackColor     | #c8e6c9   |
      | the same in the dark theme     | Material.theme: Material.Dark; Material.accent: Material.Green | switchCheckedHandleColor    | #2e7d32   |
      | a light primary of the palette | Material.primary: Material.Yellow                              | toolTextColor               | #dd000000 |
      | a light primary of the palette | Material.primary: Material.Yellow                              | toolBarColor                | #ffeb3b   |
      | a dark primary of the palette  | Material.primary: Material.Red                                 | toolBarColor                | #f44336   |
      | a primary of its own           | Material.primary: "#eeeeee"                                    | toolTextColor               | #dd000000 |
      | a primary of its own           | Material.primary: "#eeeeee"                                    | toolBarColor                | #eeeeee   |
      | a dark primary of its own      | Material.primary: "navy"                                       | toolTextColor               | #dd000000 |
      | black as the primary           | Material.primary: "black"                                      | toolTextColor               | #dd000000 |
      | a dark primary, dark theme     | Material.theme: Material.Dark; Material.primary: "navy"        | toolTextColor               | #ffffff   |
      | a light primary, dark theme    | Material.theme: Material.Dark; Material.primary: "#eeeeee"     | toolTextColor               | #ffffff   |
      | a palette primary, dark theme  | Material.theme: Material.Dark; Material.primary: Material.Lime | toolTextColor               | #dd000000 |
      | an accent of its own           | Material.accent: "#336699"                                     | switchCheckedTrackColor     | #336699   |
      | an accent, dark theme          | Material.theme: Material.Dark; Material.accent: "#336699"      | switchCheckedTrackColor     | #2f82d5   |
      | an accent, dark theme          | Material.theme: Material.Dark; Material.accent: "#336699"      | switchCheckedHandleColor    | #000000   |
      | the palette's red as a colour  | Material.theme: Material.Dark; Material.accent: "#f44336"      | switchCheckedTrackColor     | #ee7d74   |
      | the palette's red as a colour  | Material.theme: Material.Dark; Material.accent: "#f44336"      | switchCheckedHandleColor    | #410c08   |
      | a foreground                   | Material.foreground: "#336699"                                 | primaryHighlightedTextColor | #dd000000 |
      | a foreground                   | Material.foreground: "#336699"                                 | toolTextColor               | #dd000000 |
      | a foreground, dark theme       | Material.theme: Material.Dark; Material.foreground: "#336699"  | toolTextColor               | #ffffff   |
      | a background                   | Material.background: "#336699"                                 | dialogColor                 | #336699   |
      | a background                   | Material.background: "#336699"                                 | tooltipColor                | #336699   |
      | a background                   | Material.background: "#336699"                                 | toolBarColor                | #336699   |
      | a background of the palette    | Material.background: Material.Red                              | dialogColor                 | #f44336   |
      | a background of the palette    | Material.background: Material.Red                              | tooltipColor                | #f44336   |
      | a background of the palette    | Material.background: Material.Red                              | toolBarColor                | #f44336   |

  @api-QtQuick.Controls.Material.shade
  Scenario Outline: Shade <shade> of the colour <color> is <light> in the light theme and <dark> in the dark
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Material
      Item {
        objectName: "root"
        property string light
        property string dark
        Item { id: day; Material.theme: Material.Light }
        Item { id: night; Material.theme: Material.Dark }
        Component.onCompleted: {
          light = String(day.Material.shade("<color>", Material.Shade<shade>))
          dark = String(night.Material.shade("<color>", Material.Shade<shade>))
        }
      }
      """
    Then the property "light" of "root" is "<light>"
    And the property "dark" of "root" is "<dark>"

    Examples:
      | color   | shade | light   | dark    |
      | #336699 | 100   | #9dc4eb | #2f82d5 |
      | #336699 | 900   | #0e2944 | #000000 |
      | #f44336 | 200   | #f6bdb8 | #f44336 |
      | #f44336 | 500   | #f44336 | #931b12 |
      | #f44336 | 800   | #b72217 | #410c08 |
      | #f44336 | A100  | #ffffff | #f7c5c1 |
      | #f44336 | A400  | #eb675e | #ae2016 |

  Scenario: The colours follow a theme set later
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Material
      Item {
        objectName: "root"
        property string icon: String(Material.iconColor)
        property int changes: 0
        Material.onIconColorChanged: ++changes
        function night() { Material.theme = Material.Dark }
      }
      """
    When the method "night" of "root" is called
    Then the property "icon" of "root" is "#ffffff"
    And the property "changes" of "root" is 1

  @api-QtQuick.Controls.Material.touchTarget @api-QtQuick.Controls.Material.buttonVerticalPadding
  @api-QtQuick.Controls.Material.buttonHeight @api-QtQuick.Controls.Material.delegateHeight
  @api-QtQuick.Controls.Material.dialogButtonBoxHeight @api-QtQuick.Controls.Material.dialogTitleFontPixelSize
  @api-QtQuick.Controls.Material.dialogRoundedScale @api-QtQuick.Controls.Material.frameVerticalPadding
  @api-QtQuick.Controls.Material.menuItemHeight @api-QtQuick.Controls.Material.menuItemVerticalPadding
  @api-QtQuick.Controls.Material.switchIndicatorWidth @api-QtQuick.Controls.Material.switchIndicatorHeight
  @api-QtQuick.Controls.Material.switchNormalHandleHeight
  @api-QtQuick.Controls.Material.switchCheckedHandleHeight
  @api-QtQuick.Controls.Material.switchLargestHandleHeight
  @api-QtQuick.Controls.Material.switchDelegateVerticalPadding @api-QtQuick.Controls.Material.textFieldHeight
  @api-QtQuick.Controls.Material.textFieldHorizontalPadding
  @api-QtQuick.Controls.Material.textFieldVerticalPadding @api-QtQuick.Controls.Material.tooltipHeight
  Scenario Outline: <name> is <size>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Material
      Item { objectName: "root"; property int size: Material.<name> }
      """
    Then the property "size" of "root" is <size>

    Examples:
      | name                          | size |
      | touchTarget                   | 48   |
      | buttonVerticalPadding         | 14   |
      | buttonHeight                  | 40   |
      | delegateHeight                | 48   |
      | dialogButtonBoxHeight         | 52   |
      | dialogTitleFontPixelSize      | 24   |
      | dialogRoundedScale            | 28   |
      | frameVerticalPadding          | 12   |
      | menuItemHeight                | 48   |
      | menuItemVerticalPadding       | 12   |
      | switchIndicatorWidth          | 52   |
      | switchIndicatorHeight         | 32   |
      | switchNormalHandleHeight      | 16   |
      | switchCheckedHandleHeight     | 24   |
      | switchLargestHandleHeight     | 28   |
      | switchDelegateVerticalPadding | 8    |
      | textFieldHeight               | 56   |
      | textFieldHorizontalPadding    | 16   |
      | textFieldVerticalPadding      | 8    |
      | tooltipHeight                 | 32   |

  @api-QtQuick.Controls.Material.touchTarget @api-QtQuick.Controls.Material.buttonVerticalPadding
  @api-QtQuick.Controls.Material.buttonHeight @api-QtQuick.Controls.Material.delegateHeight
  @api-QtQuick.Controls.Material.dialogButtonBoxHeight @api-QtQuick.Controls.Material.dialogTitleFontPixelSize
  @api-QtQuick.Controls.Material.dialogRoundedScale @api-QtQuick.Controls.Material.frameVerticalPadding
  @api-QtQuick.Controls.Material.menuItemHeight @api-QtQuick.Controls.Material.menuItemVerticalPadding
  @api-QtQuick.Controls.Material.switchIndicatorWidth @api-QtQuick.Controls.Material.switchIndicatorHeight
  @api-QtQuick.Controls.Material.switchNormalHandleHeight
  @api-QtQuick.Controls.Material.switchCheckedHandleHeight
  @api-QtQuick.Controls.Material.switchLargestHandleHeight
  @api-QtQuick.Controls.Material.switchDelegateVerticalPadding @api-QtQuick.Controls.Material.textFieldHeight
  @api-QtQuick.Controls.Material.textFieldHorizontalPadding
  @api-QtQuick.Controls.Material.textFieldVerticalPadding @api-QtQuick.Controls.Material.tooltipHeight
  Scenario Outline: <name> is <size> in the dense variant
    Given the application starts with "QT_QUICK_CONTROLS_STYLE" set to "Material"
    And the application starts with "QT_QUICK_CONTROLS_MATERIAL_VARIANT" set to "Dense"
    And the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Material
      Item { objectName: "root"; property int size: Material.<name> }
      """
    Then the property "size" of "root" is <size>

    Examples:
      | name                          | size |
      | touchTarget                   | 44   |
      | buttonVerticalPadding         | 10   |
      | buttonHeight                  | 32   |
      | delegateHeight                | 40   |
      | dialogButtonBoxHeight         | 48   |
      | dialogTitleFontPixelSize      | 16   |
      | dialogRoundedScale            | 16   |
      | frameVerticalPadding          | 8    |
      | menuItemHeight                | 32   |
      | menuItemVerticalPadding       | 8    |
      | switchIndicatorWidth          | 40   |
      | switchIndicatorHeight         | 22   |
      | switchNormalHandleHeight      | 10   |
      | switchCheckedHandleHeight     | 16   |
      | switchLargestHandleHeight     | 18   |
      | switchDelegateVerticalPadding | 4    |
      | textFieldHeight               | 44   |
      | textFieldHorizontalPadding    | 12   |
      | textFieldVerticalPadding      | 4    |
      | tooltipHeight                 | 22   |
