# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-window.html#contentItem-prop
#   https://doc.qt.io/qt-6/qml-qtquick-window.html#activeFocusItem-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-applicationwindow.html#contentItem-attached-prop
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#createObject-method
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: The contentItem of a Window is an item of its own
  A Window is no item. What it shows is in its contentItem, an invisible
  item as large as the window: the parent of the items written in the
  window, and the item that has the focus of the window while no other has.
  An ApplicationWindow has such an item too, under the control that it
  gives as its contentItem.

  Rule: It is an item and not the window

    Background:
      Given the QML:
        """qml
        import QtQuick
        Window {
          id: w
          objectName: "win"
          property string out
          property Item late
          property Component box: Component { Item {} }
          width: 200; height: 100
          visible: true
          Item { id: one; property bool same: Window.contentItem === w.contentItem && Window.window === w }
          TapHandler { id: tap }
          HoverHandler { id: hover }
          function what() { const c = contentItem; out = [c === w, c instanceof Item, c.parent, c.objectName === "", c.z, c.clip, c.opacity].join(" ") }
          function write() {
            contentItem.objectName = "content"; contentItem.opacity = 0.5; contentItem.enabled = false
            out = [w.objectName, w.opacity, w.visible, contentItem.opacity, one.enabled].join(" ")
          }
          function holds() {
            late = box.createObject(w)
            out = [one.parent === contentItem, late.parent === contentItem, box.createObject(one).parent === one, one.same].join(" ")
          }
          function handlers() { out = [tap.parent === contentItem, tap.target === contentItem, hover.parent === contentItem].join(" ") }
          function hide() { contentItem.visible = false; out = [w.visible, one.visible].join(" ") }
          function move() { contentItem.parent = one; out = String(contentItem.parent) }
        }
        """

    @api-QtQuick.Window.contentItem
    Scenario: What it is
      When 50 milliseconds pass
      And the method "what" of "win" is called
      Then the property "out" of "win" is "false true  true 0 false 1"

    @api-QtQuick.Window.contentItem
    Scenario: What a script writes to it leaves the window as it is
      When 50 milliseconds pass
      And the method "write" of "win" is called
      Then the property "out" of "win" is "win 1 true 0.5 false"

    @api-QtQuick.Window.contentItem
    Scenario: It is the parent of the window's items, also of one made later
      When 50 milliseconds pass
      And the method "holds" of "win" is called
      Then the property "out" of "win" is "true true true true"

    Scenario: The handlers written in the window are its
      When 50 milliseconds pass
      And the method "handlers" of "win" is called
      Then the property "out" of "win" is "true true true"

    Scenario: Hiding it hides the items and not the window
      When 50 milliseconds pass
      And the method "hide" of "win" is called
      Then the property "out" of "win" is "true false"

    Scenario: It takes no item inside it for its parent
      When 50 milliseconds pass
      And the method "move" of "win" is called
      Then the property "out" of "win" is "null"

  Rule: It has the size of the window

    Background:
      Given the file "Sized.qml":
        """qml
        import QtQuick
        Window {
          property string out
          property real k: 50
          property int told: 0
          width: 200; height: 100
          visible: true
          function size() { out = [contentItem.x, contentItem.width, contentItem.height].join(" ") }
          function resize() { width = 240 }
          function write() { contentItem.width = 50; contentItem.x = 7 }
          function step(to) { k = to }
        }
        """

    Scenario: It follows the window
      Given the QML:
        """qml
        import QtQuick
        Sized { objectName: "win" }
        """
      When 50 milliseconds pass
      And the method "size" of "win" is called
      Then the property "out" of "win" is "0 200 100"
      When the method "resize" of "win" is called
      And 50 milliseconds pass
      And the method "size" of "win" is called
      Then the property "out" of "win" is "0 240 100"

    Scenario: What a script gives it holds until the window is resized
      Given the QML:
        """qml
        import QtQuick
        Sized { objectName: "win" }
        """
      When 50 milliseconds pass
      And the method "write" of "win" is called
      And 50 milliseconds pass
      And the method "size" of "win" is called
      Then the property "out" of "win" is "7 50 100"
      When the method "resize" of "win" is called
      And 50 milliseconds pass
      And the method "size" of "win" is called
      Then the property "out" of "win" is "7 240 100"

    Scenario: The size a file gives it gives way to the window's, and its place stays
      Given the QML:
        """qml
        import QtQuick
        Sized { objectName: "win"; contentItem.x: 10; contentItem.width: 60 }
        """
      When 50 milliseconds pass
      And the method "size" of "win" is called
      Then the property "out" of "win" is "10 200 100"

    Scenario: A binding of its size and the window take turns
      Given the QML:
        """qml
        import QtQuick
        Sized { objectName: "win"; contentItem.width: k }
        """
      When 50 milliseconds pass
      And the method "size" of "win" is called
      Then the property "out" of "win" is "0 200 100"
      When the method "step" of "win" is called with 70
      And the method "size" of "win" is called
      Then the property "out" of "win" is "0 70 100"
      When the method "resize" of "win" is called
      And 50 milliseconds pass
      And the method "size" of "win" is called
      Then the property "out" of "win" is "0 240 100"
      When the method "step" of "win" is called with 90
      And the method "size" of "win" is called
      Then the property "out" of "win" is "0 90 100"

  Rule: It has the focus while no item has

    Scenario: The item with the active focus as items take the focus and give it up
      Given the file "tst_focus.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          Component { id: made
            Window { width: 200; height: 100; visible: true; property alias a: a; Item { id: a; width: 50; height: 50 } }
          }
          TestCase {
            name: "Focus"
            when: windowShown
            function test_focus() {
              const w = createTemporaryObject(made, null)
              w.requestActivate()
              tryVerify(() => w.active && w.activeFocusItem === w.contentItem && w.contentItem.activeFocus)
              w.a.focus = true
              verify(w.activeFocusItem === w.a && w.contentItem.activeFocus)
              w.a.focus = false
              verify(w.activeFocusItem === w.contentItem)
              w.contentItem.focus = false
              verify(w.activeFocusItem === null)
              w.a.focus = true
              w.contentItem.forceActiveFocus()
              verify(w.activeFocusItem === w.a)
            }
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Focus::test_focus()
        """

  Rule: An ApplicationWindow has one above its contentItem

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        ApplicationWindow {
          id: w
          objectName: "win"
          property string out
          property Component box: Component { Item {} }
          width: 200; height: 100
          visible: true
          header: Rectangle { id: head; implicitHeight: 20 }
          Item { id: one; property Item root: Window.contentItem; property Item content: ApplicationWindow.contentItem }
          Popup { visible: true; Item { id: shown } }
          TapHandler { id: tap }
          function chain() { const root = one.root; out = [root === w, root === w.contentItem, one.content === w.contentItem, head.ApplicationWindow.contentItem === one.content, shown.ApplicationWindow.contentItem === one.content, root.parent, root.width, root.height].join(" ") }
          function parents() {
            const root = one.root, inRoot = box.createObject(w), inContent = box.createObject(w, { parent: w.contentItem })
            out = [one.parent === w.contentItem, head.parent === root, inRoot.parent === root, inContent.parent === w.contentItem, tap.parent === w.contentItem].join(" ")
          }
          function write() {
            one.root.objectName = "root"; one.root.opacity = 0.4
            out = [w.objectName, w.opacity, w.contentItem.opacity].join(" ")
          }
        }
        """

    @api-QtQuick.Window.contentItem
    Scenario: What the attached Window and the attached ApplicationWindow name
      When 50 milliseconds pass
      And the method "chain" of "win" is called
      Then the property "out" of "win" is "false false true true true  200 100"

    Scenario: What is in which of the two
      When 50 milliseconds pass
      And the method "parents" of "win" is called
      Then the property "out" of "win" is "true true true true true"

    Scenario: What a script writes to it leaves the window as it is
      When 50 milliseconds pass
      And the method "write" of "win" is called
      Then the property "out" of "win" is "win 1 1"

  Rule: What it holds is what the window holds

    Background:
      Given the QML:
        """qml
        import QtQuick
        Window {
          id: w
          objectName: "win"
          property string out
          property int count: contentItem.children.length
          property Component box: Component { Item { objectName: "box" } }
          property Component plain: Component { QtObject { objectName: "plain" } }
          width: 200; height: 100
          visible: true
          TextInput { id: one; objectName: "one"; activeFocusOnTab: true }
          TextInput { id: two; objectName: "two"; activeFocusOnTab: true }
          Item { TextInput { id: three; objectName: "three"; activeFocusOnTab: true } }
          function has(o) { let n = 0; for (let i = 0; i < data.length; ++i) n += data[i] === o; return n }
          function look(o) { out += [count, has(o), o.parent === contentItem].join(" ") + "|" }
          function add() { const b = box.createObject(w); look(b); b.parent = one; look(b); w.data.push(b); look(b) }
          function keep() { const p = plain.createObject(w); look(p); w.data.push(p); look(p) }
          function give() { data = [two, one]; out = [count, data.length, data[0].objectName, data[1].objectName].join(" ") }
          function next(o) { return o.nextItemInFocusChain().objectName }
          function tab() { out = [next(one), next(two), next(three), one.nextItemInFocusChain(false).objectName].join(" ") }
        }
        """

    Scenario: An item is in the data of the window as long as it is in the contentItem
      When 50 milliseconds pass
      And the method "add" of "win" is called
      Then the property "out" of "win" is "4 1 true|3 0 false|4 1 true|"
      And the log has no warnings

    Scenario: What is no item is in the data of the window once it is given to it
      When 50 milliseconds pass
      And the method "keep" of "win" is called
      Then the property "out" of "win" is "3 0 false|3 1 false|"
      And the log has no warnings

    Scenario: Assigning the data of the window takes the other items out
      When 50 milliseconds pass
      And the method "give" of "win" is called
      Then the property "out" of "win" is "2 2 two one"
      And the log has no warnings

    Scenario: Tab goes round the items of the window
      When 50 milliseconds pass
      And the method "tab" of "win" is called
      Then the property "out" of "win" is "two three one three"
      And the log has no warnings

  Rule: A window of another kind has none of an ApplicationWindow's

    Scenario: In a plain Window the attached ApplicationWindow names nothing
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Window {
          objectName: "win"
          property string out: [one.ApplicationWindow.contentItem, one.Window.contentItem === contentItem].join(" ")
          visible: true
          Item { id: one }
        }
        """
      When 50 milliseconds pass
      Then the property "out" of "win" is " true"

  # On Qt a Window has only the data of these.
  @ljos-only
  Rule: The window's children and resources are the contentItem's

    Scenario: A binding on the children of the window hears of each
      Given the QML:
        """qml
        import QtQuick
        Window {
          id: w
          objectName: "win"
          property string out
          property var seen: ({ runs: 0 })
          property int count: { ++w.seen.runs; return w.children.length }
          property Component box: Component { Item {} }
          visible: true
          Item { id: one }
          Item {}
          function add() {
            out = [count, seen.runs, children[0] === one, children[1] === contentItem.children[1]].join(" ")
            seen.runs = 0; box.createObject(w); out += "|" + [count, seen.runs].join(" ")
            seen.runs = 0; children = [one]; out += "|" + [count, children.length, one.parent === contentItem].join(" ")
          }
        }
        """
      When 50 milliseconds pass
      And the method "add" of "win" is called
      Then the property "out" of "win" is "2 1 true true|3 1|1 1 true"
      And the log has no warnings

  Rule: A handler written in the window hears of an event once

    Scenario: The wheel, the hovering pointer and a tap
      Given the file "tst_once.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          Window {
            id: w
            property var heard: ({ wheel: 0, tap: 0, press: 0, hover: 0 })
            width: 200; height: 100; visible: true
            WheelHandler { onWheel: ++w.heard.wheel }
            TapHandler { onTapped: ++w.heard.tap; onPressedChanged: if (pressed) ++w.heard.press }
            HoverHandler { onHoveredChanged: if (hovered) ++w.heard.hover }
          }
          TestCase {
            name: "Once"
            when: windowShown
            function test_once() {
              mouseMove(w.contentItem, 50, 50)
              mouseWheel(w.contentItem, 50, 50, 0, 120)
              mouseClick(w.contentItem, 50, 50)
              compare(JSON.stringify(w.heard), '{"wheel":1,"tap":1,"press":1,"hover":1}')
            }
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Once::test_once()
        """

  # Qt gives it the size of the window an event loop turn after the window
  # is shown, so an item that fills it has none until then; Ljós as it is
  # made, and nothing is laid out twice.
  @qt-diverges
  Rule: It has the size of the window from the start

    Scenario: The size it completes with
      Given the QML:
        """qml
        import QtQuick
        Window {
          objectName: "win"
          property string out
          width: 200; height: 100
          visible: false
          Item { id: fills; anchors.fill: parent }
          Component.onCompleted: out = [contentItem.width, contentItem.height, fills.width].join(" ")
        }
        """
      Then the property "out" of "win" is "200 100 200"

  # Qt lets a script move it into another window, and the first window is
  # then empty and still names it.
  @qt-diverges
  Rule: It stays in its window

    Scenario: It is not moved into another window
      Given the QML:
        """qml
        import QtQuick
        Window {
          id: w
          objectName: "win"
          property string out
          width: 200; height: 100
          visible: true
          Window { id: other; width: 50; height: 50; Item { id: there } }
          function move() {
            contentItem.parent = there
            out = [contentItem.parent, contentItem === there.parent].join(" ")
          }
        }
        """
      When 50 milliseconds pass
      And the method "move" of "win" is called
      Then the property "out" of "win" is " false"
      And the log has a warning matching "the contentItem of a window stays in the window"
