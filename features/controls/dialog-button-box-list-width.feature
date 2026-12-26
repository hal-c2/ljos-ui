# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-dialogbuttonbox.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-control.html#contentWidth-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

# The loop stays at the width it reached first, in Qt and in Ljós. That
# is a guess in Qt, whose view takes a row it has not laid out to be 100
# wide: 406, whatever the buttons ask for. In Ljós each button starts as
# wide as the widest asks to be, so that they all have room for their text.
@qt-diverges
Feature: A button box as wide as the list of its buttons
  A style writes a box's content as a view over its buttons and makes the
  box as wide as the view. The box shares that width among the buttons,
  which sets the view's width again: a loop that stays at the width it
  reached first, each button its share of it.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Templates as T
      Item {
        width: 600; height: 200
        component B: T.Button { implicitHeight: 20 }
        T.DialogButtonBox {
          id: box
          objectName: "box"
          buttonLayout: T.DialogButtonBox.WinLayout
          spacing: 2; padding: 6
          implicitWidth: contentWidth + leftPadding + rightPadding
          implicitHeight: contentHeight + topPadding + bottomPadding
          contentWidth: (contentItem as ListView)?.contentWidth
          delegate: T.Button { implicitWidth: 20 + text.length * 8; implicitHeight: 24 }
          contentItem: ListView {
            implicitWidth: contentWidth
            model: box.contentModel; spacing: box.spacing
            orientation: ListView.Horizontal
          }
          B { objectName: "mine"; implicitWidth: 50; T.DialogButtonBox.buttonRole: T.DialogButtonBox.HelpRole }
          B { objectName: "wipe"; implicitWidth: 70; T.DialogButtonBox.buttonRole: T.DialogButtonBox.DestructiveRole }
          B { objectName: "aye"; implicitWidth: 40; T.DialogButtonBox.buttonRole: T.DialogButtonBox.YesRole }
          B { objectName: "none"; implicitWidth: 44 }
        }
      }
      """

  Scenario: The buttons are each as wide as the widest asks to be
    Then the property "contentWidth" of "box" is 286
    And the property "width" of "box" is 298
    And the property "availableWidth" of "box" is 286
    And the property "width" of "mine" is 70
    And the property "x" of "wipe" is 72
    And the property "width" of "none" is 70

  Scenario: Buttons that come later share the same width with the others
    When the property "standardButtons" of "box" is set to 263168
    And 50 milliseconds pass
    Then the property "count" of "box" is 6
    And the property "contentWidth" of "box" is 286
    And the property "width" of "box" is 298
    And the property "width" of "mine" is 46
    And the property "width" of "wipe" is 46
    And the property "width" of "none" is 46
    And the property "x" of "none" is 240
