# Sources:
#   docs/DIALECT.md (§4.28: Worker; §4.4: TypeScript modules; §4.25: imports and exports; the WorkerScript row of §4.14)
#   https://html.spec.whatwg.org/multipage/workers.html (a worker's `postMessage` and `onmessage`)
#   https://html.spec.whatwg.org/multipage/structured-data.html (what a message copies)
#   https://github.com/hal-c2/ljos-ui/issues/990 (WorkerScript: isolated script runtimes)
#   language/worker-script.feature (the rules a message is copied by, verified on Qt 6.11.2)
# Qt has no typed worker module: there is nothing to compare with.

@ljos-only @headless
Feature: A Worker runs a typed module on a thread of its own
  In a `.ljos` file a `Worker` (Ljos.Core) names a `.lts` or `.ts` module
  by a relative path written in place. The module exports
  `onMessage(message: In): Out | void`; what it returns is posted back,
  a Promise settled first, and it may post more with the global
  `postMessage(out)`. The file sends with `postMessage(in)` and hears
  back through `onMessage`. The checker reads `In` and `Out` from the
  module and types both directions. Inside the module there are no QML
  objects and no `Qt` global; it may import other relative modules.

  Background:
    Given the file "sort.lts":
      """ts
      export type Request = { readonly items: readonly number[] }
      export type Reply = { readonly sorted: readonly number[]; readonly handled: number }
      let handled = 0
      export function onMessage(message: Request): Reply {
        handled += 1
        return { sorted: [...message.items].sort((a, b) => a - b), handled }
      }
      """

  Scenario: What the module returns comes back to onMessage
    Given the file "Main.ljos":
      """ljos
      Item {
        id: root
        objectName: "root"
        property string shown: ""
        Worker {
          id: sorter
          module: "./sort.lts"
          onMessage: (reply) => root.shown = `${reply.sorted.join(",")} #${reply.handled}`
        }
        function sort(items: number[]) { sorter.postMessage({ items }) }
      }
      """
    When "Main.ljos" is loaded
    And the method "sort" of "root" is called with [3, 1, 2]
    And the method "sort" of "root" is called with [9, 8]
    And 300 milliseconds pass
    Then the property "shown" of "root" is "8,9 #2"

  Scenario: A Promise the module returns is settled before it is posted
    Given the file "slow.lts":
      """ts
      async function twice(n: number): Promise<number> { return n * 2 }
      export async function onMessage(n: number): Promise<number> {
        const doubled = await twice(n)
        return doubled + 1
      }
      """
    And the file "Main.ljos":
      """ljos
      Item {
        id: root
        objectName: "root"
        property int shown: 0
        Worker { id: worker; module: "./slow.lts"; onMessage: (n) => root.shown = n }
        function send(n: number) { worker.postMessage(n) }
      }
      """
    When "Main.ljos" is loaded
    And the method "send" of "root" is called with 20
    And 300 milliseconds pass
    Then the property "shown" of "root" is 41

  Scenario: The module posts progress with postMessage and returns nothing
    Given the file "count.lts":
      """ts
      export type Progress = { readonly done: number; readonly of: number }
      export function onMessage(of: number): void {
        for (let done = 1; done <= of; done += 1) {
          const progress: Progress = { done, of }
          postMessage(progress)
        }
      }
      """
    And the file "Main.ljos":
      """ljos
      Item {
        id: root
        objectName: "root"
        property string seen: ""
        Worker { id: worker; module: "./count.lts"; onMessage: (p) => root.seen += `${p.done}/${p.of} ` }
        function send(n: number) { worker.postMessage(n) }
      }
      """
    When "Main.ljos" is loaded
    And the method "send" of "root" is called with 3
    And 300 milliseconds pass
    Then the property "seen" of "root" is "1/3 2/3 3/3 "

  Scenario: A worker module imports another module beside it
    Given the file "maths.lts":
      """ts
      export function square(n: number): number { return n * n }
      """
    And the file "squares.lts":
      """ts
      import { square } from "./maths.lts"
      export function onMessage(n: number): number { return square(n) }
      """
    And the file "Main.ljos":
      """ljos
      Item {
        id: root
        objectName: "root"
        property int shown: 0
        Worker { id: worker; module: "./squares.lts"; onMessage: (n) => root.shown = n }
        function send(n: number) { worker.postMessage(n) }
      }
      """
    When "Main.ljos" is loaded
    And the method "send" of "root" is called with 7
    And 300 milliseconds pass
    Then the property "shown" of "root" is 49

  Scenario: An exception in the module is logged at its line, and the next message is answered
    Given the file "picky.lts":
      """ts
      export function onMessage(n: number): number {
        if (n < 0) throw new Error("no negative numbers")
        return n
      }
      """
    And the file "Main.ljos":
      """ljos
      Item {
        id: root
        objectName: "root"
        property int shown: 0
        Worker { id: worker; module: "./picky.lts"; onMessage: (n) => root.shown = n }
        function send(n: number) { worker.postMessage(n) }
      }
      """
    When "Main.ljos" is loaded
    And the method "send" of "root" is called with -1
    And the method "send" of "root" is called with 5
    And 300 milliseconds pass
    Then the log has a warning matching "picky\.lts:2: Error: no negative numbers"
    And the property "shown" of "root" is 5
    And the application has no fault

  Scenario: A module named at run time was not compiled with the file, and the Worker says so
    Given the file "Main.ljos":
      """ljos
      Item {
        id: root
        objectName: "root"
        property string failed: worker.error
        Worker { id: worker }
        function send(n: number) {
          worker.module = "./sort.lts"
          worker.postMessage(n)
        }
      }
      """
    When "Main.ljos" is loaded
    And the method "send" of "root" is called with 4
    And 300 milliseconds pass
    Then the log has a warning matching "sort\.lts: the module was not compiled with the file"
    And the property "failed" of "root" is not ""

  Scenario: A terminated Worker drops what it is sent after
    Given the file "Main.ljos":
      """ljos
      Item {
        id: root
        objectName: "root"
        property int handled: 0
        property bool up: sorter.ready
        property string failed: sorter.error
        Worker {
          id: sorter
          module: "./sort.lts"
          onMessage: (reply) => root.handled = reply.handled
        }
        function sort(items: number[]) { sorter.postMessage({ items }) }
        function stop() { sorter.terminate() }
      }
      """
    When "Main.ljos" is loaded
    And the method "sort" of "root" is called with [2, 1]
    And 300 milliseconds pass
    Then the property "handled" of "root" is 1
    And the property "up" of "root" is true
    When the method "stop" of "root" is called
    And the method "sort" of "root" is called with [4, 3]
    And 300 milliseconds pass
    Then the property "handled" of "root" is 1
    And the property "up" of "root" is false
    And the property "failed" of "root" is "the worker was terminated"

  Scenario: A terminated Worker answers nothing more, not even what it was working on
    Given the file "busy.lts":
      """ts
      export function onMessage(n: number): number {
        let spins = 0
        while (spins < 3_000_000) { spins += 1 }
        return n
      }
      """
    And the file "Main.ljos":
      """ljos
      Item {
        id: root
        objectName: "root"
        property int answered: 0
        Worker { id: worker; module: "./busy.lts"; onMessage: (n) => root.answered = n }
        function sendThenStop(n: number) {
          worker.postMessage(n)
          worker.terminate()
        }
      }
      """
    When "Main.ljos" is loaded
    And the method "sendThenStop" of "root" is called with 7
    And 400 milliseconds pass
    Then the property "answered" of "root" is 0
    And the application has no fault

  Scenario: A Worker whose module changes answers from the new module
    Given the file "hello.lts":
      """ts
      export function onMessage(name: string): string { return `hello ${name}` }
      """
    And the file "bye.lts":
      """ts
      export function onMessage(name: string): string { return `bye ${name}` }
      """
    And the file "Main.ljos":
      """ljos
      Item {
        id: root
        objectName: "root"
        property string seen: ""
        Worker { module: "./bye.lts" }
        Worker { id: worker; module: "./hello.lts"; onMessage: (text) => root.seen += `${text};` }
        function send(name: string) { worker.postMessage(name) }
        function leave() { worker.module = "./bye.lts" }
      }
      """
    When "Main.ljos" is loaded
    And the method "send" of "root" is called with "a"
    And 300 milliseconds pass
    And the method "leave" of "root" is called
    And the method "send" of "root" is called with "b"
    And 300 milliseconds pass
    Then the property "seen" of "root" is "hello a;bye b;"

  Scenario: A list property reaches the module as the array it is typed as
    Given the file "Main.ljos":
      """ljos
      Item {
        id: root
        objectName: "root"
        property list<int> values: [3, 1, 2]
        property string shown: ""
        Worker {
          id: sorter
          module: "./sort.lts"
          onMessage: (reply) => root.shown = reply.sorted.join(",")
        }
        function sortValues() { sorter.postMessage({ items: root.values }) }
      }
      """
    When "Main.ljos" is loaded
    And the method "sortValues" of "root" is called
    And 300 milliseconds pass
    Then the property "shown" of "root" is "1,2,3"

  Scenario: Records a script puts in a list property reach the module as records
    Given the file "rows.ts":
      """ts
      export interface Row { readonly name: string }
      """
    And the file "names.lts":
      """ts
      export type Row = { readonly name: string }
      export function onMessage(rows: readonly Row[]): string {
        return rows.map((row) => row.name).join(",")
      }
      """
    And the file "Main.ljos":
      """ljos
      import "rows.ts" as Rows
      Item {
        id: root
        objectName: "root"
        property list<Rows.Row> rows: []
        property string shown: ""
        Worker { id: namer; module: "./names.lts"; onMessage: (names) => root.shown = names }
        function send() {
          root.rows = [{ name: "b" }, { name: "a" }]
          namer.postMessage(root.rows)
        }
      }
      """
    When "Main.ljos" is loaded
    And the method "send" of "root" is called
    And 300 milliseconds pass
    Then the property "shown" of "root" is "b,a"

  Scenario: A Worker that is a component's root runs the module its own file ships
    Given the file "join.lts":
      """ts
      export type Joined = { readonly sorted: readonly number[] }
      export function onMessage(items: readonly number[]): Joined {
        return { sorted: [...items].sort((a, b) => a - b) }
      }
      """
    And the file "Sorter.ljos":
      """ljos
      Worker { module: "./join.lts" }
      """
    And the file "Main.ljos":
      """ljos
      Item {
        id: root
        objectName: "root"
        property string shown: ""
        Sorter { id: sorter; onMessage: (reply) => root.shown = reply.sorted.join(",") }
        function sort() { sorter.postMessage([2, 1]) }
      }
      """
    When "Main.ljos" is loaded
    And the method "sort" of "root" is called
    And 300 milliseconds pass
    Then the property "shown" of "root" is "1,2"
    And the application has no fault

  Rule: The checker types both directions from the module

    Background:
      Given the file "tsconfig.json":
        """json
        { "extends": "./.ljos/tsconfig.base.json" }
        """

    Scenario: What the file sends and what it reads are checked against the module's types
      Given the file "Main.ljos":
        """ljos
        Item {
          property string shown: ""
          Worker {
            id: sorter
            module: "./sort.lts"
            onMessage: (reply) => shown = reply.total
          }
          function sort() { sorter.postMessage({ items: ["b", "a"] }) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:6:49: error: `total` has no type: `{ readonly sorted: readonly number[]; readonly handled: number }` has no member of that name [ts-no-any]
        Main.ljos:8:58: error: `message.items[0]` is a number; this gives it a string [ts-assign-type]
        Main.ljos:8:63: error: `message.items[1]` is a number; this gives it a string [ts-assign-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    Scenario: A module whose messages cannot be copied is an error
      Given the file "callback.lts":
        """ts
        export type Request = { readonly then: () => void }
        export function onMessage(message: Request): void { message.then() }
        """
      And the file "Main.ljos":
        """ljos
        Worker { module: "./callback.lts" }
        """
      When the files are checked
      Then the check reports:
        """
        callback.lts:2:44: error: a worker's message is copied, and `Request.then` is a function, which is not [worker-message]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A Map in a message is an error, since it comes out empty
      Given the file "counts.lts":
        """ts
        export type Request = { readonly counts: Map<string, number> }
        export function onMessage(message: Request): number { return 0 }
        """
      And the file "Main.ljos":
        """ljos
        Worker { module: "./counts.lts" }
        """
      When the files are checked
      Then the check reports:
        """
        counts.lts:2:44: error: a worker's message is copied, and `Request.counts` is a Map, which is not [worker-message]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: The module is a relative path written in place
      Given the file "Main.ljos":
        """ljos
        Object {
          property string which: "./sort.lts"
          property Worker worker: Worker { module: which }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:3:52: error: a Worker's `module` is a relative path written in place, so the checker can read it: `module: "./work.lts"` [worker-module]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A component built on Worker is given its module in its own file
      Given the file "sort.lts":
        """ts
        export function onMessage(items: readonly number[]): string {
          return [...items].sort((a, b) => a - b).join(",")
        }
        """
      And the file "Sorter.ljos":
        """ljos
        Worker { module: "./sort.lts" }
        """
      And the file "Main.ljos":
        """ljos
        Sorter { module: "./sort.lts" }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:1:26: error: `Sorter` is built on Worker, and its module is read and shipped only where the object is written `Worker`: bind `module` in `Sorter`'s own file, or write `Worker { module: "./sort.lts" }` here [worker-module]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A component whose root is a Worker carries its module's types to the file that uses it
      Given the file "parts/sort.lts":
        """ts
        export type Request = { readonly items: readonly number[] }
        export type Reply = { readonly sorted: readonly number[] }
        export function onMessage(message: Request): Reply {
          return { sorted: [...message.items].sort((a, b) => a - b) }
        }
        """
      And the file "parts/Sorter.ljos":
        """ljos
        Worker { module: "./sort.lts" }
        """
      And the file "Main.ljos":
        """ljos
        import "parts"
        Item {
          property string shown: ""
          property Sorter spare: Sorter { }
          Sorter { id: sorter; onMessage: (reply) => shown = reply.total }
          function sort() { sorter.postMessage({ items: ["b", "a"] }) }
          function sortSpare() { spare.postMessage({ items: [true] }) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:5:68: error: `total` has no type: `{ readonly sorted: readonly number[] }` has no member of that name [ts-no-any]
        Main.ljos:6:58: error: `message.items[0]` is a number; this gives it a string [ts-assign-type]
        Main.ljos:6:63: error: `message.items[1]` is a number; this gives it a string [ts-assign-type]
        Main.ljos:7:62: error: `message.items[0]` is a number; this gives it a boolean [ts-assign-type]
        4 files, 4 errors, 0 warnings
        ljos: 4 errors
        """

    Scenario: An onMessage that declares no parameter is sent anything that can be copied
      Given the file "tick.lts":
        """ts
        export function onMessage(): number { return 1 }
        """
      And the file "Main.ljos":
        """ljos
        Item {
          Worker { id: worker; module: "./tick.lts" }
          function send() { worker.postMessage({ any: "thing" }) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        3 files, 0 errors, 0 warnings
        """

    Scenario: A worker module has no QML objects and no `Qt` global
      Given the file "reach.lts":
        """ts
        export function onMessage(n: number): number {
          return Qt.point(n, n).x
        }
        """
      And the file "Main.ljos":
        """ljos
        Worker { module: "./reach.lts" }
        """
      When the files are checked
      Then the check reports:
        """
        reach.lts:2:18: error: a worker module runs on a thread of its own, without `Qt` or QML objects; pass what it needs in the message [worker-scope]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A worker module has no `fetch` and no `@ljos/core`
      Given the file "web.lts":
        """ts
        import { t } from "@ljos/core"
        export async function onMessage(url: string): Promise<string> {
          const response = await fetch(url)
          return t`got ${response.status}`
        }
        """
      And the file "Main.ljos":
        """ljos
        Worker { module: "./web.lts" }
        """
      When the files are checked
      Then the check reports:
        """
        web.lts:1:9: error: a worker module runs on a thread of its own, without what `@ljos/core` gives; pass what it needs in the message [worker-scope]
        web.lts:3:34: error: a worker module runs on a thread of its own, without `fetch`; fetch on the file's thread and pass what it gives in the message [worker-scope]
        3 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A worker module imports no JavaScript file
      Given the file "old.js":
        """js
        export function twice(n) { return n * 2 }
        """
      And the file "old.d.ts":
        """ts
        export declare function twice(n: number): number
        """
      And the file "twice.lts":
        """ts
        import { twice } from "./old.js"
        export function onMessage(n: number): number { return n }
        """
      And the file "Main.ljos":
        """ljos
        Worker { module: "./twice.lts" }
        """
      When the files are checked
      Then the check reports:
        """
        twice.lts:1:31: error: a worker module imports only `.lts` and `.ts` modules, and "./old.js" is JavaScript: write it as a module beside this one [worker-scope]
        4 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A Worker in a file of Qt's JavaScript is checked all the same
      Given the file "Main.ljos":
        """ljos
        pragma Scripts: JavaScript
        Worker { module: "./missing.lts" }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:2:26: error: there is no module at "./missing.lts" for the Worker to run [worker-module]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A module without onMessage is an error
      Given the file "empty.lts":
        """ts
        export const nothing: number = 0
        """
      And the file "Main.ljos":
        """ljos
        Worker { module: "./empty.lts" }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:1:26: error: "./empty.lts" exports no `onMessage(message)` for a Worker to call [worker-module]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A worker module re-exports no value from a JavaScript file
      Given the file "old.js":
        """js
        export function twice(n) { return n * 2 }
        """
      And the file "old.d.ts":
        """ts
        export declare function twice(n: number): number
        """
      And the file "twice.lts":
        """ts
        export { twice } from "./old.js"
        export function onMessage(n: number): number { return n }
        """
      And the file "Main.ljos":
        """ljos
        Worker { module: "./twice.lts" }
        """
      When the files are checked
      Then the check reports:
        """
        twice.lts:1:31: error: a worker module imports only `.lts` and `.ts` modules, and "./old.js" is JavaScript: write it as a module beside this one [worker-scope]
        4 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: onMessage writes its return type, which types the Worker's message
      Given the file "work.ts":
        """ts
        export function onMessage(n: number) { return () => n }
        """
      And the file "Main.ljos":
        """ljos
        Worker { module: "./work.ts" }
        """
      When the files are checked
      Then the check reports:
        """
        work.ts:1:25: error: a Worker's `message` is typed by what `onMessage` returns: write its return type, `onMessage(message: In): Out` [worker-message]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: An onMessage bound to a const is typed by the const's type, or by what its function returns
      Given the file "typed.ts":
        """ts
        export const onMessage: (n: number) => { readonly doubled: number } = (n) => ({ doubled: n * 2 })
        """
      And the file "arrow.ts":
        """ts
        export const onMessage = (n: number) => ({ halved: n / 2 })
        """
      And the file "Main.ljos" without its indentation:
        """ljos
        Item {
          property string shown: ""
          Worker { module: "./typed.ts"; onMessage: (reply) => shown = reply.total }
          Worker { module: "./arrow.ts"; onMessage: (reply) => shown = reply.total }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:3:70: error: `total` has no type: `{ readonly doubled: number }` has no member of that name [ts-no-any]
        Main.ljos:4:70: error: `total` has no type: `{ halved: number }` has no member of that name [ts-no-any]
        4 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: onMessage is called with the message alone, so a parameter after it is optional
      Given the file "scale.lts":
        """ts
        export type Options = { readonly factor: number }
        export function onMessage(n: number, options: Options): number { return n * options.factor }
        """
      And the file "Main.ljos":
        """ljos
        Worker { module: "./scale.lts" }
        """
      When the files are checked
      Then the check reports:
        """
        scale.lts:2:25: error: a Worker calls `onMessage` with the message alone, and `options` is a parameter it needs after it: make it optional, or send it in the message [worker-message]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A Promise in what onMessage returns is settled before it is posted
      Given the file "maybe.lts":
        """ts
        async function later(n: number): Promise<number> { return n }
        export function onMessage(n: number): number | Promise<number> {
          return n > 0 ? n : later(0)
        }
        """
      And the file "Main.ljos":
        """ljos
        Item {
          property real shown: 0
          Worker { module: "./maybe.lts"; onMessage: (reply) => shown = reply }
        }
        """
      When the files are checked
      Then the check reports:
        """
        3 files, 0 errors, 0 warnings
        """

    Scenario: What the file sends is copied as it is, even to a module that takes anything
      Given the file "any.lts":
        """ts
        export function onMessage(message: unknown): string { return typeof message }
        """
      And the file "Main.ljos":
        """ljos
        Item {
          Worker { id: worker; module: "./any.lts" }
          function send() { worker.postMessage(() => 1) }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:3:48: error: a worker's message is copied, and `() => 1` is a function, which is not [worker-message]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A worker module posts by calling postMessage by its name
      Given the file "progress.lts":
        """ts
        const send = postMessage
        export function onMessage(n: number): number {
          send("half")
          return n
        }
        """
      And the file "Main.ljos":
        """ljos
        Worker { module: "./progress.lts" }
        """
      When the files are checked
      Then the check reports:
        """
        progress.lts:1:22: error: a worker module calls `postMessage(value)` by its name, so the Worker's `message` is typed by what it posts [worker-message]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A Worker's module changes to one the file ships, of the same types
      Given the file "hello.lts":
        """ts
        export function onMessage(name: string): string { return `hello ${name}` }
        """
      And the file "count.lts":
        """ts
        export function onMessage(text: string): number { return text.length }
        """
      And the file "Main.ljos":
        """ljos
        Item {
          Worker { module: "./count.lts" }
          Worker { id: worker; module: "./hello.lts" }
          function count() { worker.module = "./count.lts" }
          function leave() { worker.module = "./gone.lts" }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:4:46: error: a Worker keeps the types of "./hello.lts", which takes a string and posts a string, and "./count.lts" takes a string and posts a number [worker-module]
        Main.ljos:5:46: error: "./gone.lts" is not a module the file ships: a Worker changes `module` to one another Worker of the file names, `Worker { module: "./gone.lts" }` [worker-module]
        4 files, 2 errors, 0 warnings
        ljos: 2 errors
        """
