# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#contentData-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-pane.html#contentData-prop
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: A popup's or pane's contentData is edited as its content item's data
  A popup's or pane's contentData is its content item's data
  (popup-content-data.feature), so editing either one edits both. An object
  pushed straight into the content item's data is listed in contentData.
  Emptying contentData empties the content item, so the next push lists
  only what was pushed.

  `look` sorts the names, as in popup-content-data.feature.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        Popup { id: popup; Text { objectName: "written" } }
        Dialog { id: dialog; Text { objectName: "written" } }
        Drawer { id: drawer; Text { objectName: "written" } }
        ToolTip { id: tip; Text { objectName: "written" } }
        Pane { id: pane; Text { objectName: "written" } }
        Frame { id: frame; Text { objectName: "written" } }
        GroupBox { id: group; Text { objectName: "written" } }
        Page { id: page; Text { objectName: "written" } }
        readonly property var hosts: ({ popup, dialog, drawer, tip, pane, frame, group, page })
        Component { id: note; QtObject { objectName: "note" } }
        Component { id: late; Text { objectName: "late" } }
        property string listed: ""; property string kids: ""
        function names(l) { const r = []; for (let i = 0; i < l.length; i++) r.push(l[i].objectName); return r.sort().join(",") }
        function poke(name) { hosts[name].contentItem.data.push(note.createObject()) }
        function empty(name) { hosts[name].contentData.length = 0; hosts[name].contentData.push(late.createObject()) }
        function look(name) { listed = names(hosts[name].contentData); kids = names(hosts[name].contentChildren) }
      }
      """

  @qt-parity @api-QtQuick.Controls.Popup.contentData @api-QtQuick.Controls.Pane.contentData
  Scenario Outline: An object pushed into the content item's data is listed in contentData
    When the method "poke" of "root" is called with "<host>"
    And the method "look" of "root" is called with "<host>"
    Then the property "listed" of "root" is "note,written"
    And the property "kids" of "root" is "written"

    Examples:
      | host   |
      | popup  |
      | dialog |
      | drawer |
      | tip    |
      | pane   |
      | frame  |
      | group  |
      | page   |

  @qt-parity @api-QtQuick.Controls.Popup.contentData @api-QtQuick.Controls.Pane.contentData
  Scenario Outline: Emptying contentData empties the content item, and a push after lists only itself
    When the method "empty" of "root" is called with "<host>"
    And the method "look" of "root" is called with "<host>"
    Then the property "listed" of "root" is "late"
    And the property "kids" of "root" is "late"

    Examples:
      | host   |
      | popup  |
      | dialog |
      | drawer |
      | tip    |
      | pane   |
      | frame  |
      | group  |
      | page   |
