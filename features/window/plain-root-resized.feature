# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-window.html#attached-properties
#   features/README.md (the step "When the window is W by H pixels")

@ljos-only
Feature: The window of a plain root takes a new size
  An application laid out for a narrow window and a wide one asks
  `Window.width`, not its root's width, which it may have set itself. When
  the window is resized, what `Window.width` and `Window.height` say, and
  the size of what the window shows, follow; a root with a size of its own
  keeps it.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 1000; height: 600
        property real ww: Window.width
        property real wh: Window.height
        property real ownWidth: Window.window.width
        property real shownIn: parent.width
        property bool narrow: Window.width < 768
      }
      """

  Scenario: Before it is resized, the window is the scenario's
    Then the property "ww" of "root" is 400
    And the property "wh" of "root" is 400
    And the property "narrow" of "root" is true

  Scenario: Resized, the window says its new size
    When the window is 1280 by 800 pixels
    Then the property "ww" of "root" is 1280
    And the property "wh" of "root" is 800
    And the property "ownWidth" of "root" is 1280
    And the property "shownIn" of "root" is 1280
    And the property "narrow" of "root" is false
    And the property "width" of "root" is 1000

  Scenario: Made narrow again, it says so
    When the window is 1280 by 800 pixels
    And the window is 390 by 800 pixels
    Then the property "ww" of "root" is 390
    And the property "narrow" of "root" is true
    And the property "height" of "root" is 600
