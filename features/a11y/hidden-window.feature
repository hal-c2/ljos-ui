# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-accessible.html
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
#   docs/ARCHITECTURE.md (section 14)
# The Qt oracle cannot read the accessibility tree through QML alone, so these
# scenarios run on Ljós only (a QAccessible helper would be needed to verify them on Qt).

@ljos-only @a11y
Feature: A hidden window in the accessibility tree
  The items of a hidden window read visible, but nobody can see them, so
  an assistive technology is told of them only while the window is shown.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Window {
        visible: true; width: 200; height: 100
        Window {
          objectName: "win"; width: 80; height: 60
          Item {
            width: 80; height: 40
            Accessible.role: Accessible.ToolBar
            Accessible.name: "Tools"
            Rectangle {
              objectName: "save"
              width: 80; height: 30
              Accessible.role: Accessible.Button
              Accessible.name: "Save"
            }
          }
        }
      }
      """
    And an assistive technology is listening

  @api-QtQuick.Window.visible
  Scenario: The items of a window that was never shown are left out
    Then the accessibility tree has no "button" named "Save"

  @api-QtQuick.Window.visible
  Scenario: The items of a window are told once it is shown
    When the property "visible" of "win" is set to true
    Then the "button" named "Save" is inside the "toolbar" named "Tools"

  @api-QtQuick.Window.visible
  Scenario: A window hidden again takes its items out
    When the property "visible" of "win" is set to true
    And the property "visible" of "win" is set to false
    Then the accessibility tree has no "button" named "Save"

  @api-QtQuick.Window.visible
  Scenario: A window shown a second time tells its items again
    When the property "visible" of "win" is set to true
    And the property "visible" of "win" is set to false
    And the property "visible" of "win" is set to true
    Then the "button" named "Save" is inside the "toolbar" named "Tools"
