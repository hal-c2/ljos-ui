# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-container.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-dialogbuttonbox.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menubar.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: Button boxes and menu bars are containers
  A DialogButtonBox and a MenuBar keep their items as any Container does:
  they have a current item, a model of the items, and the methods that
  move, put in and take out an item.

  Rule: A container, a box and a bar do the same with their items

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Templates as T
        Item {
          id: root; objectName: "root"; width: 600; height: 400
          property string seen: ""; property string told: ""
          property var made: ({ free, box, bar })
          function look(name) {
            const c = made[name], row = []
            for (let i = 0; i < c.count; ++i) row.push(c.itemAt(i).text)
            seen = row.join("") + " " + c.currentIndex + " " + (c.currentItem ? c.currentItem.text : "none")
          }
          function put(name, at, text) { made[name].insertItem(at, (name === "bar" ? item : button).createObject(root, { text })) }
          function again(name, at) { const c = made[name]; c.insertItem(at, c.itemAt(0)) }
          function drop(name) { const c = made[name]; c.removeItem(c.currentItem) }
          function isOne(name) { seen = String(made[name] instanceof T.Container) }
          Component { id: button; Button { } }
          Component { id: item; MenuBarItem { } }
          T.Container { id: free; objectName: "free"; contentItem: Row { } Button { text: "a" } Button { text: "b" } Button { text: "c" } }
          DialogButtonBox { id: box; objectName: "box"; contentItem: Row { } Button { text: "a" } Button { text: "b" } Button { text: "c" } }
          MenuBar { id: bar; objectName: "bar"; Menu { title: "a" } Menu { title: "b" } MenuBarItem { text: "c" } }
        }
        """

    Scenario Outline: It is a Container, and its first item is current (<name>)
      When the method "isOne" of "root" is called with "<name>"
      Then the property "seen" of "root" is "true"
      When the method "look" of "root" is called with "<name>"
      Then the property "seen" of "root" is "abc 0 a"
      And the property "contentModel.count" of "<name>" is 3

      Examples:
        | name |
        | free |
        | box  |
        | bar  |

    Scenario Outline: The current item is chosen by its index (<name>)
      When the method "setCurrentIndex" of "<name>" is called with 1
      And the method "look" of "root" is called with "<name>"
      Then the property "seen" of "root" is "abc 1 b"
      When the method "incrementCurrentIndex" of "<name>" is called
      And the method "incrementCurrentIndex" of "<name>" is called
      And the method "look" of "root" is called with "<name>"
      Then the property "seen" of "root" is "abc 2 c"
      When the method "decrementCurrentIndex" of "<name>" is called
      And the method "look" of "root" is called with "<name>"
      Then the property "seen" of "root" is "abc 1 b"
      When the property "currentIndex" of "<name>" is set to 7
      And the method "look" of "root" is called with "<name>"
      Then the property "seen" of "root" is "abc 7 none"

      Examples:
        | name |
        | free |
        | box  |
        | bar  |

    Scenario Outline: The current item stays current where it is moved, moveItem(<from>, <to>) (<name>)
      When the method "moveItem" of "<name>" is called with <from>, <to>
      And the method "look" of "root" is called with "<name>"
      Then the property "seen" of "root" is "<row>"

      Examples: A place there is
        | name | from | to | row     |
        | free | 0    | 2  | bca 2 a |
        | box  | 0    | 2  | bca 2 a |
        | bar  | 0    | 2  | bca 2 a |
        | free | 2    | 0  | cab 1 a |
        | box  | 2    | 0  | cab 1 a |
        | bar  | 2    | 0  | cab 1 a |

      Examples: Past the end is the last place
        | name | from | to | row     |
        | free | 0    | 9  | bca 2 a |
        | box  | 0    | 9  | bca 2 a |
        | bar  | 0    | 9  | bca 2 a |

      Examples: No such item, and before the first place
        | name | from | to | row     |
        | free | 5    | 0  | abc 0 a |
        | box  | 5    | 0  | abc 0 a |
        | bar  | 5    | 0  | abc 0 a |
        | free | 2    | -1 | abc 0 a |
        | box  | 2    | -1 | abc 0 a |
        | bar  | 2    | -1 | abc 0 a |

    Scenario Outline: An item put in at <at> leaves the index as it is (<name>)
      When the method "put" of "root" is called with "<name>", <at>, "x"
      And the method "look" of "root" is called with "<name>"
      Then the property "seen" of "root" is "<row>"

      Examples:
        | name | at | row      |
        | free | 0  | xabc 0 x |
        | box  | 0  | xabc 0 x |
        | bar  | 0  | xabc 0 x |
        | free | 2  | abxc 0 a |
        | box  | 2  | abxc 0 a |
        | bar  | 2  | abxc 0 a |

      Examples: Before the first place and past the end is the end
        | name | at | row      |
        | free | -1 | abcx 0 a |
        | box  | -1 | abcx 0 a |
        | bar  | -1 | abcx 0 a |
        | free | 99 | abcx 0 a |
        | box  | 99 | abcx 0 a |
        | bar  | 99 | abcx 0 a |

    Scenario Outline: An item that is there already is moved by insertItem (<name>)
      When the method "again" of "root" is called with "<name>", -1
      And the method "look" of "root" is called with "<name>"
      Then the property "seen" of "root" is "bca 2 a"

      Examples:
        | name |
        | free |
        | box  |
        | bar  |

    Scenario Outline: The item before one taken out is current after it (<name>)
      When the property "currentIndex" of "<name>" is set to 2
      And the method "drop" of "root" is called with "<name>"
      And the method "look" of "root" is called with "<name>"
      Then the property "seen" of "root" is "ab 1 b"
      When the method "takeItem" of "<name>" is called with 0
      And the method "look" of "root" is called with "<name>"
      Then the property "seen" of "root" is "b 0 b"
      When the method "takeItem" of "<name>" is called with 0
      And the method "look" of "root" is called with "<name>"
      Then the property "seen" of "root" is " -1 none"
      And the property "contentModel.count" of "<name>" is 0

      Examples:
        | name |
        | free |
        | box  |
        | bar  |

  Rule: What is declared is there first

    Scenario Outline: The index that is declared is kept (<type>)
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Templates as T
        <type> { objectName: "it"; currentIndex: 1; <content> <item> { text: "a" } <item> { text: "b"; objectName: "b" } }
        """
      Then the property "currentIndex" of "it" is 1
      And the property "currentItem.objectName" of "it" is "b"

      Examples:
        | type            | content             | item        |
        | T.Container     | contentItem: Row {} | Button      |
        | DialogButtonBox | contentItem: Row {} | Button      |
        | MenuBar         |                     | MenuBarItem |

    Scenario Outline: An item put in while the container is made finds the declared ones there (<type>)
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQuick.Templates as T
        Item {
          id: root; objectName: "root"
          property string seen: ""
          function look() { seen = ""; for (let i = 0; i < it.count; ++i) seen += it.itemAt(i).text; seen += " " + it.currentIndex }
          Component { id: one; <item> { } }
          <type> {
            id: it
            <content>
            <item> { text: "a"; Component.onCompleted: it.insertItem(0, one.createObject(root, { text: "x" })) }
            <item> { text: "b"; Component.onCompleted: it.addItem(one.createObject(root, { text: "y" })) }
          }
        }
        """
      When the method "look" of "root" is called
      Then the property "seen" of "root" is "xaby 0"

      Examples:
        | type            | content             | item        |
        | T.Container     | contentItem: Row {} | Button      |
        | DialogButtonBox | contentItem: Row {} | Button      |
        | MenuBar         |                     | MenuBarItem |

    # On Qt such a box has no current item until one is chosen, and loses an index that was declared: its
    # style shows the buttons with a view, which it puts in order once more when it is complete. With a row in
    # its place, with roles or with standard buttons Qt starts at the first one too, and so does every other
    # container, so Ljós has the one rule.
    @qt-diverges
    Scenario: A box whose style shows the buttons with a view starts at the first one as well
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          DialogButtonBox { objectName: "one"; Button { } Button { } }
          DialogButtonBox { objectName: "two"; currentIndex: 1; Button { } Button { } }
        }
        """
      Then the property "currentIndex" of "one" is 0
      And the property "currentIndex" of "two" is 1

  Rule: A box keeps its buttons in the order of the platform

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"; width: 600; height: 400
          property string seen: ""
          function look() {
            const row = []
            for (let i = 0; i < box.count; ++i) row.push(box.itemAt(i).text)
            seen = row.join(" ") + " | " + box.currentIndex + " " + (box.currentItem ? box.currentItem.text : "none")
          }
          function put(at, text, role) {
            const b = one.createObject(root, { text })
            b.DialogButtonBox.buttonRole = role
            box.insertItem(at, b)
          }
          Component { id: one; Button { } }
          DialogButtonBox {
            id: box; objectName: "box"; buttonLayout: DialogButtonBox.WinLayout
            Button { text: "help"; DialogButtonBox.buttonRole: DialogButtonBox.HelpRole }
            Button { text: "no"; objectName: "no"; DialogButtonBox.buttonRole: DialogButtonBox.RejectRole }
            Button { text: "ok"; DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole }
          }
        }
        """

    Scenario: The items are in the order the buttons are shown in
      When the method "look" of "root" is called
      Then the property "seen" of "root" is "ok no help | 0 ok"

    Scenario Outline: A button put in at <at> goes among those of its role (<what>)
      When the property "currentIndex" of "box" is set to <current>
      And the method "put" of "root" is called with <at>, "x", <role>
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "<row>"

      Examples: Of the accept role, 0, and of the help role, 4
        | what                   | current | at | role | row                      |
        | at the end             | 0       | -1 | 0    | ok x no help \| 0 ok     |
        | the index is another's | 1       | 0  | 0    | x ok no help \| 1 ok     |
        | the index goes with it | 0       | 0  | 4    | ok no x help \| 2 x      |

    Scenario: A button moved by hand stays out of order until another comes or goes
      When the method "moveItem" of "box" is called with 0, 6
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "no help ok | 2 ok"
      When the method "put" of "root" is called with -1, "x", 1
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "ok no x help | 0 ok"
      When the method "moveItem" of "box" is called with 0, 6
      And the method "takeItem" of "box" is called with 0
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "ok x help | 0 ok"
      When the property "currentIndex" of "box" is set to 0
      And the method "moveItem" of "box" is called with 2, 0
      And the property "currentIndex" of "box" is set to 0
      And the method "takeItem" of "box" is called with 0
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "ok x | 0 ok"

    Scenario: Another layout moves the buttons, and the current one stays current
      When the property "buttonLayout" of "box" is set to 3
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "help no ok | 2 ok"

  Rule: The menus of a bar follow its items

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"; width: 600; height: 400
          property string seen: ""
          property bool opened: b.opened
          function look() {
            const row = []
            for (let i = 0; i < bar.menus.length; ++i) row.push(bar.menus[i].title)
            seen = row.join("") + " " + bar.menuAt(0).title + " | " + bar.currentIndex
          }
          function open() { b.open() }
          function add() { bar.addMenu(a) }
          function insert() { bar.insertMenu(2, a) }
          MenuBar {
            id: bar; objectName: "bar"
            Menu { id: a; title: "a" }
            Menu { id: b; title: "b" }
            Menu { title: "c" }
          }
        }
        """

    Scenario: Moving an item moves its menu
      When the method "moveItem" of "bar" is called with 0, 2
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "bca b | 2"

    Scenario: Opening a menu leaves the current index
      When the method "open" of "root" is called
      And 50 milliseconds pass
      Then the property "opened" of "root" is true
      And the property "currentIndex" of "bar" is 0

    Scenario Outline: A menu that is in the bar already stays where it is (<method>)
      When the method "<method>" of "root" is called
      And the method "look" of "root" is called
      Then the property "seen" of "root" is "abc a | 0"
      And the log has a warning matching "cannot <method> menu: 'a' is already in the MenuBar"

      Examples:
        | method |
        | add    |
        | insert |

  Rule: What hears of a menu's item may add another

    Scenario: An item added while the bar takes in a menu comes after it, and the menu's item goes with it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"; width: 600; height: 400
          property string seen: ""; property int gone: 0; property bool nest: true
          Component { id: spare; MenuBarItem { text: "spare" } }
          Component { id: menu; Menu { title: "one" } }
          function look() {
            const row = []
            for (let i = 0; i < bar.count; ++i) row.push(bar.itemAt(i).text)
            seen += row.join() + ";"
          }
          function edit() {
            const m = menu.createObject(root)
            bar.addMenu(m); look()
            bar.removeMenu(m); look()
          }
          MenuBar {
            id: bar
            delegate: MenuBarItem {
              onParentChanged: if (root.nest && parent) { root.nest = false; bar.addItem(spare.createObject(root)) }
              Component.onDestruction: root.gone += 1
            }
          }
        }
        """
      When the method "edit" of "root" is called
      And 50 milliseconds pass
      Then the property "seen" of "root" is "one,spare;spare;"
      And the property "gone" of "root" is 1

  Rule: An item inserted while the container is made is in its content item

    Scenario Outline: What an Instantiator inserts has its parent at once (<type>)
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"; width: 400; height: 200
          property string seen: "nothing was inserted"
          function look(item) {
            const content = box.contentItem, home = content.contentItem ?? content
            seen = `${box.count} ${item.parent === home}`
          }
          <type> {
            id: box; objectName: "box"
            <child> { }
            Instantiator {
              delegate: <child> { }
              onObjectAdded: (index, made) => { box.<insert>(1, made); root.look(box.itemAt(1)) }
            }
          }
        }
        """
      Then the property "seen" of "root" is "2 true"
      And the property "count" of "box" is 2
      And the log has no warnings

      Examples:
        | type            | child     | insert     |
        | MenuBar         | Menu      | insertMenu |
        | TabBar          | TabButton | insertItem |
        | DialogButtonBox | Button    | insertItem |
        | SwipeView       | Item      | insertItem |
        | SplitView       | Item      | insertItem |

  Rule: A container without a content item holds its items all the same

    # A SwipeView is left out: Qt 6.11.2 crashes when an item is put in one.
    Scenario Outline: What is put in a container that has lost its content item is not shown anywhere (<type>)
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"; width: 400; height: 200
          property string seen
          function names() { let all = ""; for (let i = 0; i < box.count; ++i) all += box.itemAt(i).objectName; return all }
          function edit() {
            box.contentItem = null
            const c = extra.createObject(root, { objectName: "c" }), d = extra.createObject(root, { objectName: "d" })
            box.insertItem(0, c); seen = `${names()} ${c.parent}`
            box.moveItem(0, 2); seen += ` ${names()}`
            box.takeItem(0); seen += ` ${names()}`
            box.contentData.push(d); seen += ` ${names()} ${d.parent}`
          }
          Component { id: extra; <child> { } }
          <type> { id: box; objectName: "box"; <child> { objectName: "a" } <child> { objectName: "b" } }
        }
        """
      When the method "edit" of "root" is called
      Then the property "seen" of "root" is "cab null abc bc bcd null"
      And the property "count" of "box" is 3
      And the log has no warnings

      Examples:
        | type            | child     |
        | Container       | Item      |
        | TabBar          | TabButton |
        | DialogButtonBox | Button    |

    Scenario Outline: One made without a content item takes what is inserted while it is made (<type>)
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"; width: 400; height: 200
          property string seen: "nothing was inserted"
          function names() { let all = ""; for (let i = 0; i < box.count; ++i) all += box.itemAt(i).objectName; return all }
          Item { id: other; objectName: "other" }
          <type> {
            id: box; objectName: "box"; contentItem: null
            <child> { objectName: "a"; parent: other } <child> { id: b; objectName: "b" }
            Instantiator {
              delegate: <child> { objectName: "i" }
              onObjectAdded: (index, made) => { box.insertItem(1, made); root.seen = `${root.names()} ${made.parent}` }
            }
          }
          function parents() { seen = `${names()} ${box.itemAt(0).parent?.objectName} ${b.parent} ${box.contentItem}` }
        }
        """
      Then the property "seen" of "root" is "aib null"
      When the method "parents" of "root" is called
      Then the property "seen" of "root" is "aib other null null"
      And the log has no warnings

      Examples:
        | type      | child     |
        | Container | Item      |
        | TabBar    | TabButton |
