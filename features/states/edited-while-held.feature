# Sources:
#   docs/ARCHITECTURE.md (section 12.1)
#   https://doc.qt.io/qt-6/qml-qtquick-propertychanges.html
#   https://doc.qt.io/qt-6/qml-qtqml-binding.html
# Hot reload is a Ljós extension: Qt has nothing to compare it with.

@ljos-only
Feature: An edit of what a state or a Binding holds
  What a file gives a property is the property's own. While a state or a
  `Binding` holds the property an edit of it does not show; it is what the
  property has once that lets go, and it follows what it is bound to then.

  Rule: The state's value stays, and the edited one comes back

    Scenario Outline: `<was>` is edited to `<now>` while the state gives `<state>`
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property bool slant: true
          property font face: Qt.font({ pixelSize: root.n * 3 })
          readonly property string is: <read>
          Text { id: label; <was> }
          states: State { name: "on"; PropertyChanges { label.<state> } }
        }
        """
      When the property "state" of "root" is set to "on"
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property bool slant: true
          property font face: Qt.font({ pixelSize: root.n * 3 })
          readonly property string is: <read>
          Text { id: label; <now> }
          states: State { name: "on"; PropertyChanges { label.<state> } }
        }
        """
      And a reload happens
      Then there is no reload error
      And the property "is" of "root" is "<on>"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "<back>"
      When the property "n" of "root" is set to 10
      Then the property "is" of "root" is "<later>"

      Examples: A whole property
        | was                | now                      | state             | read             | on | back | later |
        | width: 5           | width: root.n + 3        | width: 50         | label.width + "" | 50 | 8    | 13    |
        | width: root.n      | width: root.n + 3        | width: 50         | label.width + "" | 50 | 8    | 13    |
        | width: root.n      | width: root.n + 3        | width: root.n * 9 | label.width + "" | 45 | 8    | 13    |
        | width: root.n      | width: 20                | width: 50         | label.width + "" | 50 | 20   | 20    |
        | text: "a"          | text: qsTr("b")          | text: "s"         | label.text       | s  | b    | b     |
        | text: "a" + root.n | text: qsTr("b") + root.n | text: "s"         | label.text       | s  | b5   | b10   |

      Examples: A member of a group or of a value
        | was                                        | now                                            | state                   | read                                           | on      | back     | later    |
        | anchors.leftMargin: 5                      | anchors.leftMargin: root.n + 3                 | anchors.leftMargin: 50  | label.anchors.leftMargin + ""                  | 50      | 8        | 13       |
        | font.pixelSize: 5                          | font.pixelSize: root.n * 4                     | font.pixelSize: 33      | label.font.pixelSize + ""                      | 33      | 20       | 40       |
        | font.pixelSize: root.n                     | font.pixelSize: root.n * 4                     | font.italic: true       | label.font.pixelSize + " " + label.font.italic | 20 true | 20 false | 40 false |
        | font.pixelSize: root.n                     | font.pixelSize: 20                             | font.italic: true       | label.font.pixelSize + " " + label.font.italic | 20 true | 20 false | 20 false |
        | font.italic: false; font.pixelSize: root.n | font.italic: false; font.pixelSize: root.n * 4 | font.italic: true       | label.font.pixelSize + " " + label.font.italic | 20 true | 20 false | 40 false |
        | font.italic: false; font.pixelSize: root.n | font.italic: false; font.pixelSize: 20         | font.italic: true       | label.font.pixelSize + " " + label.font.italic | 20 true | 20 false | 20 false |
        | font.pixelSize: root.n                     | font.pixelSize: root.n * 4                     | font.italic: root.slant | label.font.pixelSize + " " + label.font.italic | 20 true | 20 false | 40 false |
        | font.pixelSize: root.n                     | font.pixelSize: 20                             | font.italic: root.slant | label.font.pixelSize + " " + label.font.italic | 20 true | 20 false | 20 false |
        | font.italic: false; font.pixelSize: root.n | font.italic: false; font.pixelSize: root.n * 4 | font.italic: root.slant | label.font.pixelSize + " " + label.font.italic | 20 true | 20 false | 40 false |
        | font.italic: false; font.pixelSize: root.n | font.italic: false; font.pixelSize: 20         | font.italic: root.slant | label.font.pixelSize + " " + label.font.italic | 20 true | 20 false | 20 false |

      Examples: A whole value, whose members the state still gives
        | was                                     | now                                                               | state                   | read                                                                   | on            | back           | later          |
        | font.pixelSize: root.n                  | font: root.face                                                   | font.italic: true       | label.font.pixelSize + " " + label.font.italic + " " + label.font.bold | 15 true false | 15 false false | 30 false false |
        | font.pixelSize: 7                       | font: Qt.font({ pixelSize: root.n * 4 })                          | font.italic: true       | label.font.pixelSize + " " + label.font.italic + " " + label.font.bold | 20 true false | 20 false false | 40 false false |
        | font.pixelSize: 7                       | font: Qt.font({ pixelSize: root.n * 4 })                          | font.italic: root.slant | label.font.pixelSize + " " + label.font.italic + " " + label.font.bold | 20 true false | 20 false false | 40 false false |
        | font.pixelSize: 7                       | font: Qt.font({ pixelSize: root.n * 4 }); font.italic: root.n > 7 | font.italic: true       | label.font.pixelSize + " " + label.font.italic + " " + label.font.bold | 20 true false | 20 false false | 40 true false  |
        | font.pixelSize: root.n                  | font: Qt.font({ pixelSize: root.n * 4 }); font.bold: true         | font.italic: true       | label.font.pixelSize + " " + label.font.italic + " " + label.font.bold | 20 true true  | 20 false true  | 40 false true  |
        | font.pixelSize: root.n; font.bold: true | font.bold: true; font.pixelSize: 20                               | font.italic: true       | label.font.pixelSize + " " + label.font.italic + " " + label.font.bold | 20 true true  | 20 false true  | 20 false true  |
        | font: root.face; font.bold: true        | font: Qt.font({ pixelSize: root.n * 4 }); font.bold: true         | font.italic: true       | label.font.pixelSize + " " + label.font.italic + " " + label.font.bold | 20 true true  | 20 false true  | 40 false true  |
        | font: root.face; font.bold: true        | font: Qt.font({ pixelSize: root.n * 4 })                          | font.italic: true       | label.font.pixelSize + " " + label.font.italic + " " + label.font.bold | 20 true false | 20 false false | 40 false false |
        | font: root.face; font.bold: root.n > 7  | font: Qt.font({ pixelSize: root.n * 4 }); font.bold: root.n > 7   | font.italic: root.slant | label.font.pixelSize + " " + label.font.italic + " " + label.font.bold | 20 true false | 20 false false | 40 false true  |
        | font: root.face; font.bold: true        | font.bold: true; font.pixelSize: root.n                           | font.italic: true       | label.font.pixelSize + " " + label.font.italic + " " + label.font.bold | 5 true true   | 5 false true   | 10 false true  |

      Examples: A value something else gives whole, which the state holds whole
        | was             | now                                      | state             | read                                                                   | on            | back           | later          |
        | font: root.face | font: Qt.font({ pixelSize: root.n * 4 }) | font.italic: true | label.font.pixelSize + " " + label.font.italic + " " + label.font.bold | 15 true false | 20 false false | 40 false false |
        | font: root.face | font.pixelSize: root.n * 4               | font.italic: true | label.font.pixelSize + " " + label.font.italic + " " + label.font.bold | 15 true false | 20 false false | 40 false false |

    Scenario Outline: `<was>` is edited to `<now>`, which fails when the state is left
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property var nothing
          property font face: Qt.font({ pixelSize: root.n * 3 })
          readonly property string is: <read>
          Text { id: label; <was> }
          states: State { name: "on"; PropertyChanges { label.<state> } }
        }
        """
      When the property "state" of "root" is set to "on"
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property var nothing
          property font face: Qt.font({ pixelSize: root.n * 3 })
          readonly property string is: <read>
          Text { id: label; <now> }
          states: State { name: "on"; PropertyChanges { label.<state> } }
        }
        """
      And a reload happens
      Then there is no reload error
      And the property "is" of "root" is "<on>"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "<back>"
      And the log has a warning matching "Scenario.qml:9:.*TypeError: Cannot read property 'z' of undefined"
      When the property "n" of "root" is set to 10
      Then the property "is" of "root" is "<back>"

      Examples: The property has what it last had of its own, as after the same edit with no state on
        | was                        | now                                | state                                   | read                                                                   | on            | back           |
        | width: 5                   | width: root.nothing.z              | width: 50                               | label.width + ""                                                       | 50            | 5              |
        | width: root.n              | width: root.nothing.z              | width: 50                               | label.width + ""                                                       | 50            | 5              |
        | width: root.n              | width: root.nothing.z              | width: root.n * 9                       | label.width + ""                                                       | 45            | 5              |
        | width: root.n              | width: root.nothing.z              | width: root.n * 9; label.height: root.n | label.width + ""                                                       | 45            | 5              |
        | opacity: 0.5               | opacity: root.nothing.z            | opacity: 0.25                           | label.opacity + ""                                                     | 0.25          | 0.5            |
        | anchors.leftMargin: root.n | anchors.leftMargin: root.nothing.z | anchors.leftMargin: 50                  | label.anchors.leftMargin + ""                                          | 50            | 5              |
        | font.pixelSize: 5          | font.pixelSize: root.nothing.z     | font.pixelSize: 33                      | label.font.pixelSize + ""                                              | 33            | 5              |
        | font.pixelSize: root.n     | font.pixelSize: root.nothing.z     | font.pixelSize: 33                      | label.font.pixelSize + ""                                              | 33            | 5              |
        | font.italic: true          | font.italic: root.nothing.z        | font.italic: false                      | label.font.italic + ""                                                 | false         | true           |
        | font: root.face            | font: root.nothing.z               | font.italic: true                       | label.font.pixelSize + " " + label.font.italic + " " + label.font.bold | 15 true false | 15 false false |

  Rule: What is taken out of the file while the state holds it is as if it had never been given

    Scenario Outline: `<property>: <was>` is taken out while the state gives `<state>`
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property string words: "a"
          readonly property string is: label.<property> + ""
          readonly property bool same: label.<property> === plain.<property>
          Text { id: plain; text: root.words }
          Text { id: label; text: root.words; <property>: <was> }
          states: State { name: "on"; PropertyChanges { label.<property>: <state> } }
        }
        """
      When the property "state" of "root" is set to "on"
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property string words: "a"
          readonly property string is: label.<property> + ""
          readonly property bool same: label.<property> === plain.<property>
          Text { id: plain; text: root.words }
          Text { id: label; text: root.words }
          states: State { name: "on"; PropertyChanges { label.<property>: <state> } }
        }
        """
      And a reload happens
      Then there is no reload error
      And the property "is" of "root" is "<state>"
      When the property "state" of "root" is set to ""
      Then the property "same" of "root" is true
      When the property "words" of "root" is set to "some longer words"
      Then the property "same" of "root" is true
      And the log has no warnings

      Examples:
        | property           | was        | state |
        | width              | 5          | 50    |
        | width              | root.n     | 50    |
        | height             | root.n     | 50    |
        | opacity            | 0.5        | 0.25  |
        | visible            | false      | true  |
        | anchors.leftMargin | root.n     | 50    |
        | font.pixelSize     | 5          | 33    |
        | font.pixelSize     | root.n     | 33    |
        | font.italic        | root.n > 2 | true  |

    Scenario: Another member of the font is taken out while the state gives one
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          readonly property bool same: label.font.pixelSize === plain.font.pixelSize
          readonly property bool slanted: label.font.italic
          Text { id: plain }
          Text { id: label; font.pixelSize: root.n }
          states: State { name: "on"; PropertyChanges { label.font.italic: true } }
        }
        """
      When the property "state" of "root" is set to "on"
      Then the property "same" of "root" is false
      When the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          readonly property bool same: label.font.pixelSize === plain.font.pixelSize
          readonly property bool slanted: label.font.italic
          Text { id: plain }
          Text { id: label }
          states: State { name: "on"; PropertyChanges { label.font.italic: true } }
        }
        """
      And a reload happens
      Then the property "same" of "root" is true
      And the property "slanted" of "root" is true
      When the property "state" of "root" is set to ""
      Then the property "same" of "root" is true
      And the property "slanted" of "root" is false

    Scenario Outline: `<was>` is edited to `<now>` in the state "<state>"
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Item {
          id: root
          objectName: "root"
          property color tint: "#111111"
          readonly property string is: <read>
          Button { id: a; palette.active.button: "#aa0000"; palette.active.text: "#aa0001" }
          Button { id: b; palette.active.button: "#cc0000" }
          Button { id: held; <was> }
          states: State { name: "on"; PropertyChanges { <gives> } }
        }
        """
      When the property "state" of "root" is set to "<state>"
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        import QtQuick.Controls
        Item {
          id: root
          objectName: "root"
          property color tint: "#111111"
          readonly property string is: <read>
          Button { id: a; palette.active.button: "#aa0000"; palette.active.text: "#aa0001" }
          Button { id: b; palette.active.button: "#cc0000" }
          Button { id: held; <now> }
          states: State { name: "on"; PropertyChanges { <gives> } }
        }
        """
      And a reload happens
      Then there is no reload error
      And the property "is" of "root" is "<then>"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "<back>"
      When the property "tint" of "root" is set to "#222222"
      Then the property "is" of "root" is "<later>"
      And the log has no warnings

      Examples: A group taken out goes with all its members, and what is given beside it stays
        | was                                                                                         | now                                                       | state | gives                                                                   | read                                                                                                                    | then                            | back                            | later                           |
        | palette.button: root.tint; palette.active: a.palette.active                                 | palette.button: root.tint                                 |       | held.palette.button: "#0000ff"; held.palette.inactive.button: "#0000ff" | [held.palette.active.button, held.palette.inactive.button, held.palette.disabled.button, held.palette.button].join(" ") | #111111 #111111 #111111 #111111 | #111111 #111111 #111111 #111111 | #222222 #222222 #222222 #222222 |
        | palette.button: root.tint; palette.active.text: "#bb0000"; palette.active: a.palette.active | palette.button: root.tint; palette.active.text: "#bb0000" |       | held.palette.button: "#0000ff"; held.palette.inactive.button: "#0000ff" | [held.palette.active.text, held.palette.active.button, held.palette.disabled.button].join(" ")                          | #bb0000 #111111 #111111         | #bb0000 #111111 #111111         | #bb0000 #222222 #222222         |
        | palette: a.palette; palette.text: root.tint                                                 | palette.text: root.tint                                   |       | held.palette.text: "#0000ff"                                            | [held.palette.active.text, held.palette.text].join(" ")                                                                 | #111111 #111111                 | #111111 #111111                 | #222222 #222222                 |
        | palette.button: root.tint; palette.active: a.palette.active                                 | palette.button: root.tint                                 | on    | held.palette.button: "#0000ff"; held.palette.inactive.button: "#0000ff" | [held.palette.active.button, held.palette.inactive.button, held.palette.disabled.button, held.palette.button].join(" ") | #0000ff #0000ff #0000ff #0000ff | #111111 #111111 #111111 #111111 | #222222 #222222 #222222 #222222 |
        | palette.button: root.tint; palette.active.text: "#bb0000"; palette.active: a.palette.active | palette.button: root.tint; palette.active.text: "#bb0000" | on    | held.palette.button: "#0000ff"; held.palette.inactive.button: "#0000ff" | [held.palette.active.text, held.palette.active.button, held.palette.disabled.button].join(" ")                          | #bb0000 #0000ff #0000ff         | #bb0000 #111111 #111111         | #bb0000 #222222 #222222         |
        | palette: a.palette; palette.text: root.tint                                                 | palette.text: root.tint                                   | on    | held.palette.text: "#0000ff"                                            | [held.palette.active.text, held.palette.text].join(" ")                                                                 | #0000ff #0000ff                 | #111111 #111111                 | #222222 #222222                 |

      Examples: Another group in its place
        | was                                                         | now                                                         | state | gives                                 | read                                                                 | then            | back            | later           |
        | palette.button: root.tint; palette.active: a.palette.active | palette.button: root.tint; palette.active: b.palette.active |       | held.palette.active.button: "#0000ff" | [held.palette.active.button, held.palette.inactive.button].join(" ") | #cc0000 #111111 | #cc0000 #111111 | #cc0000 #222222 |
        | palette.button: root.tint; palette.active: a.palette.active | palette.button: root.tint; palette.active: b.palette.active | on    | held.palette.active.button: "#0000ff" | [held.palette.active.button, held.palette.inactive.button].join(" ") | #0000ff #111111 | #cc0000 #111111 | #cc0000 #222222 |

  Rule: A Binding holds its value over an edit as a state does

    Scenario Outline: `<was>` is edited to `<now>` while the Binding holds the width
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property bool held: false
          readonly property real is: label.width
          Item { id: label; <was> }
          Binding { target: label; property: "width"; value: 50; when: root.held }
        }
        """
      When the property "held" of "root" is set to true
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property bool held: false
          readonly property real is: label.width
          Item { id: label; <now> }
          Binding { target: label; property: "width"; value: 50; when: root.held }
        }
        """
      And a reload happens
      Then the property "is" of "root" is 50
      When the property "held" of "root" is set to false
      Then the property "is" of "root" is <back>
      When the property "n" of "root" is set to 10
      Then the property "is" of "root" is <later>

      Examples:
        | was           | now               | back | later |
        | width: 5      | width: root.n + 3 | 8    | 13    |
        | width: root.n | width: root.n + 3 | 8    | 13    |
        | width: root.n | width: 20         | 20   | 20    |
        | width: root.n | height: 1         | 0    | 0     |

    Scenario Outline: `<was>` is edited to `<now>` while the Binding holds a member of the font
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property bool held: false
          readonly property string is: label.font.pixelSize + " " + label.font.italic
          Text { id: label; <was> }
          Binding { target: label; property: "font.italic"; value: true; when: root.held }
        }
        """
      When the property "held" of "root" is set to true
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property bool held: false
          readonly property string is: label.font.pixelSize + " " + label.font.italic
          Text { id: label; <now> }
          Binding { target: label; property: "font.italic"; value: true; when: root.held }
        }
        """
      And a reload happens
      Then there is no reload error
      And the property "is" of "root" is "<on>"
      When the property "held" of "root" is set to false
      Then the property "is" of "root" is "<back>"
      When the property "n" of "root" is set to 10
      Then the property "is" of "root" is "<later>"

      Examples:
        | was                                  | now                                      | on      | back     | later    |
        | font.pixelSize: root.n               | font.pixelSize: root.n * 4               | 20 true | 20 false | 40 false |
        | font.pixelSize: 7                    | font: Qt.font({ pixelSize: root.n * 4 }) | 20 true | 20 false | 40 false |
        | font.pixelSize: root.n               | font: Qt.font({ pixelSize: root.n * 4 }) | 20 true | 20 false | 40 false |
        | font.pixelSize: 7; font.italic: true | font.pixelSize: 7                        | 7 true  | 7 false  | 7 false  |

    Scenario Outline: A side margin is taken out while a Binding with `<mode>` holds it
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property bool held: false
          readonly property real is: label.anchors.leftMargin
          Item { id: label; anchors.margins: 5; anchors.leftMargin: 3 }
          Binding { target: label; property: "anchors.leftMargin"; value: 50; when: root.held; restoreMode: Binding.<mode> }
        }
        """
      When the property "held" of "root" is set to true
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property bool held: false
          readonly property real is: label.anchors.leftMargin
          Item { id: label; anchors.margins: 5 }
          Binding { target: label; property: "anchors.leftMargin"; value: 50; when: root.held; restoreMode: Binding.<mode> }
        }
        """
      And a reload happens
      Then there is no reload error
      And the property "is" of "root" is 50
      When the property "held" of "root" is set to false
      Then the property "is" of "root" is <back>

      # What the edited file gives on Qt 6.11.2 from the start: the margin
      # has the value of all four, and no binding of its own.
      Examples:
        | mode                  | back |
        | RestoreValue          | 5    |
        | RestoreBindingOrValue | 5    |
        | RestoreBinding        | 50   |
        | RestoreNone           | 50   |

    Scenario: A state and a Binding hold it both, and let go one after the other
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property bool held: false
          readonly property real is: label.width
          Item { id: label; width: root.n }
          Binding { target: label; property: "width"; value: 50; when: root.held }
          states: State { name: "on"; PropertyChanges { label.width: 40 } }
        }
        """
      When the property "state" of "root" is set to "on"
      And the property "held" of "root" is set to true
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property bool held: false
          readonly property real is: label.width
          Item { id: label; width: root.n + 3 }
          Binding { target: label; property: "width"; value: 50; when: root.held }
          states: State { name: "on"; PropertyChanges { label.width: 40 } }
        }
        """
      And a reload happens
      Then the property "is" of "root" is 50
      When the property "held" of "root" is set to false
      Then the property "is" of "root" is 40
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is 8
      When the property "n" of "root" is set to 10
      Then the property "is" of "root" is 13

  Rule: A Behavior animates to the edited value when the state is left, not when the file is edited

    Scenario: The width glides from the state's value to the new binding's
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          readonly property real is: label.width
          readonly property bool between: label.width > 8 && label.width < 50
          Item {
            id: label
            width: root.n
            Behavior on width { NumberAnimation { duration: 1000 } }
          }
          states: State { name: "on"; PropertyChanges { label.width: 50 } }
        }
        """
      When the property "state" of "root" is set to "on"
      And 2 seconds pass
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          readonly property real is: label.width
          readonly property bool between: label.width > 8 && label.width < 50
          Item {
            id: label
            width: root.n + 3
            Behavior on width { NumberAnimation { duration: 1000 } }
          }
          states: State { name: "on"; PropertyChanges { label.width: 50 } }
        }
        """
      And a reload happens
      Then the property "is" of "root" is 50
      When the property "state" of "root" is set to ""
      And 500 milliseconds pass
      Then the property "between" of "root" is true
      When 2 seconds pass
      Then the property "is" of "root" is 8

    Scenario Outline: It does through <kind>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          readonly property real is: label.<given>
          readonly property bool between: root.is > 9 && root.is < 49
          component Bare: Text { <inside> }
          component Tag: Item {
            id: tag
            property alias wide: inner.width
            property alias wideAgain: tag.wide
            property alias size: inner.font.pixelSize
            property alias sizeAgain: tag.size
            property alias face: inner.font
            Text { id: inner; <inside> }
          }
          component Outer: Item {
            property alias size: deep.sizeAgain
            property alias face: deep.face
            Tag { id: deep }
          }
          <type> { id: label; <given>: root.n }
          states: State { name: "on"; PropertyChanges { label.<held>: 50 } }
        }
        """
      When the property "state" of "root" is set to "on"
      And 2 seconds pass
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          readonly property real is: label.<given>
          readonly property bool between: root.is > 9 && root.is < 49
          component Bare: Text { <inside> }
          component Tag: Item {
            id: tag
            property alias wide: inner.width
            property alias wideAgain: tag.wide
            property alias size: inner.font.pixelSize
            property alias sizeAgain: tag.size
            property alias face: inner.font
            Text { id: inner; <inside> }
          }
          component Outer: Item {
            property alias size: deep.sizeAgain
            property alias face: deep.face
            Tag { id: deep }
          }
          <type> { id: label; <given>: root.n + 3 }
          states: State { name: "on"; PropertyChanges { label.<held>: 50 } }
        }
        """
      And a reload happens
      Then the property "is" of "root" is 50
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is 50
      When 500 milliseconds pass
      Then the property "between" of "root" is true
      When 2 seconds pass
      Then the property "is" of "root" is 8
      When the property "n" of "root" is set to 6
      And 2 seconds pass
      Then the property "is" of "root" is 9

      Examples:
        | kind                                  | type  | inside                                                            | given          | held           |
        | a member by its own name              | Bare  | Behavior on font.pixelSize { NumberAnimation { duration: 1000 } } | font.pixelSize | font.pixelSize |
        | an alias of a property                | Tag   | Behavior on width { NumberAnimation { duration: 1000 } }          | wide           | wide           |
        | an alias of an alias of a property    | Tag   | Behavior on width { NumberAnimation { duration: 1000 } }          | wideAgain      | wideAgain      |
        | an alias of a member                  | Tag   | Behavior on font.pixelSize { NumberAnimation { duration: 1000 } } | size           | size           |
        | an alias of an alias of a member      | Tag   | Behavior on font.pixelSize { NumberAnimation { duration: 1000 } } | sizeAgain      | sizeAgain      |
        | an alias, held by another of the same | Tag   | Behavior on font.pixelSize { NumberAnimation { duration: 1000 } } | sizeAgain      | size           |
        | an alias in a component of an alias   | Outer | Behavior on font.pixelSize { NumberAnimation { duration: 1000 } } | size           | size           |
        | a member of an aliased font           | Tag   | Behavior on font.pixelSize { NumberAnimation { duration: 1000 } } | face.pixelSize | face.pixelSize |
        | a member of a font aliased twice      | Outer | Behavior on font.pixelSize { NumberAnimation { duration: 1000 } } | face.pixelSize | face.pixelSize |
        | a member of a font, held by its alias | Outer | Behavior on font.pixelSize { NumberAnimation { duration: 1000 } } | face.pixelSize | size           |

  Rule: An edit through an alias does what one of the property itself does

    Scenario Outline: `<was>` of an alias is edited to `<now>` under `<holder>`
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property bool on: false
          readonly property string is: <read>
          component Tag: Item {
            id: tag
            property alias wide: inner.width
            property alias wideAgain: tag.wide
            property alias size: inner.font.pixelSize
            property alias sizeAgain: tag.size
            property alias face: inner.font
            Text { id: inner }
          }
          Tag { id: plain }
          Tag { id: label; <was> }
          <holder>
        }
        """
      When the property "on" of "root" is set to true
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property bool on: false
          readonly property string is: <read>
          component Tag: Item {
            id: tag
            property alias wide: inner.width
            property alias wideAgain: tag.wide
            property alias size: inner.font.pixelSize
            property alias sizeAgain: tag.size
            property alias face: inner.font
            Text { id: inner }
          }
          Tag { id: plain }
          Tag { id: label; <now> }
          <holder>
        }
        """
      And a reload happens
      Then there is no reload error
      And the property "is" of "root" is "<on>"
      When the property "on" of "root" is set to false
      Then the property "is" of "root" is "<back>"
      When the property "n" of "root" is set to 10
      Then the property "is" of "root" is "<later>"
      And the log has no warnings

      Examples: Another binding, or a value
        | was               | now                        | holder                                                                               | read                 | on | back | later |
        | wideAgain: root.n | wideAgain: 20              | states: State { name: "on"; when: root.on; PropertyChanges { label.wideAgain: 50 } } | label.wideAgain + "" | 50 | 20   | 20    |
        | wideAgain: 5      | wideAgain: root.n + 3      | states: State { name: "on"; when: root.on; PropertyChanges { label.wide: 50 } }      | label.wideAgain + "" | 50 | 8    | 13    |
        | size: root.n      | size: 20                   | states: State { name: "on"; when: root.on; PropertyChanges { label.sizeAgain: 50 } } | label.sizeAgain + "" | 50 | 20   | 20    |
        | sizeAgain: root.n | sizeAgain: 20              | states: State { name: "on"; when: root.on; PropertyChanges { label.sizeAgain: 50 } } | label.sizeAgain + "" | 50 | 20   | 20    |
        | sizeAgain: 5      | sizeAgain: root.n + 3      | states: State { name: "on"; when: root.on; PropertyChanges { label.sizeAgain: 50 } } | label.sizeAgain + "" | 50 | 8    | 13    |
        | sizeAgain: root.n | size: root.n + 3           | states: State { name: "on"; when: root.on; PropertyChanges { label.sizeAgain: 50 } } | label.sizeAgain + "" | 50 | 8    | 13    |
        | sizeAgain: root.n | face.pixelSize: root.n + 3 | states: State { name: "on"; when: root.on; PropertyChanges { label.sizeAgain: 50 } } | label.sizeAgain + "" | 50 | 8    | 13    |

      Examples: Another member of the font is held
        | was                                   | now                                            | holder                                                                                   | read                                      | on      | back     | later    |
        | sizeAgain: root.n                     | sizeAgain: root.n + 3                          | states: State { name: "on"; when: root.on; PropertyChanges { label.face.italic: true } } | label.sizeAgain + " " + label.face.italic | 8 true  | 8 false  | 13 false |
        | sizeAgain: root.n                     | sizeAgain: 20                                  | states: State { name: "on"; when: root.on; PropertyChanges { label.face.italic: true } } | label.sizeAgain + " " + label.face.italic | 20 true | 20 false | 20 false |
        | sizeAgain: root.n; face.italic: false | sizeAgain: root.n + 3; face.italic: root.n > 7 | states: State { name: "on"; when: root.on; PropertyChanges { label.face.italic: true } } | label.sizeAgain + " " + label.face.italic | 8 true  | 8 false  | 13 true  |

      Examples: A Binding holds it
        | was               | now                   | holder                                                                         | read                                      | on     | back    | later    |
        | wideAgain: root.n | wideAgain: root.n + 3 | Binding { target: label; property: "wideAgain"; value: 50; when: root.on }     | label.wideAgain + ""                      | 50     | 8       | 13       |
        | size: root.n      | size: root.n + 3      | Binding { target: label; property: "sizeAgain"; value: 50; when: root.on }     | label.sizeAgain + ""                      | 50     | 8       | 13       |
        | sizeAgain: root.n | sizeAgain: root.n + 3 | Binding { target: label; property: "sizeAgain"; value: 50; when: root.on }     | label.sizeAgain + ""                      | 50     | 8       | 13       |
        | sizeAgain: root.n | sizeAgain: 20         | Binding { target: label; property: "size"; value: 50; when: root.on }          | label.sizeAgain + ""                      | 50     | 20      | 20       |
        | sizeAgain: root.n | sizeAgain: root.n + 3 | Binding { target: label; property: "face.italic"; value: true; when: root.on } | label.sizeAgain + " " + label.face.italic | 8 true | 8 false | 13 false |

      Examples: Nothing any more
        | was               | now | holder                                                                               | read                                       | on    | back | later |
        | wideAgain: root.n |     | states: State { name: "on"; when: root.on; PropertyChanges { label.wideAgain: 50 } } | (label.wideAgain === plain.wideAgain) + "" | false | true | true  |
        | size: root.n      |     | states: State { name: "on"; when: root.on; PropertyChanges { label.size: 50 } }      | (label.size === plain.size) + ""           | false | true | true  |
        | sizeAgain: root.n |     | states: State { name: "on"; when: root.on; PropertyChanges { label.sizeAgain: 50 } } | (label.sizeAgain === plain.sizeAgain) + "" | false | true | true  |
        | sizeAgain: root.n |     | Binding { target: label; property: "sizeAgain"; value: 50; when: root.on }           | (label.sizeAgain === plain.sizeAgain) + "" | false | true | true  |

    Scenario Outline: `deep.<alias>: <was>` is taken out, and the component's own is back
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property bool on: false
          readonly property string is: label.deep.<alias> + " " + label.deep.face.italic
          component Tag: Item {
            property alias wide: inner.width
            property alias size: inner.font.pixelSize
            property alias face: inner.font
            Text { id: inner; width: 9; font.pixelSize: 9; font.italic: true }
          }
          component Outer: Item { property alias deep: tag; Tag { id: tag } }
          Outer { id: label; deep.<alias>: <was> }
          states: State { name: "on"; when: root.on; PropertyChanges { label.deep.<alias>: 50 } }
        }
        """
      When the property "on" of "root" is set to true
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 5
          property bool on: false
          readonly property string is: label.deep.<alias> + " " + label.deep.face.italic
          component Tag: Item {
            property alias wide: inner.width
            property alias size: inner.font.pixelSize
            property alias face: inner.font
            Text { id: inner; width: 9; font.pixelSize: 9; font.italic: true }
          }
          component Outer: Item { property alias deep: tag; Tag { id: tag } }
          Outer { id: label }
          states: State { name: "on"; when: root.on; PropertyChanges { label.deep.<alias>: 50 } }
        }
        """
      And a reload happens
      Then there is no reload error
      And the property "is" of "root" is "50 true"
      When the property "on" of "root" is set to false
      Then the property "is" of "root" is "9 true"
      And the log has no warnings

      Examples:
        | alias | was    |
        | wide  | root.n |
        | wide  | 5      |
        | size  | root.n |
        | size  | 5      |
