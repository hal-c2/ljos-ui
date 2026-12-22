# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-propertychanges.html
#   https://doc.qt.io/qt-6/qml-qtqml-binding.html
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#implicitWidth-prop
#   hal-c2/ljos-ui#1615 (a state takes over no implicit size a file may
#   not assign)
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A state or a Binding takes over no property a file may not assign
  What a file may not assign, as the implicit size a text or a positioner
  works out, a state and a Binding do not take over either. Written
  through an id inside a PropertyChanges or a Binding, the file is
  refused, as a binding written in the object is. Named through a
  target, it is warned of when the state is entered or the Binding takes
  hold, and the item keeps the size it works out.

  Scenario Outline: A file that gives a <type>'s implicit width through its id in a <element> is refused
    Given the file "Taken.qml":
      """qml
      import QtQuick
      Item {
        <type> { id: sized }
        <given>
      }
      """
    Then loading "Taken.qml" is rejected

    Examples:
      | type | element         | given                                                          |
      | Text | PropertyChanges | states: State { PropertyChanges { sized.implicitWidth: 500 } } |
      | Row  | PropertyChanges | states: State { PropertyChanges { sized.implicitWidth: 500 } } |
      | Text | Binding         | Binding { sized.implicitWidth: 500 }                           |
      | Row  | Binding         | Binding { sized.implicitWidth: 500 }                           |

  Scenario Outline: A state whose PropertyChanges targets a <type> keeps off its implicit width
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        <type> { id: sized; objectName: "sized"; Rectangle { width: 30; height: 10 } }
        states: State { name: "wide"; PropertyChanges { target: sized; implicitWidth: 500 } }
      }
      """
    When the property "state" of "root" is set to "wide"
    Then the log has a warning matching "PropertyChanges: Cannot assign to read-only property .implicitWidth."
    And the property "implicitWidth" of "sized" is 30

    Examples:
      | type   |
      | Row    |
      | Column |

  Scenario: A Binding that targets a Row keeps off its implicit width
    Given the QML:
      """qml
      import QtQuick
      Item {
        Row { id: row; objectName: "row"; Rectangle { width: 30; height: 10 } }
        Binding { target: row; property: "implicitWidth"; value: 99 }
      }
      """
    Then the log has a warning matching "Binding: Property 'implicitWidth' on Row is read-only."
    And the property "implicitWidth" of "row" is 30
