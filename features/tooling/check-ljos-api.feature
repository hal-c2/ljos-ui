# Sources:
#   docs/DIALECT.md (the checker's rules and how it says them)
#   https://www.typescriptlang.org/docs/handbook/2/everyday-types.html
#   https://www.typescriptlang.org/docs/handbook/2/narrowing.html
# `Ljos.Ui` and its checker are Ljós's own: Qt has nothing to compare them with.
# A reported column counts the characters of the line as it is in the file, and a file given here is
# written with the eight spaces it is indented by: the first visible column is 9.

@ljos-only @headless
Feature: Checking the scripts of a file written in Ljós's API
  A file that imports `Ljos.Ui` has its scripts held to the strict
  subset of TypeScript Ljós's API is written in. A value goes only where
  its type does, a condition is a boolean, there is no `null`, `==` or
  `var`, and each is an error before anything runs. A file in Qt's QML
  is not held to them, and neither is one that says its scripts are
  still JavaScript: `ljos migrate` writes that, and a file is typed by
  taking it out.

  Rule: A script of a file in Ljós's API is held to the subset

    Scenario: A script that keeps to the subset has nothing to report
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          property bool full: level >= 1
          function fill(by: real) { if (full === false) { level = level + by } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A string written to a number is reported
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          function reset() { level = "0" }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:30: error: `level` is a real; this gives it a string [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: What the subset leaves out of JavaScript is reported
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          property bool empty: level == 0
          function clear() { var was = level; if (level) { level = 0 } }
          property unknown last: null
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:32: error: `==` converts what it compares; write `===` [ts-loose-equality]
        Gauge.ljos:5:30: error: `var` is the function's, wherever it is written; write `let` or `const` [ts-no-var]
        Gauge.ljos:5:51: error: `if` needs a boolean, and `level` is a number: compare it [ts-condition-boolean]
        Gauge.ljos:6:34: error: `null` is not a value here: a value that may be missing is optional (`?`) [ts-no-null]
        1 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    Scenario: A name a script declares is the script's, not the property it shadows
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          property string mode: ""
          signal moved(open: bool)
          property real open: 0
          function choose(level: bool) { if (level) { mode = "full" } }
          function count() { let mode = 0; mode = 1; return mode }
          onMoved: if (open) { level = 1 }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: `!` takes a boolean, as a condition does
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property int clicks: 0
          property bool opened: !clicks
          property bool closed: !opened
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:34: error: `!` needs a boolean, and `clicks` is a number: compare it [ts-condition-boolean]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

  Rule: The checker knows the type of every value a script makes

    Scenario: A local takes the type of what it starts as
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          property string label: "gauge"
          function show() { const text = label + "!"; let count = 0; count = text; level = text }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:70: error: `count` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:5:84: error: `level` is a real; this gives it a string [ts-assign-type]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A parameter hides the property of its name
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property string level: ""
          function set(level: real) { level = 2 }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A let hides the property of its name in its block only
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          function name() { if (level > 1) { let level = "full"; level = "empty" } level = "none" }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:84: error: `level` is a real; this gives it a string [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: Members and calls have the types of what they read and give
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property real level: 0
          property string name: ""
          function grow(by: real): real { return Math.max(level, by) }
          function rename() { name = grow(2); root.level = name.length; level = name.toUpperCase() }
          PointerArea { onClicked: root.width = root.name }
          Accessible.name: "Gauge"
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:7:31: error: `name` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:7:73: error: `level` is a real; this gives it a string [ts-assign-type]
        Gauge.ljos:8:36: error: `width` is a real; this gives it a string [ts-assign-type]
        1 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    Scenario: A function of another component gives and takes the types it declares
      Given the file "Helper.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function label(n: int): string { return `#${n}` }
          function size(of: string[]): int { return of.length }
          function said() { }
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Helper { id: helper }
          property real count: helper.size(["a"])
          Text { text: helper.label(3) + " items" }
          Text { text: helper.label("3") + helper.said() }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:6:37: error: `n` is a number; this gives it a string [ts-assign-type]
        Main.ljos:6:44: error: `+` needs numbers or a string, and this is an unknown value [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A component's root is of the component's own type
      Given the file "Node.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: node
          property Node up
          property int depth: up !== undefined ? up.depth + 1 : 0
          function adopt(child: Node) { child.up = node }
          function top(): Node { return up !== undefined ? up.top() : node }
          component Leaf: Item {
            id: leaf
            property Leaf next
            function link(other: Leaf) { other.next = leaf }
          }
          Item { id: inner }
          function wrong(child: Node) { child.up = inner }
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Node { id: a }
          Node { id: b; up: a }
          property int depth: b.top().depth
        }
        """
      When the files are checked
      Then the check reports:
        """
        Node.ljos:14:41: error: `up` is a Node; this gives it an Item [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: An inline component's root is of its own type, written inside an object a property holds
      Given the file "Holder.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property Item held: Item {
            component Leaf: Item {
              id: leaf
              property Leaf next
              function link(other: Leaf) { other.next = leaf }
            }
          }
          data: [
            Item {
              component Twig: Item {
                id: twig
                property Twig next
                function link(other: Twig) { other.next = twig }
              }
            }
          ]
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A type parameter of another component's function is not the type it shares a name with
      Given the file "Helper.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function first<Row>(rows: Row[], fallback: Row): Row { return rows[0] ?? fallback }
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Helper { id: helper }
          property string name: helper.first(["a"], "b")
        }
        """
      When the files are checked
      Then the check reports:
        """
        2 files, 0 errors, 0 warnings
        """

    Scenario: A generic function of another component is held to what its type parameters are called with
      Given the file "Helper.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function first<Row>(rows: Row[], fallback: Row): Row { return rows[0] ?? fallback }
          function small<T extends real>(x: T): T { return x }
          function pair<K, V extends K>(key: K, value: V): V { return value }
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Helper { id: helper }
          property string name: helper.first(["a"], "b")
          property real wrong: helper.first(["a"], "b")
          property real big: helper.small(2)
          property real text: helper.small("2")
          property string key: helper.pair("a", "b")
          property string off: helper.pair("a", 1)
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:5:32: error: `wrong` is a real; this gives it a string [ts-assign-type]
        Main.ljos:7:44: error: `x` is a number; this gives it a string [ts-assign-type]
        Main.ljos:9:49: error: `value` is a string; this gives it a number [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    Scenario: A generic function of a module is held to what its type parameters are called with
      Given the file "calls.ts":
        """ts
        export interface Right { b: number }
        export function unwrap<T>(v: { a: T } | { b: T }): T { return "a" in v ? v.a : v.b }
        export function project<T, U>(x: T, f: (x: T) => U): U { return f(x) }
        export function id<T>(x: T): T { return x }
        export function small<T extends number>(x: T): T { return x }
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "calls.ts" as Calls
        Item {
          property Calls.Right given: ({ b: 2 })
          property real b: Calls.unwrap(given)
          property real same: Calls.project(1, Calls.id)
          property string label: Calls.project(1, Calls.id)
          function pick(): string {
            const f: (x: string) => string = Calls.small
            return f("a")
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:7:34: error: `label` is a string; this gives it a number [ts-assign-type]
        Show.ljos:9:19: error: `f` is `(x: string) => string`; this gives it `(x: number) => number` [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A generic call reads type parameters that name each other, and functions in turn
      Given the file "calls.ts":
        """ts
        export function same<T extends U, U>(x: T, sample: U): T { return x }
        export function chain<T, U, V>(x: T, first: (x: T) => U, next: (x: U) => V): V { return next(first(x)) }
        export function id<T>(x: T): T { return x }
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "calls.ts" as Calls
        Item {
          property real fits: Calls.same<number, number>(1, 2)
          property real wrong: Calls.same<number, string>(1, "s")
          property string label: Calls.chain(1, x => "s", s => s.length)
          function pick(): string {
            const f: ((x: number) => string) | undefined = Calls.id
            return f === undefined ? "" : f(2)
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:5:43: error: `T` extends a string, and is given a number [ts-assign-type]
        Show.ljos:6:34: error: `label` is a string; this gives it a number [ts-assign-type]
        Show.ljos:8:19: error: `f` is `((x: number) => string) | undefined`; this gives it `(x: number) => number` [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    Scenario: A returned function's type parameter that extends a later one of its own follows the outer call's type arguments
      Given the file "make.ts":
        """ts
        export function factory<T>(x: T): { m<V extends U, U extends T>(v: V, u: U): V } { return { m: (v, u) => x === undefined ? v : u === undefined ? v : v } }
        """
      And the file "Show.ljos":
        """ljos
        import Ljos.Ui
        import "make.ts" as Make
        Item {
          property real fits: Make.factory<number>(1).m<number, number>(1, 2)
          property string wrong: Make.factory<number>(1).m<string, number>("x", 2)
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:5:60: error: `V` extends a number, and is given a string [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A component's own generic function is read with its type parameters
      Given the file "Show.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function same<T>(x: T) { return x }
          function wrong<T>(x: T): T { return x === undefined ? x : 1 }
          readonly property real size: same(1)
          readonly property string label: same(1)
        }
        """
      When the files are checked
      Then the check reports:
        """
        Show.ljos:4:40: error: this function returns a `T`; this gives it a number [ts-assign-type]
        Show.ljos:6:43: error: `label` is a string; this gives it a number [ts-assign-type]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A typed rest parameter of another component's function takes only what it declares
      Given the file "Helper.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real sum: 0
          function add(...values: real[]) { sum = values.reduce((a, b) => a + b, sum) }
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Helper { id: helper }
          function go() { helper.add(1, "2") }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:4:41: error: `rest` is a number; this gives it a string [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: An enum another component's function declares is that enum
      Given the file "Helper.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function centre(): Text.HAlignment { return Text.AlignHCenter }
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Helper { id: helper }
          property string wrong: helper.centre()
          Text { align: helper.centre() }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:4:34: error: `wrong` is a string; this gives it a Text.HAlignment [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: Arrays, arrows, templates and object literals are typed
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real total: 0
          property string label: ""
          function sum(values: readonly real[]) {
            total = values.reduce((sum, value) => sum + value, 0)
            label = values.map((value) => `${value} cm`).join(", ")
            total = values.filter((value) => value > 1).length
            const box = { width: 2, label: "two" }
            total = box.label
            label = values.map((value) => value * 2)
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:10:13: error: `total` is a real; this gives it a string [ts-assign-type]
        Gauge.ljos:11:13: error: `label` is a string; this gives it a number[] [ts-assign-type]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # As TypeScript's lib types them: `Array.from` and `new Array<T>(n)` make a `T[]`, and `map`,
    # `filter`, `slice` and `concat` of a read-only array make an array of their own, which is not.
    Scenario: An array made from another is one a script may change
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real total: 0
          function make(values: readonly real[]): void {
            const copied: number[] = Array.from(values)
            const named: string[] = Array.from(values, (value, at) => `${at}: ${value} cm`)
            const letters: string[] = Array.from("cm")
            const slots: number[] = new Array<number>(3)
            const doubled: number[] = values.map((value) => value * 2)
            const big: number[] = values.filter((value) => value > 1)
            const some: number[] = values.slice(1)
            const more: number[] = values.concat([1])
            copied.push(1)
            doubled.push(2)
            values.forEach((value) => { total = total + value })
            values.forEach((value, at) => { total = total + at })
            total = copied.length + named.length + letters.length + slots.length + big.length + some.length + more.length
          }
        }
        """
      When the files are checked with TypeScript
      Then the check reports the lines:
        """
        1 files, 0 errors, 0 warnings
        """
      And TypeScript reports nothing

    Scenario: What `Array.from`, `new Array` and `forEach` are given is typed
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property string label: ""
          function make(values: readonly real[]): void {
            label = Array.from(values)
            label = Array.from(values, (value) => `${value} cm`)
            label = new Array<string>(2)
            label = values.forEach((value) => value * 2)
            values.forEach((value) => { label = value })
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:13: error: `label` is a string; this gives it a number[] [ts-assign-type]
        Gauge.ljos:6:13: error: `label` is a string; this gives it a string[] [ts-assign-type]
        Gauge.ljos:7:13: error: `label` is a string; this gives it a string[] [ts-assign-type]
        Gauge.ljos:8:13: error: `label` is a string; this gives it undefined [ts-assign-type]
        Gauge.ljos:9:41: error: `label` is a string; this gives it a number [ts-assign-type]
        1 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    # As TypeScript's lib types it: the executor of `new Promise<T>` is given a `resolve` that
    # takes a `T` and a `reject` that takes anything.
    Scenario: A promise made with `new` gives what its type argument says
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property string label: ""
          function later(): Promise<number> {
            return new Promise<number>((resolve, reject) => {
              if (label === "") { reject(new Error("empty")) } else { resolve(label.length) }
            })
          }
          function wrong(): void {
            const p: Promise<string> = new Promise<number>((resolve) => resolve(1))
            new Promise<number>((resolve) => resolve("one"))
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:10:19: error: `p` is a Promise<string>; this gives it a Promise<number> [ts-assign-type]
        Gauge.ljos:11:54: error: `value` is a number; this gives it a string [ts-assign-type]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # A `void` argument may be left out, so `resolve()` settles a `Promise<void>`; a promise
    # that gives a value still needs it.
    Scenario: A promise that gives nothing is resolved with no argument
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function settle(): Promise<void> {
            return new Promise<void>((resolve) => { resolve() })
          }
          function wrong(): Promise<number> {
            return new Promise<number>((resolve) => { resolve() })
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:7:55: error: this call needs 1 arguments, and is given 0 [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: An operator gives the type of what it makes, and takes only what it works on
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          property bool full: false
          property string label: full ? 1 : "none"
          property real twice: level * "2"
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:34: error: `label` is a string; this gives it a string or a number [ts-assign-type]
        Gauge.ljos:6:40: error: `*` needs numbers, and this is a string [ts-assign-type]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A comparison with undefined and typeof narrow what a name is
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          property unknown given
          function follow(next: real | undefined) { if (next !== undefined) { level = next } level = next }
          function take() { if (typeof given === "number") { level = given } level = given }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:94: error: `level` is a real; this gives it a number or undefined [ts-assign-type]
        Gauge.ljos:6:78: error: `level` is a real; this gives it an unknown value [ts-assign-type]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: Optional chaining gives undefined where the object may be missing
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          function follow(other?: Item) { level = other?.width ?? 0; level = other?.width }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:70: error: `level` is a real; this gives it a number or undefined [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A binding gives its property the type of its value
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property string label: "full"
          property real level: label
          width: label + "!"
          Text { text: label.length; align: Text.AlignHCenter; verticalAlignment: Text.Fit }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:32: error: `level` is a real; this gives it a string [ts-assign-type]
        Gauge.ljos:5:18: error: `width` is a real; this gives it a string [ts-assign-type]
        Gauge.ljos:6:24: error: `text` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:6:83: error: `verticalAlignment` is a Text.VAlignment; this gives it `Text.Fit` [ts-assign-type]
        1 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    Scenario: A handler is told the event by its type, and no annotation is needed
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Window {
          id: root; property real at: 0
          component Card: Rectangle { property int place: 0 }
          onClosing: function (close) { close.accepted = false }
          PointerArea {
            Accessible.name: "Dial"
            onPressed: (mouse) => { mouse.accepted = false; root.at = mouse.x }
            onWheel: (wheel) => { wheel.accepted = false; root.at = wheel.angleDelta.y }
          }
          DropArea {
            onEntered: (drag) => { drag.accepted = false; root.at = drag.x }
            onDropped: (drop) => { drop.accept() }
          }
          Repeater {
            model: 3
            Rectangle {}
            onItemAdded: (index, item) => { item.width = index }
          }
          Repeater {
            model: 3
            Card {}
            onItemAdded: (index: int, item: Card) => { item.place = index }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A member an event lacks is refused, written as it is read
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Window {
          id: root
          property real at: 0
          onClosing: function (close) { close.acepted = false }
          PointerArea {
            Accessible.name: "Dial"
            onPressed: (mouse) => { mouse.accept = false; root.at = mouse.wide }
          }
          DropArea { onEntered: (drag) => { drag.acepted = false } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:47: error: `acepted` has no type: a CloseEvent has no member of that name [ts-no-any]
        Gauge.ljos:8:43: error: `accept` has no type: a MouseEvent has no member of that name [ts-no-any]
        Gauge.ljos:8:75: error: `wide` has no type: a MouseEvent has no member of that name [ts-no-any]
        Gauge.ljos:10:50: error: `acepted` has no type: a DragEvent has no member of that name [ts-no-any]
        1 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # A `PointerArea` has a property `pressed` beside the signal, in a group as on its own.
    Scenario: A handler written through a property is told the event of the signal, though a property has its name
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property real at: 0
          property PointerArea area: PointerArea { Accessible.name: "Dial" }
          area.onPressed: (event) => { root.at = event.x + event.nope }
          area.onClicked: (event) => { event.accepted = false }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:6:66: error: `nope` has no type: a MouseEvent has no member of that name [ts-no-any]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # Qt exports neither type and its table describes neither, so beside that table nothing is
    # known of what these two hand.
    @no-qt-table
    Scenario: A member a pinch or a laid-out line lacks is refused, whatever a file names so
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          component TextLine: Rectangle { property real place: 0 }
          property real at: 0
          PinchArea { onPinchUpdated: (pinch) => { root.at = pinch.scale + pinch.turn } }
          Text { onLineLaidOut: (line) => { line.width = 40; root.at = line.place } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:6:82: error: `turn` has no type: a PinchEvent has no member of that name [ts-no-any]
        Gauge.ljos:7:77: error: `place` has no type: a TextLine has no member of that name [ts-no-any]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

  Rule: Nothing a script reads is without a type

    Scenario: A parameter, or a local, with nothing to type it is reported
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          function grow(by) { level = level + by }
          function start() { let total; const none = []; level = total }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:25: error: `by` has no type: write its type (`by: number`, say) [ts-no-any]
        Gauge.ljos:5:34: error: `total` has no type: write its type or give it a value [ts-no-any]
        Gauge.ljos:5:54: error: `[]` has no type: write the array's type where it goes (`const xs: number[] = []`) [ts-no-any]
        1 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    Scenario: A property of `var`, a signal parameter without a type and `any` are reported
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property var given
          property unknown kept
          signal moved(by)
          function take(value: any) { kept = value }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:3:20: error: `given` has no type: write `property unknown` or a type [ts-no-any]
        Gauge.ljos:5:24: error: `by` has no type: write its type (`by: real`, say) [ts-no-any]
        Gauge.ljos:6:32: error: `any` has no type: write `unknown` or a type [ts-no-any]
        1 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    Scenario: A name not in scope, and a member its value does not have, have no type
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          property unknown given
          function show() { level = missing; level = "full".size; level = given.size }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:37: error: `missing` has no type: it is not in scope [ts-no-any]
        Gauge.ljos:5:61: error: `size` has no type: a string has no member of that name [ts-no-any]
        Gauge.ljos:5:75: error: `size` has no type: `given` is unknown: narrow it first (`typeof given === "object" && given !== null && "size" in given`), or decode it with a type guard [ts-no-any]
        1 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # As TypeScript's lib types it: `Array.of<T>(...items: T[]): T[]`. A Locale's `toString` and
    # `formattedDataSize`, and the methods of a DelegateModel's groups, are what the runtime has.
    Scenario: What a Locale, a DelegateModel's groups and `Array.of` give have types
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          property list<string> names: Array.of<string>()
          property list<real> sizes: Array.of(1, 2)
          property string shown: Locale.current.toString(1.5, "f", 2)
          property string size: Locale.current.formattedDataSize(2048)
          property real wrong: Locale.current.toString(2)
          property list<real> none: Array.of()
          DelegateModel { id: dm; model: 3; delegate: Item {} }
          function pick(): void { dm.items.addGroups(0, 1, "picked"); dm.persistedItems.remove(0) }
          function count(): string { return dm.items.count }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:8:32: error: `wrong` is a real; this gives it a string [ts-assign-type]
        Gauge.ljos:9:37: error: `Array.of()` has no type: write the type of what it holds (`Array.of<number>()`) [ts-no-any]
        Gauge.ljos:12:38: error: this function returns a string; this gives it a number [ts-assign-type]
        1 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    Scenario: A spread gives `Array.of` its items, and an optional argument takes `undefined`
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          property list<real> copied: Array.of(...[1, 2])
          property string size: Locale.current.formattedDataSize(2048, undefined, 0)
          function words(): string[] { const numbers = [1, 2]; return Array.of<string>(...numbers) }
          property list<real> none: Array.of<number>(...[])
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:6:88: error: `items` is a string; this gives it a number [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # The runtime throws for a `Locale.toString` of anything but a number, a boolean or a date.
    Scenario: A Locale's `toString` of a string is reported
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          property string flag: Locale.current.toString(true)
          property string own: Locale.current.toString()
          property string bad: Locale.current.toString("bad")
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:6:56: error: `value` is a number or a boolean or an object or undefined; this gives it a string [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # Qt 6.11's styled `Control` is a file of the style too, which a `Button` is no kind of:
    # `property Control held: button` is refused there as well. Ljós's `AbstractControl` is the
    # template every control is built on.
    Scenario: A control of any kind goes where an `AbstractControl` is wanted
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls as Controls
        Item {
          Controls.Button { id: button }
          Controls.Slider { id: slider }
          Item { id: plain }
          property Controls.AbstractControl held: button
          property Controls.AbstractControl other: plain
          property Controls.Control styled: button
          function show(): void { held = slider; console.log(held.padding) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:8:52: error: `other` is a Controls.AbstractControl; this gives it an Item [ts-assign-type]
        Gauge.ljos:9:45: error: `styled` is a Controls.Control; this gives it a Controls.Button [ts-assign-type]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # An `AbstractButton` and a `Container` look the same in every style, so each names the kind of
    # control it is: any button, anything that holds a row of items.
    Scenario Outline: Any button of <module> goes where its `AbstractButton` is wanted, and any container where its `Container` is
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        import <module> as Controls
        Item {
          Controls.Button { id: button }
          Controls.CheckBox { id: check }
          Controls.ItemDelegate { id: delegate }
          Controls.TabBar { id: bar; Controls.TabButton { id: tab } }
          Controls.SwipeView { id: pages }
          property Controls.AbstractButton pressed: button
          property Controls.AbstractButton second: check
          property Controls.AbstractButton third: delegate
          property Controls.Container holder: bar
          property Item item: button
          function down(of: Controls.AbstractButton): boolean { return of.down }
          function any(): Controls.Container { return pages }
          function show(): void { pressed = tab; holder = pages; item = bar; console.log(down(check), any().count) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

      Examples:
        | module                  |
        | Ljos.Controls           |
        | Ljos.Controls.Basic     |
        | Ljos.Controls.Fluent    |
        | Ljos.Controls.Fusion    |
        | Ljos.Controls.Material  |
        | Ljos.Controls.Universal |
        | Ljos.Controls.Windows   |
        | Ljos.Controls.iOS       |
        | Ljos.Controls.macOS     |

    Scenario: Buttons of any kind go in a list of `AbstractButton`s, and containers in one of `Container`s
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls as Controls
        Item {
          Controls.Button { id: button }
          Controls.TabBar { id: bar; Controls.TabButton { id: tab } }
          Controls.SwipeView { id: pages }
          Controls.DialogButtonBox { id: box }
          Controls.MenuBar { id: menus }
          property list<Controls.AbstractButton> buttons: [button, tab]
          property list<Controls.Container> holders: [bar, pages, box, menus]
          property list<Item> items: [button, tab, bar, pages, box, menus]
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A control that is no button is refused where an `AbstractButton` is wanted
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls as Controls
        Item {
          Controls.Slider { id: slider }
          Controls.Button { id: button }
          Controls.AbstractButton { id: bare }
          property Controls.AbstractButton pressed: slider
          property Controls.Container holder: button
          property Controls.Button named: bare
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:7:53: error: `pressed` is a Controls.AbstractButton; this gives it a Controls.Slider [ts-assign-type]
        Gauge.ljos:8:47: error: `holder` is a Controls.Container; this gives it a Controls.Button [ts-assign-type]
        Gauge.ljos:9:43: error: `named` is a Controls.Button; this gives it a Controls.AbstractButton [ts-assign-type]
        1 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    # TypeScript's own form for what a host gives a script: ambient declarations in a `.d.ts`.
    Scenario: What the program puts in the root context is declared in `context.d.ts`
      Given the file "context.d.ts":
        """ts
        interface Title { readonly name: string }
        declare const titlesModel: readonly Title[];
        declare const scale: number;
        """
      And the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: titlesModel.length * scale
          property string first: titlesModel[0]?.name ?? ""
          property string wrong: scale
          property real other: missing
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:34: error: `wrong` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:6:32: error: `missing` has no type: it is not in scope [ts-no-any]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A branch narrows what the root context holds, as it does any name
      Given the file "context.d.ts":
        """ts
        declare const external: unknown;
        """
      And the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: typeof external === "number" ? external : 0
        }
        """
      When the files are checked
      Then the check reports:
        """
        2 files, 0 errors, 0 warnings
        """

    # As a module's declarations are: a `const` keeps what the program gives it, and a `let` takes
    # only its type.
    Scenario: A script writes the root context as `context.d.ts` declares it
      Given the file "context.d.ts":
        """ts
        declare const externalScale: number;
        declare let zoom: number;
        declare var pan: number;
        declare function recenter(): void;
        """
      And the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: externalScale * zoom + pan
          function apply() {
            externalScale = 2
            zoom = "bad"
            zoom = 3
            pan = "far"
            pan = 4
            recenter = 5
            recenter()
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:13: error: `externalScale` is a constant of the root context, and keeps the value the program gives it: declare it with `let` in context.d.ts to assign it [ts-readonly]
        Gauge.ljos:6:13: error: `zoom` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:8:13: error: `pan` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:10:13: error: `recenter` is a function of the root context, which a script calls and does not assign: declare it with `let` in context.d.ts to assign it [ts-readonly]
        2 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    # A type and a value of one name are of two namespaces, as in any `.d.ts`.
    Scenario: A type of a root-context name leaves its `const` a constant
      Given the file "context.d.ts":
        """ts
        type externalScale = number;
        declare const externalScale: externalScale;
        """
      And the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function apply() {
            externalScale = 2
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:13: error: `externalScale` is a constant of the root context, and keeps the value the program gives it: declare it with `let` in context.d.ts to assign it [ts-readonly]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A destructuring assignment writes the root context as `context.d.ts` declares it
      Given the file "context.d.ts":
        """ts
        declare const externalScale: number;
        declare let zoom: number;
        """
      And the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function apply() {
            ({ externalScale } = { externalScale: 2 });
            [zoom] = [3];
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:16: error: `externalScale` is a constant of the root context, and keeps the value the program gives it: declare it with `let` in context.d.ts to assign it [ts-readonly]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # What it says TypeScript says too (TS2540, and TS2588 of the id), and a write that runs throws a
    # `TypeError`. An alias is what it leads to, but where it is declared `readonly` itself.
    Scenario: A script writes no property declared readonly, no function and no id
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          readonly property int level: 1
          readonly property alias fixed: mark.width
          property alias same: root.level
          property alias drawn: mark.width
          property int free: 0
          Rectangle { id: mark; width: 4 }
          function member(): void { root.level = 2; root["level"] = 2; root.level += 1; root.level++; [root.level] = [2] }
          function bare(): void { level = 2; level += 1; level++; [level] = [2]; ({ level } = { level: 2 }) }
          function loop(): void { for (root.level of [1]) root.free = 1; for (level of [1]) root.free = 1 }
          function through(): void { root.fixed = 2; same = 2; root.drawn = 2; drawn = 3; free += 1 }
          function named(): void { root.loop = root.bare; loop = root.bare; root = mark }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:10:42: error: `level` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:10:58: error: `root["level"]` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:10:77: error: `level` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:10:94: error: `level` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:10:109: error: `level` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:11:35: error: `level` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:11:46: error: `level` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:11:58: error: `level` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:11:68: error: `level` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:11:85: error: `level` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:12:45: error: `level` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:12:79: error: `level` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:13:43: error: `fixed` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:13:54: error: `same` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:14:41: error: `loop` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:14:59: error: `loop` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:14:77: error: `root` is the id of an object, and always names it: declare a property to hold another [ts-readonly]
        1 files, 17 errors, 0 warnings
        ljos: 17 errors
        """

    # TypeScript: TS2540 at each of these. What a native type has no setter for is told by its
    # declaration; a font's size is written through the item that holds it, and is not refused.
    Scenario: A script writes no member a native type, a component or an enum gives it to read
      Given the file "Dial.ljos":
        """ljos
        import Ljos.Ui
        Item {
          enum Access { Granted, Refused }
          readonly property int level: 1
          property int turn: 0
        }
        """
      And the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property int kept: 0
          Dial { id: dial }
          PointerArea { id: area; Accessible.name: "Dial" }
          Text { id: note }
          Timer { id: tick }
          ListView {
            id: rows
            model: 3
            delegate: Item { function pick(): void { ListView.isCurrentItem = true; root.kept = 1 } }
          }
          function native(): void { area.pressed = true; note.contentWidth = 3; tick.parent = root; rows.count += 1 }
          function made(): void { dial.level = 2; dial.turn = 3; dial.turn += 1 }
          function given(): void { Dial.Access.Granted = 1; note.font.pixelSize = 12; rows.currentIndex = 1 }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:12:63: error: `isCurrentItem` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:14:42: error: `pressed` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:14:63: error: `contentWidth` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:14:86: error: `parent` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:14:106: error: `count` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:15:40: error: `level` is readonly: a script reads it and never writes it [ts-readonly]
        Gauge.ljos:16:48: error: `Granted` is readonly: a script reads it and never writes it [ts-readonly]
        2 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    Scenario: A broken `context.d.ts` says where
      Given the file "context.d.ts":
        """ts
        declare const scale: ;
        """
      And the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: scale
        }
        """
      When the files are checked
      Then the check reports:
        """
        context.d.ts:1:30: error: Unexpected token [syntax]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # A declaration runs nothing: what only a script may write is its parser's fault, which a
    # script's parser would let by.
    Scenario: An initializer in `context.d.ts` says where
      Given the file "context.d.ts":
        """ts
        declare let scale = 1;
        """
      And the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: scale
        }
        """
      When the files are checked
      Then the check reports:
        """
        context.d.ts:1:29: error: Initializers are not allowed in ambient contexts. [syntax]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: Only the `context.d.ts` at the project's root declares the context
      Given the file "parts/context.d.ts":
        """ts
        declare const titlesModel: readonly string[];
        """
      And the file "parts/Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: titlesModel.length
        }
        """
      When the files are checked
      Then the check reports:
        """
        parts/Gauge.ljos:3:32: error: `titlesModel` has no type: it is not in scope [ts-no-any]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: An attached object read off an item is of the type attached
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Rectangle { id: card }
          function show() { card.DragSource.active = true; console.log(card.DragSource.nope) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:88: error: `nope` has no type: a DragAttached has no member of that name [ts-no-any]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: The view a delegate is in has the members of its type
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          ListView { model: 3; delegate: Item { property int rows: ListView.view.count; property real gap: ListView.view.spacing } }
          GridView { model: 3; delegate: Item { property real cell: GridView.view.cellWidth } }
          TableView { delegate: Item { property int columns: TableView.view.columns } }
          PathView { model: 3; delegate: Item { property int rows: PathView.view.count } }
          ListView { model: 3; delegate: Item { property real cell: ListView.view.cellWidth } }
          GridView { model: 3; delegate: Item { property real gap: GridView.view.spacing } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:7:83: error: `cellWidth` has no type: a ListView has no member of that name [ts-no-any]
        Main.ljos:8:82: error: `spacing` has no type: a GridView has no member of that name [ts-no-any]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: An item, a transition or a window that a property names has the members of one
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Effects
        Item {
          id: root
          property real wide: 0
          property bool on: false
          property string seen: ""
          Item { id: child }
          Row { id: row }
          Flickable { id: flick }
          Flipable { id: card }
          MultiEffect { id: effect }
          Capture { id: shot; item: child }
          function read(): void {
            wide = child.parent?.width ?? 0
            wide = card.front?.width ?? 0
            wide = effect.source?.width ?? shot.item?.width ?? 0
            wide = child.KeyNavigation.tab?.width ?? 0
            wide = root.Window.activeFocusItem?.width ?? 0
            on = flick.rebound?.running ?? row.add?.running ?? false
            seen = root.Window.window?.title ?? "none"
          }
          function wrong(): void { seen = child.parent?.label ?? card.front?.label ?? "none" }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:23:57: error: `label` has no type: an Item has no member of that name [ts-no-any]
        Main.ljos:23:78: error: `label` has no type: an Item has no member of that name [ts-no-any]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # What a method, a property or a signal hands back is described as the type it always is, so what every
    # item or button has is read from it as it is.
    Scenario: An item or a button that another type hands back has the members of one
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          id: root
          property string seen: ""
          property real wide: 0
          ListView { id: list }
          StackView { id: stack }
          Repeater { id: rows; onItemAdded: (index, item) => { root.wide = item.width } }
          ButtonGroup { id: group; onClicked: button => { root.seen = button.text } }
          function read(): void {
            wide = root.childAt(0, 0)?.width ?? 0
            wide = rows.itemAt(0)?.width ?? 0
            wide = list.itemAtIndex(0)?.width ?? 0
            wide = list.currentItem?.width ?? 0
            wide = stack.currentItem?.width ?? 0
            seen = group.checkedButton?.text ?? "none"
          }
          function wrong(): void {
            seen = rows.itemAt(0)?.label ?? "none"
            seen = group.checkedButton?.label ?? "none"
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:20:36: error: `label` has no type: an Item has no member of that name [ts-no-any]
        Main.ljos:21:41: error: `label` has no type: an AbstractButton has no member of that name [ts-no-any]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # `Theme` is written in QML: its functions give what the file says they do.
    Scenario: A method gives the value type it is declared to give, native or written in QML
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          id: root
          property string seen: ""
          property real at: 0
          Rectangle { fill: Theme.mix(Theme.accent, Theme.surface, 0.5) }
          FontMetrics { id: metrics }
          function read(): void {
            at = root.mapToGlobal(4, 4).x + metrics.boundingRect("wide").width
            at = Theme.contrast(Theme.text, Theme.surface)
          }
          function wrong(): void {
            at = Theme.mix(Theme.accent, Theme.surface, 0.5)
            seen = root.mapToGlobal(4, 4).z
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:14:13: error: `at` is a real; this gives it a color [ts-assign-type]
        Main.ljos:15:43: error: `z` has no type: a point has no member of that name [ts-no-any]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A menu, an action or a transition that a control names has the members of one
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          id: root
          property string seen: ""
          property bool on: false
          MenuBar { id: bar; MenuBarItem { id: first } }
          Button { id: button }
          ActionGroup { id: actions }
          Popup { id: popup }
          function read(): void {
            seen = first.menu?.title ?? "none"
            seen = button.action?.text ?? "none"
            seen = actions.checkedAction?.text ?? "none"
            on = popup.enter?.running ?? false
            on = first.menuBar?.menuAt(0) === first.menu
          }
          function wrong(): void {
            seen = first.menu?.label ?? "none"
            seen = button.action?.label ?? "none"
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:19:32: error: `label` has no type: a Menu has no member of that name [ts-no-any]
        Main.ljos:20:35: error: `label` has no type: an Action has no member of that name [ts-no-any]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # Qt's table says the role is a `QAccessible::Role`: an enum of the namespace
    # Accessible is extended with, whose keys are Accessible's own.
    Scenario: An attached property holds the keys of an enum its type is extended with
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        PointerArea {
          Accessible.role: Accessible.Button
          Accessible.name: "Count"
          function press() { Accessible.role = Accessible.CheckBox }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    # A singleton's name is the one object, and QML reads the keys of its enums through that name
    # too. Beside Qt's table `Easing` is such a singleton; without it `StandardPaths` is one.
    Scenario: A key of an enum a singleton declares is read through the singleton's name
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Platform
        Item {
          property int place: StandardPaths.DesktopLocation
          property int curve: Easing.OutCubic
          function show() { place = StandardPaths.HomeLocation; curve = Easing.InOutQuad }
          function wrong() { place = StandardPaths.Nowhere }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:7:52: error: `Nowhere` has no type: a StandardPaths has no member of that name [ts-no-any]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A handler's parameters, and a callback's, take their types from where they go
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          signal moved(by: real)
          onMoved: (by) => { level = by }
          onWidthChanged: level = width
          function scaled(values: readonly real[]): readonly real[] { return values.map((value) => value * 2) }
          PointerArea { onClicked: level = parent.width }
          Accessible.name: "Gauge"
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    # The target of a Connections says whose signal it is, a property that holds it too.
    Scenario: A handler in a Connections takes its types from the object a property holds
      Given the file "Dial.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          signal turned(by: real)
        }
        """
      And the file "Panel.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          id: root
          property Dial dial: Dial {}
          property string word: ""
          Connections { target: root.dial; function onTurned(by) { root.width = by } }
          Connections { target: dial; onTurned: (by) => { root.width = by } }
          Connections { target: root.dial; onTurned: (by) => { root.word = by } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Panel.ljos:9:64: error: `word` is a string; this gives it a number [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A handler's parameter has its signal's type where it is used
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property string label: ""
          signal moved(by: real)
          onMoved: label = by
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:20: error: `label` is a string; this gives it a number [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    # `Tap`'s `tapped(eventPoint, button)` names only its first argument, as Qt's TapHandler does:
    # a handler that wants the button declares it. A check of such a handler in a file that starts
    # with a word, as one that starts with `import` does, once never ended.
    Scenario: A handler of a signal whose argument has no name is checked
      Given the file "Pad.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        Item {
          property int taps: 0
          property int last: 0
          Tap { onTapped: {} }
          Tap { onSingleTapped: taps = taps + 1 }
          Tap { onDoubleTapped: { taps = 0 } }
          Tap { onTapped: (eventPoint, button) => { last = button } }
          Accessible.name: "Pad"
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: An unnamed argument is in scope by no name, so an id may have the name
      Given the file "Pad.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        Item {
          id: button
          property int taps: 0
          Tap { onTapped: button.taps = button.taps + 1 }
          Accessible.name: "Pad"
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A handler reaches an unnamed argument only by declaring it, and has its type
      Given the file "Pad.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        Item {
          property string s: ""
          Tap { onTapped: (eventPoint, button) => { s = button } }
          Tap { onSingleTapped: s = button }
          Accessible.name: "Pad"
        }
        """
      When the files are checked
      Then the check reports:
        """
        Pad.ljos:4:45: error: `s` is a string; this gives it a number [ts-assign-type]
        Pad.ljos:5:29: error: `button` has no type: it is not in scope [ts-no-any]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: What the test of `?:` reads has a type too
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Rectangle {
          // ljos-allow(color-scheme-ignored): the scenario is about the type of `?:`
          fill: area.hovered ? "#eeeeee" : "#ffffff"
          PointerArea { id: area; hoverEnabled: true }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:22: error: `hovered` has no type: a PointerArea has no member of that name [ts-no-any]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: An object spread into another gives its members, and what follows wins
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          property string label: ""
          function merge(base: { readonly level: real; readonly label: string }, change: { readonly level?: real }) {
            const next = { ...base, ...change }
            level = next.level
            label = { ...base, label: 2 }.label
            label = { ...level }.label
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:8:13: error: `label` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:9:23: error: `...level` has no type: only an object of a `{ … }` type spreads [ts-no-any]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

  Rule: A script keeps to the rest of the subset's rules

    Scenario: `as` and `!` are reported
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          property unknown last
          function read(given: number | undefined): void { level = last as number; level = given!; level = <number>last }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:73: error: `as` tells the checker a type it cannot see: narrow the value with `typeof` or a comparison [ts-no-cast]
        Gauge.ljos:5:97: error: `!` tells the checker a value is not undefined: compare it with `undefined` first [ts-no-cast]
        Gauge.ljos:5:108: error: `<number>` tells the checker a type it cannot see: narrow the value with `typeof` or a comparison [ts-no-cast]
        1 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    Scenario: A narrowed value, and `as const`, need no cast
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          property unknown last
          function read(given: number | undefined): void { if (typeof last === "number") { level = last } if (given !== undefined) { level = given } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A switch on a union that leaves a case out is reported
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property string mode: "idle"
          function step(kind: "start" | "stop" | "pause" | "skip", on: boolean): void {
            switch (kind) { case "start": mode = "running"; break; case "stop": mode = "idle"; break }
            switch (on) { case true: mode = "on" }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:13: error: this `switch` leaves out `"pause"` and `"skip"`: add a case for each, or a `default` [ts-switch-exhaustive]
        Gauge.ljos:6:13: error: this `switch` leaves out `false`: add a case for it, or a `default` [ts-switch-exhaustive]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A switch that covers every case, or has a default, has nothing to report
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property string mode: "idle"
          function step(kind: "start" | "stop", on: boolean): void {
            switch (kind) { case "start": mode = "running"; break; case "stop": mode = "idle"; break }
            switch (on) { case true: mode = "on"; break; case false: mode = "off" }
            switch (mode) { case "idle": break; default: mode = "idle" }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: Cases that fall through share a body that sees the subject as any of their labels
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property string mode: "idle"
          function onlyTodo(s: "todo"): void { mode = s }
          function onlyDoing(s: "doing"): void { mode = s }
          function step(status: "todo" | "doing" | "done"): void {
            switch (status) { case "todo": case "doing": if (status === "todo") onlyTodo(status); break; default: break }
            switch (status) { case "todo": case "doing": onlyDoing(status); break; case "done": onlyTodo(status); break }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:8:68: error: `s` is `"doing"`; this gives it `"doing" | "todo"` [ts-assign-type]
        Gauge.ljos:8:106: error: `s` is `"todo"`; this gives it `"done"` [ts-assign-type]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A case that falls through carries what its body made of the subject
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property string mode: "idle"
          function onlyDoing(s: "doing"): void { mode = s }
          function onlyNotDone(s: "todo" | "doing"): void { mode = s }
          function step(given: "todo" | "doing" | "done"): void {
            let status: "todo" | "doing" | "done" = given
            switch (status) { case "todo": status = "doing"; case "doing": onlyDoing(status); break; default: break }
            switch (status) { case "todo": status = "done"; case "doing": onlyNotDone(status); break; default: break }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:9:87: error: `s` is `"doing" | "todo"`; this gives it `"doing" | "done"` [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A variable widens a written literal, and keeps a type it is given
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property string mode: "idle"
          function onlyKnown(s: "todo" | "doing" | "done"): void { mode = s }
          function step(given: "todo" | "doing" | "done", on: boolean): void {
            let copied = given
            onlyKnown(copied)
            const first = "todo"
            let started = first
            let picked = on ? "todo" : "done"
            onlyKnown(started)
            onlyKnown(picked)
            let either = on ? given : 0
            if (typeof either === "string") onlyKnown(either)
            let below = on ? given : -1
            if (typeof below === "string") onlyKnown(below)
            const kept = on ? given : -1
            let again = kept
            if (typeof again === "string") onlyKnown(again)
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:11:23: error: `s` is `"doing" | "done" | "todo"`; this gives it `string` [ts-assign-type]
        Gauge.ljos:12:23: error: `s` is `"doing" | "done" | "todo"`; this gives it `string` [ts-assign-type]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A write to a readonly member or array is reported
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property list<real> levels
          function add(row: { readonly id: number; name: string }, xs: readonly number[]): void { row.id = 2; row.name = "x"; xs.push(1); xs[0] = 2; levels.push(3) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:103: error: `id` is readonly: build a new object with the value it should have [ts-readonly]
        Gauge.ljos:4:130: error: `push` changes the array, and it is a readonly number[]: build a new one [ts-readonly]
        Gauge.ljos:4:139: error: `xs` is a readonly number[]: build a new array rather than change it [ts-readonly]
        Gauge.ljos:4:157: error: `push` changes the array, and it is a readonly number[]: build a new one [ts-readonly]
        1 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    Scenario: A mutable object or array, and a property of a list given a new one, may be written
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property list<real> levels
          function add(row: { id: number }, xs: number[]): void { row.id = 2; xs.push(1); xs[0] = 2; levels = [...levels, 3] }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A record with a readonly member is not given where the member may be written
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function rename(row: { readonly id: number; name: string }): void { const next: { id: number; name: string } = row; const seen: { readonly id: number } = row }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:3:85: error: `next` may have its `id` written; this gives it one whose `id` is readonly: build a new object, or make the place readonly [ts-readonly]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: An element read by index may be undefined
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          function first(xs: readonly number[]): void { level = xs[0]; const n: number = xs[1] }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:57: error: `xs[0]` may be undefined, as an index may be past the end: check it first [ts-index-undefined]
        Gauge.ljos:4:78: error: `xs[1]` may be undefined, as an index may be past the end: check it first [ts-index-undefined]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: An element read by index and checked has nothing to report
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          function first(xs: readonly number[]): void { const n = xs[0]; if (n !== undefined) { level = n } level = xs[1] ?? 0 }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A member of what may be undefined, and a call of it, are reported
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          function first(xs: readonly string[], done?: () => void): void { level = xs[0].length; done() }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:84: error: `xs[0]` may be undefined, as an index may be past the end: check it first [ts-index-undefined]
        Gauge.ljos:4:98: error: `done` may be undefined: compare it with `undefined` first [ts-assign-type]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: What may be undefined, checked first, may be read and called
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property real level: 0
          function first(xs: readonly string[], done?: () => void): void { const x = xs[0]; if (x !== undefined) { level = x.length } if (done !== undefined) { done() } done?.() }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: An optional member set to undefined is reported
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function tag(given: string | undefined): void { const a: { name?: string } = { name: undefined }; let b: { name?: string } = {}; b.name = given }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:3:65: error: `name` is optional: leave it out rather than set it to undefined [ts-optional-exact]
        Gauge.ljos:3:140: error: `name` is optional: leave it out rather than set it to undefined [ts-optional-exact]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: An optional member left out, or one whose type says undefined, has nothing to report
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function tag(given: string | undefined): void { let b: { name?: string } = {}; b = given === undefined ? {} : { name: given }; const c: { name?: string | undefined } = { name: given } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A mutable array, or a method, given where variance refuses it is reported
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function share(counts: number[]): void { const both: (number | string)[] = counts; const take: { f(x: number | string): void } = { f: (x: number): void => {} } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:3:58: error: `both` is a (string | number)[]; this gives it a number[], and a mutable array holds only its own type: copy it, or make the place readonly [ts-variance]
        Gauge.ljos:3:145: error: `f` is `(x: string | number) => void`; this gives it `(x: number) => void`, and a function must take everything its place may be given [ts-variance]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A readonly array, and a method that takes more, are given where they go
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function share(counts: number[]): void { const seen: readonly (number | string)[] = counts; const take: { f(x: number): void } = { f: (x: number | string): void => {} } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: Classes, `this` in a function, prototypes, `delete`, `for…in`, `eval` and `arguments` are reported
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function odd(row: { id?: number }): void { delete row.id; for (const key in row) {} const f = function (): void { this.width = 1 } }
          function worse(): number { eval("1"); return arguments.length }
          function worst(): void { class Box {} const p = level.prototype }
          property real level: 0
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:3:54: error: `delete` is not in Ljós's API: make the member optional, and build the object without it [ts-forbidden]
        Gauge.ljos:3:69: error: `for…in` is not in Ljós's API: write `for…of` over an array or a `Map` [ts-forbidden]
        Gauge.ljos:3:125: error: `this` is not in Ljós's API: in a `function` it is whatever calls it; name the object by its id [ts-forbidden]
        Gauge.ljos:4:38: error: `eval` is not in Ljós's API: write the code it would run [ts-forbidden]
        Gauge.ljos:4:56: error: `arguments` is not in Ljós's API: write a rest parameter (`...args: number[]`) [ts-forbidden]
        Gauge.ljos:5:36: error: `class` is not in Ljós's API: write a function, or a component [ts-forbidden]
        Gauge.ljos:5:65: error: `prototype` is not in Ljós's API: write a function that takes the object [ts-forbidden]
        1 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    Scenario: `this` in QML's scope, and in an arrow there, is the scope object
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function grow(by: number): void { this.width = this.width + by; const ys = [1, 2]; for (const y of ys) { by = y } const f = (): void => { this.height = by } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    # docs/DIALECT.md §4.11: what makes an object removes it. The object has the method at run
    # time, so the report says what to write, not that it is missing.
    Scenario: `destroy()` is reported with what removes an object, whatever the object is read through
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property Item held: shown
          Rectangle { id: shown }
          function made(): Rectangle { return shown }
          function byId(): void { shown.destroy() }
          function byThis(): void { this.destroy() }
          function byParent(): void { parent.destroy(1000) }
          function byProperty(): void { held.destroy() }
          function byCall(): void { made().destroy() }
          function byName(): void { destroy() }
          function byParameter<T extends Item>(item: T): void { item.destroy() }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:6:41: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:7:42: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:8:46: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:9:46: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:10:44: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:11:37: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:12:70: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        1 files, 7 errors, 0 warnings
        ljos: 7 errors
        """

    Scenario: A `destroy` a file declares is its own, and a member no object has is still unknown
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          component Fort: Item { function destroy(): string { return "held" } }
          property font face
          Fort { id: fort }
          function own(): string { return fort.destroy() }
          function value(): void { face.destroy() }
          function missing(): void { fort.explode() }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:7:41: error: `destroy` has no type: a font has no member of that name [ts-no-any]
        Gauge.ljos:8:43: error: `explode` has no type: a Fort has no member of that name [ts-no-any]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # The name is what is refused, not the dot before it: each of these reads the same member.
    Scenario: `destroy` in brackets is refused as it is after a dot
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property Item held: shown
          Rectangle { id: shown }
          function byId(): void { shown["destroy"]() }
          function byThis(): void { this["destroy"]() }
          function byParent(): void { parent["destroy"](1000) }
          function byProperty(): void { held?.["destroy"]() }
          function byParameter<T extends Item>(item: T): void { item["destroy"]() }
          function byConst(): void { const key = "destroy"; shown[key]() }
          function byType(key: "destroy" | "width"): void { const read = shown[key] }
          function byTemplate(): void { shown[`destroy`]() }
          function written(): void { shown["destroy"] = (): void => {} }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:41: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:6:42: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:7:46: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:8:48: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:9:70: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:10:67: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:11:80: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:12:47: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:13:44: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        1 files, 9 errors, 0 warnings
        ljos: 9 errors
        """

    Scenario: A write to `destroy` is refused, and so is a `++` or a `--` of it
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Rectangle { id: shown }
          function assigned(): void { shown.destroy = (): void => {} }
          function counted(): void { shown.destroy-- }
          function countedInBrackets(): void { shown["destroy"]++ }
          function countedBefore(): void { ++shown.destroy }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:45: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:5:44: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:6:54: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:7:52: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        1 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    Scenario: `destroy` taken out of an object by a pattern is refused as it is after a dot
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property Item held: shown
          Rectangle { id: shown }
          function byId(): void { const { destroy } = shown; destroy() }
          function renamed(): void { const { destroy: end } = this; end() }
          function quoted(): void { const { "destroy": end } = parent; end() }
          function computed(): void { const { ["destroy"]: end } = held; end() }
          function byConst(): void { const key = "destroy"; const { [key]: end } = held; end() }
          function defaulted(): void { const { destroy = (): void => {} } = held; destroy() }
          function nested(row: { item: Item }): void { const { item: { destroy } } = row; destroy() }
          function inParameter({ destroy }: Item): void { destroy() }
          function byParameter<T extends Item>({ destroy }: T): void { destroy() }
          function inLoop(all: Item[]): void { for (const { destroy } of all) { destroy() } }
          function assigned(): void { let end = (): void => {}; ({ destroy: end } = shown); end() }
          function listed(all: Item[]): void { let end = (): void => {}; [{ destroy: end }] = all; end() }
          function inHead(all: Item[]): void { let destroy = (): void => {}; for ({ destroy } of all) { destroy() } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:43: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:6:46: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:7:45: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:8:48: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:9:70: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:10:48: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:11:72: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:12:34: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:13:50: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:14:61: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:15:68: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:16:77: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:17:85: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        1 files, 13 errors, 0 warnings
        ljos: 13 errors
        """

    Scenario: A `match` and an `is` pattern take no member a script may not name
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property Item held: shown
          Rectangle { id: shown }
          function matched(): string { return match (held) { when { destroy: let end }: "ends"; default: "stays" } }
          function tested(): boolean { return held is { destroy: let end } }
          function quoted(): boolean { return held is { "destroy": let end } }
          function short(): boolean { return held is { let destroy } }
          function base(): boolean { return held is { prototype: let above } }
          function field(row: { destroy: number }): boolean { return row is { destroy: 1 } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:69: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:6:57: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:7:57: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:8:60: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:9:55: error: `prototype` is not in Ljós's API: write a function that takes the object [ts-forbidden]
        1 files, 5 errors, 0 warnings
        ljos: 5 errors
        """

    Scenario: A test for a member a script may not name is refused at the name
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property Item held: shown
          Rectangle { id: shown }
          function asked(): boolean { return "destroy" in held }
          function byConst(): boolean { const key = "constructor"; return key in shown }
          function present(): boolean { return held is { destroy } }
          function chosen(): string { return match (held) { when { destroy }: "ends"; default: "stays" } }
          function own(row: { destroy: number } | { other: string }): boolean { return "destroy" in row || row is { destroy } }
          function narrowed(given: unknown): boolean { return typeof given === "object" && given !== null && "destroy" in given }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:46: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:6:75: error: `constructor` has no type: a Rectangle has no member of that name [ts-no-any]
        Gauge.ljos:7:58: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        Gauge.ljos:8:68: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        1 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    Scenario: A pattern with a default takes its members from what the default gives, once it has run
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Rectangle { id: shown }
          function given(row: { item?: undefined }): void { let end = (): void => {}; ({ item: { destroy: end } = shown } = row); end() }
          function assigned(): void {
            let dst: Item | { constructor: number } = shown;
            [{ v: dst.constructor } = (dst = { constructor: 0 }, { v: 1 })] = [undefined]
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:98: error: `destroy` is not in Ljós's API: have a view's model or a `Loader` make the object, and remove its row or set `active` to false [ts-forbidden]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A nested pattern takes nothing from a default that cannot run
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Rectangle { id: shown }
          function inPlace(): void { let n = 0; [{ constructor: n } = shown] = [{ constructor: 1 }] }
          function short(rows: { constructor: number }[]): void { let n = 0; [{ constructor: n } = shown] = rows }
          function optional(row: { item?: { constructor: number } }): void { let n = 0; ({ item: { constructor: n } = shown } = row) }
          function present(row: { item: { constructor: number } }): void { let n = 0; ({ item: { constructor: n } = shown } = row) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:81: error: `constructor` has no type: a Rectangle has no member of that name [ts-no-any]
        Gauge.ljos:6:100: error: `constructor` has no type: a Rectangle has no member of that name [ts-no-any]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A name a pattern binds with a default is what the value or the default gives
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function short(): void { const { n = 1 } = { n: undefined }; const s: string = n }
          function named(): void { const { n: n = 1 } = { n: undefined }; const s: string = n }
          function quoted(): void { const { "n": n = 1 } = { n: undefined }; const s: string = n }
          function bracketed(): void { const { ["n"]: n = 1 } = { n: undefined }; const s: string = n }
          function listed(): void { const [n = 1] = [undefined]; const s: string = n }
          function either(row: { n?: string }): void { const { n = 1 } = row; const s: string = n }
          function same(row: { n?: number }): void { const { n = 1 } = row; const m: number = n }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:3:78: error: `s` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:4:81: error: `s` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:5:84: error: `s` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:6:89: error: `s` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:7:72: error: `s` is a string; this gives it a number [ts-assign-type]
        Gauge.ljos:8:85: error: `s` is a string; this gives it a string or a number [ts-assign-type]
        1 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # A `void` may hold a value: a function typed `() => void` may return one.
    Scenario: What a default assigns is not taken as done where the default may not run
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function assigned(rows: { v?: number }[]): void { let x: string | number = 0; let n = 0; for ({ v: n = (x = "s", 0) } of rows) {} const s: string = x }
          function declared(rows: { v?: number }[]): void { let x: string | number = 0; for (const { v = (x = "s", 0) } of rows) {} const s: string = x }
          function listed(rows: number[][]): void { let x: string | number = 0; for (const [v = (x = "s", 0)] of rows) {} const s: string = x }
          function once(row: { v?: number }): void { let x: string | number = 0; const { v = (x = "s", 0) } = row; const s: string = x }
          function parameter(row: { v?: number }): void { let x: string | number = 0; const own = (v: number = (x = "s", 0)): void => { const s: string = x }; own() }
          function nothing(row: { v: void }): void { let x: string | number = 0; const { v = (x = "s", 0) } = row; const s: string = x }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:3:147: error: `s` is a string; this gives it a string or a number [ts-assign-type]
        Gauge.ljos:4:139: error: `s` is a string; this gives it a string or a number [ts-assign-type]
        Gauge.ljos:5:129: error: `s` is a string; this gives it a string or a number [ts-assign-type]
        Gauge.ljos:6:122: error: `s` is a string; this gives it a string or a number [ts-assign-type]
        Gauge.ljos:7:143: error: `s` is a string; this gives it a string or a number [ts-assign-type]
        Gauge.ljos:8:122: error: `s` is a string; this gives it a string or a number [ts-assign-type]
        1 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    # TypeScript: TS2339 where a member is said to have no type, TS2322 where a value or an optional
    # member is, TS18048 at 12.
    Scenario: A member a script writes is one its object has, and takes what a pattern gives it
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function dotted(o: { a: number }): void { o.b = 1; o.a = "x" }
          function listed(o: { a: number }): void { [o.b] = [1]; [o.a] = ["x"] }
          function keyed(o: { a: number }): void { ({ v: o.b } = { v: 1 }); ({ v: o.a } = { v: "x" }) }
          function changed(o: { a: number }): void { o.b += 1; o.b++ }
          function looped(o: { a: number }): void { for (o.a of ["x"]) {} for ([o.b] of [[1]]) {} }
          function named(n: number): void { [n] = ["x"]; ({ n } = { n: "x" }) }
          function defaulted(o: { a: number }, all: { v?: number }): void { ({ v: o.a = "x" } = all) }
          function itself(dst: { n: number }): void { [dst, dst.run] = [dst, 1] }
          function left(o: { s?: string }): void { [o.s] = [undefined] }
          function maybe(o: { a: number } | undefined): void { o.a = 1; [o.a] = [1] }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:3:55: error: `b` has no type: `{ a: number }` has no member of that name [ts-no-any]
        Gauge.ljos:3:62: error: `a` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:4:56: error: `b` has no type: `{ a: number }` has no member of that name [ts-no-any]
        Gauge.ljos:4:67: error: `a` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:5:60: error: `b` has no type: `{ a: number }` has no member of that name [ts-no-any]
        Gauge.ljos:5:83: error: `a` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:6:56: error: `b` has no type: `{ a: number }` has no member of that name [ts-no-any]
        Gauge.ljos:6:66: error: `b` has no type: `{ a: number }` has no member of that name [ts-no-any]
        Gauge.ljos:7:58: error: `a` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:7:83: error: `b` has no type: `{ a: number }` has no member of that name [ts-no-any]
        Gauge.ljos:8:46: error: `n` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:8:61: error: `n` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:9:83: error: `a` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:10:65: error: `run` has no type: `{ n: number }` has no member of that name [ts-no-any]
        Gauge.ljos:11:53: error: `s` is optional: leave it out rather than set it to undefined [ts-optional-exact]
        Gauge.ljos:12:64: error: `o` may be undefined: compare it with `undefined` first [ts-assign-type]
        Gauge.ljos:12:74: error: `o` may be undefined: compare it with `undefined` first [ts-assign-type]
        1 files, 17 errors, 0 warnings
        ljos: 17 errors
        """

    Scenario: A member that takes what a pattern gives it has nothing to report
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function given(o: { a: number; s?: string; m: "x" | "y" }): void { [o.a, o.m] = [1, "x"]; ({ v: o.s } = { v: "y" }); [o.a = 1] = [] }
          function keyed(all: { [key: string]: number }, key: string): void { [all["any"], all[key]] = [1, 2] }
          function swapped(o: { a: number; b: number }): void { [o.a, o.b] = [o.b, o.a] }
          function read(): number { let s: string | undefined = undefined; [s] = ["a"]; return s.length }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    # TypeScript: TS2322 at each. The name keeps the type written, so what it gives is not said again.
    Scenario: A default does not fit a parameter or a pattern whose type is written
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function taken({ n = "x" }: { n?: number }): number { return n }
          function plain(n: number = "x"): number { return n }
          function local(held: { n?: number }): number { const { n = "x" }: { n?: number } = held; return n }
          function nested({ a: { b = "q" } }: { a: { b?: number } }): number { return b }
          function listed([n = "x"]: number[]): number { return n }
          function whole({ a }: { a: number } = "x"): number { return a }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:3:28: error: `n` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:4:26: error: `n` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:5:66: error: `n` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:6:34: error: `b` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:7:28: error: `n` is a number; this gives it a string [ts-assign-type]
        Gauge.ljos:8:26: error: `{ a }` is `{ a: number }`; this gives it a string [ts-assign-type]
        1 files, 6 errors, 0 warnings
        ljos: 6 errors
        """

    Scenario: A default leaves a parameter that may be undefined narrowed to what it gives
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function defaulted(n: number | undefined = 1): string { return n.toFixed() }
          function again(n: number | undefined = 1): void { n = undefined }
          function taken({ n = 1 }: { n?: number | undefined }): string { return n.toFixed() }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    # TypeScript: TS18048 at 3, 4 and 5. A `continue` goes to the test, and a loop within has breaks
    # of its own.
    Scenario: What a `break` skips is not taken as done
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function last(stop: boolean): string { let n: number | undefined = undefined; do { if (stop) { break } } while ((n = 1) > 2); return n.toFixed() }
          function labelled(stop: boolean): string { let n: number | undefined = undefined; out: do { for (;;) { if (stop) { break out } break } } while ((n = 1) > 2); return n.toFixed() }
          function skipped(stop: boolean): string { let n: number | undefined = undefined; out: { if (stop) { break out } n = 1 } return n.toFixed() }
          function again(stop: boolean): string { let n: number | undefined = undefined; do { if (stop) { continue } } while ((n = 1) > 2); return n.toFixed() }
          function inner(): string { let n: number | undefined = undefined; do { for (;;) { break } } while ((n = 1) > 2); return n.toFixed() }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:3:144: error: `n` may be undefined: compare it with `undefined` first [ts-assign-type]
        Gauge.ljos:4:176: error: `n` may be undefined: compare it with `undefined` first [ts-assign-type]
        Gauge.ljos:5:138: error: `n` may be undefined: compare it with `undefined` first [ts-assign-type]
        1 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    Scenario: Every member a script may not name is refused in brackets and in a pattern too
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Rectangle { id: shown }
          function dotted(): void { const made = shown.constructor; const base = shown.prototype; const above = shown.__proto__ }
          function bracketed(): void { const made = shown["constructor"]; const base = shown["prototype"]; const above = shown["__proto__"] }
          function taken(): void { const { constructor: made, prototype: base, __proto__: above } = shown }
          function counted(): void { shown.constructor++; shown["prototype"]--; ++shown.__proto__ }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:4:56: error: `constructor` has no type: a Rectangle has no member of that name [ts-no-any]
        Gauge.ljos:4:88: error: `prototype` is not in Ljós's API: write a function that takes the object [ts-forbidden]
        Gauge.ljos:4:119: error: `__proto__` is not in Ljós's API: write a function that takes the object [ts-forbidden]
        Gauge.ljos:5:59: error: `constructor` has no type: a Rectangle has no member of that name [ts-no-any]
        Gauge.ljos:5:94: error: `prototype` is not in Ljós's API: write a function that takes the object [ts-forbidden]
        Gauge.ljos:5:128: error: `__proto__` is not in Ljós's API: write a function that takes the object [ts-forbidden]
        Gauge.ljos:6:44: error: `constructor` has no type: a Rectangle has no member of that name [ts-no-any]
        Gauge.ljos:6:63: error: `prototype` is not in Ljós's API: write a function that takes the object [ts-forbidden]
        Gauge.ljos:6:80: error: `__proto__` is not in Ljós's API: write a function that takes the object [ts-forbidden]
        Gauge.ljos:7:44: error: `constructor` has no type: a Rectangle has no member of that name [ts-no-any]
        Gauge.ljos:7:65: error: `prototype` is not in Ljós's API: write a function that takes the object [ts-forbidden]
        Gauge.ljos:7:89: error: `__proto__` is not in Ljós's API: write a function that takes the object [ts-forbidden]
        1 files, 12 errors, 0 warnings
        ljos: 12 errors
        """

    Scenario: A `destroy` a file declares is its own in brackets and in a pattern, and any other member is read
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          component Fort: Item { function destroy(): string { return "held" } }
          Fort { id: fort }
          function bracketed(): string { return fort["destroy"]() }
          function taken(): string { const { destroy, "width": wide } = fort; const all: number = wide; return destroy() }
          function field(row: { destroy: number }): number { const { destroy } = row; return destroy + row["destroy"] }
          function anyKey(key: string): void { const read = fort[key] }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    # As TypeScript's lib types `Object`.
    Scenario: What JavaScript gives every object is typed on one of QML's
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property Item held: shown
          Rectangle { id: shown }
          function made(): Rectangle { return shown }
          function tell(): string { return shown.toString() + this.toLocaleString() }
          function ask(): boolean { return held.hasOwnProperty("x") || made().propertyIsEnumerable("x") }
          function above(): boolean { return parent.isPrototypeOf(shown) }
          function same(): object { return shown.valueOf() }
          function wrong(): number { return shown.toString() }
          function wronger(): boolean { return shown.hasOwnProperty(true) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:10:38: error: this function returns a number; this gives it a string [ts-assign-type]
        Gauge.ljos:11:69: error: `v` is a string or a number or a symbol; this gives it a boolean [ts-assign-type]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    # Qt's description of its types lists a value's `toString` with nothing of what it gives.
    Scenario: What JavaScript gives every object is typed on a value, and on what a property holds
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property font face
          property point at
          property rect box
          Text { id: label }
          function tell(): string { return face.toString() + at.toLocaleString() + label.font.toString() }
          function ask(): boolean { return box.hasOwnProperty("x") }
          function wrongFace(): number { return face.toString() }
          function wrongPoint(): number { return at.toString() }
          function wrongBox(): number { return box.toString() }
          function wrongGroup(): number { return label.font.toString() }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:9:42: error: this function returns a number; this gives it a string [ts-assign-type]
        Gauge.ljos:10:43: error: this function returns a number; this gives it a string [ts-assign-type]
        Gauge.ljos:11:41: error: this function returns a number; this gives it a string [ts-assign-type]
        Gauge.ljos:12:43: error: this function returns a number; this gives it a string [ts-assign-type]
        1 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    Scenario: What JavaScript gives every object is typed by its bare name too
      Given the file "Gauge.ljos":
        """ljos
        import Ljos.Ui
        Item {
          function tell(): string { return toString() + toLocaleString() }
          function ask(): boolean { return hasOwnProperty("x") }
          function wrong(): number { return toString() }
          function wronger(): boolean { return hasOwnProperty(true) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Gauge.ljos:5:38: error: this function returns a number; this gives it a string [ts-assign-type]
        Gauge.ljos:6:63: error: `v` is a string or a number or a symbol; this gives it a boolean [ts-assign-type]
        1 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

  Rule: A file in Qt's QML is not held to it

    Scenario: The same script in Qt's QML has nothing to report
      Given the file "Gauge.qml":
        """qml
        import QtQuick
        Item {
          property real level: 0
          property bool empty: level == 0
          function clear() { var was = level; if (level) { level = 0 } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A file whose scripts are still JavaScript is not held to it
      Given the file "Gauge.ljos":
        """ljos
        pragma Scripts: JavaScript; import Ljos.Ui
        Item {
          property real level: 0
          property bool empty: level == 0
          function clear() { var was = level; if (level) { level = 0 } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A file migrated from Qt's QML compiles as it did
      Given the file "Gauge.qml":
        """qml
        import QtQuick
        Rectangle {
          property real level: 0
          property bool empty: level == 0
          // ljos-allow(color-scheme-ignored): the scenario is about migration
          color: level == 0 ? "red" : "green"
          function clear() { var was = level; if (level) { level = null } }
        }
        """
      When the files are migrated and checked
      Then the check reports:
        """
        lowered Gauge.qml (2 edits)
        scripts of Gauge.qml stay JavaScript: typed, ljos check finds 5
        renamed Gauge.qml to Gauge.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        1 files, 0 errors, 0 warnings
        """
