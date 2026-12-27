# Sources:
# - docs/ARCHITECTURE.md section 5.4 (code compiled ahead of time)
# - docs/aot-coverage.md (what the cross-check leaves unchecked)

@ljos-only
Feature: Compiled code that has done something never throws where the script runs
  Code compiled ahead of time leaves an operation it does not have to the
  script. It does so whatever it wrote, emitted or called before, and nothing
  of that is done twice. A release build has no cross-check, so these run with
  it off.

  Rule: What a call gives goes on into an operation of any kind

    Background:
      Given the compiled code cross-check is off

    Scenario: The widest item of a repeater, asked for one by one
      Given the file "Main.qml":
        """qml
        import QtQuick

        Item {
          id: root
          objectName: "root"
          property real wide: Math.max(220, Math.min(360, widest() + 8 + 8))

          function widest() {
            let most = 0
            for (let i = 0; i < rows.count; i++) {
              const item = rows.itemAt(i)
              if (item) most = Math.max(most, item.implicitWidth)
            }
            return most
          }

          Repeater {
            id: rows
            model: 3
            Item { implicitWidth: 100 * (index + 1) }
          }
        }
        """
      And the files are compiled ahead of time
      When "Main.qml" is loaded
      Then the property "wide" of "root" is 316
      And the log has no warning matching "compiled code stopped"

    Scenario: A colour is looked up by its name, then moved until it is legible
      Given the file "Look.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          id: look
          objectName: "look"
          property color ground: "#ffffff"
          property color text: "#000000"
          property color accent: "#808080"
          property color shown: look.ink("accent", 7)
          function mix(a: color, b: color, t: real): color {
            return rgba(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, 1)
          }
          function fill(name: string): color { return name === "accent" ? accent : ground }
          function reach(from: color, against: list<color>, least: real): color {
            for (let i = 0; i <= 4; i++) {
              const c = mix(from, text, i / 4)
              let worst = Infinity
              for (const g of against) worst = Math.min(worst, (g.r - c.r) * 10)
              if (worst >= least) return c
            }
            return text
          }
          function ink(name: string, least: real): color { return reach(fill(name), [ground, ground], least) }
        }
        """
      And the files are compiled ahead of time
      When "Look.ljos" is loaded
      Then the property "shown" of "look" is "#404040"
      And the log has no warning matching "compiled code stopped"

    Scenario: A menu is as wide as its widest item, and measures again as one is destroyed
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
          objectName: "root"
          property MenuItem last: null
          Component { id: entry; MenuItem {} }
          function add(wide) {
            last = entry.createObject(null, { implicitWidth: wide })
            options.addItem(last)
          }
          function fill() { for (const wide of [100, 240, 300]) add(wide) }
          function drop() { last.destroy() }
          Menu {
            id: options
            objectName: "options"
            padding: 8
            implicitWidth: Math.max(220, Math.min(360, widest() + leftPadding + rightPadding))
            function widest() {
              let widest = 0
              for (let i = 0; i < count; ++i) widest = Math.max(widest, itemAt(i).implicitWidth)
              return widest
            }
          }
        }
        """
      And the files are compiled ahead of time
      When "Main.qml" is loaded
      And the method "fill" of "root" is called
      Then the property "implicitWidth" of "options" is 316
      When the method "drop" of "root" is called
      And 50 milliseconds pass
      Then the log has no warning matching "compiled code stopped"

    Scenario: The rows of a menu are asked for a property only some of them have
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
          Menu {
            objectName: "options"
            readonly property bool hasIcons: {
              for (let i = 0; i < count; ++i) {
                const item = itemAt(i)
                if (item && (item.hasIcon ?? false)) return true
              }
              return false
            }
            MenuItem { text: "One" }
            MenuSeparator {}
            MenuItem { text: "Two"; property bool hasIcon: true }
          }
        }
        """
      And the files are compiled ahead of time
      When "Main.qml" is loaded
      Then the property "hasIcons" of "options" is true
      And the log has no warning matching "compiled code stopped"

  Rule: An effect is made once

    Background:
      Given the compiled code cross-check is off

    Scenario: A handler that writes, calls and then meets a list it cannot join
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Item {
          id: root
          objectName: "root"
          property int count: 0
          property int heard: 0
          property string text: ""
          signal told(int n)
          onTold: root.heard += 1

          function go() {
            root.count += 1
            root.told(root.count)
            root.text = "n " + String([root.count, root.heard])
          }
        }
        """
      And the files are compiled ahead of time
      When "Main.ljos" is loaded
      And the method "go" of "root" is called
      Then the property "count" of "root" is 1
      And the property "heard" of "root" is 1
      And the property "text" of "root" is "n 1,1"
      And the log has no warning matching "compiled code stopped"

    Scenario: A handler reads what follows from its own write
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Item {
          id: root
          objectName: "root"
          property int count: 0
          property int twice: root.count * 2
          property int changes: 0
          property string text: ""
          onCountChanged: root.changes += 1

          function go() {
            root.count += 1
            root.text = "n " + String([root.count, root.twice])
          }
        }
        """
      And the files are compiled ahead of time
      When "Main.ljos" is loaded
      And the method "go" of "root" is called
      Then the property "text" of "root" is "n 1,2"
      And the property "changes" of "root" is 1
      And the log has no warning matching "compiled code stopped"

    Scenario: A method that changes something gives a value the code goes on with
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls

        Item {
          id: root
          objectName: "root"
          property int count: 0
          property string text: ""

          Menu {
            id: options
            MenuItem { text: "One" }
            MenuItem { text: "Two" }
            MenuItem { text: "Three" }
          }

          function go() {
            root.count += 1
            root.text = "took " + String([options.takeItem(0) !== null, options.count])
          }
        }
        """
      And the files are compiled ahead of time
      When "Main.ljos" is loaded
      And the method "go" of "root" is called
      Then the property "text" of "root" is "took true,2"
      And the property "count" of "root" is 1
      And the log has no warning matching "compiled code stopped"

    Scenario: A handler branches on what follows from its own write
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          objectName: "root"
          property int count: 0
          property int twice: root.count * 2
          property string text: ""
          function go() {
            root.count += 1
            if (root.twice > 1) root.text = "n " + String([root.twice])
            else root.text = "low"
          }
        }
        """
      And the files are compiled ahead of time
      When "Main.ljos" is loaded
      And the method "go" of "root" is called
      Then the property "text" of "root" is "n 2"
      And the log has no warning matching "compiled code stopped"

    Scenario: A handler that emits, then joins a colour to a text
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          objectName: "root"
          property color ink: "#336699"
          property int heard: 0
          property string text: ""
          signal told(int n)
          onTold: root.heard += 1
          function go() {
            root.told(1)
            root.text = "ink " + root.ink
          }
        }
        """
      And the files are compiled ahead of time
      When "Main.ljos" is loaded
      And the method "go" of "root" is called
      Then the property "text" of "root" is "ink #336699"
      And the property "heard" of "root" is 1
      And the log has no warning matching "compiled code stopped"

    Scenario: A handler calls a method for what it does, then joins a colour to a text
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          id: root
          objectName: "root"
          property color ink: "#336699"
          property string text: ""
          Menu {
            id: options
            MenuItem { text: "One" }
            MenuItem { text: "Two" }
            MenuItem { text: "Three" }
          }
          function go() {
            options.takeItem(0)
            root.text = `left ${options.count} ${root.ink}`
          }
        }
        """
      And the files are compiled ahead of time
      When "Main.ljos" is loaded
      And the method "go" of "root" is called
      Then the property "text" of "root" is "left 2 #336699"
      And the log has no warning matching "compiled code stopped"

    Scenario: A binding goes on with what a method that changes something gives
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          objectName: "root"
          readonly property string text: "took " + String([options.takeItem(0) !== null])
          Menu {
            id: options
            objectName: "options"
            MenuItem { text: "One" }
            MenuItem { text: "Two" }
            MenuItem { text: "Three" }
          }
        }
        """
      And the files are compiled ahead of time
      When "Main.ljos" is loaded
      Then the property "text" of "root" is "took true"
      And the property "count" of "options" is 2
      And the log has no warning matching "compiled code stopped"

    Scenario: A binding goes on with what a function that is not compiled gives
      Given the file "Main.qml":
        """qml
        import QtQuick

        Item {
          id: root
          objectName: "root"
          property int heard: 0
          signal told()
          onTold: root.heard += 1
          function tell() {
            root.told()
            return /x/.test("x") ? "yes" : "no"
          }
          readonly property string text: "said " + String([root.tell()])
        }
        """
      And the files are compiled ahead of time
      When "Main.qml" is loaded
      Then the property "text" of "root" is "said yes"
      And the property "heard" of "root" is 1
      And the log has no warning matching "compiled code stopped"
