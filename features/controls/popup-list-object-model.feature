# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html (delegateModel, model)
#   https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html (delegateModel, suggestionModel)
#   https://doc.qt.io/qt-6/qml-qtqml-models-objectmodel.html
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html
#   https://github.com/hal-c2/ljos-ui/issues/1755 (an ObjectModel's items were not shown)
# Verified on Qt 6.12.1 (qml6, offscreen).

@api-QtQuick.Controls.ComboBox.delegateModel @api-QtQuick.Controls.SearchField.delegateModel
Feature: A popup list of a model that brings what shows its rows
  An `ObjectModel` has the items its rows are, and a `DelegateModel` the
  delegates of its rows. A combo box or a search field given one of them
  shows those: `delegateModel` is that model, and the control's own
  `delegate` makes nothing.

  Rule: The popup shows the model's own items

    @qt-parity
    Scenario Outline: A <control> shows what its <kind> has
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQml.Models
        Item {
          id: root; objectName: "root"; width: 400; height: 400
          property int made: 0; property string seen: ""; property bool same: false
          ObjectModel {
            id: objects
            ItemDelegate { text: "one" } ItemDelegate { text: "two" } ItemDelegate { text: "three" }
          }
          DelegateModel {
            id: delegates
            model: ["one", "two", "three"]
            delegate: ItemDelegate { required property string modelData; text: modelData }
          }
          <control> {
            id: c; <model>: <kind>
            delegate: ItemDelegate { text: "own"; Component.onCompleted: root.made++ }
          }
          function open() { c.popup.open() }
          function look() {
            seen = [0, 1, 2].map(i => c.popup.contentItem.itemAtIndex(i)?.text).join(",")
            same = c.delegateModel === c.<model>
          }
        }
        """
      When the method "open" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "one,two,three"
      And the property "made" of "root" is 0
      And the property "same" of "root" is true
      And the log has no warnings

      Examples:
        | control     | model           | kind      |
        | ComboBox    | model           | objects   |
        | ComboBox    | model           | delegates |
        | SearchField | suggestionModel | objects   |
        | SearchField | suggestionModel | delegates |

    @qt-parity
    Scenario Outline: A click on an item of an ObjectModel in a <control> picks its row
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQml.Models
        Item {
          id: root; objectName: "root"; width: 400; height: 400
          property int picked: -1; property bool shown: true
          ObjectModel { id: objects; ItemDelegate { text: "one" } ItemDelegate { text: "two" } }
          <control> { id: c; <model>: objects; onActivated: index => root.picked = index }
          function open() { c.popup.open() }
          function pick(row) { objects.get(row).clicked(); shown = c.popup.visible }
        }
        """
      When the method "open" of "root" is called
      And 100 milliseconds pass
      And the method "pick" of "root" is called with 1
      Then the property "picked" of "root" is 1
      And the property "shown" of "root" is false
      And the log has no warnings

      Examples:
        | control     | model           |
        | ComboBox    | model           |
        | SearchField | suggestionModel |

  Rule: The control reads the model's rows

    Background:
      Given the file "ThreeItems.qml":
        """qml
        import QtQuick.Controls.Basic
        import QtQml.Models
        ObjectModel {
          ItemDelegate { text: "one"; width: 100; height: 30 }
          ItemDelegate { text: "two"; width: 100; height: 30 }
          ItemDelegate { text: "three"; width: 100; height: 30 }
        }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"; width: 400; height: 400
          property int made: 0; property int picked: -1; property string seen: ""; property string row: ""; property Item extra
          ThreeItems { id: objects }
          Component { id: another; ItemDelegate { width: 100; height: 30 } }
          ComboBox {
            id: c; objectName: "c"; model: objects; textRole: "text"; focus: true
            delegate: ItemDelegate { text: "own"; Component.onCompleted: root.made++ }
            onActivated: index => root.picked = index
          }
          function open() { c.popup.open() }
          function close() { c.popup.close() }
          function append(text) { extra = another.createObject(root, { text }); objects.append(extra) }
          function remove(at) { extra = objects.get(at); objects.remove(at) }
          function move(from, to) { objects.move(from, to, 1) }
          function click(at) { objects.get(at).clicked() }
          function clickExtra() { extra.clicked() }
          function strings() { extra = objects.get(1); c.model = ["x", "y"] }
          function back() { c.model = objects }
          function noDelegate() { c.delegate = null }
          function describe() { row = [c.textAt(1), c.valueAt(1), c.currentValue, c.find("three")].join(",") }
          function look() { seen = Array.from({ length: c.count }, (_, i) => c.popup.contentItem.itemAtIndex(i)?.text).join(",") }
        }
        """

    @qt-parity
    Scenario: The rows have the text of their role and no value of their own
      When the method "describe" of "root" is called
      Then the property "count" of "c" is 3
      And the property "currentIndex" of "c" is 0
      And the property "currentText" of "c" is "one"
      And the property "displayText" of "c" is "one"
      And the property "row" of "root" is "two,,,2"
      And the log has no warnings

    @qt-parity
    Scenario Outline: The keys <first> and <then> in the open popup pick row <row>
      When the user presses "Space"
      And 100 milliseconds pass
      And the user presses "<first>"
      And the user presses "<then>"
      And the user presses "Return"
      Then the property "picked" of "root" is <row>
      And the property "currentIndex" of "c" is <row>
      And the property "currentText" of "c" is "<text>"

      Examples:
        | first | then | row | text  |
        | Down  | Down | 2   | three |
        | End   | Up   | 1   | two   |
        | End   | Home | 0   | one   |

    @qt-parity
    Scenario Outline: The key <key> picks a row while the popup is closed
      When the user presses "<key>"
      Then the property "picked" of "root" is 1
      And the property "currentText" of "c" is "two"

      Examples:
        | key  |
        | Down |
        | T    |

    @qt-parity
    Scenario: The rows that come, move and go while the popup is open are shown
      When the method "open" of "root" is called
      And 100 milliseconds pass
      And the method "append" of "root" is called with "four"
      And the method "move" of "root" is called with 0, 1
      And the method "remove" of "root" is called with 2
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "two,one,four"
      And the property "made" of "root" is 0
      When the method "click" of "root" is called with 2
      Then the property "picked" of "root" is 2
      And the log has no warnings

    @qt-parity
    Scenario: An item picks nothing before the popup was ever open
      When the method "click" of "root" is called with 1
      Then the property "picked" of "root" is -1
      And the property "currentIndex" of "c" is 0

    @qt-parity
    Scenario: An item that left the model picks nothing
      When the method "open" of "root" is called
      And 100 milliseconds pass
      And the method "remove" of "root" is called with 1
      And the method "clickExtra" of "root" is called
      Then the property "picked" of "root" is -1

    @qt-parity
    Scenario: The control's own delegates show the rows of a model of strings that comes after
      When the method "open" of "root" is called
      And 100 milliseconds pass
      And the method "strings" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "own,own"
      And the property "made" of "root" is 2
      When the method "clickExtra" of "root" is called
      Then the property "picked" of "root" is -1
      When the method "back" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "one,two,three"
      And the property "made" of "root" is 2

    @qt-parity
    Scenario: The items stay without the control's delegate
      When the method "open" of "root" is called
      And 100 milliseconds pass
      And the method "noDelegate" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "one,two,three"

    @qt-parity
    Scenario: A closed popup keeps its items and shows them again
      When the method "open" of "root" is called
      And 100 milliseconds pass
      And the method "close" of "root" is called
      And 500 milliseconds pass
      And the method "click" of "root" is called with 2
      Then the property "picked" of "root" is 2
      When the method "open" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "one,two,three"

    # The place in the list and the state are what Ljós's step reads.
    @ljos-only
    Scenario: An assistive technology is told the place of an item
      When the method "open" of "root" is called
      And 500 milliseconds pass
      Then the "listitem" named "two" is item 2 of 3
      And the "listitem" named "one" is selected
      When the method "append" of "root" is called with "four"
      And 100 milliseconds pass
      Then the "listitem" named "two" is item 2 of 4

  Rule: The model is shown in more than one place

    @qt-parity
    Scenario: Each combo box of one ObjectModel hears a click on its items
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQml.Models
        Item {
          id: root; objectName: "root"; width: 400; height: 400
          property string seen: ""
          ObjectModel { id: objects; ItemDelegate { text: "one" } ItemDelegate { text: "two" } ItemDelegate { text: "three" } }
          ComboBox { id: a; objectName: "a"; model: objects }
          ComboBox { id: b; objectName: "b"; y: 100; model: objects }
          function open(first) { (first ? a : b).popup.open() }
          function close() { a.popup.close(); b.popup.close() }
          function click(at) { objects.get(at).clicked() }
          function look() { seen = [0, 1, 2].map(i => b.popup.contentItem.itemAtIndex(i)?.text).join(",") }
        }
        """
      When the method "open" of "root" is called with true
      And 100 milliseconds pass
      And the method "click" of "root" is called with 1
      Then the property "currentIndex" of "a" is 1
      And the property "currentIndex" of "b" is 1
      When the method "close" of "root" is called
      And 500 milliseconds pass
      And the method "open" of "root" is called with false
      And 100 milliseconds pass
      And the method "click" of "root" is called with 2
      Then the property "currentIndex" of "a" is 2
      And the property "currentIndex" of "b" is 2

    @qt-parity
    Scenario: A list beside a combo box shows the same delegates
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQml.Models
        Item {
          id: root; objectName: "root"; width: 400; height: 400
          property int made: 0; property bool same: false
          DelegateModel { id: delegates; model: 3; delegate: ItemDelegate { text: index; Component.onCompleted: root.made++ } }
          ListView { id: beside; x: 200; width: 100; height: 200; model: delegates }
          ComboBox { id: c; objectName: "c"; model: delegates }
          function click(at) { beside.itemAtIndex(at).clicked() }
          function open() { c.popup.open() }
          function look() { same = beside.itemAtIndex(1) !== null && c.popup.contentItem.itemAtIndex(1) === beside.itemAtIndex(1) }
        }
        """
      When 100 milliseconds pass
      And the method "click" of "root" is called with 1
      Then the property "currentIndex" of "c" is 1
      When the method "open" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "same" of "root" is true
      And the property "made" of "root" is 3
      And the log has no warnings

  Rule: A content item that is no view

    Background:
      Given the file "Named.qml":
        """qml
        import QtQuick.Controls.Basic
        ItemDelegate { width: 90; height: 20 }
        """
      And the file "Objects.qml":
        """qml
        import QtQml.Models
        ObjectModel { Named { text: "one" } Named { text: "two" } Named { text: "three" } }
        """
      And the file "Delegates.qml":
        """qml
        import QtQml.Models
        DelegateModel { model: ["one", "two", "three"]; delegate: Named { required property string modelData; text: modelData } }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"; width: 400; height: 400
          property int made: 0; property int picked: -1; property string seen: ""
          Objects { id: objects }
          Delegates { id: delegates }
          component Rows: ListView { width: 90; height: 200; model: c.delegateModel }
          Component { id: column; Column {} }
          Component { id: nested; Item { implicitHeight: 200; Rows {} } }
          Component { id: late; Item { implicitHeight: 200; Loader { active: root.listed; sourceComponent: Rows {} } } }
          property bool listed: false
          ComboBox {
            id: c; objectName: "c"
            delegate: ItemDelegate { text: "own"; Component.onCompleted: root.made++ }
            onActivated: index => root.picked = index
          }
          function use(model, content) { give(content); c.model = { objects, delegates }[model]; c.popup.open() }
          function give(content) { c.popup.contentItem = ({ column, nested, late })[content].createObject(root) }
          function list(on) { listed = on }
          function click(at) { itemsIn(c.popup.contentItem)[at].clicked() }
          function itemsIn(at) { return at.text === undefined ? Array.from(at.children).reduce((all, k) => all.concat(itemsIn(k)), []).sort((a, b) => a.y - b.y) : [at] }
          function look() { seen = itemsIn(c.popup.contentItem).map(k => k.text).join(",") }
        }
        """

    @qt-parity
    Scenario Outline: A list in the content item shows what the <kind> has
      When the method "use" of "root" is called with "<kind>", "nested"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "one,two,three"
      When the method "click" of "root" is called with 2
      Then the property "picked" of "root" is 2
      And the property "made" of "root" is 0

      Examples:
        | kind      |
        | objects   |
        | delegates |

    @qt-parity
    Scenario Outline: A list that comes while the popup is open has the rows of the <kind>
      When the method "use" of "root" is called with "<kind>", "late"
      And 100 milliseconds pass
      And the method "list" of "root" is called with true
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "one,two,three"
      When the method "click" of "root" is called with 1
      Then the property "picked" of "root" is 1
      And the property "made" of "root" is 0

      Examples:
        | kind      |
        | objects   |
        | delegates |

    # Qt 6.12 shows no rows in a content item that is no view.
    @qt-diverges
    Scenario Outline: A column shows what the <kind> has
      When the method "use" of "root" is called with "<kind>", "column"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "one,two,three"
      When the method "click" of "root" is called with 1
      Then the property "picked" of "root" is 1
      And the property "made" of "root" is 0

      Examples:
        | kind      |
        | objects   |
        | delegates |

    # Nor in one that takes the place of another.
    @qt-diverges
    Scenario Outline: A column has what the <kind> has once it takes the place of a <first>
      When the method "use" of "root" is called with "<kind>", "<first>"
      And 100 milliseconds pass
      And the method "give" of "root" is called with "column"
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "one,two,three"
      And the property "made" of "root" is 0

      Examples:
        | kind      | first  |
        | objects   | column |
        | objects   | nested |
        | delegates | column |
        | delegates | nested |

    # On Qt 6.12 they go with the list, and the popup is empty.
    @qt-diverges
    Scenario Outline: The items of the <kind> stay in the content item when the list in it goes
      When the method "use" of "root" is called with "<kind>", "late"
      And 100 milliseconds pass
      And the method "list" of "root" is called with true
      And 100 milliseconds pass
      And the method "list" of "root" is called with false
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "one,two,three"
      And the property "made" of "root" is 0

      Examples:
        | kind      |
        | objects   |
        | delegates |

  Rule: What the popup gets back from a view lies where it put itself

    Background:
      Given the file "Placed.qml":
        """qml
        import QtQuick.Controls.Basic
        ItemDelegate { width: 30; height: 20; x: 7 }
        """
      And the file "Objects.qml":
        """qml
        import QtQml.Models
        ObjectModel { Placed { text: "a"; y: 10 } Placed { text: "b"; y: 35 } Placed { text: "c"; y: 60 } Placed { text: "d"; y: 85 } }
        """
      And the file "Delegates.qml":
        """qml
        import QtQml.Models
        DelegateModel { model: ["a", "b", "c", "d"]; delegate: Placed { required property string modelData; required property int index; text: modelData; y: 10 + index * 25 } }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"
          property string seen: ""; property ListView view
          Objects { id: objects }
          Delegates { id: delegates }
          ComboBox { id: c; popup: Popup { width: 90; height: 90; contentItem: Item {} } }
          ListView { id: list; x: 200; width: 90; height: 30; cacheBuffer: 0 }
          ListView { id: row; x: 300; width: 40; height: 60; cacheBuffer: 0; orientation: ListView.Horizontal }
          function open(kind) { c.model = { objects, delegates }[kind]; c.popup.open() }
          function lend(to) { view = to === "list" ? list : row; view.model = c.delegateModel }
          function go(at) { view.positionViewAtIndex(at, ListView.Beginning) }
          function takeBack() { view.model = null }
          function look() { seen = Array.from(c.popup.contentItem.children).filter(k => k.text !== undefined && k.visible).map(k => `${k.text}@${k.x},${k.y}`).join(" ") }
        }
        """

    # Qt 6.12 shows none of them in this popup, whose content item is no
    # view, so it has no place to put them back to.
    @qt-diverges
    Scenario Outline: What the <kind> has is where it was after a <view> went to row <first> and row <then>
      When the method "open" of "root" is called with "<kind>"
      And 100 milliseconds pass
      And the method "lend" of "root" is called with "<view>"
      And 100 milliseconds pass
      And the method "go" of "root" is called with <first>
      And 100 milliseconds pass
      And the method "go" of "root" is called with <then>
      And 100 milliseconds pass
      And the method "takeBack" of "root" is called
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "a@7,10 b@7,35 c@7,60 d@7,85"

      Examples:
        | kind      | view | first | then |
        | objects   | list | 2     | 2    |
        | objects   | list | 3     | 0    |
        | objects   | row  | 3     | 3    |
        | objects   | row  | 2     | 0    |
        | delegates | list | 3     | 3    |
        | delegates | list | 2     | 0    |
        | delegates | row  | 3     | 0    |
