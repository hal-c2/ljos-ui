# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-behavior.html#targetValue-prop
#   https://doc.qt.io/qt-6/qtqml-syntax-propertybinding.html
#   hal-c2/ljos-ui#1615 (whether a handler that a Behavior's binding loop
#   wakes is held with the binding)
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A handler the input's change wakes inside a Behavior's binding loop
  A handler of a Behavior's `targetValue` that gives the property's own
  binding a new input is a binding loop (behavior-target-handler-writes).
  A handler of that input which the new input wakes runs inside the same
  change, before the binding is let go: what it writes reaches the
  binding while it still gives its value, so it is part of the loop, and
  the binding keeps the value it had. The binding is not left held: it
  follows its input again when that changes next.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property real source: 0; property real follows: source
        property bool once: false
        onSourceChanged: if (!once && source === 80) { once = true; root.source = 20 }
        Behavior on follows {
          id: followsBehavior
          onTargetValueChanged: if (followsBehavior.targetValue === 50) root.source = 80
          NumberAnimation { duration: 100 }
        }
      }
      """

  Scenario: What the woken handler writes is part of the loop
    When the property "source" of "root" is set to 50
    And 500 milliseconds pass
    Then the log has a warning matching "Binding loop detected for property .follows."
    And the property "source" of "root" is 20
    And the property "follows" of "root" is 50

  Scenario: After that loop the binding follows its input again
    When the property "source" of "root" is set to 50
    And 500 milliseconds pass
    And the property "source" of "root" is set to 30
    And 500 milliseconds pass
    Then the property "follows" of "root" is 30
