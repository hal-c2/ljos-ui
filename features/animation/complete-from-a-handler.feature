# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-animation.html#complete-method
#   https://doc.qt.io/qt-6/qml-qtquick-animation.html#restart-method
#   hal-c2/ljos-ui#1615 (a completion asked for by the run's own value
#   handler ended the run the handler started after it)
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: An animation completed by what it runs
  complete() ends the run it is called in, at the end value, also when a
  handler of the value the animation moves calls it, or a script of its
  own. It is over once it returns: a stop() after it does nothing more,
  and a start() or restart() after it begins a run of its own, which the
  completion of the first does not end.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property string asked; property string log
        function tell(anim) { const all = asked.split(" "); asked = ""; for (const one of all) if (one) anim[one]() }
        Item { id: box; objectName: "box"; onXChanged: if (x > 20) root.tell(plain) }
        NumberAnimation {
          id: plain; objectName: "plain"; target: box; property: "x"; from: 0; to: 100; duration: 200
          onStarted: root.log += "started "; onStopped: root.log += "stopped "; onFinished: root.log += "finished "
        }
        SequentialAnimation {
          id: scripted; objectName: "scripted"
          onStarted: root.log += "started "; onStopped: root.log += "stopped "; onFinished: root.log += "finished "
          NumberAnimation { target: box; property: "y"; from: 0; to: 50; duration: 50 }
          ScriptAction { script: root.tell(scripted) }
          NumberAnimation { target: box; property: "y"; to: 100; duration: 50 }
        }
      }
      """

  Scenario Outline: An animation told to <calls> by <where> has <runs>
    When the property "asked" of "root" is set to "<calls>"
    And the method "start" of "<anim>" is called
    And 1 second passes
    Then the property "asked" of "root" is ""
    And the property "running" of "<anim>" is false
    And the property "<moves>" of "box" is 100
    And the property "log" of "root" is "<log> "

    Examples:
      | calls            | where               | anim     | moves | runs     | log                                               |
      | complete         | the value's handler | plain    | x     | one run  | started stopped finished                          |
      | complete stop    | the value's handler | plain    | x     | one run  | started stopped finished                          |
      | complete start   | the value's handler | plain    | x     | two runs | started stopped finished started stopped finished |
      | complete restart | the value's handler | plain    | x     | two runs | started stopped finished started stopped finished |
      | complete         | its own script      | scripted | y     | one run  | started stopped finished                          |
      | complete stop    | its own script      | scripted | y     | one run  | started stopped finished                          |
      | complete start   | its own script      | scripted | y     | two runs | started stopped finished started stopped finished |
      | complete restart | its own script      | scripted | y     | two runs | started stopped finished started stopped finished |
