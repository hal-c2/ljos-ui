# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#parent-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-overlay.html#overlay-attached-prop
#   https://doc.qt.io/qt-6/qml-qtquick-window.html (attached properties)
#   https://doc.qt.io/qt-6/qml-qtquick-propertyanimation.html#easing-prop
# Positions verified on Qt 6.11.2 (qml6, offscreen): a popup whose `x` reads
# `c.Window.width` of its content item stands at 300 in a window 400 wide, and
# one centred on the overlay stands at 100, both opened in
# `Component.onCompleted`, before the window has its size.
# Qt answers 0 for `Window.width` read on a Popup itself and warns that only
# an Item has a window: Ljós answers the window of the item the popup is in.

Feature: A popup's place follows the window it is in
  A popup is placed from its parent, which is an item: the window's
  overlay or the item it is declared in. Its size and its place can follow
  the window's width, read on the popup, on its content or on its parent,
  from the first frame on.

  Rule: The popup's place and size follow the window

    @qt-parity @api-QtQuick.Window.width
    Scenario: A place bound to the window width of the content item follows it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 400
          Popup {
            id: p
            objectName: "p"
            x: c.Window.width - 100
            width: 100; height: 100
            contentItem: Rectangle { id: c }
          }
          Component.onCompleted: p.open()
        }
        """
      Then the property "x" of "p" is 300
      And the property "contentItem.parent.x" of "p" is 300

    @qt-parity @api-QtQuick.Controls.Popup.parent
    Scenario: A popup opened as the application starts is placed from its parent's size
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 400
          Popup {
            id: p
            objectName: "p"
            parent: Overlay.overlay
            width: 200; height: 100
            x: (parent?.width ?? 0) / 2 - width / 2
          }
          Component.onCompleted: p.open()
        }
        """
      Then the property "x" of "p" is 100
      And the property "contentItem.parent.x" of "p" is 100

    @ljos-only @api-QtQuick.Window.width
    Scenario: A popup's own window width is the width of the window it is in
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 400
          Popup { objectName: "p"; width: Window.width; height: Window.height / 4 }
        }
        """
      Then the property "width" of "p" is 400
      And the property "height" of "p" is 100
      And the log has no warnings

  Rule: The checker knows a popup's parent and the overlay are items

    @ljos-only @headless @api-QtQuick.Controls.Popup.parent @api-QtQuick.Controls.Overlay.overlay
    Scenario: The parent of a popup and the overlay are read as items
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls as C
        Item {
          width: 400; height: 300
          C.Popup {
            parent: C.Overlay.overlay
            height: parent.height / 2
            property Item host: parent
            property Item layer: C.Overlay.overlay
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

  Rule: The design module's curves are lists an easing takes

    @ljos-only @headless @api-QtQuick.PropertyAnimation.easing
    Scenario: A curve of Motion is an easing's bezier curve
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Design
        Rectangle {
          width: 100; height: 100
          Behavior on x {
            NumberAnimation {
              duration: Motion.enterPanel
              easing.type: Easing.BezierSpline
              easing.bezierCurve: Motion.drawer
            }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    @ljos-only @api-QtQuick.PropertyAnimation.easing
    Scenario: An animation follows a curve of Motion as it follows the same list written out
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Design
        Item {
          id: root
          objectName: "root"
          width: 200; height: 100
          Rectangle { id: a; width: 10; height: 10 }
          Rectangle { id: b; width: 10; height: 10 }
          NumberAnimation {
            target: a; property: "x"; from: 0; to: 100; duration: 1000; running: true
            easing.type: Easing.BezierSpline; easing.bezierCurve: Motion.drawer
          }
          NumberAnimation {
            target: b; property: "x"; from: 0; to: 100; duration: 1000; running: true
            easing.type: Easing.BezierSpline; easing.bezierCurve: [0.32, 0.72, 0, 1, 1, 1]
          }
          readonly property bool same: a.x === b.x
          readonly property bool ahead: a.x > 60
        }
        """
      When 300 milliseconds pass
      Then the property "same" of "root" is true
      And the property "ahead" of "root" is true
