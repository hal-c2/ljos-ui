# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-propertybinding.html
# Verified on Qt 6.11.2 (qml6, offscreen), and what a binding that binds its property gives on 6.12.1.

@qt-parity
Feature: A binding that writes its own property
  A binding that gives its own property a value as it runs is replaced by that value, as by any
  other write: the property ends at the value written, not at the binding's result, and
  nothing is reported. The same goes for a binding it gives its own property: what reads the
  property gets what the new binding gives.

  Scenario: The property ends at the value the binding wrote
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property int n: { n = 5; return 3 }
      }
      """
    Then the property "n" of "root" is 5
    And the log has no warning matching "Binding loop"

  Scenario: What reads the property follows the binding it was given as it ran
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int n: 1
        property real v: next()
        property string is
        readonly property string shown: "v" + v
        function next() {
          if (n !== 2) return 10
          v = Qt.binding(() => root.n * 100)
          return 50
        }
        Component.onCompleted: {
          const all = [shown]
          for (const to of [2, 3, 9]) { n = to; all.push(shown) }
          is = all.join()
        }
      }
      """
    Then the property "is" of "root" is "v10,v200,v300,v900"
    And the log has no warnings

  # The scenarios here run each binding when it is put on, as Qt does. An application runs one
  # when something reads it: what reads this one is then what has the new binding run.
  @ljos-only
  Scenario: What reads the property has the new binding run where bindings run when read
    Given the application works out a binding only when it is read
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int n: 1
        property real v: next()
        property string is
        readonly property string shown: "v" + v
        function next() {
          if (n !== 2) return 10
          v = Qt.binding(() => root.n * 100)
          return 50
        }
        Component.onCompleted: {
          const all = [shown]
          for (const to of [2, 3, 9]) { n = to; all.push(shown) }
          is = all.join()
        }
      }
      """
    Then the property "is" of "root" is "v10,v200,v300,v900"
    And the log has no warnings

  Scenario: A binding that read the property before it was replaced is no loop
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int n: 1
        property real v: next()
        property string is
        function next() {
          if (n !== 2) return 10
          const old = v
          v = Qt.binding(() => root.n * 100)
          return old
        }
        Component.onCompleted: {
          const all = [v]
          for (const to of [2, 3, 9]) { n = to; all.push(v) }
          is = all.join()
        }
      }
      """
    Then the property "is" of "root" is "10,200,300,900"
    And the log has no warnings
