# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#visibleChildren-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#visible-prop
#   https://doc.qt.io/qt-6/qml-list.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: The children of an item that are visible
  `visibleChildren` lists the children whose `visible` reads true, in the order of `children`, so
  that an item can follow whether it has anything to show. A child hidden through its parent is
  not visible either; one that is transparent or has no size is. The list is worked out from the
  children, and nobody puts anything in it.

  Rule: A child counts while its visible reads true

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string names: ""
          Item {
            id: slot; objectName: "slot"
            Item { objectName: "plain" }
            Item { objectName: "hidden"; visible: false }
            Rectangle { objectName: "clear"; opacity: 0; width: 5; height: 5 }
            QtObject {}
            Repeater { objectName: "rows"; model: 2; Item { objectName: "row" + index } }
          }
          function list() {
            names = slot.visibleChildren.map(function (c) { return c.objectName }).join(" ")
          }
        }
        """

    @api-QtQuick.Item.visibleChildren
    Scenario: The visible children are listed in the order of the children
      When the method "list" of "root" is called
      Then the property "names" of "root" is "plain clear row0 row1 rows"

    Scenario: A child that is shown takes its place among them
      When the property "visible" of "hidden" is set to true
      And the method "list" of "root" is called
      Then the property "names" of "root" is "plain hidden clear row0 row1 rows"

    Scenario: No child of a hidden item is visible
      When the property "visible" of "slot" is set to false
      And the method "list" of "root" is called
      Then the property "names" of "root" is ""

    Scenario: A row that goes is no longer listed
      When the property "model" of "rows" is set to 1
      And the method "list" of "root" is called
      Then the property "names" of "root" is "plain clear row0 rows"

    Scenario: The items of a window that is not shown are visible in it
      Given the QML:
        """qml
        import QtQuick
        Window {
          visible: true; width: 200; height: 100
          Component { id: item; Item {} }
          Window {
            id: win
            objectName: "win"; width: 80; height: 60
            property int count: win.contentItem.visibleChildren.length
            property int counts
            onCountChanged: ++counts
            function add() { item.createObject(win.contentItem) }
            Item {}
            Item { visible: false }
            Item { property int seen: win.contentItem.visibleChildren.length }
          }
        }
        """
      Then the property "visible" of "win" is false
      And the property "count" of "win" is 2
      When the property "counts" of "win" is set to 0
      And the method "add" of "win" is called
      Then the property "count" of "win" is 3
      And the property "counts" of "win" is 1

    Scenario: A window declared in an item is not one of its children
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "holder"
          property int count: visibleChildren.length
          Window { visible: true; width: 50; height: 50 }
          Item {}
        }
        """
      Then the property "count" of "holder" is 1

  Rule: What follows the list is told when it changes, and only then

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int told: 0
          property int shown: visibleChildren.length
          onVisibleChildrenChanged: told++
          Item { id: a; objectName: "a" }
          Item { id: b; objectName: "b"; visible: false }
          Component { id: comp; Item {} }
          function reset() { told = 0 }
          property var kept
          function add(seen) { kept = comp.createObject(null, { visible: seen }); kept.parent = root }
          function leave() { a.parent = null }
        }
        """
      When the method "reset" of "root" is called

    Scenario: Showing a child tells once, and what is bound to the list follows
      When the property "visible" of "b" is set to true
      Then the property "told" of "root" is 1
      And the property "shown" of "root" is 2

    Scenario: Hiding a child tells once
      When the property "visible" of "a" is set to false
      Then the property "told" of "root" is 1
      And the property "shown" of "root" is 0

    Scenario: A child that leaves tells once
      When the method "leave" of "root" is called
      Then the property "told" of "root" is 1
      And the property "shown" of "root" is 0

    Scenario Outline: A child added that is visible <seen> tells <told> times
      When the method "add" of "root" is called with <seen>
      Then the property "told" of "root" is <told>
      And the property "shown" of "root" is <shown>

      Examples:
        | seen  | told | shown |
        | true  | 1    | 2     |
        | false | 0    | 1     |

    Scenario Outline: Changing the <property> of a child tells nothing
      When the property "<property>" of "a" is set to <value>
      Then the property "told" of "root" is 0
      And the property "shown" of "root" is 1

      Examples:
        | property | value |
        | opacity  | 0     |
        | width    | 40    |
        | z        | 3     |

  Rule: An item can hide itself while it has nothing to show

    Scenario: An item bound to its visible children hides with the last of them
      Given the QML:
        """qml
        import QtQuick
        Item {
          Item {
            id: slot; objectName: "slot"
            visible: slot.visibleChildren.length > 0
            Item { objectName: "only" }
          }
        }
        """
      Then the property "visible" of "slot" is true
      When the property "visible" of "only" is set to false
      Then the property "visible" of "slot" is false

    Scenario Outline: An item bound to <what> shows from the start with a child that is <child>
      Given the QML:
        """qml
        import QtQuick
        Item {
          Item {
            id: slot; objectName: "slot"
            visible: slot.<what>
            <child>
          }
        }
        """
      Then the property "visible" of "slot" is true

      Examples:
        | what                       | child                          |
        | childrenRect.height > 0    | Item { width: 5; height: 5 }   |
        | visibleChildren.length > 0 | Repeater { model: 2; Item {} } |

    # The new child is hidden with its parent, so it is not among the visible ones.
    Scenario Outline: An item hidden for want of visible children stays hidden when one is <how>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property string told: ""
          Component { id: comp; Item { onVisibleChanged: root.told += visible + " " } }
          Item {
            id: slot; objectName: "slot"
            visible: slot.visibleChildren.length > 0
          }
          property var kept
          property var ways: ({
            made: function() { kept = comp.createObject(slot) },
            given: function() { kept = comp.createObject(root); kept.parent = slot },
            moved: function() { kept = comp.createObject(null); kept.parent = slot }
          })
          function add(how) { ways[how](); told += slot.visible + " " + kept.visible }
        }
        """
      Then the property "visible" of "slot" is false
      When the method "add" of "root" is called with "<how>"
      Then the property "told" of "root" is "false false false"
      And the property "visible" of "slot" is false

      Examples:
        | how   |
        | made  |
        | given |
        | moved |

    Scenario: An item hidden for want of size shows when a child with one is made in it
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          Component { id: comp; Item { width: 5; height: 5 } }
          Item {
            id: slot; objectName: "slot"
            visible: slot.childrenRect.height > 0
          }
          property var kept
          property int count: slot.visibleChildren.length
          function add() { kept = comp.createObject(slot) }
        }
        """
      Then the property "visible" of "slot" is false
      When the method "add" of "root" is called
      Then the property "visible" of "slot" is true
      And the property "count" of "root" is 1

    Scenario: A child given another parent is told that it is hidden before its parent changes
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property string told: ""
          function say(what) { told += told ? ", " + what : what }
          Item { id: closed; visible: false; onVisibleChildrenChanged: root.say("closed") }
          Item {
            id: open
            Item {
              id: moved
              onVisibleChanged: root.say("visible " + visible)
              onParentChanged: root.say("parent " + visible)
            }
          }
          function go() { told = ""; moved.parent = closed }
        }
        """
      When the method "go" of "root" is called
      Then the property "told" of "root" is "visible false, parent false"

  Rule: A script cannot change what is in it

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property string said: ""
          property alias through: root.visibleChildren
          Item { id: a }
          Item { visible: false }
          property var code: ({
            number: function() { visibleChildren = 5 },
            none: function() { visibleChildren = null },
            text: function() { visibleChildren = "x" },
            array: function() { visibleChildren = [a] },
            list: function() { visibleChildren = root.children },
            item: function() { visibleChildren = a },
            alias: function() { through = [a] },
            push: function() { visibleChildren.push(a) }, pop: function() { visibleChildren.pop() },
            clear: function() { visibleChildren.length = 0 }, grow: function() { visibleChildren.length = 5 },
            splice: function() { visibleChildren.splice(0, 1) }, unshift: function() { visibleChildren.unshift(a) },
            nothing: function() { if (a.visibleChildren.pop() !== undefined) throw "taken" }
          })
          function run(name) {
            try { code[name](); said = "ok" } catch (e) { said = String(e) }
            said += "; " + visibleChildren.length
          }
        }
        """

    Scenario Outline: Assigning it <name> is refused and the list stays
      When the method "run" of "root" is called with "<name>"
      Then the property "said" of "root" is "Error: Cannot assign <from> to <list>; 1"

      Examples:
        | name   | from              | list                         |
        | number | int               | QQmlListProperty<QQuickItem> |
        | none   | std::nullptr_t    | QQmlListProperty<QQuickItem> |
        | text   | QString           | QQmlListProperty<QQuickItem> |
        | array  | QList<QObject*>   | QQmlListProperty<QQuickItem> |
        | list   | QQmlListReference | QQmlListProperty<QQuickItem> |
        | item   | QObject*          | QQmlListProperty<QQuickItem> |
        | alias  | QList<QObject*>   | QQmlListProperty<QQuickItem> |

    Scenario Outline: The list has no function to <name> with
      When the method "run" of "root" is called with "<name>"
      Then the property "said" of "root" is "TypeError: List doesn't define <function> function; 1"

      Examples:
        | name    | function     |
        | push    | an Append    |
        | pop     | a RemoveLast |
        | clear   | a RemoveLast |
        | grow    | an Append    |
        | splice  | a Replace    |
        | unshift | an Append    |

    Scenario: Taking the last of a list that is empty is no change, so it is not refused
      When the method "run" of "root" is called with "nothing"
      Then the property "said" of "root" is "ok; 1"

  # Qt says "Unable to assign QList<QObject*> to QQmlListProperty<QQuickItem>" where Ljós names the
  # property and says that it is read-only.
  @qt-diverges
  Rule: A file that gives it a value is told, and the list stays

    Scenario: A list bound to it is refused
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int shown: visibleChildren.length
          visibleChildren: [other]
          Item { id: other }
          Item {}
        }
        """
      Then the log has a warning matching "visibleChildren. is a read-only property"
      And the property "shown" of "root" is 2

  @ljos-only
  Rule: Ljós's API and its checks know it

    Scenario: A file in Ljós's API reads it
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          id: slot
          objectName: "slot"
          readonly property int shown: slot.visibleChildren.length
          Item {}
          Item { visible: false }
        }
        """
      Then the property "shown" of "slot" is 1

    Scenario: The check knows it, and that its entries are items
      Given the file "Slot.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: slot
          readonly property bool filled: slot.visibleChildren.length > 0
          readonly property real first: slot.visibleChildren[0]?.width ?? 0
          onVisibleChildrenChanged: console.log(slot.filled)
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A Qt file that uses it is lowered, and reads the same
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Item {
          id: slot
          objectName: "slot"
          property int shown: slot.visibleChildren.length
          Item {}
          Item { visible: false }
        }
        """
      Then the property "shown" of "slot" is 1
      And the log has no warnings

    Scenario: Migrating a file that uses it leaves nothing to report
      Given the file "Slot.qml":
        """qml
        import QtQuick
        Item {
          id: slot
          visible: slot.visibleChildren.length > 0
        }
        """
      When the files are migrated and checked
      Then the check reports the lines:
        """
        1 files, 0 errors, 0 warnings
        """
