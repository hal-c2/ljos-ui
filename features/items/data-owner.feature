# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#data-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#resources-prop
#   https://doc.qt.io/qt-6/qtqml-javascript-dynamicobjectcreation.html
#   https://github.com/hal-c2/ljos-ui/issues/1910
# The Qt docs do not say who destroys an object that a script puts in a list. Every scenario was
# run on Qt, those with a 3D node or view on 6.12.1 only.
# Verified on Qt 6.11.2 and 6.12.1

@qt-parity
Feature: What is put in data is the item's own
  An object that is not an item and is put in an item's `data` belongs to
  that item from then on: it goes when the item does, and no longer with
  what it was made under. `resources` only lists it, and an item stays with
  what made it wherever it is put, as a 3D node does in a 3D view. What is
  declared in a pane or a popup is the pane's or the popup's, whichever
  content item it has. What a Loader or an Instantiator made goes with that
  too, whatever has it since.

  Scenario Outline: <put> on a <host>: <gone> goes with it
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      import QtQuick.Shapes
      Item {
        id: root
        objectName: "root"
        property string gone: "none"
        property var timer: timers.createObject(root)
        property var item: items.createObject(root)
        property var path: paths.createObject(root)
        Component { id: hosts; <host> {} }
        Component { id: timers; Timer { Component.onDestruction: root.gone = "the timer" } }
        Component { id: items; Item { Component.onDestruction: root.gone = "the item" } }
        Component { id: paths; ShapePath { Component.onDestruction: root.gone = "the path" } }
        function act() {
          const h = hosts.createObject(root)
          h.<put>
          h.destroy()
        }
      }
      """
    When the method "act" of "root" is called
    And 10 milliseconds pass
    Then the property "gone" of "root" is "<gone>"

    Examples: An item's lists
      | host | put                     | gone      |
      | Item | data.push(timer)        | the timer |
      | Item | data = [timer]          | the timer |
      | Item | data.push(item, timer)  | the timer |
      | Item | resources.push(timer)   | none      |
      | Item | resources = [timer]     | none      |
      | Item | data.push(item)         | none      |
      | Item | data = [item]           | none      |
      | Item | children.push(item)     | none      |
      | Item | resources.push(item)    | none      |
      | Item | parent.data.push(timer) | none      |

    Examples: The same list of other types
      | host   | put              | gone      |
      | Row    | data.push(timer) | the timer |
      | Window | data.push(timer) | the timer |
      | Shape  | data.push(timer) | the timer |
      | Shape  | data.push(path)  | the path  |
      | Shape  | data = [path]    | the path  |

    Examples: Lists that stand for the data of an item inside
      | host              | put                       | gone      |
      | Flickable         | flickableData.push(timer) | the timer |
      | Flickable         | flickableData = [timer]   | the timer |
      | Flickable         | flickableData.push(item)  | none      |
      | ListView          | flickableData.push(timer) | the timer |
      | Pane              | contentData.push(timer)   | the timer |
      | Pane              | contentData = [timer]     | the timer |
      | Pane              | contentData.push(item)    | none      |
      | Page              | contentData.push(timer)   | the timer |
      | Popup             | contentData.push(timer)   | the timer |
      | Popup             | contentData = [timer]     | the timer |
      | ApplicationWindow | contentData.push(timer)   | the timer |
      | ApplicationWindow | contentData = [timer]     | the timer |

    Examples: A container only lists it
      | host      | put                     | gone |
      | Container | contentData.push(timer) | none |
      | Container | contentData = [timer]   | none |

  Scenario Outline: <act>: gone is <gone>, a and b have <seen>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property bool gone: false
        property string seen: ""
        property Item a: Item {}
        property Item b: items.createObject(root)
        property var kept: null
        Component { id: items; Item {} }
        Component { id: timers; Timer { Component.onDestruction: root.gone = true } }
        function made(under) { kept = timers.createObject(under); return kept }
        function act() { <act> }
        function look() { seen = [a, b].map(i => i ? i.data.length : "-").join(" ") }
      }
      """
    When the method "act" of "root" is called
    And 10 milliseconds pass
    And the method "look" of "root" is called
    Then the property "gone" of "root" is <gone>
    And the property "seen" of "root" is "<seen>"

    Examples:
      | act                                                          | gone  | seen |
      | a.data.push(made(b)); b.destroy()                            | false | 1 -  |
      | a.resources.push(made(b)); b.destroy()                       | true  | 0 -  |
      | b.data.push(made(null)); b.destroy()                         | true  | 0 -  |
      | b.data.push(made(root)); b.data.length = 0; b.destroy()      | true  | 0 -  |
      | a.data.push(made(root)); b.data.push(kept)                   | false | 1 1  |
      | a.data.push(made(root)); b.data.push(kept); b.destroy()      | true  | 0 -  |
      | b.data.push(made(root)); a.data.push(kept); b.destroy()      | false | 1 -  |
      | b.data.push(made(root)); a.resources.push(kept); b.destroy() | true  | 0 -  |
      | b.resources.push(made(root)); b.data.push(kept); b.destroy() | true  | 0 -  |
      | a.data.push(made(b)); kept.destroy()                         | true  | 0 0  |

  Scenario: An object that owns the item it is put in stays with its own owner
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property bool gone: false
        property int length: -1
        property var timer: timers.createObject(root)
        property var item: items.createObject(timer)
        Component { id: items; Item { Component.onDestruction: root.gone = true } }
        Component { id: timers; Timer { Component.onDestruction: root.gone = true } }
        function act() { item.data.push(timer); length = item.data.length }
      }
      """
    When the method "act" of "root" is called
    And 10 milliseconds pass
    Then the property "length" of "root" is 1
    And the property "gone" of "root" is false

  Scenario: A timer that no script holds runs on in the item it was put in
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int ticks: 0
        Item { id: box }
        Component { id: timers; Timer { running: true; interval: 40; onTriggered: root.ticks += 1 } }
        function act() { box.data.push(timers.createObject(null)); gc(); gc() }
      }
      """
    When the method "act" of "root" is called
    And 100 milliseconds pass
    Then the property "ticks" of "root" is 1

  Scenario Outline: <put> on a <host>: <gone> goes with it
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      import QtQuick3D
      Item {
        id: root
        objectName: "root"
        property string gone: "none"
        property var timer: timers.createObject(root)
        property var node: nodes.createObject(root)
        Component { id: hosts; <host> {} }
        Component { id: timers; Timer { Component.onDestruction: root.gone = "the timer" } }
        Component { id: nodes; Node { Component.onDestruction: root.gone = "the node" } }
        function act() {
          const h = hosts.createObject(root)
          h.<put>
          h.destroy()
        }
      }
      """
    When the method "act" of "root" is called
    And 10 milliseconds pass
    Then the property "gone" of "root" is "<gone>"

    Examples: A 3D node's and a 3D view's lists
      | host   | put              | gone      |
      | Node   | data.push(timer) | the timer |
      | Node   | data = [timer]   | the timer |
      | Node   | data.push(node)  | none      |
      | View3D | data.push(timer) | the timer |
      | View3D | data.push(node)  | none      |

    Examples: A node is placed only by a 3D view, and is any other host's own
      | host              | put                    | gone     |
      | Item              | data.push(node)        | the node |
      | Item              | resources.push(node)   | none     |
      | Window            | data.push(node)        | the node |
      | Pane              | contentData.push(node) | the node |
      | Popup             | contentData.push(node) | the node |
      | ApplicationWindow | contentData.push(node) | the node |

  Scenario Outline: What <made> has made goes with it after <put>; <end>
    Given the QML:
      """qml
      import QtQuick
      import QtQml
      Item {
        id: root
        objectName: "root"
        property bool gone: false
        property var maker: null
        Item { id: box }
        Component { id: timers; Timer { Component.onDestruction: root.gone = true } }
        Component { id: movers; Timer { id: t; Component.onCompleted: box.data.push(t); Component.onDestruction: root.gone = true } }
        Component { id: loaders; Loader { sourceComponent: timers } }
        Component { id: moving; Loader { sourceComponent: movers } }
        Component { id: instantiators; Instantiator { model: 1; delegate: timers } }
        function make() { maker = <made>.createObject(root); <put> }
        function end() { <end> }
      }
      """
    When the method "make" of "root" is called
    And 10 milliseconds pass
    Then the property "gone" of "root" is false
    When the method "end" of "root" is called
    And 10 milliseconds pass
    Then the property "gone" of "root" is true

    Examples:
      | made          | put                              | end                  |
      | loaders       | box.data.push(maker.item)        | maker.destroy()      |
      | loaders       | box.data.push(maker.item)        | maker.active = false |
      | moving        | maker.item.interval = 5          | maker.destroy()      |
      | instantiators | box.data.push(maker.objectAt(0)) | maker.destroy()      |

  Scenario Outline: A timer declared in a <host>: <gone> is gone after <act>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Item {
        id: root
        objectName: "root"
        property string gone: "none"
        property int ticks: 0
        property Item first
        property Item second
        property var host
        Component { id: items; Item {} }
        Component { id: hosts; <host> { contentItem: root.first; Ticking {} } }
        component Ticking: Timer {
          running: true; interval: 40; onTriggered: root.ticks += 1
          Component.onDestruction: root.gone = "the timer"
        }
        function act() {
          first = items.createObject(root)
          second = items.createObject(root)
          host = hosts.createObject(root)
          <act>
        }
      }
      """
    When the method "act" of "root" is called
    And 100 milliseconds pass
    Then the property "gone" of "root" is "<gone>"
    And the property "ticks" of "root" is <ticks>

    Examples: The host's own, not its content item's
      | host  | act                                        | gone      | ticks |
      | Pane  | first.destroy()                            | none      | 1     |
      | Pane  | host.contentItem = second                  | none      | 1     |
      | Pane  | host.contentItem = second; first.destroy() | none      | 1     |
      | Pane  | host.destroy()                             | the timer | 0     |
      | Pane  | host.contentItem = second; host.destroy()  | the timer | 0     |
      | Popup | first.destroy()                            | none      | 1     |
      | Popup | host.contentItem = second                  | none      | 1     |
      | Popup | host.contentItem = second; first.destroy() | none      | 1     |
      | Popup | host.destroy()                             | the timer | 0     |
      | Popup | host.contentItem = second; host.destroy()  | the timer | 0     |

  Scenario Outline: A timer put in a <host> it is in is there once
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      <host> {
        objectName: "host"
        property int added: -1
        Timer { id: t }
        function act() {
          const before = <list>.length
          <list>.push(t)
          added = <list>.length - before
        }
      }
      """
    When the method "act" of "host" is called
    Then the property "added" of "host" is 0
    And the log has 1 warning matching "List didn't append all objects"

    Examples:
      | host              | list        |
      | Item              | data        |
      | Pane              | contentData |
      | ApplicationWindow | contentData |

  Scenario Outline: A timer given twice to a <host> as it is made is there once
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Item {
        objectName: "root"
        property int count: -1
        Timer { id: t }
        <host> { id: host; <list>: [t, t] }
        function act() {
          count = 0
          for (let i = 0; i < host.<list>.length; ++i) if (host.<list>[i] === t) ++count
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "count" of "root" is 1

    Examples:
      | host              | list        |
      | Item              | data        |
      | Pane              | contentData |
      | Popup             | contentData |
      | ApplicationWindow | contentData |
