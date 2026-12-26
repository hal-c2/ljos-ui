# Sources:
#   https://doc.qt.io/qt-6/qml-list.html
#   https://doc.qt.io/qt-6/qqmllistproperty.html
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#states-prop
#   https://github.com/hal-c2/ljos-ui/issues/1912
# The Qt docs do not say what a list does with an object that is not of its type, or which lists
# have room for a null. Every scenario was run on Qt.
# Verified on Qt 6.11.2 and 6.12.1

@qt-parity
Feature: The list of a native type holds objects of its type
  An object of another type is warned about and is not in the list. A list that is only kept,
  like `Item.states`, has a `null` in its place, and takes a `null` it is given. A list whose
  owner does something with each entry, like `Item.children`, leaves both out.

  Rule: What a script puts in

    Scenario Outline: <type>.<list> given a Timer and a null
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import QtQml.Models
        Item {
          id: root
          objectName: "root"
          property string seen: ""
          property <type> host: <type> {}
          property Component one: Component { <entry> {} }
          property Timer timer: Timer { objectName: "t" }
          function look() {
            seen += "[" + Array.from(host.<list>, o => o ? "it" : String(o)).join(" ") + "] "
          }
          function act() {
            host.<list>.push(timer); look()
            host.<list>.push(null); look()
            host.<list> = [timer]; look()
            host.<list> = [null]; look()
            host.<list> = timer; look()
            host.<list> = [timer, one.createObject(root)]; look()
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "seen" of "root" is "<seen> "
      And the log has 4 warnings matching "Cannot append QQmlTimer\(0x[0-9a-f]+, name = .t.\) to a QML list of <class>\*"

      Examples: Lists that have room for a null
        | type            | list         | entry           | class                   | seen                                              |
        | Item            | states       | State           | QQuickState             | [null] [null null] [null] [null] [null] [null it] |
        | StateGroup      | states       | State           | QQuickState             | [null] [null null] [null] [null] [null] [null it] |
        | Transition      | animations   | NumberAnimation | QQuickAbstractAnimation | [null] [null null] [null] [null] [null] [null it] |
        | Gradient        | stops        | GradientStop    | QQuickGradientStop      | [null] [null null] [null] [null] [null] [null it] |
        | Path            | pathElements | PathLine        | QQuickPathElement       | [null] [null null] [null] [null] [null] [null it] |
        | SpriteSequence  | sprites      | Sprite          | QQuickSprite            | [null] [null null] [null] [null] [null] [null it] |
        | AnchorAnimation | targets      | Item            | QQuickItem              | [null] [null null] [null] [null] [null] [null it] |

      Examples: Lists that have none
        | type                | list              | entry           | class                   | seen                |
        | Item                | children          | Item            | QQuickItem              | [] [] [] [] [] [it] |
        | Item                | transitions       | Transition      | QQuickTransition        | [] [] [] [] [] [it] |
        | Item                | transform         | Rotation        | QQuickTransform         | [] [] [] [] [] [it] |
        | StateGroup          | transitions       | Transition      | QQuickTransition        | [] [] [] [] [] [it] |
        | ParallelAnimation   | animations        | NumberAnimation | QQuickAbstractAnimation | [] [] [] [] [] [it] |
        | SequentialAnimation | animations        | NumberAnimation | QQuickAbstractAnimation | [] [] [] [] [] [it] |
        | Flickable           | flickableChildren | Item            | QQuickItem              | [] [] [] [] [] [it] |
        | Pane                | contentChildren   | Item            | QQuickItem              | [] [] [] [] [] [it] |
        | Popup               | contentChildren   | Item            | QQuickItem              | [] [] [] [] [] [it] |
        | ButtonGroup         | buttons           | Button          | QQuickAbstractButton    | [] [] [] [] [] [it] |
        | ActionGroup         | actions           | Action          | QQuickAction            | [] [] [] [] [] [it] |

    @api-Qt.labs.platform.MenuBar.menus
    Scenario: A type of the same name in another module is another type
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import Qt.labs.platform as P
        Item {
          id: root
          objectName: "root"
          property string seen: ""
          P.MenuBar { id: bar }
          Menu { id: other }
          P.Menu { id: own }
          function act() {
            for (const given of [[other], [own]]) {
              bar.menus = given
              seen += Array.from(bar.menus, m => m === own ? "own" : "other").join("") + " "
            }
            bar.menus.push(other)
            seen += bar.menus.length
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "seen" of "root" is " own 1"
      And the log has 2 warnings matching "Cannot append .* to a QML list of QQuickLabsPlatformMenu\*"

    Scenario Outline: <type>.<list> takes any object, and <null>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          property string seen: ""
          property <type> host: <type> {}
          property Timer timer: Timer {}
          function look() {
            seen += "[" + Array.from(host.<list>, o => o ? "it" : String(o)).join(" ") + "] "
          }
          function act() {
            host.<list>.push(timer); look()
            host.<list> = [timer]; look()
            host.<list> = [null]; look()
            host.<list> = [null, timer]; look()
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "seen" of "root" is "<seen> "
      And the log has 0 warnings matching "Cannot append"

      Examples:
        | type            | list        | null          | seen                       |
        | NumberAnimation | targets     | a null        | [it] [it] [null] [null it] |
        | PropertyAction  | targets     | a null        | [it] [it] [null] [null it] |
        | Item            | data        | leaves it out | [it] [it] [] [it]          |
        | Pane            | contentData | leaves it out | [it] [it] [] [it]          |

    Scenario Outline: An entry replaced, <write>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string seen: ""
          Timer { id: timer; objectName: "t" }
          states: [State { name: "a" }, State { name: "b" }]
          transitions: [Transition { from: "a" }, Transition { from: "b" }]
          State { id: s; name: "i" }
          Transition { id: t; from: "i" }
          function act() {
            <write>
            seen = states.map(o => o ? o.name : "null") + " " + transitions.map(o => o.from)
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "seen" of "root" is "<seen>"
      And the log has <warnings> warnings matching "Cannot (insert|splice|unshift|append) QQmlTimer\(0x[0-9a-f]+, name = .t.\) (to|into) a QML list of QQuick(State|Transition)\*"

      Examples:
        | write                  | seen       | warnings |
        | states[0] = s          | i,b a,b    | 0        |
        | states[0] = timer      | null,b a,b | 1        |
        | states[0] = null       | null,b a,b | 0        |
        | states[0] = 1          | a,b a,b    | 0        |
        | states.splice(0, 1, s) | i,b a,b    | 0        |
        | transitions[0] = t     | a,b i,b    | 0        |
        | transitions[0] = timer | a,b b      | 1        |
        | transitions[0] = null  | a,b b      | 0        |
        | transitions[1] = t     | a,b a,i    | 0        |

    Scenario Outline: What is neither an object nor null leaves the entries: <write>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string seen: ""
          states: [State { name: "a" }, State { name: "b" }]
          transitions: [Transition { from: "a" }, Transition { from: "b" }]
          Item { objectName: "a" }
          Item { objectName: "b" }
          function act() {
            try { <write> } catch (e) { seen = e.message.replace(/"/g, "'") + " " }
            seen += states.map(o => o ? o.name : "null") + " " + transitions.map(o => o.from)
            seen += " " + children.map(o => o.objectName)
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "seen" of "root" is "<seen>"
      And the log has no warnings

      Examples:
        | write                      | seen                                                                   |
        | states[1] = "x"            | a,b a,b a,b                                                            |
        | states[0] = ({})           | a,b a,b a,b                                                            |
        | states[0] = undefined      | Value is undefined and could not be converted to an object a,b a,b a,b |
        | states.fill(1)             | Cannot assign to read-only property '0' a,b a,b a,b                    |
        | states.fill(undefined)     | Value is undefined and could not be converted to an object a,b a,b a,b |
        | transitions[1] = 1         | a,b a,b a,b                                                            |
        | transitions[1] = undefined | Value is undefined and could not be converted to an object a,b a,b a,b |
        | transitions.fill({}, 1)    | Cannot assign to read-only property '1' a,b a,b a,b                    |
        | children[0] = 1            | a,b a,b a,b                                                            |
        | children[0] = undefined    | a,b a,b a,b                                                            |
        | children.fill(1)           | Cannot assign to read-only property '0' a,b a,b a,b                    |

  Rule: What reads such a list steps over a null

    Scenario: A state and an animation beside nulls
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int reached: 0
          states: State { name: "on"; PropertyChanges { root.reached: 5 } }
          transitions: Transition { id: way; NumberAnimation { property: "reached"; duration: 20 } }
          function act() {
            states.unshift(null)
            states.push(null)
            way.animations.unshift(null)
            state = "on"
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "reached" of "root" becomes 5 within 1000 milliseconds
      And the property "states.length" of "root" is 3
      And the log has no warnings

    # qml6 6.11.2 and 6.12.1 crash when they draw a gradient that has a null among its stops.
    # Ljós draws the stops that are there.
    @qt-diverges
    Scenario: A gradient with a null among its stops is drawn with the others
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          objectName: "root"
          width: 40; height: 40
          gradient: Gradient {
            id: shade
            GradientStop { position: 0; color: "#ff0000" }
            GradientStop { position: 1; color: "#ff0000" }
          }
          function act() { shade.stops.unshift(null); shade.stops.push(null) }
        }
        """
      When the method "act" of "root" is called
      Then the pixel at 20, 20 of the window is "#ff0000"
      And the log has no warnings
