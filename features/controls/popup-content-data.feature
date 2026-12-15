# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#contentData-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#contentChildren-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#contentItem-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-pane.html#contentData-prop
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A popup's or pane's content lists are those of its content item
  contentData and contentChildren of a popup, a dialog, a drawer, a tool
  tip, a combo box's popup, a pane, a frame, a group box and a page are
  what their content item holds, as it holds it now: the delegates a
  Repeater in it made and an item put straight into the content item are
  there too. Given a new content item later, they list that item's
  content, and what was declared stays with the old one; what is pushed
  to contentData after that goes into the new content item.

  `look` sorts the names: Qt lists an item's resources before its
  children, and that order is not what these scenarios are about.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        Popup { id: popup; Text { objectName: "written" } Repeater { objectName: "rep"; model: 2; Text { objectName: "made" + index } } }
        Dialog { id: dialog; Text { objectName: "written" } Repeater { objectName: "rep"; model: 2; Text { objectName: "made" + index } } }
        Drawer { id: drawer; Text { objectName: "written" } Repeater { objectName: "rep"; model: 2; Text { objectName: "made" + index } } }
        ToolTip { id: tip; Text { objectName: "written" } Repeater { objectName: "rep"; model: 2; Text { objectName: "made" + index } } }
        Pane { id: pane; Text { objectName: "written" } Repeater { objectName: "rep"; model: 2; Text { objectName: "made" + index } } }
        Frame { id: frame; Text { objectName: "written" } Repeater { objectName: "rep"; model: 2; Text { objectName: "made" + index } } }
        GroupBox { id: group; Text { objectName: "written" } Repeater { objectName: "rep"; model: 2; Text { objectName: "made" + index } } }
        Page { id: page; Text { objectName: "written" } Repeater { objectName: "rep"; model: 2; Text { objectName: "made" + index } } }
        ComboBox { id: combo; model: 3 }
        readonly property var hosts: ({ popup, dialog, drawer, tip, pane, frame, group, page, combo: combo.popup })
        Component { id: column; Column { Text { objectName: "first" } Text { objectName: "second" } QtObject { objectName: "note" } } }
        Component { id: rows; Column { Repeater { objectName: "rows"; model: 2; Text { objectName: "row" + index } } } }
        Component { id: late; Text { objectName: "late" } }
        property string listed: ""; property string kids: ""; property bool lateInContent: false
        function names(l) { const r = []; for (let i = 0; i < l.length; i++) r.push(l[i].objectName); return r.sort().join(",") }
        function give(name, what) { hosts[name].contentItem = (what === "rows" ? rows : column).createObject() }
        function push(name) { const t = late.createObject(); hosts[name].contentData.push(t); lateInContent = t.parent === hosts[name].contentItem }
        function look(name) { listed = names(hosts[name].contentData); kids = names(hosts[name].contentChildren) }
      }
      """

  @api-QtQuick.Controls.Popup.contentData @api-QtQuick.Controls.Popup.contentChildren @api-QtQuick.Controls.Pane.contentData @api-QtQuick.Controls.Pane.contentChildren
  Scenario Outline: What a Repeater made among the declared content is listed with it
    When the method "look" of "root" is called with "<host>"
    Then the property "listed" of "root" is "made0,made1,rep,written"
    And the property "kids" of "root" is "made0,made1,rep,written"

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

  @api-QtQuick.Controls.Popup.contentItem @api-QtQuick.Controls.Pane.contentData
  Scenario Outline: A content item given later is what the lists show
    When the method "give" of "root" is called with "<host>"
    And the method "look" of "root" is called with "<host>"
    Then the property "listed" of "root" is "first,note,second"
    And the property "kids" of "root" is "first,second"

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
      | combo  |

  @api-QtQuick.Controls.Popup.contentData
  Scenario Outline: What is pushed after that goes into the new content item
    When the method "give" of "root" is called with "<host>"
    And the method "push" of "root" is called with "<host>"
    And the method "look" of "root" is called with "<host>"
    Then the property "lateInContent" of "root" is true
    And the property "listed" of "root" is "first,late,note,second"
    And the property "kids" of "root" is "first,late,second"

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
      | combo  |

  @api-QtQuick.Controls.Popup.contentChildren
  Scenario Outline: The rows a Repeater makes in a content item given later are listed
    When the method "give" of "root" is called with "<host>", "rows"
    And the method "look" of "root" is called with "<host>"
    Then the property "listed" of "root" is "row0,row1,rows"
    And the property "kids" of "root" is "row0,row1,rows"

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
      | combo  |
