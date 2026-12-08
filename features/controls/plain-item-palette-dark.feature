# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#palette-prop
#   https://doc.qt.io/qt-6/qstylehints.html#colorScheme-prop
#   docs/ARCHITECTURE.md (palette)
#
# On qml6 a plain item reads the platform's colours where nobody above it
# set one, and those differ from one system to another (item-palette.feature);
# Ljós gives it the style's, in the scheme shown, as it gives a window and a
# control theirs.

@ljos-only @api-QtQuick.Item.palette
Feature: The palette of a plain item in a dark colour scheme
  A plain item that nobody above gave a colour reads the style's, as the
  window and the controls around it do. In a dark colour scheme that is the
  style's dark palette, so text drawn in `palette.windowText` on a window's
  `palette.window` is light on dark, and not dark on dark. A colour an
  author gave stays, and reaches the items inside as before.

  Scenario: Inside a window that starts dark
    Given the system setting "color scheme" is "dark"
    And the QML:
      """ljos
      import Ljos.Ui
      Window {
        objectName: "root"
        width: 300; height: 200; visible: true
        color: palette.window
        Text { objectName: "words"; text: "Hello"; color: palette.windowText }
      }
      """
    Then the property "palette.window" of "root" is "#000000"
    And the property "palette.windowText" of "words" is "#d4d6d8"
    And the property "color" of "words" is "#d4d6d8"
    And the property "palette.disabled.windowText" of "words" is "#3f4040"

  Scenario: Inside a plain item that starts dark
    Given the system setting "color scheme" is "dark"
    And the QML:
      """ljos
      import Ljos.Ui
      Rectangle {
        objectName: "page"
        width: 300; height: 200
        fill: palette.window
        Text { objectName: "words"; text: "Hello"; color: palette.windowText }
      }
      """
    Then the property "palette.window" of "page" is "#000000"
    And the property "color" of "words" is "#d4d6d8"

  Scenario: The scheme turns dark and back while the window runs
    Given the QML:
      """ljos
      import Ljos.Ui
      Window {
        objectName: "root"
        width: 300; height: 200; visible: true
        color: palette.window
        Text { objectName: "words"; text: "Hello"; color: palette.windowText }
      }
      """
    Then the property "color" of "words" is "#26282a"
    When the system setting "color scheme" changes to dark
    And 100 milliseconds pass
    Then the property "color" of "words" is "#d4d6d8"
    And the property "palette.window" of "root" is "#000000"
    And the property "color" of "root" is "#000000"
    When the system setting "color scheme" changes to light
    And 100 milliseconds pass
    Then the property "color" of "words" is "#26282a"

  Scenario: A colour an author gave stays dark or light
    Given the system setting "color scheme" is "dark"
    And the QML:
      """ljos
      import Ljos.Ui
      Window {
        width: 300; height: 200; visible: true
        Item {
          objectName: "given"
          palette.windowText: "#123456"
          Text { objectName: "under"; text: "Under"; color: palette.windowText }
          Text { objectName: "other"; text: "Other"; color: palette.text }
        }
      }
      """
    Then the property "color" of "under" is "#123456"
    And the property "palette.windowText" of "given" is "#123456"
    And the property "color" of "other" is "#eff0f2"

  # Issue #1093: the background is a plain item whose parent is the control,
  # so it reads the control's dark palette. The colours are compared with
  # each other, not with a value, because the style's values may change.
  Scenario: A control's background reads the control's dark colours
    Given the system setting "color scheme" is "dark"
    And the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Controls
      ApplicationWindow {
        objectName: "root"
        width: 240; height: 120; visible: true
        property bool sameButton: `${plate.fill}` === `${saveButton.palette.button}`
        property bool sameText: `${plate.palette.buttonText}` === `${saveButton.palette.buttonText}`
        Button {
          id: saveButton
          text: "Save note"
          background: Rectangle {
            id: plate
            implicitWidth: 100; implicitHeight: 40
            fill: palette.button
          }
        }
      }
      """
    Then the property "sameButton" of "root" is true
    And the property "sameText" of "root" is true

  # Issue #1087: these read the light colours whenever no Rectangle sat
  # between them and the root.
  Scenario: A root text reads the dark window text
    Given the system setting "color scheme" is "dark"
    And the QML:
      """ljos
      import Ljos.Ui
      Text { objectName: "words"; text: "Hello"; color: palette.windowText }
      """
    Then the property "color" of "words" is "#d4d6d8"

  Scenario: A text in a column reads the dark window text, also through the column's id
    Given the system setting "color scheme" is "dark"
    And the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Layout
      Column {
        id: page
        Text { objectName: "words"; text: "Hello"; color: palette.windowText }
        Text { objectName: "named"; text: "Hello"; color: page.palette.windowText }
      }
      """
    Then the property "color" of "words" is "#d4d6d8"
    And the property "color" of "named" is "#d4d6d8"

  Scenario: Rectangles in an application window and a popup read the dark base
    Given the system setting "color scheme" is "dark"
    And the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Controls
      ApplicationWindow {
        id: window
        objectName: "root"
        width: 300; height: 200; visible: true
        property bool sameBase: `${sheet.fill}` === `${window.palette.base}`
        property bool samePopupBase: `${card.fill}` === `${tip.palette.base}`
        Rectangle { id: sheet; width: 100; height: 50; fill: palette.base }
        Popup {
          id: tip
          visible: true
          background: Rectangle { id: card; fill: palette.base }
          Label { text: "Tip" }
        }
      }
      """
    Then the property "sameBase" of "root" is true
    And the property "samePopupBase" of "root" is true

  # The style is part of what a plain item reads, as the scheme is: when a
  # reload brings in the window's first Fusion control, the plain items
  # read Fusion's colours with it.
  Scenario: A reload that turns the window Fusion gives its plain items Fusion's colours
    Given the application starts with the controls configuration:
      """
      [Controls]
      Style=Fusion
      """
    And the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Window {
        id: root
        objectName: "root"
        width: 200; height: 100; visible: true
        property bool same: `${plate.color}` === `${root.palette.button}`
        Rectangle { id: plate; width: 50; height: 50; color: palette.button }
      }
      """
    Then the property "same" of "root" is true
    When the file "Scenario.qml" is changed to:
      """qml
      import QtQuick
      import QtQuick.Controls
      Window {
        id: root
        objectName: "root"
        width: 200; height: 100; visible: true
        property bool same: `${plate.color}` === `${root.palette.button}`
        Rectangle { id: plate; width: 50; height: 50; color: palette.button }
        Button { y: 60; text: "close" }
      }
      """
    And a reload happens
    Then the property "same" of "root" is true
