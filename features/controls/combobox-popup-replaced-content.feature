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
          function closeAndGive(kind) { c.popup.close(); giveAndOpen(kind) }
          function giveBack() { put(old) }
          function append() { rows.append({ name: "d" }) }
          function rowsIn(item) { return Array.from((item.contentItem || item).children).filter(k => k.text !== undefined).sort((a, b) => a.y - b.y).map(k => k.text).join(",") }
          function look() { seen = rowsIn(c.popup.contentItem); try { kept = rowsIn(old) } catch (e) { kept = "" } }
        }
        """

    # Qt 6.12 makes no rows under a content item that is no view.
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

    # Qt 6.12 shows no rows in the column, whatever had them before it.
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
        | column   |

    # Qt 6.12 shows no rows in either column.
    @qt-diverges
    Scenario Outline: A column that replaces a column has every row after <first> and <then>
      When the method "<first>" of "root" is called with "column"
      And 500 milliseconds pass
      And the method "<then>" of "root" is called with "column"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "0,1,2"
      And the property "kept" of "root" is ""
      And the property "made" of "root" is 3

      Examples:
        | first       | then         |
        | giveAndOpen | give         |
        | openAndGive | give         |
        | giveAndOpen | closeAndGive |
        | give        | giveAndOpen  |

    # Qt 6.12 shows neither the rows there were nor the new one in the column.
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

  # Qt 6.12 makes no rows of its own in a content item that is no list, so
  # once the list goes the popup is empty there.
  Rule: A list that comes, moves or goes while the popup is open

    Background:
      Given the file "RowList.qml":
        """qml
        import QtQuick
        ListView { width: 90; height: 60; cacheBuffer: 0 }
        """
      And the file "NameRow.qml":
        """qml
        import QtQuick.Controls.Basic
        ItemDelegate { required property string modelData; width: 90; height: 20; text: modelData }
        """
      And the file "ListsPopup.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Popup {
          id: popup; property Item of; implicitWidth: 90; implicitHeight: 180
          contentItem: Item {
            RowList {}
            RowList { y: 60 }
            Loader { y: 120; active: false; sourceComponent: RowList { model: popup.of.delegateModel } }
          }
        }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"
          property Item box; property int beside: -1; property string seen: ""; property int picked: -1
          readonly property var names: Array.from({ length: 30 }, (_, i) => "r" + i)
          ComboBox { id: combo; model: root.names; delegate: NameRow {} popup: ListsPopup { of: combo } onActivated: index => root.picked = index }
          SearchField { id: search; suggestionModel: root.names; delegate: NameRow {} popup: ListsPopup { of: search } onActivated: index => root.picked = index }
          RowList { id: outside; x: 300 }
          function part(at) { return box.popup.contentItem.children[at] }
          function rowsIn(item) { return Array.from(item.children).filter(k => k.text !== undefined && k.visible).sort((a, b) => a.y - b.y) }
          function open(kind) { box = kind === "combo" ? combo : search; box.popup.open() }
          function first() { part(0).model = box.delegateModel; part(1).model = null }
          function second() { part(0).model = null; part(1).model = box.delegateModel }
          function load() { part(2).active = true }
          function loseModel() { part(0).model = null } function destroyList() { part(0).destroy() }
          function loseAndClose() { loseModel(); box.popup.close() } function closeAndLose() { box.popup.close(); loseModel() }
          function unload() { part(2).active = false }
          function lend() { outside.model = box.delegateModel }
          function scroll() { outside.contentY = 60 }
          function takeBack() { outside.model = null }
          function all() { return [box.popup.contentItem, part(0).contentItem, part(1).contentItem, part(2).item?.contentItem].reduce((rows, i) => i ? rows.concat(rowsIn(i)) : rows, []) }
          function look() { beside = rowsIn(box.popup.contentItem).length; seen = all().slice(0, 3).map(r => r.text).join(",") }
          function pick(row) { all().find(r => r.text === row).clicked() }
        }
        """

    @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
    Scenario Outline: A list that gets the rows of the open <kind> late has them, and none are beside it
      When the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "<comes>" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "r0,r1,r2"
      And the property "beside" of "root" is 0
      When the method "pick" of "root" is called with "r1"
      Then the property "picked" of "root" is 1

      Examples:
        | kind   | comes |
        | combo  | first |
        | combo  | load  |
        | search | first |
        | search | load  |

    @qt-parity @api-QtQuick.Controls.ComboBox.activated-signal
    Scenario Outline: A click picks a row of the <to> list, which has the rows of the other in the open <kind>
      When the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "<from>" of "root" is called
      And 100 milliseconds pass
      And the method "<to>" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "r0,r1,r2"
      And the property "beside" of "root" is 0
      When the method "pick" of "root" is called with "r1"
      Then the property "picked" of "root" is 1

      Examples:
        | kind   | from   | to     |
        | combo  | first  | second |
        | combo  | second | first  |
        | search | first  | second |
        | search | second | first  |

    @qt-diverges
    Scenario Outline: The open <kind> shows the rows itself once the list goes (<goes>)
      When the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "<comes>" of "root" is called
      And 100 milliseconds pass
      And the method "<goes>" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "r0,r1,r2"
      And the property "beside" of "root" is 30
      When the method "pick" of "root" is called with "r1"
      Then the property "picked" of "root" is 1

      Examples:
        | kind   | comes | goes        |
        | combo  | first | loseModel   |
        | combo  | first | destroyList |
        | combo  | load  | unload      |
        | search | first | loseModel   |
        | search | first | destroyList |
        | search | load  | unload      |

    @qt-diverges
    Scenario Outline: The <kind> shows the rows itself at the next opening once the list went as it closed (<goes>)
      When the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "first" of "root" is called
      And 100 milliseconds pass
      And the method "<goes>" of "root" is called
      And 100 milliseconds pass
      And the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "r0,r1,r2"
      And the property "beside" of "root" is 30

      Examples:
        | kind   | goes         |
        | combo  | loseAndClose |
        | combo  | closeAndLose |
        | search | loseAndClose |
        | search | closeAndLose |

    @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
    Scenario Outline: A list that went from the open <kind> and is there again has the rows, and none are beside it
      When the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "load" of "root" is called
      And 100 milliseconds pass
      And the method "unload" of "root" is called
      And 100 milliseconds pass
      And the method "load" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "r0,r1,r2"
      And the property "beside" of "root" is 0

      Examples:
        | kind   |
        | combo  |
        | search |

    @qt-diverges
    Scenario Outline: The open <kind> shows again the rows a list elsewhere had, those scrolled away too
      When the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "lend" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "<left>"
      When the method "scroll" of "root" is called
      And 100 milliseconds pass
      And the method "takeBack" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "r0,r1,r2"
      And the property "beside" of "root" is 30

      Examples:
        | kind   | left     |
        | combo  | r4,r5,r6 |
        | search | r4,r5,r6 |

  # Qt 6.12 takes no `DelegateModel` as the model of a SortFilterProxyModel.
  Rule: A list that shows the rows through a SortFilterProxyModel

    The proxy turns the rows around by their text, so "r8" is the second
    row of the list.

    Background:
      Given the file "TurnedRows.qml":
        """qml
        import QtQuick
        import QtQml.Models
        SortFilterProxyModel { sorters: RoleSorter { roleName: "name"; sortOrder: Qt.DescendingOrder } }
        """
      And the file "RowList.qml":
        """qml
        import QtQuick
        ListView { width: 90; height: 60; cacheBuffer: 0 }
        """
      And the file "NameRow.qml":
        """qml
        import QtQuick.Controls.Basic
        ItemDelegate { required property string name; width: 90; height: 20; text: name }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQml.Models
        Item {
          id: root; objectName: "root"
          property Item box; property Item list; property int beside: -1; property string seen: ""; property int picked: -1
          ListModel { id: names; Component.onCompleted: { for (let i = 0; i < 30; i++) append({ name: "r" + i }) } }
          component Holder: Popup { implicitWidth: 90; implicitHeight: 180; contentItem: Item {} }
          ComboBox { id: combo; model: names; textRole: "name"; delegate: NameRow {} popup: Holder {} onActivated: index => root.picked = index }
          SearchField { id: search; suggestionModel: names; textRole: "name"; delegate: NameRow {} popup: Holder {} onActivated: index => root.picked = index }
          TurnedRows { id: turned }
          Component { id: over; RowList { model: turned } }
          Component { id: within; RowList { model: TurnedRows { model: root.box.delegateModel } } }
          Component { id: twice; RowList { model: SortFilterProxyModel { model: turned } } }
          function make(what) { turned.model = box.delegateModel; list = what.createObject(box.popup.contentItem) }
          function showOver() { make(over) } function showWithin() { make(within) } function showTwice() { make(twice) }
          function open(kind) { box = kind === "combo" ? combo : search; box.popup.open() }
          function loseModel() { list.model = null } function destroyList() { list.destroy() } function loseSource() { turned.model = null }
          function rowsIn(item) { return Array.from(item.children).filter(k => k.text !== undefined && k.visible).sort((a, b) => a.y - b.y) }
          function all() { return (list ? rowsIn(list.contentItem) : []).concat(rowsIn(box.popup.contentItem)) }
          function look() { beside = rowsIn(box.popup.contentItem).length; seen = all().slice(0, 3).map(r => r.text).join(",") }
          function pick(row) { all().find(r => r.text === row).clicked() }
        }
        """

    @ljos-only
    Scenario Outline: A list that comes to the open <kind> (<comes>) has the rows, and none are beside it
      When the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "<comes>" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "r9,r8,r7"
      And the property "beside" of "root" is 0
      When the method "pick" of "root" is called with "r8"
      Then the property "picked" of "root" is 8

      Examples:
        | kind   | comes      |
        | combo  | showOver   |
        | combo  | showWithin |
        | combo  | showTwice  |
        | search | showOver   |
        | search | showWithin |
        | search | showTwice  |

    @ljos-only
    Scenario Outline: The open <kind> shows the rows itself once such a list goes (<comes>, <goes>)
      When the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "<comes>" of "root" is called
      And 100 milliseconds pass
      And the method "<goes>" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "r0,r1,r2"
      And the property "beside" of "root" is 30
      When the method "pick" of "root" is called with "r1"
      Then the property "picked" of "root" is 1

      Examples:
        | kind   | comes      | goes        |
        | combo  | showOver   | loseModel   |
        | combo  | showOver   | destroyList |
        | combo  | showOver   | loseSource  |
        | combo  | showWithin | destroyList |
        | combo  | showTwice  | loseSource  |
        | search | showOver   | loseModel   |
        | search | showOver   | destroyList |
        | search | showOver   | loseSource  |
        | search | showWithin | destroyList |
        | search | showTwice  | loseSource  |

  Rule: A list declared in the popup with a SortFilterProxyModel over the rows

    @ljos-only
    Scenario Outline: The rows of a <control> are in the list, in the proxy's order
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQml.Models
        Item {
          id: root; objectName: "root"
          property int beside: -1; property string seen: ""; property int picked: -1
          ListModel { id: names; Component.onCompleted: { for (let i = 0; i < 30; i++) append({ name: "r" + i }) } }
          SortFilterProxyModel { id: turned; model: box.delegateModel; sorters: RoleSorter { roleName: "name"; sortOrder: Qt.DescendingOrder } }
          <control> {
            id: box; <model>: names; textRole: "name"
            delegate: ItemDelegate { required property string name; width: 90; height: 20; text: name }
            onActivated: index => root.picked = index
            popup: Popup {
              implicitWidth: 90; implicitHeight: 180
              contentItem: Item { ListView { id: list; width: 90; height: 60; cacheBuffer: 0; model: turned } }
            }
          }
          function rowsIn(item) { return Array.from(item.children).filter(k => k.text !== undefined && k.visible).sort((a, b) => a.y - b.y) }
          function open() { box.popup.open() }
          function look() { beside = rowsIn(box.popup.contentItem).length; seen = rowsIn(list.contentItem).slice(0, 3).map(r => r.text).join(",") }
          function pick(row) { rowsIn(list.contentItem).find(r => r.text === row).clicked() }
        }
        """
      When the method "open" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "r9,r8,r7"
      And the property "beside" of "root" is 0
      When the method "pick" of "root" is called with "r8"
      Then the property "picked" of "root" is 8

      Examples:
        | control     | model           |
        | ComboBox    | model           |
        | SearchField | suggestionModel |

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

  # Qt 6.12.1 crashes on proxies whose rows come from each other.
  Rule: A view of proxies that are each other's model, beside the control

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQml.Models
        Item {
          id: root; objectName: "root"
          property Item box; property int beside: -1; property string seen: ""; property int picked: -1
          component NumberRow: ItemDelegate { width: 90; height: 20; text: index }
          SortFilterProxyModel { id: first }
          SortFilterProxyModel { id: second; model: first }
          ListView { id: list; y: 200; width: 90; height: 60; model: second; delegate: Item { height: 20 } }
          ComboBox { id: combo; model: 3; delegate: NumberRow {} popup: Popup { contentItem: Column {} } onActivated: index => root.picked = index }
          SearchField { id: search; suggestionModel: 3; delegate: NumberRow {} popup: Popup { contentItem: Column {} } onActivated: index => root.picked = index }
          function open(kind) { box = kind === "combo" ? combo : search; box.popup.open() }
          function join() { first.model = second }
          function rows() { return Array.from(box.popup.contentItem.children).filter(k => k.text !== undefined).sort((a, b) => a.y - b.y) }
          function look() { seen = rows().map(k => k.text).join(","); beside = list.count }
          function pick(row) { rows().find(r => r.text === row).clicked() }
        }
        """

    @ljos-only
    Scenario Outline: The <kind> opens with its rows, and the proxies have none
      When the method "join" of "root" is called
      And 100 milliseconds pass
      And the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the log has a warning matching "QML SortFilterProxyModel: its model has its rows from this one"
      And the property "beside" of "root" is 0
      And the property "seen" of "root" is "0,1,2"
      When the method "pick" of "root" is called with "1"
      Then the property "picked" of "root" is 1

      Examples:
        | kind   |
        | combo  |
        | search |

    @ljos-only
    Scenario Outline: The open <kind> keeps its rows once the proxies are joined
      When the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "join" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the log has a warning matching "QML SortFilterProxyModel: its model has its rows from this one"
      And the property "beside" of "root" is 0
      And the property "seen" of "root" is "0,1,2"
      When the method "pick" of "root" is called with "1"
      Then the property "picked" of "root" is 1

      Examples:
        | kind   |
        | combo  |
        | search |
