# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menu.html (contentModel, addItem, insertItem)
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#contentItem-prop
#   https://github.com/hal-c2/ljos-ui/issues/1691
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: The items of a menu whose content item was replaced
  A menu's items are in one place at a time: the content item the menu has
  now. A list that was replaced keeps none of them and gets no new ones.

  `seen` is the text of each item in the menu's content item, from the top.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"
        property string seen: ""; property Item old
        Component { id: list; ListView { implicitHeight: 200; implicitWidth: 90; model: m.contentModel } }
        Component { id: column; Column {} }
        Component { id: extra; MenuItem { text: "new" } }
        Menu { id: early; MenuItem { text: "a" } MenuItem { text: "b" } }
        Component.onCompleted: { early.contentItem = column.createObject(root); early.open() }
        Menu { id: m; MenuItem { text: "a" } MenuItem { text: "b" } }
        function put(item) { old = m.contentItem; m.contentItem = item }
        function give(kind) { put((kind === "list" ? list : column).createObject(root)) }
        function giveBack() { put(old) }
        function open() { m.open() }
        function giveAndOpen(kind) { give(kind); open() }
        function openAndGive(kind) { open(); give(kind) }
        function openAndClose() { open(); m.close() }
        function closeAndGive(kind) { m.close(); give(kind) }
        function add() { m.addItem(extra.createObject(root)) }
        function rowsIn(item) { return Array.from((item.contentItem || item).children).filter(k => k.text !== undefined).sort((a, b) => a.y - b.y).map(k => k.text).join(",") }
        function look() { seen = rowsIn(m.contentItem) }
        function lookEarly() { seen = rowsIn(early.contentItem) }
      }
      """

  @qt-parity @api-QtQuick.Controls.Menu.contentModel
  Scenario Outline: A list given to a menu has every item after <first> and <then>
    When the method "<first>" of "root" is called with "list"
    And 500 milliseconds pass
    And the method "<then>" of "root" is called with "list"
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "a,b"

    Examples:
      | first        | then        |
      | giveAndOpen  | look        |
      | openAndGive  | look        |
      | open         | give        |
      | openAndClose | giveAndOpen |

  @qt-parity @api-QtQuick.Controls.Menu.addItem
  Scenario: An item added after a list was replaced is in the new list
    When the method "giveAndOpen" of "root" is called with "list"
    And 100 milliseconds pass
    And the method "give" of "root" is called with "list"
    And 100 milliseconds pass
    And the method "add" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "a,b,new"

  # Qt 6.12 leaves the items with the list that was replaced last.
  @qt-diverges
  Scenario: A list given back has the items again
    When the method "giveAndOpen" of "root" is called with "list"
    And 100 milliseconds pass
    And the method "give" of "root" is called with "list"
    And 100 milliseconds pass
    And the method "giveBack" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "a,b"

  # Qt 6.12 leaves the items it had in the list that was replaced; Ljós
  # puts a menu's items in whatever content item the menu has.
  Rule: A content item that is no view

    @qt-diverges
    Scenario Outline: A column given to a menu has every item after <first> and <then>
      When the method "<first>" of "root" is called with "column"
      And 500 milliseconds pass
      And the method "<then>" of "root" is called with "column"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "a,b"

      Examples:
        | first        | then        |
        | giveAndOpen  | look        |
        | openAndGive  | look        |
        | open         | give        |
        | openAndClose | giveAndOpen |

    @qt-diverges
    Scenario Outline: A column that replaces a column has every item after <first> and <then>
      When the method "<first>" of "root" is called with "column"
      And 500 milliseconds pass
      And the method "<then>" of "root" is called with "column"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "a,b"
      When the method "add" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "a,b,new"

      Examples:
        | first       | then         |
        | giveAndOpen | give         |
        | openAndGive | give         |
        | giveAndOpen | closeAndGive |
        | give        | give         |
        | give        | giveAndOpen  |

    @qt-diverges
    Scenario: A column given when the application starts has every item
      When 100 milliseconds pass
      And the method "lookEarly" of "root" is called
      Then the property "seen" of "root" is "a,b"

    @qt-diverges
    Scenario: An item added after a column replaced a list is in the column
      When the method "giveAndOpen" of "root" is called with "list"
      And 100 milliseconds pass
      And the method "give" of "root" is called with "column"
      And 100 milliseconds pass
      And the method "add" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "a,b,new"
