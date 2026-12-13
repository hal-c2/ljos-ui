# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/1301
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html#platform-prop
#   https://doc.qt.io/qt-6/qml-qtquick-safearea.html
#
# @ljos-only: Qt names only the system it runs on, and its offscreen
# window has no title bar over its content.

@ljos-only
Feature: A scene shown as another system lays it out
  A test or a picture can say which system the application runs on and
  how much of the window a title bar drawn over it covers, so a window
  that lays itself out one way on macOS can be seen that way on any
  machine.

  Background:
    Given the file "Shell.qml":
      """qml
      import QtQuick
      Rectangle {
          objectName: "root"
          width: 200; height: 120
          property string os: Qt.platform.os
          property bool drawsOwnControls: Qt.platform.os !== "osx"
          property real bandTop: band.y
          Rectangle {
              id: band
              y: parent.SafeArea.margins.top
              width: parent.width; height: 24
          }
      }
      """

  @api-QtQml.Qt.platform
  Scenario: The application sees the system it is told it runs on
    Given the application runs on "osx"
    When "Shell.qml" is loaded
    Then the property "os" of "root" is "osx"
    And the property "drawsOwnControls" of "root" is false

  @api-QtQuick.SafeArea.margins
  Scenario: The content starts clear of a title bar drawn over it
    Given the application runs on "osx"
    And a title bar covers the top 28 pixels of the window
    When "Shell.qml" is loaded
    Then the property "bandTop" of "root" is 28

  Scenario: Without either, the application is where it runs
    When "Shell.qml" is loaded
    Then the property "bandTop" of "root" is 0
