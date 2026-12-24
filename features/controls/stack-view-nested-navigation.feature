# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-stackview.html
# Verified on Qt 6.12.1 (qml6, offscreen); the scenarios marked @qt-diverges
# say what qml6 does instead.

@qt-parity
Feature: A StackView asked to navigate while it navigates
  A page may ask its StackView to go somewhere else while the view is still
  on its way: as the page is made, or as it is told that it comes or goes.
  The view refuses with a warning and ends where the first call takes it.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"; width: 300; height: 200
        property string on: ""; property string act: ""; property string seen: ""; property string log: ""
        component Page: Item { property string tag
          function turn(at) { if (root.on === at) { root.on = ""; root.seen = "" + root.go(root.act, "n") } }
          Component.onCompleted: turn("completed")
          Component.onDestruction: if (tag === "l") root.log += tag + ":destroyed "
          StackView.onActivating: turn("activating")
          StackView.onDeactivated: turn("deactivated")
          StackView.onRemoved: turn("removed") }
        Component { id: page; Page {} }
        Component { id: noItem; QtObject { Component.onCompleted: stack.get(2, StackView.ForceLoad) } }
        StackView { id: stack; objectName: "stack"; anchors.fill: parent; pushEnter: null; pushExit: null
          popEnter: null; popExit: null; replaceEnter: null; replaceExit: null }
        Component.onCompleted: { go("push", "a"); go("push", "b") }
        function go(way, tag) { return way === "push" ? stack.push(page, { tag }) : way === "pop" ? stack.pop() : way === "clear" ? stack.clear() : stack.replace(page, { tag }) }
        function nest(way, at, inner) { on = at; act = inner; go(way, "c") }
        function tags() { let l = []; for (let i = 0; i < stack.depth; ++i) l.push(stack.get(i).tag); log = l.join(" ") }
        function look() { stack.push([page, { tag: "l" }, page, { tag: "c" }]); on = "completed"; act = "clear"; const p = stack.get(2, StackView.ForceLoad); seen += " " + p }
        function pushNoItem() { stack.push([page, { tag: "l" }, noItem]) }
      }
      """

  @api-QtQuick.Controls.StackView.push @api-QtQuick.Controls.StackView.pop @api-QtQuick.Controls.StackView.replace @api-QtQuick.Controls.StackView.clear
  Scenario Outline: A <inner> as a page is told "<at>" by a <way> is refused
    When the method "nest" of "root" is called with "<way>", "<at>", "<inner>"
    Then the property "seen" of "root" is "<answer>"
    And the log has a warning matching "QML StackView: cannot <inner> while already in the process of completing a <way>"
    When the method "tags" of "root" is called
    Then the property "log" of "root" is "<pages>"

    Examples:
      | way     | at          | inner   | answer    | pages |
      | push    | completed   | pop     | null      | a b c |
      | push    | activating  | replace | null      | a b c |
      | push    | deactivated | clear   | undefined | a b c |
      | pop     | activating  | push    | undefined | a     |
      | pop     | removed     | pop     | null      | a     |
      | replace | completed   | push    | undefined | a c   |
      | replace | removed     | clear   | undefined | a c   |
      | clear   | removed     | push    | undefined |       |

  # Making a page to look at it is no navigation, so its page may navigate.
  # Qt crashes: it goes on with the entry the clear has freed.
  @qt-diverges @api-QtQuick.Controls.StackView.get
  Scenario: A page loaded for a look that clears the stack is not handed out
    When the method "look" of "root" is called
    And 50 milliseconds pass
    Then the property "seen" of "root" is "undefined null"
    And the property "depth" of "stack" is 0
    And the property "log" of "root" is "l:destroyed "

  # qml6 keeps the pages under the one it could not make, the loaded one too.
  @qt-diverges @api-QtQuick.Controls.StackView.push
  Scenario: A page loaded under one that cannot be made goes with it
    When the method "pushNoItem" of "root" is called
    And 50 milliseconds pass
    Then the property "depth" of "stack" is 2
    And the property "log" of "root" is "l:destroyed "
