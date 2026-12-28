# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-drag.html (active, start, drop, cancel)
#   https://doc.qt.io/qt-6/qml-qtquick-droparea.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQuick.Drag.active
Feature: Drag.active reads whether the drag goes on while its areas are told
  An area hears of a drag that starts or ends before Drag says that active changed, and finds
  in active what is true already. Only a script that gives active a value ends its binding.

  Scenario Outline: What a drag tells when <first> starts it and <then> ends it reads whether it goes on
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"; width: 300; height: 300; property string said; property bool held
        function say(what) { said += what + " " + box.Drag.active + ";" }
        function begins() { <begins> }
        function ends() { <ends> }
        DropArea {
          width: 100; height: 100
          onEntered: root.say("entered")
          onExited: root.say("exited")
          onDropped: root.say("dropped")
          onContainsDragChanged: root.say("contains")
        }
        Item {
          id: box; x: 20; y: 20; width: 10; height: 10
          <active>
          Drag.onTargetChanged: root.say("target")
          Drag.onActiveChanged: root.say("active")
        }
      }
      """
    When the method "begins" of "root" is called
    And the method "ends" of "root" is called
    Then the property "said" of "root" is "entered true;contains true;target true;active true;<said>"

    Examples:
      | first     | then     | active                 | begins                 | ends                    | said                                                    |
      | a script  | a script |                        | box.Drag.active = true | box.Drag.active = false | exited false;contains false;target false;active false;  |
      | a script  | drop()   |                        | box.Drag.active = true | box.Drag.drop()         | dropped false;contains false;target false;active false; |
      | start()   | cancel() |                        | box.Drag.start()       | box.Drag.cancel()       | exited false;contains false;target false;active false;  |
      | a binding | itself   | Drag.active: root.held | held = true            | held = false            | exited false;contains false;target false;active false;  |
      | a binding | drop()   | Drag.active: root.held | held = true            | box.Drag.drop()         | dropped false;contains false;target false;active false; |

  Scenario Outline: A binding on active starts the next drag after <ends>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"; width: 300; height: 300; property string said; property bool held
        function drags() {
          held = true; <ends>; held = false
          said = ""
          held = true; said += box.Drag.active; held = false; said += box.Drag.active
        }
        DropArea { width: 100; height: 100; onEntered: root.said += "entered "; onExited: root.said += " exited " }
        Item { id: box; x: 20; y: 20; width: 10; height: 10; Drag.active: root.held }
      }
      """
    When the method "drags" of "root" is called
    Then the property "said" of "root" is "entered true exited false"

    Examples:
      | ends                                |
      | box.Drag.drop()                     |
      | box.Drag.cancel()                   |
      | box.Drag.cancel(); box.Drag.start() |
