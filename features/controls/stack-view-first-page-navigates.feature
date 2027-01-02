# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-stackview.html#initialItem-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-stackview.html#get-method
# Verified on Qt 6.11.2 (qml6, offscreen); the scenarios marked @qt-diverges
# say what qml6 does instead.

Feature: A StackView whose page navigates while it is being made
  Making the first page is no navigation, so that page may navigate: a
  start page that finds the user signed in goes on to the next one as it
  completes. The page it leaves is covered like any other by then.

  # qml6 shows the first page too, under the next one and as active as it: the
  # view shows the page it made whatever came on top of it meanwhile.
  @qt-diverges @api-QtQuick.Controls.StackView.initialItem
  Scenario Outline: A first page that asks for <what> is covered by it
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"; width: 300; height: 200
        property string seen: ""; property Item start: null
        Component { id: next; Item { objectName: "next" } }
        Component { id: first; Item { objectName: "first"
          Component.onCompleted: { root.start = this; stack.<call> } } }
        StackView { id: stack; objectName: "stack"; anchors.fill: parent; popEnter: null; popExit: null; initialItem: first }
        function look() { seen = stack.depth + " " + stack.currentItem.objectName + " " + start.visible + " " + (start.StackView.status === StackView.Active) }
        function back() { stack.pop(null) }
      }
      """
    When 600 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "<depth> next false false"
    When the method "back" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "1 first true true"

    Examples:
      | what                            | call                            | depth |
      | the next one                    | push(next)                      | 2     |
      | the next one with no transition | push(next, StackView.Immediate) | 2     |
      | the next two                    | push([next, next])              | 3     |

  @qt-parity @api-QtQuick.Controls.StackView.initialItem
  Scenario Outline: A first page that <what> is gone
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"; width: 300; height: 200; property string seen: ""; property int gone: 0
        Component { id: next; Item { objectName: "next" } }
        Component { id: first; Item { Component.onCompleted: stack.<call>; Component.onDestruction: root.gone++ } }
        StackView { id: stack; anchors.fill: parent; replaceEnter: null; replaceExit: null; initialItem: first }
        function look() { const c = stack.currentItem; seen = stack.depth + " " + (c ? c.objectName + " " + c.visible : c) }
      }
      """
    When 600 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "<seen>"
    And the property "gone" of "root" is 1

    Examples:
      | what             | call          | seen        |
      | is replaced      | replace(next) | 1 next true |
      | clears the stack | clear()       | 0 null      |

  # qml6 shows the page it was asked to load, under the ones that cover it.
  @qt-diverges @api-QtQuick.Controls.StackView.get @api-QtQuick.Controls.StackView.find
  Scenario Outline: A covered page that <call> loads stays covered
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"; width: 300; height: 200; property string seen: ""
        Component { id: page; Item { property string tag } }
        StackView { id: stack; objectName: "stack"; anchors.fill: parent; popEnter: null; popExit: null }
        function load() {
          stack.push([page, { tag: "a" }, page, { tag: "b" }])
          const p = stack.<call>
          seen = p.tag + " " + p.visible + " " + stack.currentItem.tag
        }
        function back() { stack.pop(); seen = stack.currentItem.tag + " " + stack.currentItem.visible }
      }
      """
    When the method "load" of "root" is called
    Then the property "seen" of "root" is "a false b"
    When the method "back" of "root" is called
    Then the property "seen" of "root" is "a true"

    Examples:
      | call                                            |
      | get(0, StackView.ForceLoad)                     |
      | find((p) => p.tag === "a", StackView.ForceLoad) |

  @qt-parity @api-QtQuick.Controls.StackView.get
  Scenario: An item that is there twice stays shown when the covered place loads it
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"; width: 300; height: 200; property string seen: ""
        Item { id: page }
        StackView { id: stack; anchors.fill: parent }
        function load() {
          stack.push([page, page], StackView.Immediate)
          seen = (stack.get(0, StackView.ForceLoad) === page) + " " + page.visible + " " + (stack.currentItem === page)
        }
      }
      """
    When the method "load" of "root" is called
    Then the property "seen" of "root" is "true true true"
