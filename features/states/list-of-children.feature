# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#children-prop
#   https://doc.qt.io/qt-6/qml-qtqml-binding.html#restoreMode-prop
#   https://doc.qt.io/qt-6/qml-qtquick-propertychanges.html#restoreEntryValues-prop
#   https://github.com/hal-c2/ljos-ui/issues/1675
# The Qt docs do not say what is left in a list of children after a state or a Binding that gave
# it others has gone. Measured on Qt 6.12.1: the entries are not put back as a value is. A list
# that follows something follows it again; one that does not keeps what it was given, unless the
# Binding restores values.

@qt-parity
Feature: A state or a Binding gives an item other children for a while
  The items a list of children is given are the item's, and the ones it
  had have no parent, for as long as nothing gives the list others.

  Background:
    Given the file "Noted.qml":
      """qml
      import QtQuick
      Item {
        property bool on: false
        property bool second: false
        property bool which: false
        property Item holder
        property var items: []
        property string seen: ""
        width: 100; height: 100
        // The names in a list of children, then how many of the items the holder has.
        function note(list) {
          let names = []
          for (let i = 0; i < list.length; ++i) names.push(list[i].objectName)
          const held = items.filter(o => o.parent === holder).length
          seen += (seen ? " " : "") + names + ":" + held
        }
      }
      """

  Scenario Outline: <what> lets go of children that were declared
    Given the QML:
      """qml
      import QtQuick
      Noted {
        id: root
        objectName: "root"
        holder: inner
        items: [own, other]
        function move() {
          note(inner.children)
          on = true
          note(inner.children)
          on = false
          note(inner.children)
        }
        Item { id: other; objectName: "other" }
        Item {
          id: inner
          Item { id: own; objectName: "own" }
        }
        <given>
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | what                                 | given                                                                                                   | seen                  |
      | A state                              | states: State { when: root.on; PropertyChanges { inner.children: [other] } }                            | own:1 other:1 other:1 |
      | A state that restores no entries     | states: State { when: root.on; PropertyChanges { restoreEntryValues: false; inner.children: [other] } } | own:1 other:1 other:1 |
      | A Binding with RestoreNone           | Binding { when: root.on; restoreMode: Binding.RestoreNone; inner.children: [other] }                    | own:1 other:1 other:1 |
      | A Binding with RestoreBinding        | Binding { when: root.on; restoreMode: Binding.RestoreBinding; inner.children: [other] }                 | own:1 other:1 other:1 |
      | A Binding with RestoreValue          | Binding { when: root.on; restoreMode: Binding.RestoreValue; inner.children: [other] }                   | own:1 other:1 own:1   |
      | A Binding with RestoreBindingOrValue | Binding { when: root.on; restoreMode: Binding.RestoreBindingOrValue; inner.children: [other] }          | own:1 other:1 own:1   |

  Scenario Outline: <what> lets go of children that follow something, which has changed
    Given the QML:
      """qml
      import QtQuick
      Noted {
        id: root
        objectName: "root"
        holder: inner
        items: [one, two, other]
        function move() {
          on = true
          note(inner.children)
          which = true
          note(inner.children)
          on = false
          note(inner.children)
          which = false
          note(inner.children)
        }
        Item { id: one; objectName: "one" }
        Item { id: two; objectName: "two" }
        Item { id: other; objectName: "other" }
        Item { id: inner; children: root.which ? [two] : [one] }
        <given>
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | what                                 | given                                                                                                   | seen                            |
      | A state                              | states: State { when: root.on; PropertyChanges { inner.children: [other] } }                            | other:1 other:1 two:1 one:1     |
      | A state that restores no entries     | states: State { when: root.on; PropertyChanges { restoreEntryValues: false; inner.children: [other] } } | other:1 other:1 other:1 other:1 |
      | A Binding with RestoreNone           | Binding { when: root.on; restoreMode: Binding.RestoreNone; inner.children: [other] }                    | other:1 other:1 other:1 other:1 |
      | A Binding with RestoreBinding        | Binding { when: root.on; restoreMode: Binding.RestoreBinding; inner.children: [other] }                 | other:1 other:1 two:1 one:1     |
      | A Binding with RestoreValue          | Binding { when: root.on; restoreMode: Binding.RestoreValue; inner.children: [other] }                   | other:1 other:1 other:1 other:1 |
      | A Binding with RestoreBindingOrValue | Binding { when: root.on; restoreMode: Binding.RestoreBindingOrValue; inner.children: [other] }          | other:1 other:1 two:1 one:1     |

  Scenario Outline: Children written while <what> holds a list that <has>
    Given the QML:
      """qml
      import QtQuick
      Noted {
        id: root
        objectName: "root"
        holder: inner
        items: [one, two, other]
        function move() {
          on = true
          inner.children = [two]
          note(inner.children)
          on = false
          note(inner.children)
        }
        Item { id: one; objectName: "one" }
        Item { id: two; objectName: "two" }
        Item { id: other; objectName: "other" }
        Item { id: inner<bound> }
        <given>
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | what                                 | has            | bound             | given                                                                                          | seen        |
      | a state                              | has no binding |                   | states: State { when: root.on; PropertyChanges { inner.children: [other] } }                   | two:1 two:1 |
      | a Binding with RestoreNone           | has no binding |                   | Binding { when: root.on; restoreMode: Binding.RestoreNone; inner.children: [other] }           | two:1 two:1 |
      | a Binding with RestoreBinding        | has no binding |                   | Binding { when: root.on; restoreMode: Binding.RestoreBinding; inner.children: [other] }        | two:1 two:1 |
      | a Binding with RestoreValue          | has no binding |                   | Binding { when: root.on; restoreMode: Binding.RestoreValue; inner.children: [other] }          | two:1 two:1 |
      | a Binding with RestoreBindingOrValue | has no binding |                   | Binding { when: root.on; restoreMode: Binding.RestoreBindingOrValue; inner.children: [other] } | two:1 two:1 |
      | a state                              | has a binding  | ; children: [one] | states: State { when: root.on; PropertyChanges { inner.children: [other] } }                   | two:1 one:1 |
      | a Binding with RestoreNone           | has a binding  | ; children: [one] | Binding { when: root.on; restoreMode: Binding.RestoreNone; inner.children: [other] }           | two:1 two:1 |
      | a Binding with RestoreBinding        | has a binding  | ; children: [one] | Binding { when: root.on; restoreMode: Binding.RestoreBinding; inner.children: [other] }        | two:1 two:1 |
      | a Binding with RestoreValue          | has a binding  | ; children: [one] | Binding { when: root.on; restoreMode: Binding.RestoreValue; inner.children: [other] }          | two:1 two:1 |
      | a Binding with RestoreBindingOrValue | has a binding  | ; children: [one] | Binding { when: root.on; restoreMode: Binding.RestoreBindingOrValue; inner.children: [other] } | two:1 two:1 |

  Scenario Outline: A binding given while <what> holds a list that <has>
    Given the QML:
      """qml
      import QtQuick
      Noted {
        id: root
        objectName: "root"
        holder: inner
        items: [one, two, other]
        function move() {
          on = true
          inner.children = Qt.binding(() => root.which ? [one] : [two])
          note(inner.children)
          on = false
          note(inner.children)
          which = true
          note(inner.children)
        }
        Item { id: one; objectName: "one" }
        Item { id: two; objectName: "two" }
        Item { id: other; objectName: "other" }
        Item { id: inner<bound> }
        <given>
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | what                                 | has            | bound             | given                                                                                          | seen              |
      | a state                              | has no binding |                   | states: State { when: root.on; PropertyChanges { inner.children: [other] } }                   | two:1 two:1 two:1 |
      | a Binding with RestoreNone           | has no binding |                   | Binding { when: root.on; restoreMode: Binding.RestoreNone; inner.children: [other] }           | two:1 two:1 one:1 |
      | a Binding with RestoreBinding        | has no binding |                   | Binding { when: root.on; restoreMode: Binding.RestoreBinding; inner.children: [other] }        | two:1 two:1 one:1 |
      | a Binding with RestoreValue          | has no binding |                   | Binding { when: root.on; restoreMode: Binding.RestoreValue; inner.children: [other] }          | two:1 two:1 one:1 |
      | a Binding with RestoreBindingOrValue | has no binding |                   | Binding { when: root.on; restoreMode: Binding.RestoreBindingOrValue; inner.children: [other] } | two:1 two:1 one:1 |
      | a state                              | has a binding  | ; children: [one] | states: State { when: root.on; PropertyChanges { inner.children: [other] } }                   | two:1 one:1 one:1 |
      | a Binding with RestoreNone           | has a binding  | ; children: [one] | Binding { when: root.on; restoreMode: Binding.RestoreNone; inner.children: [other] }           | two:1 two:1 one:1 |
      | a Binding with RestoreBinding        | has a binding  | ; children: [one] | Binding { when: root.on; restoreMode: Binding.RestoreBinding; inner.children: [other] }        | two:1 two:1 one:1 |
      | a Binding with RestoreValue          | has a binding  | ; children: [one] | Binding { when: root.on; restoreMode: Binding.RestoreValue; inner.children: [other] }          | two:1 two:1 one:1 |
      | a Binding with RestoreBindingOrValue | has a binding  | ; children: [one] | Binding { when: root.on; restoreMode: Binding.RestoreBindingOrValue; inner.children: [other] } | two:1 two:1 one:1 |

  Scenario Outline: Of two Bindings with <mode> the later one lets go first
    Given the QML:
      """qml
      import QtQuick
      Noted {
        id: root
        objectName: "root"
        holder: inner
        items: [own, two, other]
        function move() {
          on = true
          note(inner.children)
          second = true
          note(inner.children)
          second = false
          note(inner.children)
          on = false
          note(inner.children)
        }
        Item { id: two; objectName: "two" }
        Item { id: other; objectName: "other" }
        Item {
          id: inner
          Item { id: own; objectName: "own" }
        }
        Binding { when: root.on; restoreMode: Binding.<mode>; inner.children: [other] }
        Binding { when: root.second; restoreMode: Binding.<mode>; inner.children: [two] }
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | mode                  | seen                          |
      | RestoreNone           | other:1 two:1 two:1 two:1     |
      | RestoreBinding        | other:1 two:1 other:1 other:1 |
      | RestoreValue          | other:1 two:1 two:1 two:1     |
      | RestoreBindingOrValue | other:1 two:1 other:1 own:1   |

  Scenario Outline: Of two Bindings that give <form> with <mode> the <order> one lets go first of a list that <has>
    Given the QML:
      """qml
      import QtQuick
      Noted {
        id: root
        objectName: "root"
        holder: inner
        items: [own, two, other]
        function move() {
          <given>
          on = true
          second = true
          note(inner.children)
          <first> = false
          note(inner.children)
          <then> = false
          note(inner.children)
        }
        Item { id: own; objectName: "own" }
        Item { id: two; objectName: "two" }
        Item { id: other; objectName: "other" }
        Item { id: inner<bound> }
        <one>
        <two>
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | form      | mode                  | order   | has            | bound             | given                  | first  | then   | one                                                                                                                      | two                                                                                                                        | seen                  |
      | a value   | RestoreNone           | earlier | has a binding  | ; children: [own] |                        | on     | second | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreNone }           | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreNone }           | two:1 two:1 two:1     |
      | a value   | RestoreBinding        | earlier | has a binding  | ; children: [own] |                        | on     | second | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreBinding }        | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreBinding }        | two:1 two:1 two:1     |
      | a value   | RestoreValue          | earlier | has a binding  | ; children: [own] |                        | on     | second | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreValue }          | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreValue }          | two:1 two:1 other:1   |
      | a value   | RestoreBindingOrValue | earlier | has a binding  | ; children: [own] |                        | on     | second | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreBindingOrValue } | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreBindingOrValue } | two:1 two:1 other:1   |
      | a value   | RestoreNone           | earlier | has no binding |                   | inner.children = [own] | on     | second | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreNone }           | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreNone }           | two:1 two:1 two:1     |
      | a value   | RestoreBinding        | earlier | has no binding |                   | inner.children = [own] | on     | second | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreBinding }        | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreBinding }        | two:1 two:1 two:1     |
      | a value   | RestoreValue          | earlier | has no binding |                   | inner.children = [own] | on     | second | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreValue }          | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreValue }          | two:1 two:1 other:1   |
      | a value   | RestoreBindingOrValue | earlier | has no binding |                   | inner.children = [own] | on     | second | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreBindingOrValue } | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreBindingOrValue } | two:1 two:1 other:1   |
      | a binding | RestoreNone           | earlier | has a binding  | ; children: [own] |                        | on     | second | Binding { when: root.on; restoreMode: Binding.RestoreNone; inner.children: [other] }                                     | Binding { when: root.second; restoreMode: Binding.RestoreNone; inner.children: [two] }                                     | two:1 two:1 two:1     |
      | a binding | RestoreBinding        | earlier | has a binding  | ; children: [own] |                        | on     | second | Binding { when: root.on; restoreMode: Binding.RestoreBinding; inner.children: [other] }                                  | Binding { when: root.second; restoreMode: Binding.RestoreBinding; inner.children: [two] }                                  | two:1 two:1 other:1   |
      | a binding | RestoreValue          | earlier | has a binding  | ; children: [own] |                        | on     | second | Binding { when: root.on; restoreMode: Binding.RestoreValue; inner.children: [other] }                                    | Binding { when: root.second; restoreMode: Binding.RestoreValue; inner.children: [two] }                                    | two:1 two:1 two:1     |
      | a binding | RestoreBindingOrValue | earlier | has a binding  | ; children: [own] |                        | on     | second | Binding { when: root.on; restoreMode: Binding.RestoreBindingOrValue; inner.children: [other] }                           | Binding { when: root.second; restoreMode: Binding.RestoreBindingOrValue; inner.children: [two] }                           | two:1 two:1 other:1   |
      | a value   | RestoreNone           | later   | has a binding  | ; children: [own] |                        | second | on     | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreNone }           | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreNone }           | two:1 two:1 two:1     |
      | a value   | RestoreBinding        | later   | has a binding  | ; children: [own] |                        | second | on     | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreBinding }        | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreBinding }        | two:1 two:1 two:1     |
      | a value   | RestoreValue          | later   | has a binding  | ; children: [own] |                        | second | on     | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreValue }          | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreValue }          | two:1 other:1 other:1 |
      | a value   | RestoreBindingOrValue | later   | has a binding  | ; children: [own] |                        | second | on     | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreBindingOrValue } | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreBindingOrValue } | two:1 other:1 own:1   |
      | a value   | RestoreNone           | later   | has no binding |                   | inner.children = [own] | second | on     | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreNone }           | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreNone }           | two:1 two:1 two:1     |
      | a value   | RestoreBinding        | later   | has no binding |                   | inner.children = [own] | second | on     | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreBinding }        | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreBinding }        | two:1 two:1 two:1     |
      | a value   | RestoreValue          | later   | has no binding |                   | inner.children = [own] | second | on     | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreValue }          | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreValue }          | two:1 other:1 own:1   |
      | a value   | RestoreBindingOrValue | later   | has no binding |                   | inner.children = [own] | second | on     | Binding { target: inner; property: "children"; value: other; when: root.on; restoreMode: Binding.RestoreBindingOrValue } | Binding { target: inner; property: "children"; value: two; when: root.second; restoreMode: Binding.RestoreBindingOrValue } | two:1 other:1 own:1   |

  Scenario Outline: <what> lets go of what a Pane holds
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Noted {
        id: root
        objectName: "root"
        holder: pane.contentItem
        items: [own, other]
        function move() {
          on = true
          note(pane.contentChildren)
          on = false
          note(pane.contentChildren)
        }
        Item { id: other; objectName: "other" }
        Pane {
          id: pane
          Item { id: own; objectName: "own" }
        }
        <given>
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | what                                 | given                                                                                                | seen            |
      | A state                              | states: State { when: root.on; PropertyChanges { pane.contentChildren: [other] } }                   | other:1 other:1 |
      | A Binding with RestoreNone           | Binding { when: root.on; restoreMode: Binding.RestoreNone; pane.contentChildren: [other] }           | other:1 other:1 |
      | A Binding with RestoreBinding        | Binding { when: root.on; restoreMode: Binding.RestoreBinding; pane.contentChildren: [other] }        | other:1 other:1 |
      | A Binding with RestoreValue          | Binding { when: root.on; restoreMode: Binding.RestoreValue; pane.contentChildren: [other] }          | other:1 own:1   |
      | A Binding with RestoreBindingOrValue | Binding { when: root.on; restoreMode: Binding.RestoreBindingOrValue; pane.contentChildren: [other] } | other:1 own:1   |
