# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-behavior.html#targetValue-prop
#   https://doc.qt.io/qt-6/qtqml-syntax-propertybinding.html
#   hal-c2/ljos-ui#1542 (the device's Behavior, which re-reads its target
#   after the handlers of `targetValue` have run)
# Measured on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A Behavior's target handler that writes the property again
  A handler of a Behavior's `targetValue` runs while the Behavior takes
  a new value, before its animation has started towards it. The write
  the Behavior is taking is not done yet, so it is the one the property
  goes to.

  A handler that writes the property again moves `targetValue` on to
  what it wrote, but the animation still goes to the value the Behavior
  was given. A handler that gives the property's own binding a new input
  asks that binding for a value while it is still giving one: that is a
  binding loop, reported as one, as it is without a Behavior. So is a
  handler that gives a new input to a binding a state gives the property.
  The binding keeps its value, and follows its input again when that
  changes next.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property real spot: 0
        property real source: 0
        property real follows: source
        property string pick: "blue"
        property color tint: pick
        property real input: 0
        property real fed: 0
        states: State { name: "feeding"; PropertyChanges { root.fed: root.input } }
        readonly property bool midway: spot > 0 && spot < 50
        readonly property var spotTarget: spotBehavior.targetValue
        readonly property bool tintIsRed: Qt.colorEqual(tint, "red")
        Behavior on spot {
          id: spotBehavior
          onTargetValueChanged: if (spotBehavior.targetValue === 50) root.spot = 80
          NumberAnimation { duration: 100 }
        }
        Behavior on follows {
          id: followsBehavior
          onTargetValueChanged: if (followsBehavior.targetValue === 50) root.source = 80
          NumberAnimation { duration: 100 }
        }
        Behavior on tint {
          id: tintBehavior
          onTargetValueChanged: if (Qt.colorEqual(tintBehavior.targetValue, "red")) root.pick = "green"
          ColorAnimation { duration: 100 }
        }
        Behavior on fed {
          id: fedBehavior
          onTargetValueChanged: if (fedBehavior.targetValue === 50) root.input = 80
          NumberAnimation { duration: 100 }
        }
      }
      """

  Scenario: A write the handler makes leaves the property going where it was sent
    When the property "spot" of "root" is set to 50
    And 500 milliseconds pass
    Then the property "spot" of "root" is 50
    And the property "spotTarget" of "root" is 80

  Scenario: The property is animated to where it was sent
    When the property "spot" of "root" is set to 50
    And 50 milliseconds pass
    Then the property "midway" of "root" is true

  Scenario: A binding the handler gives a new input is a loop
    When the property "source" of "root" is set to 50
    And 500 milliseconds pass
    Then the property "follows" of "root" is 50
    And the property "source" of "root" is 80
    And the log has a warning matching "Binding loop detected for property .follows."

  Scenario: A colour binding the handler gives a new input is a loop
    When the property "pick" of "root" is set to "red"
    And 500 milliseconds pass
    Then the property "tintIsRed" of "root" is true
    And the property "pick" of "root" is "green"
    And the log has a warning matching "Binding loop detected for property .tint."

  Scenario: After the loop the binding follows its input again
    When the property "source" of "root" is set to 50
    And 500 milliseconds pass
    And the property "source" of "root" is set to 20
    And 500 milliseconds pass
    Then the property "follows" of "root" is 20

  Scenario: A binding a state gives the property that the handler gives a new input is a loop
    When the property "input" of "root" is set to 50
    And the property "state" of "root" is set to "feeding"
    And 500 milliseconds pass
    Then the property "fed" of "root" is 50
    And the property "input" of "root" is 80
    And the log has a warning matching "Binding loop detected for property .fed."

  Scenario: A state's binding the handler gives a new input as it changes is a loop
    When the property "state" of "root" is set to "feeding"
    And the property "input" of "root" is set to 50
    And 500 milliseconds pass
    Then the property "fed" of "root" is 50
    And the property "input" of "root" is 80
    And the log has a warning matching "Binding loop detected for property .fed."

  Scenario: A state's binding follows its input again after the loop
    When the property "state" of "root" is set to "feeding"
    And the property "input" of "root" is set to 50
    And 500 milliseconds pass
    And the property "input" of "root" is set to 20
    And 500 milliseconds pass
    Then the property "fed" of "root" is 20
