# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-stackview.html
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A StackView drops a request with something in it that is no page
  A page is an item, a component or the address of one. With any other
  object among the pages of a request, the view takes none of them: the
  pages before and after it stay out too, and the shown page stays.

  @api-QtQuick.Controls.StackView.push @api-QtQuick.Controls.StackView.replace
  Scenario Outline: <request> changes nothing
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        objectName: "root"
        property string seen
        component Tool: Window { }
        component Data: QtObject { }
        Tool { id: tool }
        Data { id: plain }
        Item { id: page }
        Item { id: a }
        Item { id: b }
        StackView { id: stack; objectName: "stack"; initialItem: page }
        StackView { id: bare }
        function told(view, given) { return (given === null) + " " + view.depth }
        function ask() {
          seen = told(stack, stack.<request>)
          seen += ", " + told(bare, bare.<request>)
          seen += ", " + (stack.currentItem === page) + " " + a.z + " " + b.z
        }
      }
      """
    When the method "ask" of "root" is called
    Then the property "seen" of "root" is "true 1, true 0, true 0 0"
    And the log has 2 warnings matching "QML StackView: <asked>: <type> is not supported. Must be Item or Component."

    Examples:
      | request                       | asked   | type |
      | push([a, tool, { z: 5 }])     | push    | Tool |
      | push([a, tool, { z: 5 }, b])  | push    | Tool |
      | push([a, tool])               | push    | Tool |
      | push([tool, a])               | push    | Tool |
      | push([a, plain])              | push    | Data |
      | push([tool, plain, a])        | push    | Tool |
      | push(a, tool)                 | push    | Tool |
      | push(tool, { z: 5 })          | push    | Tool |
      | replace([a, tool, { z: 5 }])  | replace | Tool |
      | replace([a, plain])           | replace | Data |
      | replace(null, [a, tool])      | replace | Tool |

  @api-QtQuick.Controls.StackView.push
  Scenario Outline: What is no object in <pages> is skipped, and the pages come
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        objectName: "root"
        property string seen
        Item { id: a }
        Item { id: b }
        StackView { id: stack }
        function ask() {
          stack.push(<pages>)
          seen = stack.depth + " " + (stack.currentItem === b)
        }
      }
      """
    When the method "ask" of "root" is called
    Then the property "seen" of "root" is "2 true"
    And the log has no warnings

    Examples:
      | pages                  |
      | [a, null, b]           |
      | [a, undefined, b]      |
      | [a, { z: 5 }, null, b] |

  # Qt 6.12.1 puts in the page before the window once more, and crashes when
  # there is none before it. Ljós drops the request, as `push` does.
  @qt-diverges @api-QtQuick.Controls.StackView.pushItems
  @api-QtQuick.Controls.StackView.replaceCurrentItem
  Scenario Outline: <request> changes nothing either
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        objectName: "root"
        property string seen
        component Tool: Window { }
        Tool { id: tool }
        Item { id: page }
        Item { id: a }
        StackView { id: stack; initialItem: page }
        function ask() {
          const given = stack.<request>
          seen = given + " " + stack.depth + " " + (stack.currentItem === page) + " " + a.z
        }
      }
      """
    When the method "ask" of "root" is called
    Then the property "seen" of "root" is "null 1 true 0"
    And the log has a warning matching "QML StackView: <asked>: Tool is not supported. Must be Item or Component."

    Examples:
      | request                                 | asked              |
      | pushItems([a, tool, { z: 5 }])          | pushItems          |
      | pushItems([tool, a])                    | pushItems          |
      | replaceCurrentItem([a, tool, { z: 5 }]) | replaceCurrentItem |
