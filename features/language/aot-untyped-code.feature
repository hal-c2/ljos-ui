# Sources:
#   docs/ARCHITECTURE.md (section 5.4, the amendment for shipped files; goal 7, targets)
#   docs/research/13-aot-spike.md
#   docs/research/16-small-devices.md (a program whose scripts all compile carries no JavaScript engine)
# Compiling to native code ahead of time is Ljós's own: Qt has nothing to
# compare it with. What a file does is the same either way, and that is
# what these scenarios hold it to.

@ljos-only
Feature: Code the compiler cannot type is compiled ahead of time too
  What the compiler cannot type from a file's declarations, a script's
  function, a native method, an object written as a literal, a signal's
  parameter a native type does not type, is still compiled ahead of time:
  to native code that works on values as the dynamic tiers do. Such code
  runs as the dynamic tiers run it, with the same values and in the same
  order, so a program whose every expression compiles needs no
  JavaScript engine at all.

  Rule: A typed TypeScript module's functions and constants compile with the files that import it

    Background:
      Given the file "pulse.ts":
        """ts
        export type Zone = "easy" | "hard"
        export interface Reading { bpm: number; zone: Zone }
        export const limits: readonly number[] = [60, 150]
        const unit = "bpm"

        export function zone(bpm: number): Zone {
            return bpm < (limits[1] ?? 150) ? "easy" : "hard"
        }
        export function label(bpm: number): string {
            return bpm.toFixed(1) + " " + unit
        }
        export function total(values: readonly number[]): number {
            let sum = 0
            for (const v of values) {
                sum += v
            }
            return sum
        }
        export function reading(bpm: number): Reading {
            return { bpm: Math.round(bpm), zone: zone(bpm) }
        }
        export function first(values: readonly number[]): number {
            return values[0] ?? -1
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "pulse.ts" as Pulse
        Item {
            id: root
            objectName: "root"
            property real bpm: 72.25
            property string label: Pulse.label(root.bpm)
            property string zone: Pulse.reading(root.bpm).zone
            property real rounded: Pulse.reading(root.bpm).bpm
            property real sum: Pulse.total([1, 2, 3])
            property real none: Pulse.first([])
            property real limits: Pulse.limits.length
        }
        """
      And the files are compiled ahead of time

    Scenario: A program that imports a typed module runs with no JavaScript engine
      Given the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      Then the program carries no JavaScript engine
      And the property "label" of "root" is "72.3 bpm"
      And the property "zone" of "root" is "easy"
      And the property "rounded" of "root" is 72
      And the property "sum" of "root" is 6
      And the property "none" of "root" is -1
      And the property "limits" of "root" is 2
      When the property "bpm" of "root" is set to 151
      Then the property "zone" of "root" is "hard"
      And the property "label" of "root" is "151.0 bpm"

    Scenario: A module's compiled functions give what the dynamic tiers give
      Given the compiled code cross-check is on
      When "Main.ljos" is loaded
      And the property "bpm" of "root" is set to 151
      Then the property "zone" of "root" is "hard"
      And the file "Main.ljos" ran compiled code
      And the log has no warning matching "compiled code and the dynamic tiers differ"

  Rule: A function that writes, and a call of a component's function, compile

    Background:
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
            id: root
            objectName: "root"
            property int count: 2
            property int bumps: 0
            property string shown: root.describe(root.count)
            property string other: counter.describe(root.count + 1)
            function describe(n: int): string {
                return n > 1 ? n + " items" : "one item"
            }
            function bump(by: int) {
                root.count = root.count + by
                root.bumps++
            }
            Item {
                id: counter
                function describe(n: int): string {
                    return "#" + n
                }
            }
        }
        """
      And the files are compiled ahead of time

    Scenario: Functions that write run with no JavaScript engine
      Given the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      Then the program carries no JavaScript engine
      And the property "shown" of "root" is "2 items"
      And the property "other" of "root" is "#3"
      When the method "bump" of "root" is called with -1
      Then the property "count" of "root" is 1
      And the property "bumps" of "root" is 1
      And the property "shown" of "root" is "one item"
      And the property "other" of "root" is "#2"

    Scenario: Compiled functions that write give what the dynamic tiers give
      Given the compiled code cross-check is on
      When "Main.ljos" is loaded
      And the method "bump" of "root" is called with 3
      Then the property "shown" of "root" is "5 items"
      And the file "Main.ljos" ran compiled code
      And the log has no warning matching "compiled code and the dynamic tiers differ"

  Rule: A native method, the time and a handler with several effects compile

    # The timer is restarted between its effects: what runs before the
    # restart, the restart and what runs after it happen once each, in
    # that order.
    Background:
      Given the system clock reads "2026-11-18T09:41:07Z"
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
            id: root
            objectName: "root"
            property int ticks: 0
            property string order: ""
            property real started: 0
            property real took: 0
            Timer {
                id: timer
                interval: 1000
                repeat: true
                running: true
                onTriggered: root.ticks++
            }
            function again() {
                root.order = root.order + "a"
                timer.restart()
                root.order = root.order + "b"
                root.started = Date.now()
            }
            function lap() {
                root.took = Date.now() - root.started
            }
        }
        """
      And the files are compiled ahead of time

    Scenario: A native method and the time run with no JavaScript engine
      Given the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      And 600 milliseconds pass
      And the method "again" of "root" is called
      And 600 milliseconds pass
      Then the property "ticks" of "root" is 0
      When 600 milliseconds pass
      Then the property "ticks" of "root" is 1
      And the property "order" of "root" is "ab"
      When the method "lap" of "root" is called
      Then the property "took" of "root" is 1200
      And the program carries no JavaScript engine

    Scenario: A compiled native method and the time give what the dynamic tiers give
      Given the compiled code cross-check is on
      When "Main.ljos" is loaded
      And the method "again" of "root" is called
      And 1500 milliseconds pass
      And the method "lap" of "root" is called
      Then the property "ticks" of "root" is 1
      And the property "order" of "root" is "ab"
      And the property "took" of "root" is 1500
      And the file "Main.ljos" ran compiled code
      And the log has no warning matching "compiled code and the dynamic tiers differ"

  Rule: Object literals, untyped signal parameters and a delegate's context compile

    Background:
      Given the file "shape.ts":
        """ts
        export interface Spot {
            x: number
            y: number
        }

        export type Mode = "idle" | "busy"

        export const names: readonly string[] = ["a", "b", "c"]
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "shape.ts" as Shape
        Item {
            id: root
            objectName: "root"; width: 200; height: 200
            Accessible.role: Accessible.Button; Accessible.name: "Count"
            property int taps: 0
            property Shape.Mode mode: "idle"
            readonly property Shape.Spot spot: root.taps > 0 ? { x: root.taps * 10, y: 5 } : { x: 0, y: 0 }
            readonly property real spotX: root.spot.x
            property string row: ""
            Tap {
                onTapped: { root.taps++; root.mode = root.taps > 1 ? "idle" : "busy" }
            }
            Repeater {
                model: Shape.names
                delegate: Item {
                    id: cell
                    required property string modelData; required property int index
                    objectName: "cell" + cell.index
                    readonly property string tag: cell.index + cell.modelData
                    Component.onCompleted: root.row = root.row + cell.tag
                }
            }
        }
        """
      And the files are compiled ahead of time

    Scenario: Object literals, a native signal's parameters and delegates run with no JavaScript engine
      Given the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      Then the program carries no JavaScript engine
      And the property "row" of "root" is "0a1b2c"
      And the property "tag" of "cell2" is "2c"
      When the user presses the pointer at 50, 50
      And the user releases the pointer at 50, 50
      Then the property "taps" of "root" is 1
      And the property "spotX" of "root" is 10
      And the property "mode" of "root" is "busy"

    Scenario: Compiled object literals and delegates give what the dynamic tiers give
      Given the compiled code cross-check is on
      When "Main.ljos" is loaded
      And the user presses the pointer at 50, 50
      And the user releases the pointer at 50, 50
      Then the property "spotX" of "root" is 10
      And the property "row" of "root" is "0a1b2c"
      And the file "Main.ljos" ran compiled code
      And the log has no warning matching "compiled code and the dynamic tiers differ"

  Rule: Compiled code runs a function whole or leaves all of it to the script, and a loop that never ends is cut off

    # An array of objects the script made is the script's own: compiled
    # code reading it leaves the function to the script. By then it has
    # written `count`, but that write was held, so the script's run is the
    # only one that makes it.
    Scenario: A function compiled code leaves to the script after a write makes that write once
      Given the file "spots.ts":
        """ts
        export interface Spot {
            x: number
            y: number
        }

        export const spots: readonly Spot[] = [{ x: 4, y: 5 }]
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "spots.ts" as Spots
        Item {
            id: root
            objectName: "root"
            property int count: 0
            property int first: 0
            function mark() {
                root.count = root.count + 1
                root.first = Spots.spots[0]?.x ?? -1
            }
        }
        """
      And the files are compiled ahead of time
      When "Main.ljos" is loaded
      And the method "mark" of "root" is called
      Then the property "count" of "root" is 1
      And the property "first" of "root" is 4

    # `tint` keeps a `Map`, so it stays a script, and what it gives is not
    # known until it is called. A colour put in a text is the script's to
    # do: compiled code finds that out after the call.
    Scenario: What compiled code cannot do with what a call gave it, the script does
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
            id: root
            objectName: "root"
            property real red: 1
            property int calls: 0
            property string said: ""
            property string shown: "is " + root.tint(root.red)
            function tint(red: real): color {
                const tints = new Map<string, color>()
                tints.set("it", rgba(red, 0, 0, 1))
                return tints.get("it") ?? "blue"
            }
            function counted(red: real): color {
                root.calls++
                return root.tint(red)
            }
            function say() {
                root.said = "is " + root.counted(root.red)
            }
        }
        """
      And the files are compiled ahead of time
      And the compiled code cross-check is off
      When "Main.ljos" is loaded
      Then the property "shown" of "root" is "is #ff0000"
      When the method "say" of "root" is called
      Then the property "said" of "root" is "is #ff0000"
      And the property "calls" of "root" is 1
      When the property "red" of "root" is set to 0
      Then the property "shown" of "root" is "is #000000"
      And the log has no warning matching "compiled code stopped"

    # A module compiled whole: its constants are the program's own.
    Scenario: Without the JavaScript engine a function that reads a module's constant runs compiled, whole
      Given the file "spots.ts":
        """ts
        export const spots: readonly number[] = [4, 5]
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "spots.ts" as Spots
        Item {
            id: root
            objectName: "root"
            property int count: 0
            property int first: 0
            function mark() {
                root.count = root.count + 1
                root.first = Spots.spots[0] ?? -1
            }
        }
        """
      And the files are compiled ahead of time
      And the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      And the method "mark" of "root" is called
      Then the property "count" of "root" is 1
      And the property "first" of "root" is 4
      And the program carries no JavaScript engine

    # A `list<real>` handed to a function is the property's own list to
    # the script, so where JavaScript runs, compiled code leaves the
    # function to it, whole. Without it, the list is a value like any
    # other and the function runs compiled.
    Scenario: A declared list handed to a module's function gives what the script gives without the JavaScript engine
      Given the file "health.ts":
        """ts
        export function push(history: readonly number[], value: number, keep: number): number[] {
            const next: number[] = []
            for (let i = Math.max(0, history.length - keep + 1); i < history.length; i++) {
                next.push(history[i] ?? value)
            }
            next.push(value)
            return next
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "health.ts" as Health
        Item {
            id: root
            objectName: "root"
            property int samples: 0
            property int bpm: 60
            property list<real> history: [60, 61, 62]
            function sample() {
                root.samples = root.samples + 1
                root.bpm = root.bpm + root.samples
                root.history = Health.push(root.history, root.bpm, 3)
            }
        }
        """
      And the files are compiled ahead of time
      And the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      And the method "sample" of "root" is called
      And the method "sample" of "root" is called
      Then the property "samples" of "root" is 2
      And the property "bpm" of "root" is 63
      And the property "history" of "root" is [62, 61, 63]
      And the log has no warning matching "compiled code and the dynamic tiers differ"

    Scenario: A declared list handed to a module's function gives what the script gives under the cross-check
      Given the file "health.ts":
        """ts
        export function push(history: readonly number[], value: number, keep: number): number[] {
            const next: number[] = []
            for (let i = Math.max(0, history.length - keep + 1); i < history.length; i++) {
                next.push(history[i] ?? value)
            }
            next.push(value)
            return next
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "health.ts" as Health
        Item {
            id: root
            objectName: "root"
            property int samples: 0
            property int bpm: 60
            property list<real> history: [60, 61, 62]
            function sample() {
                root.samples = root.samples + 1
                root.bpm = root.bpm + root.samples
                root.history = Health.push(root.history, root.bpm, 3)
            }
        }
        """
      And the files are compiled ahead of time
      And the compiled code cross-check is on
      When "Main.ljos" is loaded
      And the method "sample" of "root" is called
      And the method "sample" of "root" is called
      Then the property "samples" of "root" is 2
      And the property "bpm" of "root" is 63
      And the property "history" of "root" is [62, 61, 63]
      And the log has no warning matching "compiled code and the dynamic tiers differ"

    Scenario: A compiled loop that never ends is cut off as a script's would be
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
            id: root
            objectName: "root"
            property int count: 0
            function spin() {
                let n = 0
                while (n >= 0) {
                    n = n + 1
                }
                root.count = n
            }
        }
        """
      And the files are compiled ahead of time
      And the program is built without the JavaScript engine
      When "Main.ljos" is loaded
      And the method "spin" of "root" is called
      Then the application fault is a "JsInterrupted" matching "interrupted"
      And the property "count" of "root" is 0
