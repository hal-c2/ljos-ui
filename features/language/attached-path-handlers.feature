# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#attached-properties-and-attached-signal-handlers
#   https://doc.qt.io/qt-6/qml-qtquick-controls-scrollbar.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-tooltip.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: Handlers of what an attached property holds
  `ScrollBar.vertical` holds a scroll bar, and `ScrollBar.vertical.onPositionChanged` handles
  a signal of that bar, as `ScrollBar.vertical.policy` gives it a value.

  Rule: The handler is connected to the object the attached property holds

    @api-QtQuick.Controls.ScrollBar.vertical @api-QtQuick.Controls.ScrollBar.horizontal
    Scenario: A handler of a scroll view's own bar runs, however the path is written
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Controls.Basic as C
        Item {
          id: root
          objectName: "root"
          width: 100; height: 100
          property string dotted
          property string grouped
          property string qualified
          ScrollView {
            id: view
            width: 50; height: 50; contentWidth: 200; contentHeight: 400
            Item { width: 200; height: 400 }
            ScrollBar.vertical.onStepSizeChanged: root.dotted += ScrollBar.vertical.stepSize + ";"
            ScrollBar.vertical { onStepSizeChanged: root.grouped += view.ScrollBar.vertical.stepSize + ";" }
            C.ScrollBar.horizontal.onStepSizeChanged: root.qualified += C.ScrollBar.horizontal.stepSize + ";"
          }
          function step() {
            view.ScrollBar.vertical.stepSize = 0.5
            view.ScrollBar.horizontal.stepSize = 0.25
          }
        }
        """
      When the method "step" of "root" is called
      Then the property "dotted" of "root" is "0.5;"
      And the property "grouped" of "root" is "0.5;"
      And the property "qualified" of "root" is "0.25;"

    @api-QtQuick.Controls.ScrollBar.vertical @api-QtQuick.Controls.ScrollIndicator.vertical
    Scenario: A component's user handles the bar the component gave itself
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          width: 100; height: 100
          property real bar: -1
          property real indicator: -1
          component Page: Flickable {
            width: 50; height: 50; contentWidth: 50; contentHeight: 400
            ScrollBar.vertical: ScrollBar { }
            ScrollIndicator.vertical: ScrollIndicator { }
          }
          Page {
            id: page
            ScrollBar.vertical.onPositionChanged: root.bar = ScrollBar.vertical.position
            ScrollIndicator.vertical.onPositionChanged: root.indicator = ScrollIndicator.vertical.position
          }
          function scroll() { page.contentY = 100 }
        }
        """
      When the method "scroll" of "root" is called
      Then the property "bar" of "root" is 0.25
      And the property "indicator" of "root" is 0.25

    @api-QtQuick.Controls.ToolTip.toolTip
    Scenario: A handler of the shared tool tip runs, with the signal's own names
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          width: 100; height: 100
          property string said
          property int waits: -1
          Rectangle {
            id: item
            ToolTip.toolTip.onTextChanged: root.said = ToolTip.toolTip.text
            ToolTip.toolTip { onDelayChanged: () => { root.waits = item.ToolTip.toolTip.delay } }
          }
          function tell() {
            item.ToolTip.toolTip.text = "saved"
            item.ToolTip.toolTip.delay = 7
          }
        }
        """
      When the method "tell" of "root" is called
      Then the property "said" of "root" is "saved"
      And the property "waits" of "root" is 7

  Rule: A way that leads through nothing refuses the object

    # Qt: an object declaration that gives a member of an object a property does not hold is
    # not made. Ljós says the same, and makes the object without the member where the file
    # was compiled (`not_assignable`); a text a script makes is refused by both.
    Scenario Outline: <what> through a property that holds no object
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 100; height: 100
          property string said
          function make() {
            try {
              Qt.createQmlObject(`import QtQuick
                import QtQuick.Controls.Basic
                Item {
                  id: outer
                  component Holder: Item { property Item held }
                  <declaration>
                }`, root)
              said = "made"
            } catch (e) { said = e.qmlErrors[0].message }
          }
        }
        """
      When the method "make" of "root" is called
      Then the property "said" of "root" is "Cannot set properties on <step> as it is null"

      Examples:
        | what                        | declaration                                     | step |
        | An attached handler         | StackView.view.onDepthChanged: { }              | view |
        | An attached handler, inside | StackView.view { onDepthChanged: { } }          | view |
        | An attached literal         | StackView.view.width: 3                         | view |
        | An attached binding         | StackView.view.width: outer.width               | view |
        | A handler                   | Holder { held.onWidthChanged: { } }             | held |
        | A literal                   | Holder { held.width: 3 }                        | held |
        | A literal of a group        | Holder { held.anchors.margins: 3 }              | held |
        | An object                   | Holder { held.data: Item { } }                  | held |
