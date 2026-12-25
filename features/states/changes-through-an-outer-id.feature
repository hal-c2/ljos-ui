# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-binding.html
#   https://doc.qt.io/qt-6/qml-qtquick-propertychanges.html
#   https://doc.qt.io/qt-6/qtqml-documents-scope.html
# Verified on Qt 6.11.2 and 6.12.1 (qml, offscreen).

@api-QtQml.Binding @api-QtQuick.PropertyChanges
Feature: A Binding or a PropertyChanges that names an object of the component around it
  A component sees the ids of the one it is written in, and so do the `id.property: value` of a
  Binding and of a PropertyChanges in it. The nearest object of that id has the value.

  @qt-parity
  Rule: An id of the component around names its object

    Scenario Outline: In a component a Loader makes, <written> gives <what>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int n: 30
          Rectangle { id: box; objectName: "box"; width: 1; border.width: 1 }
          Loader {
            sourceComponent: Component {
              Item { state: "on"; <inside> }
            }
          }
        }
        """
      Then the property "<property>" of "box" is <first>
      When the property "n" of "root" is set to 45
      Then the property "<property>" of "box" is <then>
      And the log has no warning matching "non-existent"

      Examples:
        | written           | what     | property     | first | then | inside                                                                     |
        | a Binding         | a value  | width        | 50    | 50   | Binding { box.width: 50 }                                                  |
        | a Binding         | a result | width        | 60    | 90   | Binding { box.width: root.n * 2 }                                          |
        | a Binding         | a member | border.width | 5     | 5    | Binding { box.border.width: 5 }                                            |
        | a PropertyChanges | a value  | width        | 50    | 50   | states: State { name: "on"; PropertyChanges { box.width: 50 } }            |
        | a PropertyChanges | a result | width        | 60    | 90   | states: State { name: "on"; PropertyChanges { box.width: root.n * 2 } }    |
        | a PropertyChanges | a member | border.width | 5     | 5    | states: State { name: "on"; PropertyChanges { box.border.width: 5 } }      |

    Scenario: A component two deep names an id of the outermost
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int n: 30
          Rectangle { id: box; objectName: "box"; width: 1 }
          Loader {
            sourceComponent: Component {
              Item { Loader { sourceComponent: Component { Item { Binding { box.width: root.n } } } } }
            }
          }
        }
        """
      Then the property "width" of "box" is 30
      When the property "n" of "root" is set to 45
      Then the property "width" of "box" is 45

    Scenario: The delegate whose condition holds has its value there
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int current: 1
          Rectangle { id: box; objectName: "box"; width: 1 }
          Repeater {
            model: 3
            delegate: Item {
              required property int index
              Binding { box.width: 40 + index; when: root.current === index }
            }
          }
        }
        """
      Then the property "width" of "box" is 41
      When the property "current" of "root" is set to 2
      Then the property "width" of "box" is 42
      When the property "current" of "root" is set to 5
      Then the property "width" of "box" is 1

    Scenario: Leaving the state puts back what the outer object had
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property bool on: true
          Rectangle { id: box; objectName: "box"; width: 1 }
          Loader {
            sourceComponent: Component {
              Item { states: State { when: root.on; PropertyChanges { box.width: 50 } } }
            }
          }
        }
        """
      Then the property "width" of "box" is 50
      When the property "on" of "root" is set to false
      Then the property "width" of "box" is 1

  @qt-parity
  Rule: The nearest object of the id is the one named

    Scenario Outline: An id of the component itself hides the outer one from <written>
      Given the QML:
        """qml
        import QtQuick
        Item {
          Rectangle { id: box; objectName: "outer"; width: 1 }
          Loader {
            sourceComponent: Component {
              Item {
                state: "on"
                Rectangle { id: box; objectName: "inner"; width: 2 }
                <inside>
              }
            }
          }
        }
        """
      Then the property "width" of "inner" is 50
      And the property "width" of "outer" is 1

      Examples:
        | written           | inside                                                          |
        | a Binding         | Binding { box.width: 50 }                                       |
        | a PropertyChanges | states: State { name: "on"; PropertyChanges { box.width: 50 } } |

  @qt-parity
  Rule: A name that is both an id and a group of the target

    Scenario Outline: <written> gives "border.width" to the <owner>
      Given the QML:
        """qml
        import QtQuick
        Item {
          Rectangle { id: border; objectName: "named"; width: 1 }
          Rectangle { id: box; objectName: "box"; border.width: 1 }
          Item { state: "on"; <beside> }
          Loader { sourceComponent: Component { Item { state: "on"; <inside> } } }
        }
        """
      Then the property "width" of "named" is <named>
      And the property "border.width" of "box" is <box>

      Examples:
        | written                             | owner            | named | box | beside                                                                          | inside                                                                          |
        | A Binding beside the id             | object of the id | 7     | 1   | Binding { target: box; border.width: 7 }                                        |                                                                                 |
        | A Binding in a component inside     | object of the id | 7     | 1   |                                                                                 | Binding { target: box; border.width: 7 }                                        |
        | A state beside the id               | target           | 1     | 7   | states: State { name: "on"; PropertyChanges { target: box; border.width: 7 } }  |                                                                                 |
        | A state in a component inside       | target           | 1     | 7   |                                                                                 | states: State { name: "on"; PropertyChanges { target: box; border.width: 7 } }  |
        | A state whose target is null        | object of the id | 7     | 1   | states: State { name: "on"; PropertyChanges { target: null; border.width: 7 } } |                                                                                 |
        | A state inside whose target is null | object of the id | 7     | 1   |                                                                                 | states: State { name: "on"; PropertyChanges { target: null; border.width: 7 } } |

  @qt-parity
  Rule: Where a component is used, the ids there are in sight too

    Background:
      Given the file "Widens.qml":
        """qml
        import QtQuick
        Item { Binding { box.width: 22 } }
        """
      And the file "Changes.qml":
        """qml
        import QtQuick
        Item { state: "on"; states: State { name: "on"; PropertyChanges { box.width: 33 } } }
        """

    Scenario Outline: <written> names an id of the file that uses it
      Given the QML:
        """qml
        import QtQuick
        Item {
          Rectangle { id: box; objectName: "box"; width: 1 }
          component Inline: Item { Binding { box.width: 50 } }
          <user> { }
        }
        """
      Then the property "width" of "box" is <width>

      Examples:
        | written                          | user    | width |
        | A Binding in another file        | Widens  | 22    |
        | A PropertyChanges in another file | Changes | 33    |
        | A Binding in an inline component | Inline  | 50    |

  # qml 6.11.2 and 6.12.1 crash as the handler is given.
  @qt-diverges
  Rule: A handler may be given through an outer id

    Scenario: The outer object's handler lasts as long as the state
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property bool on: true
          property int pings: 0
          QtObject { id: source; objectName: "source"; signal ping() }
          Loader {
            sourceComponent: Component {
              Item { states: State { when: root.on; PropertyChanges { source.onPing: root.pings++ } } }
            }
          }
        }
        """
      When the method "ping" of "source" is called
      Then the property "pings" of "root" is 1
      When the property "on" of "root" is set to false
      And the method "ping" of "source" is called
      Then the property "pings" of "root" is 1
