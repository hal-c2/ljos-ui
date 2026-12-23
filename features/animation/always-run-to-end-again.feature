# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-animation.html#alwaysRunToEnd-prop
#   https://doc.qt.io/qt-6/qml-qtquick-animation.html#restart-method
#   hal-c2/ljos-ui#1583 (start and restart while an alwaysRunToEnd run goes out)
#   hal-c2/ljos-ui#1615 (started again from its own running handler or script)
# Verified on Qt 6.12.1 (qml6, offscreen), but for the scenarios tagged @ljos-only: qml6's
# clock under the runner does not stop at an exact instant, so a value on its way is not told there.

@qt-parity
Feature: Starting an animation again while it runs to its end
  With alwaysRunToEnd, stop() lets the run go on to the end of the loop it
  is in. Starting the animation again while it does, or restarting it,
  begins a run of one loop again; a run of more goes on where it is, with
  all its loops counted again from the one it is in. Either way it reports
  one start and one end, and running turns off before stopped. So it does
  when the start comes from the animation's own running handler, or from
  a script it runs itself.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property string log; property bool again; property bool againScript
        Rectangle { id: box; objectName: "box" }
        NumberAnimation {
          objectName: "through"; alwaysRunToEnd: true; target: box; property: "width"
          from: 0; to: 100; duration: 200; onStopped: log += "stopped "; onFinished: log += "finished "
        }
        NumberAnimation {
          objectName: "throughTwice"; alwaysRunToEnd: true; target: box; property: "z"; from: 0; to: 100; duration: 200; loops: 2
          onStarted: log += "started "; onStopped: log += "stopped "; onFinished: log += "finished "
          onRunningChanged: log += running ? "on " : "off "
        }
        NumberAnimation {
          id: back; objectName: "back"; alwaysRunToEnd: true; target: box; property: "x"; from: 0; to: 100; duration: 200; loops: 2
          onRunningChanged: if (!running && root.again) { root.again = false; back.start() }
        }
        SequentialAnimation {
          id: scripted; objectName: "scripted"; alwaysRunToEnd: true; loops: 2
          PauseAnimation { duration: 100 }
          ScriptAction { script: if (root.againScript) { root.againScript = false; scripted.start() } }
          PauseAnimation { duration: 100 }
        }
      }
      """

  # restart() is documented as stop() then start(); under alwaysRunToEnd
  # stop() lets the run go on, so whether start() then begins again from
  # `from` or joins the run under way is measured, not read. Measured: a
  # run of one loop begins again; one of more goes on where it is, with
  # all its loops again counted from the one it is in.
  @ljos-only
  Scenario: With alwaysRunToEnd, restart() begins again from the start
    When the method "start" of "through" is called
    And 100 milliseconds pass
    And the method "restart" of "through" is called
    And 50 milliseconds pass
    Then the property "width" of "box" is at most 50

  Scenario: With alwaysRunToEnd, restart() runs its whole duration again
    When the method "start" of "through" is called
    And 100 milliseconds pass
    And the method "restart" of "through" is called
    And 150 milliseconds pass
    Then the property "running" of "through" is true
    And the property "log" of "root" is ""

  Scenario: With alwaysRunToEnd, an animation started again while it runs out keeps all its loops
    When the method "start" of "throughTwice" is called
    And 100 milliseconds pass
    And the method "stop" of "throughTwice" is called
    And the method "start" of "throughTwice" is called
    And 200 milliseconds pass
    Then the property "running" of "throughTwice" is true
    And the property "log" of "root" is "started on off on "

  @ljos-only
  Scenario: With alwaysRunToEnd, an animation of more loops started again goes on where it is
    When the method "start" of "throughTwice" is called
    And 100 milliseconds pass
    And the method "stop" of "throughTwice" is called
    And the method "start" of "throughTwice" is called
    And 150 milliseconds pass
    Then the property "z" of "box" is at most 50

  Scenario: With alwaysRunToEnd, an animation started again in its last loop has all its loops from there
    When the method "start" of "throughTwice" is called
    And 300 milliseconds pass
    And the method "stop" of "throughTwice" is called
    And the method "start" of "throughTwice" is called
    And 200 milliseconds pass
    Then the property "running" of "throughTwice" is true

  @ljos-only
  Scenario: With alwaysRunToEnd, an animation started again in its last loop goes on where it is
    When the method "start" of "throughTwice" is called
    And 300 milliseconds pass
    And the method "stop" of "throughTwice" is called
    And the method "start" of "throughTwice" is called
    And 200 milliseconds pass
    Then the property "z" of "box" is at least 25

  Scenario: With alwaysRunToEnd, an animation started again twice in one loop keeps the loops it was given
    When the method "start" of "throughTwice" is called
    And 300 milliseconds pass
    And the method "stop" of "throughTwice" is called
    And the method "start" of "throughTwice" is called
    And the method "stop" of "throughTwice" is called
    And the method "start" of "throughTwice" is called
    And 400 milliseconds pass
    Then the property "running" of "throughTwice" is false
    And the property "log" of "root" is "started on off on off on off stopped finished "

  Scenario: With alwaysRunToEnd, an animation started again reports one start and one end
    When the method "start" of "throughTwice" is called
    And 100 milliseconds pass
    And the method "stop" of "throughTwice" is called
    And the method "start" of "throughTwice" is called
    And 1 second passes
    Then the property "z" of "box" is 100
    And the property "log" of "root" is "started on off on off stopped finished "

  Scenario: An animation that always runs to its end shows running off before stopped
    When the method "start" of "throughTwice" is called
    And 1 second passes
    Then the property "log" of "root" is "started on off stopped finished "

  Scenario: With alwaysRunToEnd, an animation its running handler starts again keeps all its loops
    When the method "start" of "back" is called
    And 300 milliseconds pass
    And the property "again" of "root" is set to true
    And the method "stop" of "back" is called
    And 200 milliseconds pass
    Then the property "again" of "root" is false
    And the property "running" of "back" is true

  Scenario: With alwaysRunToEnd, an animation its own script starts again keeps all its loops
    When the method "start" of "scripted" is called
    And 250 milliseconds pass
    And the property "againScript" of "root" is set to true
    And the method "stop" of "scripted" is called
    And 200 milliseconds pass
    Then the property "againScript" of "root" is false
    And the property "running" of "scripted" is true
