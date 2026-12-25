# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html#exit-method
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html#quit-method
#   https://doc.qt.io/qt-6/qcoreapplication.html#exit
# https://github.com/hal-c2/ljos-ui/issues/1704
# `ljos run` is a Ljós tool, so Ljós alone runs these. Every status below is
# what qml6 of Qt 6.12.1 ends with for the same file, but for the `.ljos` one.

@ljos-only @headless @api-QtQml.Qt.exit
Feature: The status an application ends with
  The code a script gives `Qt.exit()` is the status of the process, so that
  what started the application can tell how it went. `Qt.quit()` is an exit
  with 0. The application still ends as it does when it quits: the script
  goes on to its end, and `Component.onDestruction` runs.

  Rule: The code reaches the process

    Scenario Outline: From <where>
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          <script>
          Component.onDestruction: console.log("taken down")
        }
        """
      When the author runs "ljos run Main.qml --headless"
      Then the command exits with status 3
      And the command's output mentions "taken down"

      Examples:
        | where                      | script                                                                                   |
        | the start                  | Component.onCompleted: Qt.exit(3)                                                        |
        | a timer                    | Timer { interval: 20; running: true; onTriggered: Qt.exit(3) }                           |
        | a call that waits its turn | Component.onCompleted: Qt.callLater(() => Qt.exit(3))                                    |
        | a promise                  | Component.onCompleted: Promise.resolve(3).then(code => Qt.exit(code))                    |
        | a component made later     | Component.onCompleted: Qt.createQmlObject("import QtQml; QtObject { Component.onCompleted: Qt.exit(3) }", this) |

    Scenario: An application of several windows ends with the code any of them gives
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          Window { visible: true }
          Window {
            visible: true
            Timer { interval: 20; running: true; onTriggered: Qt.exit(4) }
          }
        }
        """
      When the author runs "ljos run Main.qml --headless"
      Then the command exits with status 4

    Scenario: Quitting ends with 0
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { Component.onCompleted: Qt.quit() }
        """
      When the author runs "ljos run Main.qml --headless"
      Then the command exits with status 0

    # A run that watches its files ends the same way.
    Scenario: The code of an application whose files are watched
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { Timer { interval: 50; running: true; onTriggered: Qt.exit(5) } }
        """
      When the author runs "ljos run Main.qml --headless --watch"
      Then the command exits with status 5

    # The API of Ljós has it on `App`, where the code may be left out.
    Scenario Outline: App.<call> in a file of Ljós's API
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item { Component.onCompleted: App.<call> }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status <status>

      Examples:
        | call    | status |
        | exit(6) | 6      |
        | exit()  | 0      |
        | quit()  | 0      |

  Rule: The last request decides, until the application starts to end

    Scenario Outline: <calls>
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          Component.onCompleted: { <calls> }
        }
        """
      When the author runs "ljos run Main.qml --headless"
      Then the command exits with status <status>

      Examples:
        | calls                   | status |
        | Qt.exit(3); Qt.exit(4)  | 4      |
        | Qt.quit(); Qt.exit(5)   | 5      |
        | Qt.exit(5); Qt.quit()   | 0      |

    Scenario: A singleton hears of the end after the application
      Given the file "kept/qmldir":
        """
        singleton Kept Kept.qml
        """
      And the file "kept/Kept.qml":
        """qml
        pragma Singleton
        import QtQml
        QtObject {
          property string said: "up"
          Component.onDestruction: console.log(said + ", then the singleton")
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "kept"
        Item {
          Component.onCompleted: { Kept.said = "shown"; Qt.exit(3) }
          Component.onDestruction: Kept.said = "the root"
        }
        """
      When the author runs "ljos run Main.qml --headless"
      Then the command exits with status 3
      And the command's output mentions "the root, then the singleton"

    Scenario: What the application keeps while it is taken down is there the next time
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtCore
        Item {
          Settings { id: kept; location: Qt.resolvedUrl("app.conf"); property int runs: 0 }
          Component.onCompleted: Qt.exit(kept.runs)
          Component.onDestruction: kept.runs = kept.runs + 4
        }
        """
      When the author runs "ljos run Main.qml --headless"
      Then the command exits with status 0
      When the author runs "ljos run Main.qml --headless"
      Then the command exits with status 4

    Scenario: A code given while the application is taken down comes too late
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          Component.onCompleted: Qt.quit()
          Component.onDestruction: Qt.exit(7)
        }
        """
      When the author runs "ljos run Main.qml --headless"
      Then the command exits with status 0

  # A process of a desktop ends with a number from 0 to 255: the system keeps
  # the lowest eight bits of what it is given.
  Rule: The code is a whole number, of which the system keeps what it can

    Scenario Outline: Qt.exit(<code>) ends with <status>
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { Component.onCompleted: Qt.exit(<code>) }
        """
      When the author runs "ljos run Main.qml --headless"
      Then the command exits with status <status>

      Examples:
        | code      | status |
        | 255       | 255    |
        | -1        | 255    |
        | 264       | 8      |
        | 2.7       | 2      |
        | "12"      | 12     |
        | "x"       | 0      |
        | undefined | 0      |
