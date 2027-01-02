# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#createObject-method
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#destruction-signal
#   https://doc.qt.io/qt-6/qml-qtquick-loader.html#active-prop
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html#createComponent-method
#   docs/ARCHITECTURE.md §6.1 (Destruction)
# Verified on Qt 6.12.1 (qml6, offscreen); the rules on components asked for by a script, connected
# handlers and creations cut short on Qt 6.11.2.

Feature: What is still made in a tree that was let go
  A Loader that is turned off tells its item that it goes, and deletes it a little later. A script
  that kept the item can still ask it for objects in between. A component written in the item makes
  none any more; one from outside does, and what it made hears Component.onDestruction like any
  other object.

  @qt-parity
  Rule: A component written in a tree that was let go makes nothing

    Background:
      Given the file "Leaf.qml":
        """qml
        import QtQuick
        Item {}
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int made: 0; property int told: 0; property int untold: made - told; property bool nothing: false; property string seen: ""
          component Leaf: Item { Component.onCompleted: root.made++; Component.onDestruction: root.told++ }
          Component { id: outer; Leaf {} }
          Component { id: page; Item {
              property alias loader: inner; property alias later: own
              Component { id: own; Leaf {} }
              Loader { id: inner } } }
          Loader { id: l; sourceComponent: page } Loader { id: outside }
          function letGo() { const p = l.item; l.active = false; return p }
          function create() { nothing = letGo().later.createObject(root) === null }
          function incubate() { nothing = letGo().later.incubateObject(root) === null }
          function load() { const p = letGo(); p.loader.sourceComponent = p.later; nothing = p.loader.item === null }
          function loadUrl() { const p = letGo(); p.loader.source = "Leaf.qml"; nothing = p.loader.item === null }
          function loadOutside() { outside.sourceComponent = letGo().later; nothing = outside.item === null }
          function createOuter() { outer.createObject(letGo()) } function loadOuter() { letGo().loader.sourceComponent = outer }
          function loadLater() { const p = letGo(); p.loader.asynchronous = true; p.loader.sourceComponent = outer }
          function createWithGetter() { nothing = l.item.later.createObject(root, { get width() { letGo(); return 5 } }) === null }
          function incubateWithGetter() { l.item.later.incubateObject(root, { get width() { letGo(); return 5 } }) }
          function say(it) { seen = it.status + " " + it.item + " " + it.progress } function sayOutside() { say(outside) }
          function fullOutside() { outside.sourceComponent = outer; made = 0; loadOutside(); say(outside) }
          function sayUrl() { const p = letGo(); p.loader.source = "Leaf.qml"; say(p.loader) }
        }
        """

    Scenario Outline: <way> with a component of the tree makes no object, and says why
      When the method "<way>" of "root" is called
      Then the property "nothing" of "root" is true
      And the log has a warning matching "invalid context"
      When 100 milliseconds pass
      Then the property "made" of "root" is 0

      Examples:
        | way              |
        | create           |
        | incubate         |
        | load             |
        | loadOutside      |
        | createWithGetter |

    # What incubateObject returns differs: null in Ljós, an incubator in qml6.
    Scenario: An incubation whose properties let the tree go as they are read makes nothing
      When the method "incubateWithGetter" of "root" is called
      And 100 milliseconds pass
      Then the property "made" of "root" is 0

    Scenario: A Loader in the tree loads no file
      When the method "loadUrl" of "root" is called
      Then the property "nothing" of "root" is true

    Scenario: An empty Loader refused a component is as far as it gets
      When the method "loadOutside" of "root" is called
      And the method "sayOutside" of "root" is called
      Then the property "seen" of "root" is "0 null 1"

    Scenario: An empty Loader refused a file has not begun
      When the method "sayUrl" of "root" is called
      Then the property "seen" of "root" is "0 null 0"

    # qml6 leaves the status of the item it let go: Ready, with no item.
    @qt-diverges
    Scenario: A Loader that had an item and is refused the next one holds nothing
      When the method "fullOutside" of "root" is called
      Then the property "seen" of "root" is "0 null 1"
      And the property "made" of "root" is 0

    # Whether the object is there before the tree is deleted is a matter of time.
    Scenario: An asynchronous Loader in the tree makes nothing that is not told
      When the method "loadLater" of "root" is called
      And 100 milliseconds pass
      Then the property "untold" of "root" is 0

    Scenario Outline: The object <way> makes of a component from outside is told that it goes
      When the method "<way>" of "root" is called
      Then the property "made" of "root" is 1
      When 100 milliseconds pass
      Then the property "told" of "root" is 1

      Examples:
        | way         |
        | createOuter |
        | loadOuter   |

  @qt-parity
  Rule: What is made while a tree is told that it goes is told as well

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int made: 0; property int told: 0
          component Leaf: Item { Component.onCompleted: root.made++; Component.onDestruction: root.told++ }
          ListModel { id: feed }
          Component { id: outer; Leaf {} }
          Component { id: rows; Item { Repeater { model: feed; Leaf {} }
              Component.onDestruction: { feed.append({ n: 0 }); feed.append({ n: 1 }) } } }
          Component { id: object; Item { id: o; Component { id: own; Leaf {} }
              Component.onDestruction: { own.createObject(o); outer.createObject(o) } } }
          Component { id: loader; Item { Loader { id: a; active: false; sourceComponent: Leaf {} }
              Loader { id: b; active: false; sourceComponent: outer }
              Component.onDestruction: { a.active = true; b.active = true } } }
          Component { id: child; Item { id: c; Component { id: own; Leaf {} }
              Item { Component.onDestruction: { own.createObject(c); outer.createObject(c) } } } }
          Loader { id: l }
          function off(name) { l.sourceComponent = { rows, object, loader, child }[name]; l.active = false }
          function destroyIt(name) { ({ rows, object, loader, child })[name].createObject(root).destroy() }
        }
        """

    Scenario Outline: Both objects of "<what>", made as the tree goes by <way>, are told
      When the method "<way>" of "root" is called with "<what>"
      And 100 milliseconds pass
      Then the property "made" of "root" is 2
      And the property "told" of "root" is 2

      Examples:
        | what   | way       |
        | rows   | off       |
        | object | off       |
        | loader | off       |
        | child  | off       |
        | rows   | destroyIt |
        | object | destroyIt |
        | loader | destroyIt |
        | child  | destroyIt |

  @qt-parity
  Rule: No object is told twice

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property string log: ""
          component Leaf: Item { Component.onDestruction: root.log += "leaf," }
          ListModel { id: feed; ListElement { n: 0 } ListElement { n: 1 } }
          Component { id: loader; Item { Loader { id: inner; sourceComponent: Leaf {} }
              Component.onDestruction: { root.log += "tree,"; inner.active = false } } }
          Component { id: model; Item { Repeater { model: feed; Leaf {} }
              Component.onDestruction: { root.log += "tree,"; feed.clear() } } }
          Component { id: itself; Item { Loader { id: own
                sourceComponent: Item { Component.onDestruction: { root.log += "leaf,"; own.active = false } } }
              Component.onDestruction: root.log += "tree," } }
          Component { id: late; Item { Loader { id: latest; active: false
                sourceComponent: Item { Component.onDestruction: { root.log += "leaf,"; latest.active = false } } }
              Component.onDestruction: { root.log += "tree,"; latest.active = true } } }
          Loader { id: l }
          function off(name) { l.sourceComponent = { loader, model, itself, late }[name]; l.active = false }
        }
        """

    Scenario Outline: What a handler of the tree lets go by its <what> hears it once
      When the method "off" of "root" is called with "<what>"
      And 100 milliseconds pass
      Then the property "log" of "root" is "<log>"

      Examples:
        | what   | log             |
        | loader | tree,leaf,      |
        | model  | tree,leaf,leaf, |
        | itself | tree,leaf,      |
        | late   | tree,leaf,      |

  # qml6 tells it as the tree goes instead, once, though it stays: from there on its bindings stand still
  # and its functions throw.
  @qt-diverges
  Rule: An object made of a component of the tree for an owner that stays is told as it goes itself

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int n: 1; property int told: 0; property int seen: 0; property var made: null
          component Leaf: Item { property int twice: root.n * 2; Component.onDestruction: root.told++ }
          Component { id: page; Item { property Component own: Component { Leaf {} } } }
          Loader { id: l; sourceComponent: page }
          function letGo() { made = l.item.own.createObject(root); l.active = false }
          function change() { n = 5; seen = made.twice }
          function drop() { made.destroy() }
        }
        """

    Scenario: It goes on when the tree goes, and hears of its own end once
      When the method "letGo" of "root" is called
      And 100 milliseconds pass
      And the method "change" of "root" is called
      Then the property "seen" of "root" is 10
      And the property "told" of "root" is 0
      When the method "drop" of "root" is called
      And 100 milliseconds pass
      Then the property "told" of "root" is 1

  @qt-parity
  Rule: A control makes nothing more in a tree that was let go

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"; width: 200; height: 200
          property int made: 0; property int told: 0
          component Leaf: Item { implicitWidth: 5; implicitHeight: 5; Component.onCompleted: root.made++; Component.onDestruction: root.told++ }
          Component { id: outer; Leaf {} }
          Component { id: page; Item { width: 200; height: 200
              property alias dots: dots; property alias stack: stack; property alias input: input; property alias later: own
              property alias days: days; property alias weeks: weeks; property alias month: month
              Component { id: own; Leaf {} }
              DayOfWeekRow { id: days } WeekNumberColumn { id: weeks } MonthGrid { id: month }
              PageIndicator { id: dots; delegate: outer }
              StackView { id: stack }
              TextInput { id: input; focus: true } } }
          Loader { id: l; focus: true; sourceComponent: page }
          function letGo() { const p = l.item; l.active = false; return p }
          function count() { letGo().dots.count = 5 }
          function push() { const p = letGo(); p.stack.push(p.later) }
          function cursor() { letGo().input.cursorDelegate = outer }
          function date(view) { letGo()[view].delegate = outer }
          function pushOuter() { letGo().stack.push(outer) }
        }
        """

    Scenario Outline: <what> makes no object
      When the method "<way>" of "root" is called
      And 100 milliseconds pass
      Then the property "made" of "root" is 0

      Examples:
        | what                                     | way    |
        | A PageIndicator given a count            | count  |
        | A StackView given a component of its own | push   |
        | A TextInput given a cursor               | cursor |

    Scenario Outline: A <what> given a delegate makes no object
      When the method "date" of "root" is called with "<view>"
      And 100 milliseconds pass
      Then the property "made" of "root" is 0

      Examples:
        | what             | view  |
        | DayOfWeekRow     | days  |
        | WeekNumberColumn | weeks |
        | MonthGrid        | month |

    Scenario: A page pushed from outside is made, and told that it goes
      When the method "pushOuter" of "root" is called
      And 100 milliseconds pass
      Then the property "made" of "root" is 1
      And the property "told" of "root" is 1

  @qt-parity
  Rule: A menu makes no item more in a tree that was let go

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"; width: 200; height: 200
          property int made: 0
          Component { id: action; Action { text: "act" } }
          Component { id: submenu; Menu { title: "sub" } }
          Component { id: page; Item { width: 200; height: 200
              property alias menu: menu; property alias bar: bar
              Component { id: entry; MenuItem { Component.onCompleted: root.made++ } }
              Component { id: title; MenuBarItem { Component.onCompleted: root.made++ } }
              Menu { id: menu; delegate: entry }
              MenuBar { id: bar; delegate: title } } }
          Loader { id: l; sourceComponent: page }
          function letGo() { const p = l.item; l.active = false; return p }
          function addAction() { const a = action.createObject(root); letGo().menu.addAction(a) }
          function addSubmenu() { const m = submenu.createObject(root); letGo().menu.addMenu(m) }
          function addToBar() { const m = submenu.createObject(root); letGo().bar.addMenu(m) }
        }
        """

    Scenario Outline: A <what> makes none
      When the method "<way>" of "root" is called
      And 100 milliseconds pass
      Then the property "made" of "root" is 0

      Examples:
        | what                 | way        |
        | Menu given an action | addAction  |
        | Menu given a menu    | addSubmenu |
        | MenuBar given a menu | addToBar   |

  @qt-parity
  Rule: A component a script of the tree asks for is one of the tree

    Background:
      Given the file "Leaf.qml":
        """qml
        import QtQuick
        Item {}
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"
          property bool nothing: false; property var kept: null; property int status: -1; property bool late: false
          Component { id: page; Item {
              function file() { return Qt.createComponent("Leaf.qml") }
              function type() { return Qt.createComponent("QtQuick", "Item") }
              Component.onDestruction: if (root.late) root.kept = file() } }
          Loader { id: l; sourceComponent: page } Loader { id: outside }
          StackView { id: stack }
          function own() { return Qt.createComponent("Leaf.qml") }
          function keep() { kept = l.item.file() }
          function letGo() { l.active = false }
          function before() { keep(); letGo(); again() }
          function after() { late = true; letGo(); status = kept.status }
          function ofType() { kept = l.item.type(); letGo(); again() }
          function again() { nothing = kept.createObject(root) === null }
          function incubated() { keep(); letGo(); nothing = kept.incubateObject(root) === null }
          function loaded() { keep(); letGo(); outside.sourceComponent = kept; nothing = outside.item === null }
          function pushed() { keep(); letGo(); nothing = stack.push(kept) === null }
          function outsiders() { kept = own(); letGo(); again() }
        }
        """

    Scenario Outline: A component got with Qt.createComponent and <what> makes nothing
      When the method "<way>" of "root" is called
      Then the property "nothing" of "root" is true
      And the log has a warning matching "invalid context"

      Examples:
        | what                          | way       |
        | used once the tree was let go | before    |
        | asked for by its module       | ofType    |
        | used by incubateObject        | incubated |
        | given to a Loader             | loaded    |
        | pushed on a StackView         | pushed    |

    Scenario: One asked for as the tree is told that it goes is ready, and makes nothing after
      When the method "after" of "root" is called
      And 100 milliseconds pass
      And the method "again" of "root" is called
      Then the property "status" of "root" is 1
      And the property "nothing" of "root" is true

    Scenario: It makes nothing once the tree is deleted either
      When the method "keep" of "root" is called
      And the method "letGo" of "root" is called
      And 100 milliseconds pass
      And the method "again" of "root" is called
      Then the property "nothing" of "root" is true
      And the log has a warning matching "invalid context"

    Scenario: One a script outside the tree asks for goes on
      When the method "outsiders" of "root" is called
      Then the property "nothing" of "root" is false

  @qt-parity
  Rule: A handler that a script connects hears the destruction like one that is written

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property string log: ""
          signal gone()
          onGone: log += "gone"
          function first() { log += "first" } function second() { log += "second" }
          Component { id: arrow; Item { Component.onCompleted: Component.destruction.connect(() => root.log += "arrow") } }
          Component { id: method; Item { Component.onCompleted: Component.destruction.connect(root.first) } }
          Component { id: relay; Item { Component.onCompleted: Component.destruction.connect(root.gone) } }
          Component { id: bound; Item { id: b; Component.onCompleted: Component.destruction.connect(b, () => root.log += "bound") } }
          Component { id: child; Item { Item { Component.onCompleted: Component.destruction.connect(root.first) } } }
          Component { id: watched; Item { id: w; Connections { target: w.Component; function onDestruction() { root.log += "watched" } } } }
          Component { id: one; Item { Component.onCompleted: {
              Component.destruction.connect(root.first); Component.destruction.connect(root.second)
              Component.destruction.disconnect(root.first) } } }
          Component { id: later; Item { id: i; function hook() { i.Component.destruction.connect(root.second) } } }
          Loader { id: l }
          function off(name) {
            l.sourceComponent = { arrow, method, relay, bound, child, watched, one, later }[name]
            l.item.hook?.()
            l.active = false
          }
        }
        """

    Scenario Outline: <what> is called once
      When the method "off" of "root" is called with "<name>"
      And 100 milliseconds pass
      Then the property "log" of "root" is "<log>"

      Examples:
        | what                                        | name    | log     |
        | A function                                  | arrow   | arrow   |
        | A method                                    | method  | first   |
        | A signal                                    | relay   | gone    |
        | A function with the object it is called for | bound   | bound   |
        | A method on an object further down          | child   | first   |
        | A handler of Connections                    | watched | watched |
        | The one of two that was not disconnected    | one     | second  |
        | One connected after the object completed    | later   | second  |

  @qt-parity
  Rule: What a Loader is turned off in the middle of is as far as it got

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property string log: ""; property string on: ""
          function say(what) { log += (log ? " " : "") + what }
          function at(where) { if (on === where) l.active = false }
          Component { id: page; Item {
              property int n: { root.at("binding"); return 1 }
              Component.onCompleted: { root.say("+a"); root.at("root") }
              Component.onDestruction: root.say("-a")
              Item { Component.onCompleted: root.say("+b"); Component.onDestruction: root.say("-b") }
              Item { Component.onCompleted: { root.say("+c"); root.at("child") }
                Component.onDestruction: root.say("-c") }
              Item { Component.onCompleted: root.say("+d"); Component.onDestruction: root.say("-d") }
              width: n } }
          Loader { id: l }
          function load(where) { on = where; l.sourceComponent = page }
          function loadLater(where) { l.asynchronous = true; load(where) }
        }
        """

    Scenario Outline: Turned off by <where> in a <way>, "<log>" is all its objects hear
      When the method "<way>" of "root" is called with "<where>"
      And 200 milliseconds pass
      Then the property "log" of "root" is "<log>"

      Examples:
        | where   | way       | log               |
        | binding | load      |                   |
        | root    | load      | +a -a             |
        | child   | load      | +a +d +c -c -d -a |
        | root    | loadLater | +a -a             |
        | child   | loadLater | +a +d +c -c -d -a |

  @qt-parity
  Rule: An object is told that it goes only after it completed

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQml
        Item {
          id: root; objectName: "root"; width: 100; height: 100
          property int made: 0; property int told: 0; property int early: 0
          property bool even: made > 0 && told === made; property var act: null
          component Leaf: Item { property bool complete: false; property bool acts: false; width: 5; height: 5
            Component.onCompleted: { root.made++; complete = true; if (acts) { const f = root.act; root.act = null; f?.() } }
            Component.onDestruction: { root.told++; if (!complete) root.early++ } }
          component Row: Leaf { required property int index; Leaf {} Leaf { acts: parent.index === 1 } Leaf {} }
          Component { id: tree; Leaf { Leaf {} Leaf { acts: true } Leaf {} } }
          Component { id: page; Item { id: inside; function owner() { return inside } } }
          Component { id: repeater; Item { Repeater { model: 3; delegate: Row {} } } }
          Component { id: list; ListView { width: 100; height: 100; model: 3; delegate: Row {} } }
          Component { id: objects; Instantiator { model: 3; delegate: Row {} } }
          Loader { id: l; anchors.fill: parent }
          function off() { l.active = false }
          function rows(name) { act = off; l.sourceComponent = { repeater, list, objects }[name] }
          function create() { l.sourceComponent = page; const o = l.item.owner(); act = off; tree.createObject(o) }
          function incubate() { l.sourceComponent = page; const o = l.item.owner(); act = off; tree.incubateObject(o) }
        }
        """

    Scenario Outline: A row of a <view> that turns off the Loader it is in
      When the method "rows" of "root" is called with "<view>"
      And 200 milliseconds pass
      Then the property "early" of "root" is 0
      And the property "even" of "root" is true

      Examples:
        | view     |
        | repeater |
        | list     |
        | objects  |

    Scenario Outline: An object made with <way> that lets go of the tree it is made for
      When the method "<way>" of "root" is called
      And 200 milliseconds pass
      Then the property "early" of "root" is 0
      And the property "even" of "root" is true

      Examples:
        | way      |
        | create   |
        | incubate |

  # No file here has an onDestruction, so the first handler there is at all is connected by what is
  # still being made.
  @qt-parity
  Rule: So is an object that is first listened to while it is being made

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property string log: ""
          function say(what) { log += (log ? " " : "") + what }
          function off() { l.active = false }
          component Sub: Item {}
          Component { id: page; Item { id: inside; function owner() { return inside } } }
          Component { id: first; Item {
              Component.onCompleted: { b.Component.destruction.connect(() => root.say("-b")); root.say("+a"); root.off() }
              Item { id: b; Component.onCompleted: root.say("+b") } } }
          Component { id: lacking; Item {
              required property int lacks
              property int n: { Component.destruction.connect(() => root.say("-a")); return 1 }
              width: n; Component.onCompleted: root.say("+a") } }
          Component { id: inner; Item {
              Component.onCompleted: { s.Component.destruction.connect(() => root.say("-b")); root.say("+a"); root.off() }
              Sub { id: s; Component.onCompleted: root.say("+b") } } }
          Loader { id: l }
          function load(name) { l.sourceComponent = { first, lacking }[name] }
          function loadLater(name) { l.asynchronous = true; load(name) }
          function create(name) { l.sourceComponent = page; ({ first, inner })[name].createObject(l.item.owner()) }
        }
        """

    Scenario Outline: <what> hears "<log>"
      When the method "<way>" of "root" is called with "<name>"
      And 200 milliseconds pass
      Then the property "log" of "root" is "<log>"

      Examples:
        | what                                         | way       | name    | log      |
        | A Loader's item that turns it off            | load      | first   | +a       |
        | One made in slices that turns its Loader off | loadLater | first   | +a       |
        | One that lacks a required property           | load      | lacking |          |
        | One made for a tree it lets go of            | create    | first   | +a +b -b |
        | One of those with a component of its own     | create    | inner   | +a +b -b |

  @qt-parity
  Rule: An object written inside another is told like one of a component of its own

    Scenario Outline: Each object written in <what> that lets go of its tree is told once
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"; property string log: ""; property string seen: ""
          function say(what) { log += (log ? " " : "") + what }
          function off() { l.active = false }
          Component { id: page; Item { id: inside; function owner() { return inside } } }
          Component { id: tree; Item {
              Component.onCompleted: { root.say("+a"); root.off() } Component.onDestruction: root.say("-a")
              Item { Component.onCompleted: root.say("+b"); Component.onDestruction: root.say("-b")
                Item { Component.onCompleted: root.say("+c"); Component.onDestruction: root.say("-c") } } } }
          Component { id: rows; Item { Repeater { model: 2; delegate: Item { id: row
              required property int index
              Component.onCompleted: { root.say("+a" + index); if (index === 1) root.off() }
              Component.onDestruction: root.say("-a" + index)
              Item { Component.onCompleted: root.say("+b" + row.index); Component.onDestruction: root.say("-b" + row.index) } } } } }
          Loader { id: l }
          function create() { l.sourceComponent = page; tree.createObject(l.item.owner()) }
          function repeat() { l.sourceComponent = rows }
          function count() {
            const said = log.split(" ")
            const times = (name) => said.filter((s, i) => s === "-" + name && i > said.indexOf("+" + name)).length
            seen = said.filter((s) => s[0] === "+").map((s) => s.slice(1)).sort().map((name) => name + ":" + times(name)).join(" ")
              + " of " + said.filter((s) => s[0] === "-").length
          }
        }
        """
      When the method "<way>" of "root" is called
      And 200 milliseconds pass
      And the method "count" of "root" is called
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | what                        | way    | seen                     |
        | an object createObject made | create | a:1 b:1 c:1 of 3         |
        | a row of a Repeater         | repeat | a0:1 a1:1 b0:1 b1:1 of 4 |
