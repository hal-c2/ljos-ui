# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#grouped-properties
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#attached-properties-and-attached-signal-handlers
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html#isQtObject-method
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1702

@qt-parity
Feature: A group and an attached object are objects of their own type
  `rect.border` and what `Keys` attaches to an item are objects as the item
  is one: each prints as its own class, and Qt.isQtObject() knows it. A group
  that holds a value (`button.icon`) is none, and no more is an object a
  script made, whatever its members are called.

  Scenario Outline: <object> prints as a <class>
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        id: root
        objectName: "root"
        property string text: "" + root.<object>
        property bool printed: /^<class>\(0x[0-9a-f]+\)$/.test(text)
        property bool same: root.<object>.toString() === text && String(root.<object>) === text
      }
      """
    Then the property "printed" of "root" is true
    And the property "same" of "root" is true

    Examples:
      | object  | class              |
      | anchors | QQuickAnchors      |
      | border  | QQuickPen          |
      | layer   | QQuickItemLayer    |
      | Keys    | QQuickKeysAttached |

  Scenario Outline: <group> of a <type> prints as a <class>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        objectName: "root"
        Component { id: made; <type> { } }
        property string text
        property bool object
        Component.onCompleted: {
          const of = made.createObject(this).<group>
          text = ("" + of).replace(/^(\w+)\(0x[0-9a-f]+\)$/, "$1")
          object = Qt.isQtObject(of) && typeof of.destroy === "function"
        }
      }
      """
    Then the property "text" of "root" is "<class>"
    And the property "object" of "root" is true

    Examples:
      | type          | group            | class                      |
      | BorderImage   | border           | QQuickScaleGrid            |
      | SpinBox       | up               | QQuickIndicatorButton      |
      | RangeSlider   | first            | QQuickRangeSliderNode      |
      | DragHandler   | xAxis            | QQuickDragAxis             |
      | DropArea      | drag             | QQuickDropAreaDrag         |
      | MouseArea     | drag             | QQuickDrag                 |
      | PinchArea     | pinch            | QQuickPinch                |
      | Flickable     | visibleArea      | QQuickFlickableVisibleArea |
      | ListView      | section          | QQuickViewSection          |
      | Popup         | anchors          | QQuickPopupAnchors         |
      | AnchorChanges | anchors          | QQuickAnchorSet            |
      | Item          | palette          | QQuickPalette              |
      | Item          | palette.disabled | QQuickColorGroup           |

  Scenario Outline: What <type> attaches prints as a <class>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      import QtQuick.Layouts
      import QtQuick.Window
      Item {
        id: root
        objectName: "root"
        property var of: root.<type>
        property string text: ("" + of).replace(/^(\w+)\(0x[0-9a-f]+\)$/, "$1")
        property bool object: Qt.isQtObject(of)
        property string first: Object.keys(of)[0]
      }
      """
    Then the property "text" of "root" is "<class>"
    And the property "object" of "root" is true
    And the property "first" of "root" is "objectName"

    Examples:
      | type              | class                           |
      | KeyNavigation     | QQuickKeyNavigationAttached     |
      | LayoutMirroring   | QQuickLayoutMirroringAttached   |
      | Layout            | QQuickLayoutAttached            |
      | Component         | QQmlComponentAttached           |
      | ListView          | QQuickListViewAttached          |
      | GridView          | QQuickGridViewAttached          |
      | PathView          | QQuickPathViewAttached          |
      | TableView         | QQuickTableViewAttached         |
      | Drag              | QQuickDragAttached              |
      | Screen            | QQuickScreenAttached            |
      | Window            | QQuickWindowAttached            |
      | Accessible        | QQuickAccessibleAttached        |
      | Positioner        | QQuickPositionerAttached        |
      | ToolTip           | QQuickToolTipAttached           |
      | ScrollBar         | QQuickScrollBarAttached         |
      | ScrollIndicator   | QQuickScrollIndicatorAttached   |
      | ButtonGroup       | QQuickButtonGroupAttached       |
      | SplitView         | QQuickSplitViewAttached         |
      | StackView         | QQuickStackViewAttached         |
      | SwipeView         | QQuickSwipeViewAttached         |
      | TabBar            | QQuickTabBarAttached            |
      | Overlay           | QQuickOverlayAttached           |
      | DialogButtonBox   | QQuickDialogButtonBoxAttached   |
      | ApplicationWindow | QQuickApplicationWindowAttached |
      | Tumbler           | QQuickTumblerAttached           |
      | SafeArea          | QQuickSafeArea                  |

  Scenario Outline: <group> of a <type> is a value, not an object
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        objectName: "root"
        Component { id: made; <type> { } }
        property bool object: true
        property string text
        Component.onCompleted: {
          const of = made.createObject(this).<group>
          object = Qt.isQtObject(of)
          text = ("" + of).replace(/\(.*$/, "")
        }
      }
      """
    Then the property "object" of "root" is false
    And the property "text" of "root" is "<class>"

    Examples:
      | type            | group          | class              |
      | DragHandler     | centroid       | QQuickHandlerPoint |
      | NumberAnimation | easing         | QEasingCurve       |
      | Behavior        | targetProperty | QQmlProperty       |
      | Button          | icon           | QQuickIcon         |
      | Text            | font           | QFont              |

  Scenario Outline: Qt.isQtObject(<value>) is <result>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Rectangle {
        id: root
        objectName: "root"
        Text { id: label }
        ListModel { id: rows; ListElement { n: 1 } }
        property var plain: [{ a: 1 }]
        property bool got: Qt.isQtObject(<value>)
      }
      """
    Then the property "got" of "root" is <result>

    Examples:
      | value                  | result |
      | root                   | true   |
      | rows                   | true   |
      | rows.get(0)            | true   |
      | root.anchors           | true   |
      | root.border            | true   |
      | root.layer             | true   |
      | root.Keys              | true   |
      | root.Layout            | true   |
      | Qt.application         | true   |
      | Qt                     | true   |
      | { destroy() { } }      | false  |
      | Object.create(root)    | false  |
      | plain[0]               | false  |
      | label.font             | false  |
      | Qt.point(1, 2)         | false  |
      | Qt.locale()            | false  |
      | root.children          | false  |
      | root.update            | false  |
      | null                   | false  |
      | undefined              | false  |
      | 1                      | false  |

  Scenario Outline: Qt.isQtObject(<given>) throws
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string error
        Component.onCompleted: { try { Qt.isQtObject(<given>) } catch (e) { error = "" + e } }
      }
      """
    Then the property "error" of "root" is "<error>"

    Examples:
      | given | error                         |
      |       | Error: Insufficient arguments |
      | 1, 2  | Error: Too many arguments     |

  Scenario: JSON.stringify writes a group's properties
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        id: root
        objectName: "root"
        border { width: 3; color: "red" }
        property var back: JSON.parse(JSON.stringify(root.border))
        property string got: back.width + " " + ("color" in back) + " " + ("destroy" in back)
        property string kept: "" + JSON.parse(JSON.stringify({ a: { destroy() { }, b: 1 } })).a.b
      }
      """
    Then the property "got" of "root" is "3 true false"
    And the property "kept" of "root" is "1"
