# Sources:
#   features/README.md (the tier 1 cross-check step)
#   https://doc.qt.io/qt-6/qml-list.html
# Qt has no tiers, so this runs on Ljós only.

@ljos-only
Feature: The tiers agree on a list of numbers
  A list of whole numbers a binding gives back is the same list whichever
  tier ran it: a number is a number, held as an integer or not.

  Background:
    Given the file "Boxes.qml":
      """qml
      import QtQuick
      Item {
        property int length: 6
        property list<int> groups: []
        readonly property list<int> parts: groups.length > 0 ? groups : [length]
        property var held: [3, 3]
        readonly property var copied: held
      }
      """
    And the tier 1 cross-check is on

  @api-QtQml.list
  Scenario: A list of integers handed on by a binding does not differ
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Boxes { id: split; groups: [3, 3] }
        Boxes { id: whole }
        property string seen: JSON.stringify(split.parts) + " " + JSON.stringify(whole.parts)
          + " " + JSON.stringify(split.copied)
      }
      """
    Then the property "seen" of "root" is "[3,3] [6] [3,3]"
    And the log has no warning matching "tier 1 and tier 2 differ"
