# Sources:
#   https://tc39.es/ecma262/#sec-meta-properties (import.meta)
#   https://tc39.es/ecma262/#sec-hostgetimportmetaproperties
#   https://tc39.es/ecma262/#sec-innermoduleevaluation (top-level await)
#   https://tc39.es/ecma262/#sec-for-in-and-for-of-statements (for await)
#   docs/DIALECT.md (§4.4: TypeScript modules)
# Qt was not compared: what a module may write is ECMAScript's, and TC39 is the oracle.

@ljos-only @headless
Feature: What only a module may write
  A module (`.mjs`, `.ts`, `.lts`) is ECMAScript module code, so it may
  write what only a module may: `import.meta`, the module's own object,
  and `await` at its top level, which makes everything that imports the
  module wait until it is done. A QML file that imports such a module
  reads what it exports once its top level has finished.

  Rule: `import.meta` is the module's own object

    Scenario Outline: `import.meta.url` is the address of the <kind> file
      Given the file "<file>":
        """
        export const here = import.meta.url
        """
      And the QML:
        """qml
        import QtQuick
        import "<file>" as Place
        Item {
          objectName: "root"
          property bool beside: Place.here.endsWith("/<file>")
        }
        """
      Then the property "beside" of "root" is true
      And the log has no warnings

      Examples:
        | kind       | file      |
        | JavaScript | place.mjs |
        | TypeScript | place.ts  |

    Scenario: `import.meta` is one object with no prototype
      Given the file "place.mjs":
        """js
        function meta() { return import.meta }
        export const same = meta() === import.meta
        export const bare = Object.getPrototypeOf(import.meta) === null
        """
      And the QML:
        """qml
        import QtQuick
        import "place.mjs" as Place
        Item {
          objectName: "root"
          property bool same: Place.same
          property bool bare: Place.bare
        }
        """
      Then the property "same" of "root" is true
      And the property "bare" of "root" is true
      And the log has no warnings

  Rule: A module that awaits at its top level is read once it is done

    Scenario Outline: A binding reads what a <kind> module awaited
      Given the file "<file>":
        """
        <line>
        """
      And the QML:
        """qml
        import QtQuick
        import "<file>" as Ready
        Item {
          objectName: "root"
          property int answer: Ready.answer
        }
        """
      Then the property "answer" of "root" is 42
      And the log has no warnings

      Examples:
        | kind       | file      | line                                                                                       |
        | JavaScript | ready.mjs | export const answer = await Promise.resolve(42)                                            |
        | TypeScript | ready.ts  | const later = async (): Promise<number> => 42; export const answer: number = await later() |

    Scenario: A module that imports one that awaits runs once it is done
      Given the file "ready.mjs":
        """js
        export const answer = await Promise.resolve(42)
        """
      And the file "twice.mjs":
        """js
        import { answer } from "./ready.mjs"
        export const doubled = answer * 2
        """
      And the QML:
        """qml
        import QtQuick
        import "twice.mjs" as Twice
        Item {
          objectName: "root"
          property int doubled: Twice.doubled
        }
        """
      Then the property "doubled" of "root" is 84
      And the log has no warnings

    Scenario: A script that imports a script waiting on a module runs once it is done
      Given the file "ready.mjs":
        """js
        export const answer = await Promise.resolve(42)
        """
      And the file "middle.js":
        """js
        .import "ready.mjs" as Ready
        var answer = Ready.answer
        """
      And the file "outer.js":
        """js
        .import "middle.js" as Middle
        var doubled = Middle.answer * 2
        """
      And the QML:
        """qml
        import QtQuick
        import "outer.js" as Outer
        Item {
          objectName: "root"
          property int doubled: Outer.doubled
        }
        """
      Then the property "doubled" of "root" is 84
      And the log has no warnings

    Scenario: A script whose top level throws once the module it waits on is done is told
      Given the file "ready.mjs":
        """js
        export const answer = await Promise.resolve(42)
        """
      And the file "middle.js":
        """js
        .import "ready.mjs" as Ready
        throw new Error("no middle " + Ready.answer)
        """
      And the file "outer.js":
        """js
        .import "middle.js" as Middle
        var ran = true
        """
      And the QML:
        """qml
        import QtQuick
        import "outer.js" as Outer
        Item {
          objectName: "root"
          property bool failed: Outer === undefined
        }
        """
      Then the property "failed" of "root" is true
      And the log has 1 warning matching "middle.js: Error: no middle 42"

    Scenario: A `for await` loop at the top level is awaited
      Given the file "sum.mjs":
        """js
        let total = 0
        for await (const n of [Promise.resolve(1), 2, Promise.resolve(3)]) {
          total = total + n
        }
        export const sum = total
        """
      And the QML:
        """qml
        import QtQuick
        import "sum.mjs" as Sum
        Item {
          objectName: "root"
          property int sum: Sum.sum
        }
        """
      Then the property "sum" of "root" is 6
      And the log has no warnings

    Scenario: A module whose top level throws after an await is told
      Given the file "broken.mjs":
        """js
        await Promise.resolve()
        throw new Error("no answer")
        export const answer = 1
        """
      And the QML:
        """qml
        import QtQuick
        import "broken.mjs" as Broken
        Item {
          objectName: "root"
          property bool failed: Broken === undefined
        }
        """
      Then the property "failed" of "root" is true
      And the log has 1 warning matching "broken.mjs: Error: no answer"

    Scenario: A module that imports one whose top level threw is not run
      Given the file "broken.mjs":
        """js
        await Promise.resolve()
        throw new Error("no answer")
        export const answer = 1
        """
      And the file "user.mjs":
        """js
        import "./broken.mjs"
        export const ran = true
        """
      And the QML:
        """qml
        import QtQuick
        import "user.mjs" as User
        Item {
          objectName: "root"
          property bool failed: User === undefined
        }
        """
      Then the property "failed" of "root" is true
      And the log has 1 warning matching "no answer"

    Scenario: A module whose top level throws what is not an error is told once
      Given the file "broken.mjs":
        """js
        await Promise.resolve()
        throw "no answer"
        export const answer = 1
        """
      And the file "one.mjs":
        """js
        import "./broken.mjs"
        export const ran = true
        """
      And the file "two.mjs":
        """js
        import "./broken.mjs"
        export const ran = true
        """
      And the QML:
        """qml
        import QtQuick
        import "one.mjs" as One
        import "two.mjs" as Two
        Item {
          objectName: "root"
          property bool failed: One === undefined && Two === undefined
        }
        """
      Then the property "failed" of "root" is true
      And the log has 1 warning matching "no answer"

  Rule: What reads a module before its top level is done

    Scenario: A handler that reads a module still running is told it has not finished
      Given the file "later.mjs":
        """js
        export const answer = await new Promise(() => {})
        """
      And the QML:
        """qml
        import QtQuick
        import "later.mjs" as Later
        Item {
          objectName: "root"
          property bool told: false
          Component.onCompleted: {
            try {
              Later.answer
            } catch (e) {
              told = e instanceof ReferenceError
                && e.message.includes("later.mjs")
                && e.message.endsWith(" has not finished its top level")
            }
          }
        }
        """
      Then the property "told" of "root" is true
