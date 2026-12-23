# Sources:
#   https://doc.qt.io/qt-6/qtqml-javascript-dynamicobjectcreation.html#deleting-objects-dynamically
#   https://doc.qt.io/qt-6/qtqml-documents-scope.html
#   https://doc.qt.io/qt-6/qtqml-syntax-propertybinding.html
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1667

@qt-parity
Feature: The methods every object has
  Every object answers to toString(), destroy() and what JavaScript gives
  any object, whichever object it is and however a script reaches it. An
  object may be destroyed by a script that made it, or by one of the file
  that declares it inside another; any other belongs to what made it, and
  destroy() throws.

  Rule: A bare name is the method of the object the script belongs to

    Scenario Outline: <call> called by its bare name is <result>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int own: 1
          property string got
          property string bound: "" + (toString() === root.toString())
          function text() { }
          Component.onCompleted: got = "" + (<call>)
        }
        """
      Then the property "got" of "root" is "<result>"
      And the property "bound" of "root" is "true"

      Examples:
        | call                                | result   |
        | toString() === String(root)         | true     |
        | toLocaleString() === String(root)   | true     |
        | valueOf() === root                  | true     |
        | hasOwnProperty("own")               | true     |
        | hasOwnProperty("text")              | true     |
        | hasOwnProperty("width")             | true     |
        | hasOwnProperty("destroy")           | true     |
        | hasOwnProperty("nope")              | false    |
        | typeof toString                     | function |
        | typeof destroy                      | function |

    Scenario Outline: hasOwnProperty("<name>") of an object that declares none is <result>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          ListModel { id: rows }
          Component { id: part; Item { } }
          property var asked: [root, rows, part, Qt.application]
          property string got: asked.map(o => o.hasOwnProperty("<name>")).join(" ")
        }
        """
      Then the property "got" of "root" is "<result> <result> <result> <result>"

      Examples:
        | name                 | result |
        | toString             | true   |
        | destroy              | true   |
        | hasOwnProperty       | false  |
        | isPrototypeOf        | false  |
        | propertyIsEnumerable | false  |
        | toLocaleString       | false  |
        | valueOf              | false  |
        | constructor          | false  |
        | toJSON               | false  |

    Scenario Outline: A declared <member> is what a script reaches: <read> is <result>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got: "" + (<read>)
          QtObject { id: held; <member> }
        }
        """
      Then the property "got" of "root" is "<result>"

      Examples:
        | member                                            | read                             | result |
        | function hasOwnProperty(n) { return "mine " + n } | held.hasOwnProperty("x")         | mine x |
        | property string hasOwnProperty: "text"            | held.hasOwnProperty              | text   |
        | function toJSON() { return "mine" }               | JSON.parse(JSON.stringify(held)) | mine   |
        | property string toJSON: "text"                    | held.toJSON                      | text   |

    Scenario Outline: hasOwnProperty("<name>") of an object whose file declares <member> is true
      Given the file "Base.qml":
        """qml
        import QtQuick
        QtObject { <member> }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got: held.hasOwnProperty("<name>") + " " + more.hasOwnProperty("<name>")
          Base { id: held }
          Base { id: more; property int added: 1 }
        }
        """
      Then the property "got" of "root" is "true true"

      Examples:
        | name           | member                                |
        | toJSON         | function toJSON() { return "mine" }   |
        | toJSON         | property string toJSON: "text"        |
        | toLocaleString | function toLocaleString() { }         |
        | valueOf        | function valueOf() { return "mine" }  |

    Scenario: Each object's script has its own
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          component Part: QtObject { function text() { return toString() } }
          property QtObject held: Part { }
          property bool inner: false
          Item { id: kid; Component.onCompleted: root.inner = toString() === String(kid) && toString() !== String(root) }
          property bool part: held.text() === String(held)
        }
        """
      Then the property "inner" of "root" is true
      And the property "part" of "root" is true

    Scenario: A delegate's script has its own
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property bool same: false
          Repeater {
            model: ListModel { ListElement { name: "a" } }
            Text { id: row; Component.onCompleted: root.same = toString() === String(row) }
          }
        }
        """
      Then the property "same" of "root" is true

  Rule: destroy() refuses an object that belongs to what made it

    Scenario Outline: A script cannot destroy <what>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string kind
          property string error: "none"
          Loader { id: loader; sourceComponent: Item { } }
          Repeater { id: rows; model: 1; Item { } }
          Rectangle { id: box }
          function drop() {
            kind = typeof (<object>).destroy
            try { (<object>).destroy() } catch (e) { error = "" + e }
          }
        }
        """
      When the method "drop" of "root" is called
      And 10 milliseconds pass
      Then the property "kind" of "root" is "function"
      And the property "error" of "root" is "Error: Invalid attempt to destroy() an indestructible object"
      And the object "root" exists

      Examples:
        | what                 | object         |
        | the anchors          | root.anchors   |
        | a border             | box.border     |
        | a layer              | box.layer      |
        | the application      | Qt.application |
        | what a Loader loaded | loader.item    |
        | a delegate           | rows.itemAt(0) |

    Scenario Outline: The root cannot be destroyed while it completes: destroy(<argument>)
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string error: "none"
          Component.onCompleted: { try { destroy(<argument>) } catch (e) { error = e.message } }
        }
        """
      When 100 milliseconds pass
      Then the property "error" of "root" is "Invalid attempt to destroy() an indestructible object"

      Examples:
        | argument |
        |          |
        | 5        |

    # The parity runner makes the root with createObject(), so there a script may
    # destroy it. `qml6 Main.qml` refuses with this error.
    @ljos-only
    Scenario: The root cannot be destroyed once it is up
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string error: "none"
          function drop() { try { root.destroy() } catch (e) { error = "" + e } }
        }
        """
      When the method "drop" of "root" is called
      And 10 milliseconds pass
      Then the property "error" of "root" is "Error: Invalid attempt to destroy() an indestructible object"

    Scenario: An object a script makes is not the script's while it completes
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string early: "none"
          property string late: "none"
          Component {
            id: comp
            Item { Component.onCompleted: { try { destroy() } catch (e) { root.early = e.message } } }
          }
          Component.onCompleted: {
            const made = comp.createObject(root)
            try { made.destroy() } catch (e) { late = e.message }
          }
        }
        """
      Then the property "early" of "root" is "Invalid attempt to destroy() an indestructible object"
      And the property "late" of "root" is "none"

  Rule: destroy() takes what a file declares inside another object, and what a script made

    Scenario Outline: A script destroys <what>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          property int gone: 0
          property string error: "none"
          property var made
          component Counted: Item { Component.onDestruction: root.gone += 1 }
          property QtObject held: Counted { }
          Counted { id: kid; Counted { id: inner } }
          Button { id: button; contentItem: Counted { } }
          Component { id: comp; Counted { } }
          function drop() { try { (<object>).destroy() } catch (e) { error = e.message } }
        }
        """
      When the method "drop" of "root" is called
      And 10 milliseconds pass
      Then the property "error" of "root" is "none"
      And the property "gone" of "root" is <count>

      Examples:
        | what                              | object                    | count |
        | a child and what is in it         | kid                       | 2     |
        | a child of a child                | inner                     | 1     |
        | an object a property holds        | root.held                 | 1     |
        | a control's part                  | button.contentItem        | 1     |
        | what createObject() made          | comp.createObject(root)   | 1     |
        | what createObject() made for none | comp.createObject()       | 1     |

    Scenario: A script destroys what Qt.createQmlObject() made
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int gone: 0
          property string error: "none"
          Component.onCompleted: {
            const made = Qt.createQmlObject("import QtQuick; Item { Component.onDestruction: parent.gone += 1 }", root)
            try { made.destroy() } catch (e) { error = e.message }
          }
        }
        """
      When 10 milliseconds pass
      Then the property "error" of "root" is "none"
      And the property "gone" of "root" is 1

  Rule: A member declared under one of the two names leaves the object its own

    Scenario Outline: <declares> does not take the place of the object's own
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          Item { id: kid; objectName: "kid"; <declares> }
          property bool prints: kid.toString() === String(kid) && String(kid) !== "mine"
          property string kinds: typeof kid.toString + " " + typeof kid.destroy
          function drop() { kid.destroy() }
        }
        """
      Then the property "prints" of "root" is true
      And the property "kinds" of "root" is "function function"
      When the method "drop" of "root" is called
      And 10 milliseconds pass
      Then the object "root/kid" does not exist

      Examples:
        | declares                              |
        | function toString() { return "mine" } |
        | function destroy() { return "mine" }  |
        | property int toString: 5              |
        | property int destroy: 5               |
