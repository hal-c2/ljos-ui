# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-textfield.html#pressAndHold-signal
#   https://doc.qt.io/qt-6/qml-qtquick-controls-textfield.html#released-signal
#   https://doc.qt.io/qt-6/qml-qtquick-controls-textarea.html#pressAndHold-signal
#   https://doc.qt.io/qt-6/qml-qtquick-textinput.html#selectByMouse-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#keepMouseGrab-prop
#   https://doc.qt.io/qt-6/qml-qtquick-flickable.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: What a TextField and a TextArea make of a press
  A press in a field may become a click, a drag that selects or a press
  and hold, and the field takes the keyboard only once it knows. A drag is
  one that has gone more than ten pixels sideways; how far it went up or
  down does not count. So a hand that trembles still makes a press and
  hold, and a drag that scrolls the page past a field leaves the keyboard
  where it was. The second press of a double click selects its word at
  once. The numbers are those of the bundled font, Liberation Sans, at 14
  pixels.

  Rule: A press is held back until it is known what it is

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          width: 400; height: 300
          property string log: ""
          function say(what, item) { log += what + (item.activeFocus ? "* " : " ") }
          TextField {
            id: field; objectName: "field"
            x: 20; y: 20; width: 200; height: 60; padding: 10; text: "hello brave"
            font.family: "Liberation Sans"; font.pixelSize: 14
            onPressed: root.say("pressed", field)
            onReleased: root.say("released", field)
            onPressAndHold: root.say("held", field)
          }
          TextArea {
            id: area; objectName: "area"
            x: 20; y: 120; width: 200; height: 60; padding: 10; text: "hello brave"
            font.family: "Liberation Sans"; font.pixelSize: 14
            onPressed: root.say("pressed", area)
            onReleased: root.say("released", area)
            onPressAndHold: root.say("held", area)
          }
        }
        """

    Scenario Outline: The <item> pressed at 60, <y> and moved to <to> has the keyboard: <keyboard>
      When the user presses the pointer at 60, <y>
      And the user moves the pointer to <to>
      Then the property "activeFocus" of "<item>" is <keyboard>

      Examples:
        | item  | y   | to      | keyboard |
        | field | 50  | 70, 50  | false    |
        | field | 50  | 71, 50  | true     |
        | field | 50  | 49, 50  | true     |
        | field | 50  | 60, 75  | false    |
        | field | 50  | 68, 58  | false    |
        | area  | 140 | 70, 140 | false    |
        | area  | 140 | 71, 140 | true     |
        | area  | 140 | 49, 140 | true     |
        | area  | 140 | 60, 165 | false    |
        | area  | 140 | 68, 148 | false    |

    Scenario Outline: A press on the <item> that moves up and down is a click once it is released
      When the user presses the pointer at 60, <y>
      And the user moves the pointer to 60, <below>
      And the user releases the pointer at 60, <below>
      Then the property "activeFocus" of "<item>" is true
      And the property "selectedText" of "<item>" is ""

      Examples:
        | item  | y   | below |
        | field | 50  | 75    |
        | area  | 140 | 165   |

    Scenario Outline: A press on the <item> that trembles is still a press and hold
      When the user presses the pointer at 60, <y>
      And the user moves the pointer to 65, <y>
      And the user moves the pointer to 58, <below>
      And 1 second passes
      Then the property "log" of "root" is "pressed held "

      Examples:
        | item  | y   | below |
        | field | 50  | 75    |
        | area  | 140 | 165   |

    Scenario Outline: A press and hold on the <item> selects nothing, wherever it goes then
      When the user presses the pointer at 60, <y>
      And 1 second passes
      And the user moves the pointer to 80, <y>
      And the user moves the pointer to 100, <y>
      And the user releases the pointer at 100, <y>
      Then the property "log" of "root" is "pressed held released "
      And the property "activeFocus" of "<item>" is false
      And the property "selectedText" of "<item>" is ""

      Examples:
        | item  | y   |
        | field | 50  |
        | area  | 140 |

    # A star is for the keyboard, had as the signal is told.
    Scenario Outline: A click on the <item> is told before it takes the keyboard
      When the user presses the pointer at 60, <y>
      And the user moves the pointer to 65, <y>
      And the user releases the pointer at 65, <y>
      Then the property "log" of "root" is "pressed released "
      And the property "activeFocus" of "<item>" is true

      Examples:
        | item  | y   |
        | field | 50  |
        | area  | 140 |

    Scenario Outline: A drag on the <item> has the keyboard before its release is told
      When the user presses the pointer at 60, <y>
      And the user moves the pointer to 90, <y>
      And the user releases the pointer at 90, <y>
      Then the property "log" of "root" is "pressed released* "

      Examples:
        | item  | y   |
        | field | 50  |
        | area  | 140 |

  Rule: The second press of a double click selects at once

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          width: 400; height: 300
          property string log: ""
          TextField {
            id: field; objectName: "field"
            x: 20; y: 20; width: 200; height: 60; padding: 10; text: "hello brave world"
            font.family: "Liberation Sans"; font.pixelSize: 14
            onPressAndHold: root.log += "held "
          }
          TextArea {
            id: area; objectName: "area"
            x: 20; y: 120; width: 200; height: 60; padding: 10; text: "hello brave world"
            font.family: "Liberation Sans"; font.pixelSize: 14
            onPressAndHold: root.log += "held "
          }
        }
        """

    Scenario Outline: The word in the <item> is selected while the button is down
      When the user presses the pointer at 40, <y>
      And the user releases the pointer at 40, <y>
      And the user presses the pointer at 40, <y>
      Then the property "selectedText" of "<item>" is "hello"
      And the property "log" of "root" is ""

      Examples:
        | item  | y   |
        | field | 50  |
        | area  | 140 |

    Scenario Outline: A double click on the <item> that goes on selects on: <selected>
      When the user presses the pointer at 40, <y>
      And the user releases the pointer at 40, <y>
      And the user presses the pointer at 40, <y>
      And the user moves the pointer to 45, <y>
      Then the property "selectedText" of "<item>" is "hello"
      When the user moves the pointer to 81, <y>
      Then the property "selectedText" of "<item>" is "<selected>"

      Examples:
        | item  | y   | selected    |
        | field | 50  | hello br    |
        | area  | 140 | hello brave |

    Scenario Outline: A double click on the <item> that stays is a press and hold too
      When the user presses the pointer at 40, <y>
      And the user releases the pointer at 40, <y>
      And the user presses the pointer at 40, <y>
      And 1 second passes
      Then the property "log" of "root" is "held "
      When the user moves the pointer to 81, <y>
      And the user releases the pointer at 81, <y>
      Then the property "selectedText" of "<item>" is "hello"

      Examples:
        | item  | y   |
        | field | 50  |
        | area  | 140 |

  Rule: A handler that is told of the release decides before the field does

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 300
          TextField {
            id: shy; objectName: "shy"
            x: 20; y: 20; width: 200; text: "hello brave"
            onReleased: enabled = false
            onActiveFocusChanged: seen = true
            property bool seen: false
          }
          Loader {
            id: loader; objectName: "loader"
            x: 20; y: 120
            sourceComponent: TextField { width: 200; text: "hello brave"; onReleased: loader.active = false }
          }
        }
        """

    Scenario: A field its handler disables does not take the keyboard
      When the user touches 60, 40
      Then the property "seen" of "shy" is false

    Scenario: A field its handler takes away is gone, and nothing is wrong
      When the user touches 60, 140
      Then the property "status" of "loader" is 0
      And the log has no warnings

  Rule: In a Flickable a field gives up a drag that scrolls and an area does not

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 300
          Flickable {
            objectName: "page"
            width: 200; height: 200
            contentWidth: 200; contentHeight: 1000
            TextField {
              objectName: "field"
              width: 200; height: 100; padding: 10; text: "hello brave world"
              font.family: "Liberation Sans"; font.pixelSize: 14
            }
            TextArea {
              objectName: "area"
              y: 100; width: 200; height: 300; padding: 10; text: "hello brave world\nhello brave world"
              font.family: "Liberation Sans"; font.pixelSize: 14
            }
          }
        }
        """

    Scenario: A drag up over a field scrolls and leaves the keyboard alone
      When the user presses the pointer at 60, 90
      And the user moves the pointer to 60, 70
      And the user moves the pointer to 60, 50
      And the user moves the pointer to 60, 30
      And the user releases the pointer at 60, 30
      Then the property "contentY" of "page" is at least 1
      And the property "activeFocus" of "field" is false

    Scenario: A drag that began across a field goes on selecting
      When the user presses the pointer at 11, 50
      And the user moves the pointer to 25, 50
      And the user moves the pointer to 41, 30
      And the user moves the pointer to 41, 5
      And the user releases the pointer at 41, 5
      Then the property "contentY" of "page" is 0
      And the property "selectedText" of "field" is "hello"

    Scenario: A drag up over an area is a click on it
      When the user presses the pointer at 60, 190
      And the user moves the pointer to 60, 170
      And the user moves the pointer to 60, 150
      And the user moves the pointer to 60, 130
      Then the property "activeFocus" of "area" is false
      When the user releases the pointer at 60, 130
      Then the property "contentY" of "page" is 0
      And the property "activeFocus" of "area" is true
      And the property "selectedText" of "area" is ""

    Scenario: A press and hold on an area keeps the drag that follows
      When the user presses the pointer at 60, 190
      And 1 second passes
      And the user moves the pointer to 60, 170
      And the user moves the pointer to 60, 150
      And the user moves the pointer to 60, 130
      And the user releases the pointer at 60, 130
      Then the property "contentY" of "page" is 0
      And the property "activeFocus" of "area" is false

    Scenario: An area that does not select by mouse lets the page scroll
      When the property "selectByMouse" of "area" is set to false
      And the user presses the pointer at 60, 190
      And the user moves the pointer to 60, 170
      And the user moves the pointer to 60, 150
      And the user moves the pointer to 60, 130
      And the user releases the pointer at 60, 130
      Then the property "contentY" of "page" is at least 1
      And the property "activeFocus" of "area" is false

  Rule: A TextInput that a drag goes along keeps it

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          width: 400; height: 300
          Flickable {
            objectName: "strip"
            x: 200; width: 200; height: 100
            contentWidth: 1000; contentHeight: 100
            TextInput {
              objectName: "input"
              x: 10; y: 40; width: 600; selectByMouse: true; text: "hello brave world"
              font.family: "Liberation Sans"; font.pixelSize: 14
            }
          }
        }
        """

    Scenario: A drag along a TextInput selects where the Flickable goes sideways too
      When the user presses the pointer at 211, 48
      And the user moves the pointer to 225, 48
      And the user moves the pointer to 235, 48
      And the user moves the pointer to 276, 48
      And the user releases the pointer at 276, 48
      Then the property "contentX" of "strip" is 0
      And the property "selectedText" of "input" is "hello brave"
