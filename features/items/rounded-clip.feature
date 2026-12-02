# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#clip-prop
#   https://doc.qt.io/qt-6/qml-qtquick-rectangle.html#radius-prop
#   docs/ARCHITECTURE.md (section 7.1: R, the reference renderer; B0, egui)
# Qt documents `clip` as the item's bounding rectangle, so a rounded
# Rectangle's children are drawn into its square corners there. Ljós clips
# them to the rounded shape: a card, a menu or an avatar with rounded corners
# then needs no mask. That is Ljós's own, so the scenarios are `@ljos-only`.

@ljos-only
Feature: A rounded Rectangle that clips clips to its rounded shape
  A Rectangle with a `radius` and `clip: true` hides what its children
  draw outside its rounded corners, not only outside its bounds, in
  Qt's QML and in Ljós's API alike. A corner of its own `topLeftRadius`
  and its family is cut as the Rectangle draws it.

  Scenario: A child is cut at the rounded corners
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 120; height: 80; color: "#ffffff"
        Rectangle {
          x: 10; y: 10; width: 100; height: 60; radius: 12
          color: "#ffffff"; clip: true
          Rectangle { width: 100; height: 20; color: "#ff0000" }
        }
      }
      """
    Then the pixel at 11, 11 of the window is "#ffffff"
    And the pixel at 108, 11 of the window is "#ffffff"
    And the pixel at 60, 15 of the window is "#ff0000"
    And the pixel at 11, 25 of the window is "#ff0000"

  Scenario: Ljós's API clips the same way
    Given the QML:
      """ljos
      import Ljos.Ui
      Rectangle {
        width: 120; height: 80; fill: "#ffffff"
        Rectangle {
          x: 10; y: 10; width: 100; height: 60; radius: 12
          fill: "#ffffff"; clip: true
          Rectangle { width: 100; height: 20; fill: "#ff0000" }
        }
      }
      """
    Then the pixel at 11, 11 of the window is "#ffffff"
    And the pixel at 60, 15 of the window is "#ff0000"

  Scenario: Each corner is cut by its own radius
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 120; height: 80; color: "#ffffff"
        Rectangle {
          x: 10; y: 10; width: 100; height: 60
          topLeftRadius: 0; topRightRadius: 16
          color: "#ffffff"; clip: true
          Rectangle { width: 100; height: 20; color: "#ff0000" }
        }
      }
      """
    Then the pixel at 11, 11 of the window is "#ff0000"
    And the pixel at 108, 11 of the window is "#ffffff"

  Scenario: A square Rectangle that clips still clips to its bounds
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 120; height: 80; color: "#ffffff"
        Rectangle {
          x: 10; y: 10; width: 100; height: 60
          color: "#ffffff"; clip: true
          Rectangle { x: -5; width: 110; height: 20; color: "#ff0000" }
        }
      }
      """
    Then the pixel at 11, 11 of the window is "#ff0000"
    And the pixel at 7, 15 of the window is "#ffffff"

  Scenario: A mirrored Rectangle rounds the corner it is mirrored to
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 120; height: 80; color: "#ffffff"
        Rectangle {
          x: 10; y: 10; width: 100; height: 60
          topLeftRadius: 16; topRightRadius: 0
          color: "#ffffff"; clip: true
          transform: Scale { origin.x: 50; xScale: -1 }
          Rectangle { width: 100; height: 20; color: "#ff0000" }
        }
      }
      """
    Then the pixel at 108, 11 of the window is "#ffffff"
    And the pixel at 11, 11 of the window is "#ff0000"

  Scenario: A Rectangle scaled wider than high has elliptic corners
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        width: 120; height: 80; color: "#ffffff"
        Rectangle {
          x: 10; y: 10; width: 50; height: 60; radius: 20
          color: "#ffffff"; clip: true
          transform: Scale { xScale: 2 }
          Rectangle { width: 50; height: 20; color: "#ff0000" }
        }
      }
      """
    Then the pixel at 25, 12 of the window is "#ffffff"
    And the pixel at 60, 15 of the window is "#ff0000"
