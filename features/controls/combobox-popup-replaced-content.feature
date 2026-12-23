# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html (delegateModel, popup)
#   https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html (delegateModel, popup)
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#contentItem-prop
#   https://github.com/hal-c2/ljos-ui/issues/1691 (the rows a column was left without)
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: The rows of a popup list whose content item was replaced
  The rows of a combo box's or a search field's popup are one object each,
  in one place at a time. When the popup gets another content item, the
  rows go there: a list that was replaced keeps none of them and gets no
  new ones, whether it goes with the change or the application holds it.

  `seen` is the text of each row in the popup's content item, from the top,
  and `kept` of each row in the one it replaced; `made` counts the rows ever
  made.

  # Qt 6.12 makes no rows under a content item that is no view; Ljós makes
  # one for every row there.
  Rule: A column in the declaration of the popup the control has

    @qt-diverges
    Scenario Outline: The column of a <control> opened at once has the rows of <rows>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQml.Models
        Item {
          id: root; objectName: "root"
          property int made: 0; property string seen: ""
          ListModel { id: list; ListElement { name: "a" } ListElement { name: "b" } ListElement { name: "c" } }
          ObjectModel { id: objects; Item {} Item {} Item {} }
          <control> {
            id: c; <model>: <rows>
            delegate: ItemDelegate { width: 90; height: 20; text: index; Component.onCompleted: root.made++ }
            popup.contentItem: Column { id: column }
          }
          function look() { seen = Array.from(column.children).map(k => k.text).join(",") }
          Component.onCompleted: c.popup.open()
        }
        """
      When 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "0,1,2"
      And the property "made" of "root" is 3

      Examples:
        | control     | model           | rows            |
        | ComboBox    | model           | list            |
        | ComboBox    | model           | ["a", "b", "c"] |
        | ComboBox    | model           | 3               |
        | ComboBox    | model           | objects         |
        | SearchField | suggestionModel | list            |
        | SearchField | suggestionModel | ["a", "b", "c"] |
        | SearchField | suggestionModel | 3               |

  Rule: Another content item given to the popup

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"
          property int made: 0; property string seen: ""; property string kept: ""; property Item old
          ListModel { id: rows; ListElement { name: "a" } ListElement { name: "b" } ListElement { name: "c" } }
          component List: ListView { implicitHeight: 200; implicitWidth: 90; model: c.delegateModel }
          Component { id: list; List {} }
          Component { id: nested; Item { implicitHeight: 200; List { width: 90; height: 200 } } }
          Component { id: repeated; Column { Repeater { model: c.delegateModel } } }
          Component { id: column; Column {} }
          ComboBox { id: c; model: rows; delegate: ItemDelegate { width: 90; height: 20; text: index; Component.onCompleted: root.made++ } }
          function put(item) { old = c.popup.contentItem; c.popup.contentItem = item }
          function give(kind) { put(({ list, nested, repeated, column })[kind].createObject(root)) }
          function open() { c.popup.open() }
          function giveAndOpen(kind) { give(kind); open() }
          function openAndGive(kind) { open(); give(kind) }
          function openAndClose() { open(); c.popup.close() }
          function giveBack() { put(old) }
          function append() { rows.append({ name: "d" }) }
          function rowsIn(item) { return Array.from((item.contentItem || item).children).filter(k => k.text !== undefined).sort((a, b) => a.y - b.y).map(k => k.text).join(",") }
          function look() { seen = rowsIn(c.popup.contentItem); try { kept = rowsIn(old) } catch (e) { kept = "" } }
        }
        """

    @qt-diverges
    Scenario Outline: A column given to the popup has every row once after <first> and <then>
      When the method "<first>" of "root" is called with "column"
      And 500 milliseconds pass
      And the method "<then>" of "root" is called with "column"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "0,1,2"
      And the property "made" of "root" is 3

      Examples:
        | first        | then        |
        | giveAndOpen  | look        |
        | openAndGive  | look        |
        | open         | give        |
        | openAndClose | giveAndOpen |

    @qt-diverges
    Scenario Outline: A column has the rows of the application's own <kind> it replaces
      When the method "giveAndOpen" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "give" of "root" is called with "column"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "0,1,2"
      And the property "kept" of "root" is ""
      And the property "made" of "root" is 3

      Examples:
        | kind     |
        | list     |
        | nested   |
        | repeated |

    @qt-diverges
    Scenario: A row that comes after a list was replaced is in the column
      When the method "giveAndOpen" of "root" is called with "list"
      And 100 milliseconds pass
      And the method "give" of "root" is called with "column"
      And the method "append" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "0,1,2,3"
      And the property "made" of "root" is 4

    @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
    Scenario: A list takes the rows of the list it replaces
      When the method "giveAndOpen" of "root" is called with "list"
      And 100 milliseconds pass
      And the method "give" of "root" is called with "list"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "0,1,2"
      And the property "kept" of "root" is ""

    @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
    Scenario: A row that comes after a list was replaced is in the new list
      When the method "giveAndOpen" of "root" is called with "list"
      And 100 milliseconds pass
      And the method "give" of "root" is called with "list"
      And 100 milliseconds pass
      And the method "append" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "0,1,2,3"

    # Qt 6.12 leaves the rows with the list that was replaced last, and the
    # popup shows none.
    @qt-diverges
    Scenario Outline: A list given back after a <kind> has the rows again
      When the method "giveAndOpen" of "root" is called with "list"
      And 100 milliseconds pass
      And the method "give" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "giveBack" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "0,1,2"
      And the property "kept" of "root" is ""
      And the property "made" of "root" is 3

      Examples:
        | kind   |
        | list   |
        | column |

  # A list anywhere in the content item is the one that shows the rows.
  Rule: A list inside the content item

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"
          property int made: 0; property int beside: -1; property string seen: ""; property int picked: -1
          component Rows: ListView { objectName: "rows"; implicitHeight: 60; implicitWidth: 90; cacheBuffer: 0 }
          component Box: ComboBox { model: 30; delegate: ItemDelegate { width: 90; height: 20; text: index; Component.onCompleted: root.made++ } }
          Box { id: item; popup.contentItem: Item { implicitHeight: 60; Rows { width: 90; height: 60; model: item.delegateModel } } }
          Box { id: scroll; popup.contentItem: ScrollView { implicitHeight: 60; Rows { model: scroll.delegateModel } } }
          Box { id: visible; popup.contentItem: Item { implicitHeight: 60; Rows { width: 90; height: 60; model: visible.popup.visible ? visible.delegateModel : null } } }
          Box { id: loader; popup.contentItem: Item { implicitHeight: 60; Loader { active: loader.popup.visible; sourceComponent: Rows { width: 90; height: 60; model: loader.delegateModel } } } }
          Box { id: given; onActivated: index => root.picked = index }
          Component { id: wrapped; Item { implicitHeight: 60; Rows { width: 90; height: 60; model: given.delegateModel } } }
          readonly property var boxes: ({ item, scroll, visible, loader, given })
          function open(kind) { boxes[kind].popup.open() }
          function close(kind) { boxes[kind].popup.close() }
          function give() { given.popup.contentItem = wrapped.createObject(root) }
          function list(at) { if (at.objectName === "rows") return at; for (const k of at.children) { const l = list(k); if (l) return l } return null }
          function strays(at) { return at.objectName === "rows" ? 0 : Array.from(at.children).reduce((n, k) => n + strays(k), at.text === undefined ? 0 : 1) }
          function look(kind) { const top = boxes[kind].popup.contentItem, l = list(top); beside = strays(top); seen = [0, 1, 2].map(i => l.itemAtIndex(i)?.text).join(",") }
          function pick() { list(given.popup.contentItem).itemAtIndex(2).clicked() }
        }
        """

    @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
    Scenario Outline: A list declared in <kind> has the rows, and none are beside it
      When the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "look" of "root" is called with "<kind>"
      Then the property "seen" of "root" is "0,1,2"
      And the property "beside" of "root" is 0

      Examples:
        | kind    |
        | item    |
        | scroll  |
        | visible |
        | loader  |

    @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
    Scenario Outline: A list in <kind> has the rows at the second opening
      When the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "close" of "root" is called with "<kind>"
      And 500 milliseconds pass
      And the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "look" of "root" is called with "<kind>"
      Then the property "seen" of "root" is "0,1,2"
      And the property "beside" of "root" is 0

      Examples:
        | kind    |
        | visible |
        | loader  |

    @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
    Scenario: Only the rows in sight are made
      When the method "open" of "root" is called with "item"
      And 100 milliseconds pass
      Then the property "made" of "root" is 4

    @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
    Scenario: A wrapped list given to the open popup has the rows, and none are beside it
      When the method "open" of "root" is called with "given"
      And 100 milliseconds pass
      And the method "give" of "root" is called
      And 500 milliseconds pass
      And the method "look" of "root" is called with "given"
      Then the property "seen" of "root" is "0,1,2"
      And the property "beside" of "root" is 0

    @qt-parity @api-QtQuick.Controls.ComboBox.activated-signal
    Scenario: A click on a row of a wrapped list picks it
      When the method "give" of "root" is called
      And the method "open" of "root" is called with "given"
      And 100 milliseconds pass
      And the method "pick" of "root" is called
      Then the property "picked" of "root" is 2

  # Qt 6.12 leaves the rows in the list of the popup the control had first,
  # and no other popup shows any.
  Rule: Another popup given to the control

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"
          property int made: 0; property string seen: ""
          Popup { id: list; contentItem: ListView { implicitHeight: 200; implicitWidth: 90; model: c.delegateModel } }
          Popup { id: column; contentItem: Column {} }
          ComboBox { id: c; model: 3; delegate: ItemDelegate { width: 90; height: 20; text: index; Component.onCompleted: root.made++ } }
          function open(kind) { c.popup.close(); c.popup = kind === "list" ? list : column; c.popup.open() }
          function rowsIn(item) { return Array.from((item.contentItem || item).children).filter(k => k.text !== undefined).sort((a, b) => a.y - b.y).map(k => k.text).join(",") }
          function look() { seen = rowsIn(c.popup.contentItem) }
        }
        """

    @qt-diverges
    Scenario: A popup with a column has the rows of the popup with a list
      When the method "open" of "root" is called with "list"
      And 100 milliseconds pass
      And the method "open" of "root" is called with "column"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "0,1,2"
      And the property "made" of "root" is 3

    @qt-diverges
    Scenario: A popup with a list that is given back has the rows
      When the method "open" of "root" is called with "list"
      And 100 milliseconds pass
      And the method "open" of "root" is called with "column"
      And 100 milliseconds pass
      And the method "open" of "root" is called with "list"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "0,1,2"
