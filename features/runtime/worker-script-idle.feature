# Sources:
#   docs/ARCHITECTURE.md (principle 6: 0 % CPU when idle)
#   docs/ARCHITECTURE.md §3.2 (threads)
#   https://github.com/hal-c2/ljos-ui/issues/990 (WorkerScript: isolated script runtimes)
#   https://github.com/hal-c2/ljos-ui/issues/1505 (a registry's ping is the accessibility adapter's)

# The oracle's threads cannot be read. When a worker's thread wakes is Ljós's own.
@ljos-only @desktop
Feature: A worker with nothing to do does not wake
  A worker's thread sleeps until a message comes or it is told to stop.
  Nothing on it runs on a timer: the jobs of its script's promises run right
  after the message that made them, and its heap is measured and collected
  between messages, not on a clock. A screen reader's registry may ping the
  application meanwhile; the accessibility adapter answers on its own
  thread (features/tooling/desktop-wake-causes.feature), which wakes no
  worker.

  Background:
    Given the file "echo.js":
      """js
      const kept = []
      WorkerScript.onMessage = function (message) {
          kept.push({ message: message })
          new Promise(function () { })
          Promise.resolve(message).then(function (m) { WorkerScript.sendMessage(m) })
      }
      """
    And the QML:
      """qml
      import QtQuick
      Rectangle {
          id: root
          objectName: "root"
          width: 200; height: 100; color: "white"
          property int answered: 0
          property var worker: WorkerScript {
              id: script
              source: "echo.js"
              onMessage: root.answered += 1
          }
          function burst(n) { for (let i = 0; i < n; i++) script.sendMessage(i) }
      }
      """

  Scenario: A worker that was never sent anything stays asleep
    When 1000 milliseconds pass
    And the wakes of the application's threads are counted
    And 2000 milliseconds pass
    Then no thread but the window's woke since they were counted
    And the window's thread woke at most 0 times since the wakes were counted

  # A promise that never settles is not work waiting: the worker sleeps all the same.
  Scenario: A worker that has answered everything goes back to sleep
    When 1000 milliseconds pass
    And the method "burst" of "root" is called with 200
    Then the property "answered" of "root" becomes 200 within 5000 milliseconds
    When the wakes of the application's threads are counted
    And 2000 milliseconds pass
    Then no thread but the window's woke since they were counted
    And the window's thread woke at most 0 times since the wakes were counted
