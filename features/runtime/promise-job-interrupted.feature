# Sources:
#   docs/ARCHITECTURE.md §9.2 (a hard limit on one run of JavaScript)
#   docs/ARCHITECTURE.md §9.3 (faults: JsInterrupted)
#   docs/DIALECT.md §4.19 (Task: onFailed)
#   https://tc39.es/ecma262/#sec-await
#   https://tc39.es/ecma262/#sec-promise-jobs

# Qt has no time limit on JavaScript: a promise job that never returns hangs the application.
@ljos-only
Feature: A promise job is held to the time limit on its own
  Each promise job, a `then` callback or the rest of an `async` function
  after an `await`, may take as long as one run of JavaScript. Jobs queued
  together are not cut off because the ones before them used the time:
  what is left runs next. A job that runs past the limit is interrupted,
  and the work it belongs to still ends: the promise of its `async`
  function, or the one its `then` gave, rejects with the interrupt, so
  what awaits it goes on.

  Background:
    Given JavaScript is timed by a clock on which native work a script asks for takes 0 seconds
    And one run of JavaScript may take 0.3 seconds

  Scenario: Jobs queued together that take longer than the limit between them all run
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int handled: 0
        property string said: "pending"
        // About 120 milliseconds of script each: two fit in the limit, three do not.
        function work() { let s = 0; for (let i = 0; i < 120000; i++) s += i; return s }
        Component.onCompleted: {
          const one = async () => { await null; work(); root.handled += 1 }
          const runs = []
          for (let i = 0; i < 8; i++) runs.push(one())
          Promise.all(runs).then(() => { root.said = `done ${root.handled}` })
        }
      }
      """
    When 1 second passes
    Then the property "said" of "root" is "done 8"
    And the log has no warning matching "interrupted"

  Scenario Outline: A job that never ends rejects the promise <of>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property string said: "pending"
        Component.onCompleted: <call>.then(() => { root.said = "resolved" },
          e => { root.said = `rejected: ${e.message}` })
      }
      """
    When 1 second passes
    Then the property "said" of "root" is "rejected: interrupted"
    And the log has a warning matching "interrupted"

    Examples:
      | of                    | call                                           |
      | of its async function | (async () => { await null; for (;;) {} })()    |
      | its then gave         | Promise.resolve().then(() => { for (;;) {} })  |

  Scenario: A Task whose run is interrupted fails
    Given the QML:
      """ljos
      import Ljos.Core
      import Ljos.Ui
      Item {
        id: root; objectName: "root"
        property string said: "pending"
        Task {
          id: load; objectName: "load"
          run: async (signal: AbortSignal): Promise<number> => { await Promise.resolve(); for (;;) {} }
          onDone: (n: number) => { root.said = "done" }
          onFailed: (e: unknown) => {
            root.said = typeof e === "object" && e !== null && "message" in e && typeof e.message === "string"
              ? `failed: ${e.message}` : "failed"
          }
        }
      }
      """
    When 1 second passes
    Then the property "said" of "root" is "failed: interrupted"
    And the log has a warning matching "interrupted"
