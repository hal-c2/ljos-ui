# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-animation.html#alwaysRunToEnd-prop
#   https://doc.qt.io/qt-6/qml-qtquick-animation.html#restart-method
#   hal-c2/ljos-ui#1583 (start and restart while an alwaysRunToEnd run goes out)
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: Starting an animation again while it runs to its end
  With alwaysRunToEnd, stop() lets the run go on to the end of the loop it
  is in. Starting the animation again while it does, or restarting it,
  begins a run of one loop again; a run of more goes on where it is, with
  all its loops counted again from the one it is in. Either way it reports
  one start and one end, and running turns off before stopped.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property string log
        Rectangle { id: box; objectName: "box" }
        NumberAnimation {
          objectName: "through"; alwaysRunToEnd: true; target: box; property: "width"
          from: 0; to: 100; duration: 200; onStopped: log += "stopped "; onFinished: log += "finished "
        }
        NumberAnimation {
          objectName: "throughTwice"; alwaysRunToEnd: true; target: box; property: "z"
          from: 0; to: 100; duration: 200; loops: 2
          onStarted: log += "started "; onStopped: log += "stopped "; onFinished: log += "finished "
          onRunningChanged: log += running ? "on " : "off "
        }
      }
      """

  # restart() is documented as stop() then start(); under alwaysRunToEnd
  # stop() lets the run go on, so whether start() then begins again from
  # `from` or joins the run under way is measured, not read. Measured: a
  # run of one loop begins again; one of more goes on where it is, with
  # all its loops again counted from the one it is in.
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
    And the property "z" of "box" is at least 25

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
