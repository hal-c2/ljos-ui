# Sources:
#   docs/ARCHITECTURE.md (sections 12.1 and 19.4)
#   features/components/ui-form-files.feature (what a `.ui.qml` file is, which Qt answers the same)
# Qt does not reload files as they run, so this runs on Ljós only.
# https://github.com/hal-c2/ljos-ui/issues/2067

@ljos-only
Feature: An edit of a .ui.qml file reaches the files that use its type
  A form `PanelForm.ui.qml` is used as `PanelForm`, so no file that uses it
  has its file's name. The files that use it are compiled again when what it
  declares changes, as they are for any other component.

  Background:
    Given the file "Base.qml":
      """qml
      import QtQuick
      Item {
        property int p: 1
        readonly property int own: p
        function write(v: int) { p = v }
      }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      Item {
        objectName: "root"
        PanelForm { id: used }
        property string got: used.own + " " + used.p
        function write() { used.write(3) }
      }
      """

  Scenario: The form gains a property of its base's name
    Given the file "PanelForm.ui.qml":
      """qml
      import QtQuick
      Base { }
      """
    When "Main.qml" is loaded
    And the method "write" of "root" is called
    Then the property "got" of "root" is "3 3"
    When the file "PanelForm.ui.qml" is changed to:
      """qml
      import QtQuick
      Base { property int p: 5 }
      """
    And a reload happens
    Then there is no reload error
    And the property "got" of "root" is "3 5"

  Scenario: The form changes the type of a property a file that uses it sets
    Given the file "PanelForm.ui.qml":
      """qml
      import QtQuick
      Item { property int level: 4 }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      Item {
        objectName: "root"
        PanelForm { id: used; level: 7 }
        property string got: typeof used.level + " " + used.level
      }
      """
    When "Main.qml" is loaded
    Then the property "got" of "root" is "number 7"
    When the file "PanelForm.ui.qml" is changed to:
      """qml
      import QtQuick
      Item { property color level: "red" }
      """
    And a reload happens
    Then the reload error is in "Main.qml" at line 4
    And the reload error matches "color expected"
