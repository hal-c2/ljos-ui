# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-control.html
#   https://doc.qt.io/qt-6/qtquickcontrols-customize.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-abstractbutton.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-container.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A control given its own parts is as big as they ask
  A control's implicit size is the bigger of what its content item asks
  with the paddings round it and what its background asks with the insets
  round it. An application that writes both parts itself so gets a control
  of the size of its parts, whichever type it starts from: a bare
  AbstractButton or Container as well as a Button.

  Rule: The type that a style draws nothing for is sized by its parts too

    @api-QtQuick.Controls.AbstractButton
    Scenario: A bare button in a layout has its content's room, and is pressed there
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        import QtQuick.Controls.Basic
        ColumnLayout {
          objectName: "column"
          spacing: 0
          property int clicks: 0
          AbstractButton {
            objectName: "first"
            contentItem: Item { implicitWidth: 120; implicitHeight: 40 }
            onClicked: parent.clicks += 1
          }
          AbstractButton {
            objectName: "second"
            contentItem: Item { implicitWidth: 80; implicitHeight: 30 }
          }
        }
        """
      When the user touches 60, 20
      Then the property "clicks" of "column" is 1
      And the property "height" of "first" is 40
      And the property "y" of "second" is 40
      And the property "implicitWidth" of "column" is 120

    Scenario Outline: The template of a type has no size of its own
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Templates as T
        Item {
          width: 900; height: 700
          T.<type> {
            objectName: "it"
            padding: 5
            contentItem: Item { implicitWidth: 120; implicitHeight: 40 }
          }
        }
        """
      Then the property "implicitWidth" of "it" is 0
      And the property "implicitContentWidth" of "it" is 120

      Examples:
        | type           |
        | AbstractButton |
        | Container      |
        | Control        |

  Rule: The content item and the paddings round it

    @api-QtQuick.Controls.Control.implicitContentWidth
    Scenario Outline: <type> without a background is as big as its content item with its paddings
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          <type> {
            objectName: "it"
            leftPadding: 5; rightPadding: 9; topPadding: 1; bottomPadding: 3
            background: null
            contentItem: Item { implicitWidth: 323; implicitHeight: 147 }
          }
        }
        """
      Then the property "implicitWidth" of "it" is 337
      And the property "implicitHeight" of "it" is 151

      Examples:
        | type           |
        | AbstractButton |
        | Button         |
        | CheckBox       |
        | CheckDelegate  |
        | ComboBox       |
        | Container      |
        | Control        |
        | DelayButton    |
        | Dial           |
        | Dialog         |
        | DoubleSpinBox  |
        | Drawer         |
        | Frame          |
        | GroupBox       |
        | ItemDelegate   |
        | Menu           |
        | MenuBarItem    |
        | MenuItem       |
        | MenuSeparator  |
        | Page           |
        | PageIndicator  |
        | Pane           |
        | Popup          |
        | ProgressBar    |
        | RadioButton    |
        | RadioDelegate  |
        | RoundButton    |
        | ScrollView     |
        | SearchField    |
        | SpinBox        |
        | SplitView      |
        | SwipeDelegate  |
        | Switch         |
        | SwitchDelegate |
        | TabButton      |
        | ToolBar        |
        | ToolButton     |
        | ToolSeparator  |
        | ToolTip        |
        | Tumbler        |

    Scenario Outline: <type> follows its content item as that grows
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          <type> {
            objectName: "it"
            leftPadding: 5; rightPadding: 9; topPadding: 1; bottomPadding: 3
            background: null
            contentItem: Item { implicitWidth: 323; implicitHeight: 147 }
          }
        }
        """
      When the property "contentItem.implicitWidth" of "it" is set to 611
      And the property "contentItem.implicitHeight" of "it" is set to 407
      Then the property "implicitWidth" of "it" is 625
      And the property "implicitHeight" of "it" is 411

      Examples:
        | type           |
        | AbstractButton |
        | Button         |
        | Container      |
        | Control        |
        | ItemDelegate   |
        | Menu           |
        | Page           |
        | Pane           |
        | Popup          |
        | ScrollView     |
        | Tumbler        |

  Rule: The background and the insets round it

    @api-QtQuick.Controls.Control.implicitBackgroundWidth
    Scenario Outline: <type> is as big as its background with its insets
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          <type> {
            objectName: "it"
            leftInset: 5; rightInset: 9; topInset: 1; bottomInset: 3
            background: Item { implicitWidth: 451; implicitHeight: 261 }
            contentItem: Item { }
          }
        }
        """
      Then the property "implicitWidth" of "it" is 465
      And the property "implicitHeight" of "it" is 265

      Examples:
        | type            |
        | AbstractButton  |
        | Button          |
        | CheckBox        |
        | CheckDelegate   |
        | ComboBox        |
        | Container       |
        | Control         |
        | DelayButton     |
        | Dial            |
        | Dialog          |
        | DialogButtonBox |
        | DoubleSpinBox   |
        | Drawer          |
        | Frame           |
        | GroupBox        |
        | ItemDelegate    |
        | Menu            |
        | MenuBar         |
        | MenuBarItem     |
        | MenuItem        |
        | MenuSeparator   |
        | Page            |
        | PageIndicator   |
        | Pane            |
        | Popup           |
        | ProgressBar     |
        | RadioButton     |
        | RadioDelegate   |
        | RangeSlider     |
        | RoundButton     |
        | ScrollView      |
        | SearchField     |
        | Slider          |
        | SpinBox         |
        | SplitView       |
        | SwipeDelegate   |
        | SwipeView       |
        | Switch          |
        | SwitchDelegate  |
        | TabBar          |
        | TabButton       |
        | ToolBar         |
        | ToolButton      |
        | ToolSeparator   |
        | ToolTip         |
        | Tumbler         |

    Scenario Outline: <type> follows its background as that grows
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 900; height: 700
          <type> {
            objectName: "it"
            leftInset: 5; rightInset: 9; topInset: 1; bottomInset: 3
            background: Item { implicitWidth: 451; implicitHeight: 261 }
            contentItem: Item { }
          }
        }
        """
      When the property "background.implicitWidth" of "it" is set to 611
      And the property "background.implicitHeight" of "it" is set to 407
      Then the property "implicitWidth" of "it" is 625
      And the property "implicitHeight" of "it" is 411

      Examples:
        | type           |
        | AbstractButton |
        | Button         |
        | Container      |
        | Control        |
        | Pane           |
        | Popup          |
        | SwipeView      |

  Rule: Every style has it

    Scenario Outline: <type> of the <style> style is as big as its content item with its paddings
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.<style>
        Item {
          width: 900; height: 700
          <type> {
            objectName: "it"
            leftPadding: 5; rightPadding: 9; topPadding: 1; bottomPadding: 3
            background: null
            contentItem: Item { implicitWidth: 323; implicitHeight: 147 }
          }
        }
        """
      Then the property "implicitWidth" of "it" is 337
      And the property "implicitHeight" of "it" is 151

      Examples:
        | style        | type           |
        | Fusion       | AbstractButton |
        | Fusion       | Container      |
        | Fusion       | Menu           |
        | Fusion       | ScrollView     |
        | Fusion       | SplitView      |
        | Fusion       | Tumbler        |
        | Material     | AbstractButton |
        | Material     | Container      |
        | Material     | ScrollView     |
        | Material     | SplitView      |
        | Material     | Tumbler        |
        | Universal    | AbstractButton |
        | Universal    | Container      |
        | Universal    | Menu           |
        | Universal    | ScrollView     |
        | Universal    | SplitView      |
        | Universal    | Tumbler        |
        | FluentWinUI3 | AbstractButton |
        | FluentWinUI3 | Container      |
        | FluentWinUI3 | Menu           |
        | FluentWinUI3 | ScrollView     |
        | FluentWinUI3 | SplitView      |
        | FluentWinUI3 | Tumbler        |

    Scenario Outline: <type> of the <style> style is as big as its background with its insets
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.<style>
        Item {
          width: 900; height: 700
          <type> {
            objectName: "it"
            leftInset: 5; rightInset: 9; topInset: 1; bottomInset: 3
            background: Item { implicitWidth: 451; implicitHeight: 261 }
            contentItem: Item { }
          }
        }
        """
      Then the property "implicitWidth" of "it" is 465
      And the property "implicitHeight" of "it" is 265

      Examples:
        | style        | type           |
        | Fusion       | AbstractButton |
        | Fusion       | Container      |
        | Fusion       | SplitView      |
        | Material     | AbstractButton |
        | Material     | Container      |
        | Material     | SplitView      |
        | Universal    | AbstractButton |
        | Universal    | Container      |
        | Universal    | SplitView      |
        | FluentWinUI3 | AbstractButton |
        | FluentWinUI3 | Container      |
        | FluentWinUI3 | SplitView      |
