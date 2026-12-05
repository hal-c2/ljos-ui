# Sources:
#   docs/ARCHITECTURE.md §3.2 (threads), §19.4 (the inspector)
#   docs/ARCHITECTURE.md principle 7 (bounded messages)
#   https://www.erlang.org/doc/apps/observer/observer_ug.html (Processes: message queue length, heap, reductions)
#   https://github.com/hal-c2/ljos-ui/issues/990 (WorkerScript: isolated script runtimes)
# The inspector is a Ljós extension: Qt has nothing to compare it with.

@ljos-only @headless
Feature: Workers in the inspector
  As Erlang's observer lists each process with its message queue, heap and
  reductions, `app_processes` lists each worker: the object that owns it and
  where that is written, its script, whether it is waiting or running, its
  inbox (how deep, how many it holds, how many were sent, refused and
  handled), its heap as measured after its last message, how many messages
  woke it, and its faults. Each worker's inbox is a mailbox of its own,
  named after its owner and its script, and its thread is a thread of the
  role `worker` that names the worker. While script is recorded, each
  worker's handlers are timed on its own thread and listed apart from the
  hints, since what they cost holds up the worker and not the frame.

  Background:
    Given the file "keep.js":
      """js
      const kept = []
      WorkerScript.onMessage = function (message) {
          if (message === "wait") { const end = Date.now() + 500; while (Date.now() < end) { } }
          if (message === "keep") kept.push(new ArrayBuffer(4194304))
          WorkerScript.sendMessage(kept.length)
      }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property int answered: 0
          property var worker: WorkerScript {
              id: keeper
              source: "keep.js"
              onMessage: root.answered += 1
          }
          function send(message, times) { for (let i = 0; i < times; i++) keeper.sendMessage(message) }
      }
      """
    And the inspector is connected

  Scenario: A worker is listed with its owner, its script and its inbox
    When 300 milliseconds pass
    And the method "send" of "root" is called with "hello", 3
    And 300 milliseconds pass
    And the agent calls the tool "app_processes" with:
      """json
      {"kind": "worker"}
      """
    Then the answer's "/processes" has 1 entries
    And the answer's "/processes/0/name" is "WorkerScript#keeper"
    And the answer's "/processes/0/locator" is "id=keeper"
    And the answer's "/processes/0/at" matches "Scenario\.qml:6:[0-9]+$"
    And the answer's "/processes/0/source" matches "keep\.js$"
    And the answer's "/processes/0/state" is "waiting"
    And the answer's "/processes/0/inbox/capacity" is 256
    And the answer's "/processes/0/inbox/depth" is 0
    And the answer's "/processes/0/inbox/sent" is 3
    And the answer's "/processes/0/inbox/drained" is 3
    And the answer's "/processes/0/inbox/refused" is 0
    And the answer's "/processes/0/wakes" is at least 1
    And the answer's "/processes/0/faults" is 0

  Scenario: A busy worker shows what waits in its inbox
    When 300 milliseconds pass
    And the method "send" of "root" is called with "wait", 1
    And 100 milliseconds pass
    And the method "send" of "root" is called with "hello", 10
    And the agent calls the tool "app_processes" with:
      """json
      {"kind": "worker"}
      """
    Then the answer's "/processes/0/state" is "running"
    And the answer's "/processes/0/inbox/depth" is 10
    And the answer's "/processes/0/inbox/sent" is 11

  Scenario: What a full inbox refused is counted
    When 300 milliseconds pass
    And the method "send" of "root" is called with "wait", 1
    And 100 milliseconds pass
    And the method "send" of "root" is called with "hello", 300
    And the agent calls the tool "app_processes" with:
      """json
      {"kind": "worker"}
      """
    Then the answer's "/processes/0/inbox/depth" is 256
    And the answer's "/processes/0/inbox/refused" is 44

  Scenario: The heap is measured after each message
    When 300 milliseconds pass
    And the method "send" of "root" is called with "keep", 2
    And 300 milliseconds pass
    And the agent calls the tool "app_processes" with:
      """json
      {"kind": "worker"}
      """
    Then the answer's "/processes/0/heap_bytes" is at least 8388608

  Scenario: Each worker's inbox is a mailbox of its own
    When 300 milliseconds pass
    And the agent calls the tool "app_processes" with:
      """json
      {"kind": "mailbox", "mailbox": "WorkerScript#keeper (keep.js)"}
      """
    Then the answer's "/mailboxes" has 1 entries
    And the answer's "/mailboxes/0/capacity" is 256

  Scenario: A worker's thread is a thread of the role worker
    When 300 milliseconds pass
    And the agent calls the tool "app_processes" with:
      """json
      {"kind": "thread"}
      """
    Then the answer's text matches "^thread ljos-worker-[0-9]+ \[worker\] WorkerScript#keeper "

  Scenario: A worker's script time is listed apart from the hints
    When 300 milliseconds pass
    And the agent calls the tool "app_frames" with:
      """json
      {"script": true, "record": true}
      """
    And the method "send" of "root" is called with "wait", 1
    And 700 milliseconds pass
    And the agent calls the tool "app_frames" with:
      """json
      {"script": true}
      """
    Then the answer's "/workers" has 1 entries
    And the answer's "/workers/0/name" is "WorkerScript#keeper"
    And the answer's "/workers/0/script_runs" is 1
    And the answer's "/workers/0/longest_script_us" is at least 500000
    And the answer's "/workers/0/late" is true
    And the answer's text contains "WorkerScript#keeper"
