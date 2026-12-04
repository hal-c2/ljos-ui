# Sources:
#   docs/ARCHITECTURE.md (principle 6: 0 % CPU when idle; §6 the event loop)
#   docs/DIALECT.md §4.19 (fetch of a file: URL)
#   https://tc39.es/ecma262/#sec-promise-jobs
#   https://github.com/hal-c2/ljos-ui/issues/889

# The oracle's event loop cannot be read: when a reply reaches script is Ljós's own.
@ljos-only @desktop
Feature: A finished reply reaches script without waiting for a frame
  A file read, a download or another of the platform's services answers
  on a thread of its own. The answer wakes the window's thread at once,
  and the script that waits for it goes on then, between frames: a
  frame is drawn only when what the script did changes what is shown,
  and at the display's pace. Many reads one after another take as long
  as the reads, not a frame each.

  # On the desktop surface: the passes are the shell's, paced by the
  # display, which the headless runner does not have.
  Scenario: Reads one after another finish between frames
    Given the application may read files under "docs"
    And the text file "docs/note.txt":
      """
      a line of text
      """
    And the QML:
      """ljos
      import Ljos.Ui; import Ljos.Core
      Rectangle {
        id: root; objectName: "root"
        width: 200; height: 100; color: "white"
        property int read: 0
        property bool done: false
        function start(): void {
          const load = async (): Promise<void> => {
            for (let i = 0; i < 300; i++) {
              const reply = await fetch(url("docs/note.txt"))
              const text = await reply.text()
              if (text.length > 0) root.read += 1
            }
            root.done = true
          }
          load()
        }
      }
      """
    When the window's passes are counted
    And the method "start" of "root" is called
    And 2 seconds pass
    Then the property "done" of "root" is true
    And the property "read" of "root" is 300
    And the window ran at most 60 passes since they were counted
