# Sources:
#   docs/DIALECT.md (§4.1 the modules)
#   https://doc.qt.io/qt-6/qml-qt-labs-synchronizer-synchronizer.html
# The same numbers as synchronizer.feature's first scenarios, held by the
# file in Ljós's API, where `Synchronizer` is `Ljos.Core`'s.

Feature: Ljos.Core's Synchronizer keeps properties in step
  Ljós's API has Qt's `Synchronizer` in `Ljos.Core` as it is, so a file
  that imports `Ljos.Core` ties properties together as `Qt.labs.synchronizer`
  does, and `ljos migrate` lowers that import to `Ljos.Core`.

  @ljos-only
  Scenario: A file of Ljós's API keeps properties in step with Ljos.Core's Synchronizer
    Given the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
        id: root
        objectName: "ljos"
        property int base: 3
        property int a: base * 2
        property int b: 1
        property int c: 0
        Synchronizer {
          sourceObject: root; sourceProperty: "a"
          targetObject: root; targetProperty: "b"
        }
        Synchronizer on c { property alias source: root.base }
      }
      """
    Then the property "b" of "ljos" is 6
    And the property "c" of "ljos" is 3
    When the property "b" of "ljos" is set to 20
    Then the property "a" of "ljos" is 20
    And the property "base" of "ljos" is 3
    And the log has no warnings
