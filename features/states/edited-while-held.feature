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
