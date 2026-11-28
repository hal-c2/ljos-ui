# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-accessible.html
#   features/README.md (the Given steps)
# The Qt oracle cannot read the accessibility tree through QML alone, so these
# scenarios run on Ljós only.

@ljos-only @a11y
Feature: An assistive technology listens from before a file is loaded
  A scenario that loads its own file says, in the order it happens, that an
  assistive technology is listening and then that the file is loaded: the
  tree is read as the file is, and follows each change from then on.

  Background:
    Given the file "Main.qml":
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        width: 400; height: 400
        Button { objectName: "go"; text: "Go" }
      }
      """

  Scenario: Listening before the load reads the tree as the file is loaded
    Given an assistive technology is listening
    When "Main.qml" is loaded
    Then the accessibility tree has a "button" named "Go"

  Scenario: The tree heard from before the load follows a change
    Given an assistive technology is listening
    When "Main.qml" is loaded
    And the property "text" of "go" is set to "Stop"
    Then the accessibility tree has a "button" named "Stop"
    And the accessibility tree has no "button" named "Go"
