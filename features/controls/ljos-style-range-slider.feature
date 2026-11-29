# Sources:
#   docs/DIALECT.md (§4.16 the controls)
#   https://www.w3.org/WAI/ARIA/apg/patterns/slider-multithumb/
#   https://www.w3.org/WAI/ARIA/apg/patterns/slider/
#   https://doc.qt.io/qt-6/qml-qtquick-controls-rangeslider.html
# Ljós's own style is Ljós's: Qt has no Ljos.Controls to compare it with,
# and Qt's range slider takes no Home, End or page keys, so every scenario
# is `@ljos-only`.

@ljos-only
Feature: Ljós's own range slider
  The range slider of Ljos.Controls holds two values on one track, the
  first never past the second, and each handle is a slider of its own as
  WAI-ARIA's multi-thumb slider has it: a reader meets "Minimum" and
  "Maximum", each going from the track's end to the other handle, and
  hears what each says of its value. The keys are the slider pattern's:
  both arrow pairs step, Left and Right the other way round when the
  slider reads from the right, the page keys go a tenth of the way and
  Home and End go as far as the handle may. A press on the track takes the
  nearer handle. The style's one-handle slider takes the same keys,
  going as far as the track goes.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import Ljos.Controls
      Item {
        objectName: "root"; width: 400; height: 200
        property bool rtl: false
        RangeSlider {
          objectName: "price"; width: 208
          LayoutMirroring.enabled: rtl
          from: 0; to: 100; stepSize: 1
          first.value: 20; second.value: 80
          Accessible.name: "Price"
        }
        RangeSlider {
          objectName: "plain"; y: 50; width: 208
          from: 0; to: 1; stepSize: 0.25
          first.value: 0.25; second.value: 0.5
          secondValueText: second.value * 100 + " percent"
        }
        Slider {
          objectName: "volume"; y: 100; width: 208
          LayoutMirroring.enabled: rtl
          from: 0; to: 50; stepSize: 1; value: 20
          Accessible.name: "Volume"
        }
      }
      """

  Scenario: Each handle is a slider of its own, as far as the other
    Then the "slider" named "Minimum Price" is at 20 in the range 0 to 80
    And the "slider" named "Maximum Price" is at 80 in the range 20 to 100
    And the "slider" named "Minimum Price" has the value "20"

  Scenario: Without a name the handles are the minimum and the maximum
    Then the "slider" named "Minimum" is at 0.25 in the range 0 to 0.5
    And the "slider" named "Minimum" has the value "0.25"
    And the "slider" named "Maximum" has the value "50 percent"

  Scenario: Both pairs of arrow keys step a handle
    When the method "forceActiveFocus" of "price" is called
    And the user presses "Right"
    Then the property "first.value" of "price" is 21
    When the user presses "Up"
    Then the property "first.value" of "price" is 22
    When the user presses "Down"
    And the user presses "Left"
    Then the property "first.value" of "price" is 20
    And the "slider" named "Minimum Price" has the value "20"

  Scenario: Left and Right go the other way when the slider reads from the right
    When the property "rtl" of "root" is set to true
    And the method "forceActiveFocus" of "price" is called
    And the user presses "Left"
    Then the property "first.value" of "price" is 21
    When the user presses "Right"
    Then the property "first.value" of "price" is 20

  Scenario: The page keys go a tenth of the way
    When the method "forceActiveFocus" of "price" is called
    And the user presses "PageUp"
    Then the property "first.value" of "price" is 30
    When the user presses "PageDown"
    And the user presses "PageDown"
    Then the property "first.value" of "price" is 10

  Scenario: Home and End go as far as the other handle lets a handle go
    When the method "forceActiveFocus" of "price" is called
    And the user presses "End"
    Then the property "first.value" of "price" is 80
    When the user presses "Home"
    Then the property "first.value" of "price" is 0
    When the user presses "Tab"
    And the user presses "End"
    Then the property "second.value" of "price" is 100
    When the user presses "Home"
    Then the property "second.value" of "price" is 0
    And the property "first.value" of "price" is 0

  Scenario: A press on the track takes the nearer handle
    When the user presses the pointer at 140, 12
    And the user releases the pointer at 140, 12
    Then the property "second.value" of "price" is 70
    And the property "first.value" of "price" is 20
    And the property "second.handle.activeFocus" of "price" is true

  Scenario: An assistive technology steps a handle
    When an assistive technology asks the "slider" named "Maximum Price" to decrease
    Then the property "second.value" of "price" is 79
    And the "slider" named "Minimum Price" is at 20 in the range 0 to 79

  Scenario: The slider of the style takes the same keys, as far as the track
    When the method "forceActiveFocus" of "volume" is called
    And the user presses "Up"
    Then the property "value" of "volume" is 21
    When the user presses "PageUp"
    Then the property "value" of "volume" is 26
    When the user presses "End"
    Then the property "value" of "volume" is 50
    When the user presses "Home"
    Then the property "value" of "volume" is 0
    When the user presses "Down"
    Then the property "value" of "volume" is 0
    And the "slider" named "Volume" is at 0 in the range 0 to 50

  Scenario: Left and Right go the other way on a slider that reads from the right
    When the property "rtl" of "root" is set to true
    And the method "forceActiveFocus" of "volume" is called
    And the user presses "Left"
    Then the property "value" of "volume" is 21
