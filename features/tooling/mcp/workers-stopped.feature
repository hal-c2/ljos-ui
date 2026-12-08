# Sources:
#   docs/ARCHITECTURE.md §19.4 (the inspector)
#   docs/DIALECT.md §4.28 (Worker: terminate)
#   docs/script-cost.md (a worker's script time in the recording)
#   https://github.com/hal-c2/ljos-ui/issues/990 (WorkerScript: isolated script runtimes)
# The inspector is a Ljós extension: Qt has nothing to compare it with.

@ljos-only @headless
Feature: A worker stopped in the middle of a message keeps its time in the recording
  While script is recorded, a worker that is stopped keeps its row in
  `app_frames` until the recording ends. A message it was running when it
  was stopped is cut off and counted, read after its thread has ended, so
  a worker stopped in the first message it ran in the recording is listed
  with that message, not dropped as one that ran nothing.

  Scenario: A Worker terminated in its first recorded message keeps that message's time
    Given the file "spin.lts":
      """ts
      export function onMessage(n: number): number {
        postMessage(0)
        // Spins far longer than the scenario waits: the stop cuts it off.
        let spins = 0
        while (spins < 2_000_000_000) { spins += 1 }
        return n
      }
      """
    And the file "Main.ljos":
      """ljos
      Item {
        id: root
        objectName: "root"
        property bool running: false
        Worker { id: worker; module: "./spin.lts"; onMessage: (n) => root.running = true }
        function start() { worker.postMessage(1) }
        function stop() { worker.terminate() }
      }
      """
    When "Main.ljos" is loaded
    Given the inspector is connected
    When the agent calls the tool "app_frames" with:
      """json
      {"script": true, "record": true}
      """
    And the method "start" of "root" is called
    Then the property "running" of "root" becomes true within 3000 milliseconds
    When the method "stop" of "root" is called
    And the agent calls the tool "app_frames" with:
      """json
      {"script": true}
      """
    Then the answer's "/workers" has 1 entries
    And the answer's "/workers/0/script_runs" is 1
