# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-stackview.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A StackView says why it does nothing
  A call that cannot be done changes nothing, returns null and says in the
  log what was wrong with it. Asking for what already is, such as popping
  to the page on top, is no mistake and says nothing.

  Scenario Outline: The log says why <call> on a stack of <depth> does nothing
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        objectName: "root"
        property string seen: ""
        Component { id: page; Item {} }
        Item { id: other }
        StackView { id: stack }
        function ask() {
          for (let i = 0; i < <depth>; ++i) stack.push(page, StackView.Immediate)
          const top = stack.currentItem
          seen = stack.<call> + " " + stack.depth + " " + (stack.currentItem === top)
        }
      }
      """
    When the method "ask" of "root" is called
    Then the property "seen" of "root" is "null <depth> true"
    And the log has a warning matching "QML StackView: <says>"

    Examples:
      | call             | depth | says                                                      |
      | popToIndex(3)    | 3     | popToIndex: index 3 is out of bounds [(]3 item[(]s[)][)]  |
      | popToIndex(-1)   | 3     | popToIndex: index -1 is out of bounds [(]3 item[(]s[)][)] |
      | popToIndex(0)    | 0     | popToIndex: index 0 is out of bounds [(]0 item[(]s[)][)]  |
      | popCurrentItem() | 0     | pop: no items to pop                                      |
      | popToItem(other) | 0     | pop: no items to pop                                      |
      | popToItem(null)  | 2     | pop: item cannot be null                                  |
      | popToItem(other) | 2     | pop: can't find item to pop: (QQuick)?Item                |
      | pop(other)       | 2     | pop: can't find item to pop: (QQuick)?Item                |
      | push()           | 1     | push: missing arguments                                   |
      | push(5)          | 1     | push: nothing to push                                     |
      | push([])         | 1     | push: nothing to push                                     |
      | push(null)       | 1     | push: nothing to push                                     |
      | replace()        | 1     | replace: missing arguments                                |
      | replace([])      | 1     | replace: nothing to push                                  |
      | replace(null, 5) | 1     | replace: nothing to push                                  |

  Scenario Outline: <call> on a stack of <depth> says nothing
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        objectName: "root"
        property string seen: ""
        Component { id: page; Item {} }
        Item { id: other }
        StackView { id: stack }
        function ask() {
          for (let i = 0; i < <depth>; ++i) stack.push(page, StackView.Immediate)
          seen = stack.<call> + " " + stack.depth
        }
      }
      """
    When the method "ask" of "root" is called
    Then the property "seen" of "root" is "null <depth>"
    And the log has no warnings

    Examples:
      | call                         | depth |
      | popToIndex(1)                | 2     |
      | popToItem(stack.currentItem) | 2     |
      | pop()                        | 0     |
      | pop()                        | 1     |
      | pop(other)                   | 1     |
      | get(9)                       | 1     |
