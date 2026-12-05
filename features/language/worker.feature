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
      import Ljos.Core
      import Ljos.Ui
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
      import Ljos.Core
      import Ljos.Ui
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
      import Ljos.Core
      import Ljos.Ui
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
      import Ljos.Core
      import Ljos.Ui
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
      import Ljos.Core
      import Ljos.Ui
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

  Rule: The checker types both directions from the module

    Scenario: What the file sends and what it reads are checked against the module's types
      Given the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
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
        Main.ljos:8:49: error: `total` has no type: an object has no member of that name [ts-no-any]
        Main.ljos:10:48: error: `message.items` is a readonly number[]; this gives it a string[] [ts-assign-type]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A module whose messages cannot be copied is an error
      Given the file "callback.lts":
        """ts
        export type Request = { readonly then: () => void }
        export function onMessage(message: Request): void { message.then() }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Core
        Worker { module: "./callback.lts" }
        """
      When the files are checked
      Then the check reports:
        """
        callback.lts:2:44: error: a worker's message is copied, and `Request.then` is a function, which is not [worker-message]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: The module is a relative path written in place
      Given the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        Item {
          id: root
          property string which: "./sort.lts"
          Worker { module: root.which }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:6:28: error: a Worker's `module` is a relative path written in place, so the checker can read it: `module: "./work.lts"` [worker-module]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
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
        import Ljos.Core
        Worker { module: "./reach.lts" }
        """
      When the files are checked
      Then the check reports:
        """
        reach.lts:2:18: error: a worker module runs on a thread of its own, without `Qt` or QML objects; pass what it needs in the message [worker-scope]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A module without onMessage is an error
      Given the file "empty.lts":
        """ts
        export const nothing: number = 0
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Core
        Worker { module: "./empty.lts" }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:2:26: error: "./empty.lts" exports no `onMessage(message)` for a Worker to call [worker-module]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """
