# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-timer.html#interval-prop
#   https://doc.qt.io/qt-6/qml-qtqml-timer.html#restart-method
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A Timer of no interval
  A Timer with an interval of 0 triggers as soon as the work at hand is done. Its own handler may
  start it again each time: it then triggers once for each start, and whatever else is due comes in
  between.

  Rule: It triggers once for each start

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property string seen: ""
          property int again: 0
          property int ticks: 0
          function note(what) { seen += (seen && " ") + what }
          Timer {
            id: chain; interval: 0
            onTriggered: { note("chain" + ++again); if (again < 4) restart() }
          }
          Timer { id: other; interval: 0; onTriggered: note("other") }
          Timer { id: ticking; interval: 10; repeat: true; onTriggered: ticks++ }
          function one() { other.start(); note("said") }
          function both() { chain.start(); other.start() }
          function tick() { ticking.start(); chain.start() }
        }
        """

    Scenario: It triggers after the code that starts it
      When the method "one" of "root" is called
      And 30 milliseconds pass
      Then the property "seen" of "root" is "said other"

    Scenario: One its handler starts again lets the others trigger in between
      When the method "both" of "root" is called
      And 50 milliseconds pass
      Then the property "seen" of "root" is "chain1 other chain2 chain3 chain4"

    Scenario: A repeating timer goes on while one of no interval is started again
      When the method "tick" of "root" is called
      And 55 milliseconds pass
      Then the property "seen" of "root" is "chain1 chain2 chain3 chain4"
      And the property "ticks" of "root" is at least 4

  # Qt 6.11.2, though its documentation does not say so.
  Rule: There is no time between the runs of one that repeats, so there are none

    Scenario Outline: A repeating timer <how> never triggers, though it runs
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int ticks: 0
          property alias on: t.running
          Timer { id: t; interval: <from>; repeat: true; running: true; onTriggered: ticks++ }
          function change() { t.interval = <to>; ticks = 0 }
        }
        """
      When the method "change" of "root" is called
      And 100 milliseconds pass
      Then the property "ticks" of "root" is 0
      And the property "on" of "root" is true

      Examples:
        | how                          | from | to |
        | of no interval               | 0    | 0  |
        | whose interval is taken away | 200  | 0  |

    Scenario: A repeating timer that is given an interval triggers by it
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int ticks: 0
          property alias every: t.interval
          Timer { id: t; interval: 0; repeat: true; running: true; onTriggered: ticks++ }
        }
        """
      When 50 milliseconds pass
      Then the property "ticks" of "root" is 0
      When the property "every" of "root" is set to 20
      And 50 milliseconds pass
      Then the property "ticks" of "root" is 2

    Scenario: One that is told not to repeat triggers after all
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int ticks: 0
          property alias again: t.repeat
          property alias on: t.running
          Timer { id: t; interval: 0; repeat: true; running: true; onTriggered: ticks++ }
        }
        """
      When 50 milliseconds pass
      And the property "again" of "root" is set to false
      And 50 milliseconds pass
      Then the property "ticks" of "root" is 1
      And the property "on" of "root" is false

    Scenario: A repeating timer of no interval that triggers as it starts does so once
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int ticks: 0
          Timer { interval: 0; repeat: true; running: true; triggeredOnStart: true; onTriggered: ticks++ }
        }
        """
      When 100 milliseconds pass
      Then the property "ticks" of "root" is 1
