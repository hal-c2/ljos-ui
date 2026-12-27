# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-drag.html
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html (attached properties)
#   https://doc.qt.io/qt-6/qml-qtquick-layouts-layout.html#useDefaultSizePolicy-attached-prop
#   https://doc.qt.io/qt-6/qml-qtquick-enterkey.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-tooltip.html (attached properties)
# Verified on Qt 6.11.2 (qml6, offscreen). Qt 6.12.1 has another ToolTip.delay
# and ToolTip.timeout: -1 and 10000.

@qt-parity
Feature: What an attached property reads before anything sets it
  Reading an attached property of an item nothing has set it on gives a value to go by, the same
  one Qt gives, and a type the view, the layout or the drag would have filled in reads as it does
  on an item none of them knows.

  @api-QtQuick.Drag.imageSourceSize @api-QtQuick.Drag.mimeData @api-QtQuick.Drag.keys
  @api-QtQml.Models.DelegateModel.groups @api-QtQml.Models.DelegateModel.itemsIndex
  @api-QtQml.Models.DelegateModel.persistedItemsIndex @api-QtQml.Models.DelegateModel.inItems
  @api-QtQml.Models.DelegateModel.model @api-QtQuick.Layouts.StackLayout.index
  @api-QtQuick.Layouts.StackLayout.isCurrentItem @api-QtQuick.Layouts.StackLayout.layout
  @api-QtQuick.Layouts.Layout.useDefaultSizePolicy @api-QtQuick.EnterKey.type
  @api-QtQuick.Controls.ToolTip.delay @api-QtQuick.Controls.ToolTip.timeout
  @api-QtQuick.Controls.ApplicationWindow.window
  Scenario Outline: <read> is <value>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      import QtQuick.Layouts
      import QtQml.Models
      Item {
        id: it
        objectName: "root"
        property string value: ""
        function read() { value = String(<read>) }
      }
      """
    When the method "read" of "root" is called
    Then the property "value" of "root" is "<value>"

    Examples:
      | read                                    | value  |
      | it.Drag.imageSourceSize.width           | -1     |
      | it.Drag.imageSourceSize.height          | -1     |
      | typeof it.Drag.mimeData                 | object |
      | Object.keys(it.Drag.mimeData).length    | 0      |
      | it.Drag.keys.length                     | 0      |
      | it.DelegateModel.groups.length          | 0      |
      | it.DelegateModel.itemsIndex             | -1     |
      | it.DelegateModel.persistedItemsIndex    | -1     |
      | it.DelegateModel.inItems                | false  |
      | it.DelegateModel.model                  | null   |
      | it.StackLayout.index                    | -1     |
      | it.StackLayout.isCurrentItem            | false  |
      | it.StackLayout.layout                   | null   |
      | it.Layout.useDefaultSizePolicy          | 2      |
      | Layout.SizePolicyImplicit               | 1      |
      | Layout.SizePolicyExplicit               | 2      |
      | it.EnterKey.type                        | 0      |
      | it.ToolTip.delay                        | 0      |
      | it.ToolTip.timeout                      | -1     |
      | it.ApplicationWindow.window             | null   |
      | it.ApplicationWindow.contentItem        | null   |
      | it.ApplicationWindow.activeFocusControl | null   |
      | it.ApplicationWindow.menuBar            | null   |
      | it.ApplicationWindow.header             | null   |
      | it.ApplicationWindow.footer             | null   |

  @api-QtQuick.Drag.imageSourceSize
  Scenario: The size of a drag's picture is whole
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property real wide: Drag.imageSourceSize.width
        property real high: Drag.imageSourceSize.height
        Drag.imageSourceSize: Qt.size(3.7, 4.2)
      }
      """
    Then the property "wide" of "root" is 4
    And the property "high" of "root" is 4

  @api-QtQuick.Layouts.Layout.useDefaultSizePolicy
  Scenario: A size policy an item is given is what it reads
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        objectName: "root"
        property int policy: Layout.useDefaultSizePolicy
        Layout.useDefaultSizePolicy: Layout.SizePolicyImplicit
      }
      """
    Then the property "policy" of "root" is 1

  @api-QtQuick.EnterKey.type
  Scenario: The kind of Enter key a text input is given is what it reads
    Given the QML:
      """qml
      import QtQuick
      TextInput {
        objectName: "root"
        property bool searches: EnterKey.type === Qt.EnterKeySearch
        EnterKey.type: Qt.EnterKeySearch
      }
      """
    Then the property "searches" of "root" is true
