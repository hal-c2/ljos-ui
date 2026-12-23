# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-behavior.html#targetValue-prop
#   https://doc.qt.io/qt-6/qml-qtquick-propertychanges.html
#   hal-c2/ljos-ui#1582 (a handler that feeds the binding the Behavior is
#   taking a value from)
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A Behavior's target handler that feeds a state's binding
  A binding a state gives a property is the property's binding while the
  state is applied. A handler of the property's Behavior that gives that
  binding a new input asks it for a value while it is still giving one,
  as with the property's own binding: that is a binding loop, reported as
  one, whether the state is applied after the input changes or before.
  The binding keeps its value, and follows its input again when that
  changes next.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property real input: 0
        property real fed: 0
        states: State { name: "feeding"; PropertyChanges { root.fed: root.input } }
        Behavior on fed {
          id: fedBehavior
          onTargetValueChanged: if (fedBehavior.targetValue === 50) root.input = 80
          NumberAnimation { duration: 100 }
        }
      }
      """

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
