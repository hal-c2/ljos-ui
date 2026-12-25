# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#createObject-method
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menu.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-container.html
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: Where an object made under a control goes
  A popup is no item. What `createObject(popup)` makes is owned by it and is
  in none of its lists until something puts it there. A container is an item,
  and a new child of it becomes one of its items.

  Rule: A popup only owns what is made under it

    Scenario Outline: An item made under a <popup> is not in it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          <popup> { id: host; <child> { objectName: "one" } }
          Component { id: made; <child> { } }
          Component.onCompleted: {
            const before = host.contentData.length
            const item = made.createObject(host)
            got = (host.contentData.length - before) + " " + item.parent
          }
        }
        """
      Then the property "got" of "root" is "0 null"
      And the log has 1 warnings matching "QML \w+: Created graphical object was not placed in the graphics scene\."

      Examples:
        | popup   | child    |
        | Menu    | MenuItem |
        | Popup   | Item     |
        | Dialog  | Item     |
        | Drawer  | Item     |
        | ToolTip | Item     |

    Scenario: A menu has the item made under it once it is added
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          Menu { id: menu; MenuItem { text: "one" } }
          Component { id: made; MenuItem { } }
          Component.onCompleted: {
            const added = made.createObject(menu, { text: "two" })
            got = menu.count
            menu.addItem(added)
            got += " " + menu.count
            menu.insertItem(0, made.createObject(menu, { text: "zero" }))
            menu.contentData.push(made.createObject(null, { text: "three" }))
            for (let i = 0; i < menu.count; i++) got += " " + menu.itemAt(i).text
          }
        }
        """
      Then the property "got" of "root" is "1 2 zero one two three"

    Scenario: A timer made under a popup is in no list and gives no warning
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property int kept: -1
          Popup { id: popup; Item { } }
          Component { id: made; Timer { } }
          Component.onCompleted: { made.createObject(popup); kept = popup.contentData.length }
        }
        """
      Then the property "kept" of "root" is 1
      And the log has no warnings

    Scenario: An item made from text under a popup is not in it and gives no warning
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          Popup { id: popup; Item { } }
          Component.onCompleted: {
            const item = Qt.createQmlObject("import QtQuick; Item { }", popup)
            got = popup.contentData.length + " " + item.parent
          }
        }
        """
      Then the property "got" of "root" is "1 null"
      And the log has no warnings

    Scenario Outline: An item made under a popup and given a parent of its own gives the warning too (<how>)
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          property bool shown
          <host> { id: host }
          Component { id: made; Item { } }
          Component.onCompleted: shown = made.createObject(host, <given>).parent === root
        }
        """
      Then the property "shown" of "root" is true
      And the log has 1 warnings matching "QML QQuickItem: Created graphical object was not placed in the graphics scene\."

      Examples:
        | how         | host     | given            |
        | in a popup  | Popup    | { parent: root } |
        | in an object | QtObject | { parent: root } |

    Scenario: An item made under an ObjectModel is no row of it
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        Item {
          objectName: "root"
          property int rows: -1
          ObjectModel { id: model; Item { } }
          Component { id: made; Item { } }
          Component.onCompleted: { made.createObject(model); rows = model.count }
        }
        """
      Then the property "rows" of "root" is 1

  Rule: A container takes in the items that become its children

    Scenario Outline: An item made under a <container> is one of its items
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          <container> { id: host; <part> <child> { objectName: "one" } }
          Component { id: made; <child> { objectName: "two" } }
          Component.onCompleted: {
            made.createObject(host)
            const moved = made.createObject(null, { objectName: "three" })
            moved.parent = host
            got = host.count
            for (const item of host.contentChildren) got += " " + item.objectName
          }
        }
        """
      Then the property "got" of "root" is "3 one two three"
      And the log has no warnings

      Examples:
        | container       | part                | child     |
        | SwipeView       |                     | Item      |
        | SplitView       |                     | Item      |
        | Container       | contentItem: Row {} | Item      |
        | TabBar          |                     | TabButton |
        | DialogButtonBox |                     | Button    |

    Scenario Outline: A plain item made under a <container> stays its child
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          <container> { id: host; <child> { } }
          Component { id: made; Item { } }
          Component.onCompleted: {
            const item = made.createObject(host)
            got = host.count + " " + (item.parent === host)
          }
        }
        """
      Then the property "got" of "root" is "1 true"

      Examples:
        | container       | child     |
        | TabBar          | TabButton |
        | DialogButtonBox | Button    |
        | MenuBar         | Menu      |

    Scenario: A menu bar takes in a MenuBarItem made under it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          MenuBar { id: bar; Menu { title: "one" } }
          Component { id: made; MenuBarItem { } }
          Component.onCompleted: {
            const item = made.createObject(bar)
            got = bar.count + " " + (bar.itemAt(1) === item)
          }
        }
        """
      Then the property "got" of "root" is "2 true"

    Scenario Outline: An item made under a <pane> is a plain child of it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          <pane> { id: host; Item { } }
          Component { id: made; Item { } }
          Component.onCompleted: {
            const before = host.contentChildren.length
            const item = made.createObject(host)
            got = (host.contentChildren.length - before) + " " + (item.parent === host)
          }
        }
        """
      Then the property "got" of "root" is "0 true"
      And the log has no warnings

      Examples:
        | pane       |
        | Pane       |
        | Page       |
        | GroupBox   |
        | ToolBar    |
        | ScrollView |

    Scenario: The items stand in the order they came
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          SwipeView { id: view; Item { objectName: "one" } }
          Component { id: made; Item { } }
          Component { id: bound; Item { parent: view; objectName: "bound" } }
          Component.onCompleted: {
            made.createObject(null, { objectName: "given", parent: view })
            bound.createObject(null)
            for (const item of view.contentChildren) got += item.objectName + " "
          }
        }
        """
      Then the property "got" of "root" is "one given bound "

    Scenario Outline: An item declared beside a <container> that names it as its parent is only its child
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property int kept: -1
          <child> { parent: host }
          <container> { id: host; <child> { } }
          <child> { parent: host }
          Component.onCompleted: kept = host.count
        }
        """
      Then the property "kept" of "root" is 1

      Examples:
        | container       | child     |
        | SwipeView       | Item      |
        | TabBar          | TabButton |
        | DialogButtonBox | Button    |

    Scenario: A page made under a swipe view knows its place as it completes
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          property string got
          property int base: 20
          SwipeView { id: view; width: 100; height: 100; Item { } }
          Component {
            id: made
            Item {
              property int twice: root.base * 2
              Component.onCompleted: root.got += SwipeView.index + " " + (SwipeView.view === view) + " " + view.count + " " + twice + "; "
            }
          }
          Component.onCompleted: { made.createObject(view); made.createObject(view) }
        }
        """
      Then the property "got" of "root" is "1 true 2 40; 2 true 3 40; "

    Scenario: What a repeater made under a swipe view makes are its items
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property int kept: -1; property int beside: -1
          SwipeView { id: view; Item { } }
          Component { id: made; Repeater { model: 2; Item { objectName: "page" } } }
          Component.onCompleted: {
            made.createObject(view)
            kept = view.count
            beside = Array.from(view.children).filter(k => k.objectName === "page").length
          }
        }
        """
      Then the property "kept" of "root" is 3
      And the property "beside" of "root" is 0

    Scenario: A tab button made checked is the current one
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          TabBar { id: tabs; TabButton { } }
          Component { id: made; TabButton { } }
          Component.onCompleted: {
            const tab = made.createObject(tabs, { checked: true })
            got = tabs.count + " " + tabs.currentIndex + " " + tab.checked + " " + tabs.itemAt(0).checked
          }
        }
        """
      Then the property "got" of "root" is "2 1 true false"

    Scenario: A tab button made with a width of its own keeps it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          TabBar { id: tabs; width: 102; TabButton { objectName: "first" } }
          Component { id: made; TabButton { } }
          Component.onCompleted: {
            made.createObject(tabs, { objectName: "wide", width: 30 })
            made.createObject(tabs, { objectName: "shared" })
          }
        }
        """
      Then the property "width" of "wide" is 30
      And the property "width" of "first" is 35
      And the property "width" of "shared" is 35

    Scenario: A button made in a box stands where its role puts it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got
          DialogButtonBox {
            id: box
            buttonLayout: DialogButtonBox.WinLayout
            Button { objectName: "no"; DialogButtonBox.buttonRole: DialogButtonBox.RejectRole }
          }
          Component {
            id: made
            Button { objectName: "yes"; DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole }
          }
          Component.onCompleted: {
            made.createObject(box)
            for (let i = 0; i < box.count; i++) got += box.itemAt(i).objectName + " "
          }
        }
        """
      Then the property "got" of "root" is "yes no "

    Scenario Outline: An item of a <container> that is destroyed is no item of it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property int kept: host.count
          <container> { id: host; <child> { } }
          Component { id: made; <child> { } }
          function drop() { host.itemAt(1).destroy() }
          Component.onCompleted: { <add>; <add> }
        }
        """
      Then the property "kept" of "root" is 3
      When the method "drop" of "root" is called
      And 50 milliseconds pass
      Then the property "kept" of "root" is 2

      Examples:
        | container       | child       | add                                  |
        | SwipeView       | Item        | made.createObject(host)              |
        | SplitView       | Item        | made.createObject(host)              |
        | TabBar          | TabButton   | made.createObject(host)              |
        | DialogButtonBox | Button      | made.createObject(host)              |
        | MenuBar         | MenuBarItem | made.createObject(host)              |
        | Menu            | MenuItem    | host.addItem(made.createObject(null)) |

    Scenario Outline: An item of a <container> that moves into another is an item of both
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got: names(from) + "/" + names(to)
          <container> { id: from; <child> { objectName: "a" } <child> { objectName: "b" } <child> { objectName: "c" } }
          <container> { id: to; <child> { objectName: "d" } }
          function names(host) { return Array.from({ length: host.count }, (_, i) => host.itemAt(i).objectName).join(" ") }
          function move() { from.itemAt(1).parent = to }
          function drop() { to.itemAt(1).destroy() }
        }
        """
      When the method "move" of "root" is called
      Then the property "got" of "root" is "a b c/d b"
      When the method "drop" of "root" is called
      And 50 milliseconds pass
      Then the property "got" of "root" is "a c/d"

      Examples:
        | container       | child       |
        | SwipeView       | Item        |
        | SplitView       | Item        |
        | TabBar          | TabButton   |
        | DialogButtonBox | Button      |
        | MenuBar         | MenuBarItem |

    Scenario: The current tab stays current when one before it is destroyed
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string got: tabs.currentIndex + " " + tabs.currentItem?.objectName
          TabBar { id: tabs; TabButton { objectName: "one" } }
          Component { id: made; TabButton { } }
          function drop() { tabs.itemAt(1).destroy() }
          Component.onCompleted: {
            made.createObject(tabs, { objectName: "two" })
            made.createObject(tabs, { objectName: "three" })
            tabs.currentIndex = 2
          }
        }
        """
      Then the property "got" of "root" is "2 three"
      When the method "drop" of "root" is called
      And 50 milliseconds pass
      Then the property "got" of "root" is "1 three"
