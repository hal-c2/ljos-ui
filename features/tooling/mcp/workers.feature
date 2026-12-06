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
          // Holds until it is stopped, once it has said so: what waits in
          // its inbox stays there while the inspector looks.
          if (message === "hold") { WorkerScript.sendMessage("holding"); for (;;) { } }
          if (message === "wait") { const end = Date.now() + 500; while (Date.now() < end) { } }
          if (message === "keep") kept.push(new ArrayBuffer(4194304))
          WorkerScript.sendMessage(kept.length)
      }
      """
    And the file "rest.js":
      """js
      WorkerScript.onMessage = function (message) { WorkerScript.sendMessage(message) }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property int answered: 0
          property int burst: 0
          property bool holding: false
          property var worker: WorkerScript {
              id: keeper
              source: "keep.js"
              onMessage: (answer) => {
                  if (answer === "holding") { root.holding = true; root.send("hello", root.burst) }
                  else root.answered += 1
              }
          }
          function send(message, times) { for (let i = 0; i < times; i++) keeper.sendMessage(message) }
          function hold(times) { burst = times; keeper.sendMessage("hold") }
          function swap(source) { keeper.source = source }
      }
      """
    And the inspector is connected

  Scenario: A worker is listed with its owner, its script and its inbox
    When 300 milliseconds pass
    And the method "send" of "root" is called with "hello", 3
    Then the property "answered" of "root" becomes 3 within 2000 milliseconds
    When the agent calls the tool "app_processes" until the answer's "/processes/0/state" is "waiting" within 2000 milliseconds, with:
      """json
      {"kind": "worker"}
      """
    Then the answer's "/processes" has 1 entries
    And the answer's "/processes/0/name" is "WorkerScript#keeper"
    And the answer's "/processes/0/locator" is "id=keeper"
    And the answer's "/processes/0/at" matches "Scenario\.qml:8:[0-9]+$"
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
    And the method "hold" of "root" is called with 10
    Then the property "holding" of "root" becomes true within 2000 milliseconds
    When the agent calls the tool "app_processes" with:
      """json
      {"kind": "worker"}
      """
    Then the answer's "/processes/0/state" is "running"
    And the answer's "/processes/0/inbox/depth" is 10
    And the answer's "/processes/0/inbox/sent" is 11

  Scenario: What a full inbox refused is counted
    When 300 milliseconds pass
    And the method "hold" of "root" is called with 300
    Then the property "holding" of "root" becomes true within 2000 milliseconds
    When the agent calls the tool "app_processes" with:
      """json
      {"kind": "worker"}
      """
    Then the answer's "/processes/0/inbox/depth" is 256
    And the answer's "/processes/0/inbox/refused" is 44

  Scenario: The heap is measured after each message
    When 300 milliseconds pass
    And the method "send" of "root" is called with "keep", 2
    Then the property "answered" of "root" becomes 2 within 2000 milliseconds
    When the agent calls the tool "app_processes" until the answer's "/processes/0/heap_bytes" is at least 8388608 within 2000 milliseconds, with:
      """json
      {"kind": "worker"}
      """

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
    And the agent calls the tool "app_frames" until the answer's "/workers/0/script_runs" is 1 within 3000 milliseconds, with:
      """json
      {"script": true}
      """
    Then the answer's "/workers" has 1 entries
    And the answer's "/workers/0/name" is "WorkerScript#keeper"
    And the answer's "/workers/0/script_runs" is 1
    # Date.now() counts whole milliseconds: the 500 ms loop can end up to one short.
    And the answer's "/workers/0/longest_script_us" is at least 499000
    And the answer's "/workers/0/late" is true
    And the answer's text contains "WorkerScript#keeper"

  # Off a recording the answer lists nothing: a worker keeps the counts of
  # the recording that ended, but they are not the answer's.
  Scenario: Off a recording no worker's script time is listed
    When 300 milliseconds pass
    And the agent calls the tool "app_frames" with:
      """json
      {"script": true, "record": true}
      """
    And the method "send" of "root" is called with "wait", 1
    And the agent calls the tool "app_frames" until the answer's "/workers/0/script_runs" is 1 within 3000 milliseconds, with:
      """json
      {"script": true}
      """
    And the agent calls the tool "app_frames" with:
      """json
      {"script": true, "record": false}
      """
    Then the answer's "/recording" is false
    And the answer's "/workers" has 0 entries

  # What a worker of an earlier source ran in the recording stays in it
  # after its thread ends, until the recording does.
  Scenario: A worker that ends keeps its script time in the recording
    When 300 milliseconds pass
    And the agent calls the tool "app_frames" with:
      """json
      {"script": true, "record": true}
      """
    And the method "send" of "root" is called with "wait", 1
    And the agent calls the tool "app_frames" until the answer's "/workers/0/script_runs" is 1 within 3000 milliseconds, with:
      """json
      {"script": true}
      """
    And the method "swap" of "root" is called with "rest.js"
    And the agent calls the tool "app_processes" until the answer's "/processes/0/generation" is 2 within 3000 milliseconds, with:
      """json
      {"kind": "worker"}
      """
    And the agent calls the tool "app_frames" with:
      """json
      {"script": true}
      """
    Then the answer's "/workers" has 1 entries
    And the answer's "/workers/0/source" matches "keep\.js$"
    And the answer's "/workers/0/script_runs" is 1
