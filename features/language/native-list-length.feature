# Sources:
#   https://doc.qt.io/qt-6/qml-list.html
#   https://doc.qt.io/qt-6/qqmllistproperty.html
#   https://github.com/hal-c2/ljos-ui/issues/1911
# The Qt docs do not say what a list does with a length it has no entries for, or which functions
# of an array a list whose entries are not replaced has. Every scenario was run on Qt.
# Verified on Qt 6.11.2 and 6.12.1, but for what the notes below say.

@qt-parity
Feature: The list of a native type made longer, and put in another order
  A list that has room for a null is filled with them. Any other says that it has none, and stays
  as it is. The lists that are the item tree have no way to replace an entry, so what would move
  one is refused before it starts.

  Rule: Longer without a push

    Scenario Outline: <type>.<list>, <act>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          property string seen: ""
          property <type> host: <type> {}
          property Component one: Component { <entry> { objectName: "i" } }
          function act() {
            const l = host.<list>, i = one.createObject(root)
            l.push(one.createObject(root, { objectName: "a" }))
            l.push(one.createObject(root, { objectName: "b" }))
            let got
            try { <act>; got = "ok" } catch (e) { got = String(e) }
            const all = Array.from(l, o => o ? o.objectName : "null")
            seen = got + ": " + (all.join("") || "none")
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "seen" of "root" is "<seen>"

      Examples: A list with room for a null
        | type       | list         | entry           | act                             | seen           |
        | Item       | states       | State           | l.length = 4                    | ok: abnullnull |
        | Item       | states       | State           | Array.prototype.push.call(l, i) | ok: abnull     |
        | StateGroup | states       | State           | l.length = 3                    | ok: abnull     |
        | Transition | animations   | NumberAnimation | l.length = 3                    | ok: abnull     |
        | Gradient   | stops        | GradientStop    | l.length = 3                    | ok: abnull     |
        | Path       | pathElements | PathLine        | l.length = 3                    | ok: abnull     |

      Examples: A list without
        | type              | list            | entry           | act                             | seen                                            |
        | Item              | children        | Item            | l.length = 3                    | TypeError: List doesn't append null objects: ab |
        | Item              | children        | Item            | Array.prototype.push.call(l, i) | TypeError: List doesn't append null objects: ab |
        | Item              | data            | Item            | l.length = 3                    | TypeError: List doesn't append null objects: ab |
        | Item              | data            | Item            | Array.prototype.push.call(l, i) | TypeError: List doesn't append null objects: ab |
        | Item              | transitions     | Transition      | l.length = 3                    | TypeError: List doesn't append null objects: ab |
        | Item              | transitions     | Transition      | Array.prototype.push.call(l, i) | TypeError: List doesn't append null objects: ab |
        | ParallelAnimation | animations      | NumberAnimation | l.length = 3                    | TypeError: List doesn't append null objects: ab |
        | Pane              | contentChildren | Item            | l.length = 3                    | TypeError: List doesn't append null objects: ab |
        | Pane              | contentChildren | Item            | Array.prototype.push.call(l, i) | TypeError: List doesn't append null objects: ab |
        | ButtonGroup       | buttons         | Button          | l.length = 3                    | TypeError: List doesn't append null objects: ab |
        | ButtonGroup       | buttons         | Button          | Array.prototype.push.call(l, i) | TypeError: List doesn't append null objects: ab |

      Examples: A write past the end adds nothing and says nothing
        | type        | list            | entry      | act             | seen   |
        | Item        | children        | Item       | l[l.length] = i | ok: ab |
        | Item        | children        | Item       | l[5] = i        | ok: ab |
        | Item        | data            | Item       | l[l.length] = i | ok: ab |
        | Item        | transitions     | Transition | l[l.length] = i | ok: ab |
        | Pane        | contentChildren | Item       | l[l.length] = i | ok: ab |
        | ButtonGroup | buttons         | Button     | l[l.length] = i | ok: ab |

      Examples: Shorter, and as long as it is
        | type        | list            | entry  | act          | seen     |
        | Item        | states          | State  | l.length = 1 | ok: a    |
        | Item        | children        | Item   | l.length = 1 | ok: a    |
        | Item        | children        | Item   | l.length = 2 | ok: ab   |
        | Item        | children        | Item   | l.pop()      | ok: a    |
        | ButtonGroup | buttons         | Button | l.pop()      | ok: a    |
        | Pane        | contentChildren | Item   | l.length = 0 | ok: none |

      Examples: A length no list can have
        | type        | list        | entry      | act                   | seen                                 |
        | Item        | states      | State      | l.length = 1e30       | RangeError: Invalid list length.: ab |
        | Item        | states      | State      | l.length = 4294967296 | RangeError: Invalid list length.: ab |
        | Item        | states      | State      | l.length = -1         | RangeError: Invalid list length.: ab |
        | Item        | states      | State      | l.length = 1.5        | RangeError: Invalid list length.: ab |
        | Item        | states      | State      | l.length = 2.5        | RangeError: Invalid list length.: ab |
        | Item        | states      | State      | l.length = NaN        | RangeError: Invalid list length.: ab |
        | Item        | children    | Item       | l.length = 1e30       | RangeError: Invalid list length.: ab |
        | Item        | children    | Item       | l.length = -1         | RangeError: Invalid list length.: ab |
        | Item        | children    | Item       | l.length = 1.5        | RangeError: Invalid list length.: ab |
        | Item        | transitions | Transition | l.length = 1e30       | RangeError: Invalid list length.: ab |
        | Item        | transitions | Transition | l.length = -1         | RangeError: Invalid list length.: ab |
        | Item        | transitions | Transition | l.length = 1.5        | RangeError: Invalid list length.: ab |
        | ButtonGroup | buttons     | Button     | l.length = 1e30       | RangeError: Invalid list length.: ab |
        | ButtonGroup | buttons     | Button     | l.length = -1         | RangeError: Invalid list length.: ab |
        | ButtonGroup | buttons     | Button     | l.length = 1.5        | RangeError: Invalid list length.: ab |

    # Qt has no limit: it fills the list until the memory is gone, and the application with it.
    # Ljós fills a list up to 16777216 entries.
    @qt-diverges
    Scenario Outline: A length that would take all memory: <act>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string seen: ""
          states: [State { name: "a" }, State { name: "b" }]
          function act() {
            const l = states
            let got
            try { <act>; got = "ok" } catch (e) { got = String(e) }
            seen = got + ": " + l.length + " " + l[0].name + l[1].name
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "seen" of "root" is "RangeError: Invalid list length.: 2 ab"

      Examples:
        | act                   |
        | l.length = 16777217   |
        | l.length = 4294967295 |

    # Qt 6.11.2 lets a write past the end of `states` go without a word, as it does for every
    # native list. 6.12.1 crashes there. Ljós does what 6.11.2 does.
    @qt-diverges
    Scenario Outline: A write past the end of <type>.<list>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string seen: ""
          property <type> host: <type> {}
          property Component one: Component { <entry> {} }
          function act() {
            host.<list>[0] = one.createObject(root)
            host.<list>[3] = one.createObject(root)
            seen = "length " + host.<list>.length
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "seen" of "root" is "length 0"
      And the log has no warnings

      Examples:
        | type              | list       | entry           |
        | Item              | states     | State           |
        | Gradient          | stops      | GradientStop    |
        | Transition        | animations | NumberAnimation |
        | ParallelAnimation | animations | NumberAnimation |
        | NumberAnimation   | targets    | Item            |

  Rule: The functions of an array that move entries

    Scenario Outline: <act> on <type>.<list>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          property string seen: ""
          property <type> host: <type> {}
          property Component one: Component { <entry> {} }
          function names(l) { return Array.from(l, o => o.objectName).join("") || "none" }
          function act() {
            const l = host.<list>, i = one.createObject(root, { objectName: "i" })
            for (const n of ["a", "b", "c"]) l.push(one.createObject(root, { objectName: n }))
            const by = (x, y) => x.objectName < y.objectName ? 1 : -1
            let got
            try { got = <act> } catch (e) { got = String(e) }
            seen = (got && got.length !== undefined && typeof got !== "string" ? names(got)
              : got && got.objectName || got) + " " + names(l)
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "seen" of "root" is "<seen>"

      Examples: A list that is only kept
        | type | list   | entry | act               | seen      |
        | Item | states | State | l.splice(0, 0, i) | none iabc |
        | Item | states | State | l.splice(0, 1, i) | a ibc     |
        | Item | states | State | l.splice(1, 1)    | b ac      |
        | Item | states | State | l.splice(-2)      | bc a      |
        | Item | states | State | l.shift()         | a bc      |
        | Item | states | State | l.unshift(i)      | 4 iabc    |
        | Item | states | State | l.reverse()       | cba cba   |
        | Item | states | State | l.sort(by)        | cba cba   |
        | Item | states | State | l.fill(i, 1)      | aii aii   |

      Examples: A list whose entries are not replaced
        | type      | list              | entry | act               | seen                                                  |
        | Item      | children          | Item  | l.splice(0, 0, i) | TypeError: List doesn't define a Replace function abc |
        | Item      | children          | Item  | l.splice(0, 1)    | TypeError: List doesn't define a Replace function abc |
        | Item      | children          | Item  | l.shift()         | TypeError: List doesn't define a Replace function abc |
        | Item      | children          | Item  | l.unshift(i)      | TypeError: List doesn't define a Replace function abc |
        | Item      | children          | Item  | l.sort(by)        | TypeError: List doesn't define a Replace function abc |
        | Item      | data              | Item  | l.splice(0, 1)    | TypeError: List doesn't define a Replace function abc |
        | Item      | resources         | Timer | l.splice(0, 1)    | TypeError: List doesn't define a Replace function abc |
        | Flickable | flickableChildren | Item  | l.shift()         | TypeError: List doesn't define a Replace function abc |
        | Item      | children          | Item  | (l[0] = i, l[0])  | a abc                                                 |

      Examples: A list without room for a null loses the last entry
        | type | list        | entry      | act               | seen     |
        | Item | transitions | Transition | l.splice(0, 0, i) | none iab |
        | Item | transitions | Transition | l.splice(0, 1, i) | a ibc    |
        | Item | transitions | Transition | l.splice(0, 1)    | a bc     |

      Examples: An unshift, which only a list with room for a null takes
        | type              | list            | entry           | act               | seen                                            |
        | Item              | transitions     | Transition      | l.unshift(i)      | TypeError: List doesn't append null objects abc |
        | Item              | transitions     | Transition      | l.unshift(i, i)   | TypeError: List doesn't append null objects abc |
        | Item              | transitions     | Transition      | l.unshift()       | 3 abc                                           |
        | ParallelAnimation | animations      | NumberAnimation | l.unshift(i)      | TypeError: List doesn't append null objects abc |
        | ParallelAnimation | animations      | NumberAnimation | l.unshift(i, i)   | TypeError: List doesn't append null objects abc |
        | Item              | transform       | Rotation        | l.unshift(i)      | TypeError: List doesn't append null objects abc |
        | ButtonGroup       | buttons         | Button          | l.unshift(i)      | TypeError: List doesn't append null objects abc |
        | Pane              | contentChildren | Item            | l.unshift(i)      | TypeError: List doesn't append null objects abc |
        | Transition        | animations      | NumberAnimation | l.unshift(i)      | 4 iabc                                          |
        | Transition        | animations      | NumberAnimation | l.unshift(i, i)   | 5 iiabc                                         |
        | Transition        | animations      | NumberAnimation | l.splice(0, 0, i) | none iabc                                       |

    # Qt moves the entries of `buttons` and `contentChildren` by replacing one after the other. An
    # entry that is in the list already is not put in again, so sorting three leaves two, or one.
    # Ljós keeps all of them.
    @qt-diverges
    Scenario Outline: <type>.<list> keeps every entry through <act>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          property string seen: ""
          property <type> host: <type> {}
          property Component one: Component { <entry> {} }
          function act() {
            const l = host.<list>
            for (const n of ["a", "b", "c"]) l.push(one.createObject(root, { objectName: n }))
            const by = (x, y) => x.objectName < y.objectName ? 1 : -1
            <act>
            seen = Array.from(l, o => o.objectName).join("")
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "seen" of "root" is "cba"

      Examples:
        | type        | list            | entry    | act         |
        | ButtonGroup | buttons         | Button   | l.sort(by)  |
        | ButtonGroup | buttons         | Button   | l.reverse() |
        | ActionGroup | actions         | Action   | l.sort(by)  |
        | ActionGroup | actions         | Action   | l.reverse() |
        | Item        | transform       | Rotation | l.sort(by)  |
        | Pane        | contentChildren | Item     | l.sort(by)  |
        | Pane        | contentChildren | Item     | l.reverse() |

    # In Qt a member that is taken out on the way leaves its group: the group has no checked
    # button then, also when the button is put in again, and loses the entries that are in the
    # list twice meanwhile. Ljós moves the entries, and a member leaves when it is out at the end.
    @qt-diverges
    Scenario Outline: The checked member of a <group> after <act>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string seen: ""
          <member> { id: a; objectName: "a"; checkable: true }
          <member> { id: b; objectName: "b"; checkable: true }
          <member> { id: c; objectName: "c"; checkable: true }
          <member> { id: i; objectName: "i"; checkable: true }
          <group> { id: group; <list>: [a, b, c] }
          function act() {
            b.checked = true
            const l = group.<list>, by = (x, y) => x.objectName < y.objectName ? 1 : -1
            <act>
            const now = group.<checked>
            seen = Array.from(l, o => o.objectName).join("") + " " + (now ? now.objectName : "none")
              + " " + b.checked
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "seen" of "root" is "<seen>"

      Examples:
        | group       | member | list    | checked       | act                         | seen       |
        | ButtonGroup | Button | buttons | checkedButton | l.sort(by)                  | cba b true |
        | ButtonGroup | Button | buttons | checkedButton | l.sort((x, y) => -by(x, y)) | abc b true |
        | ButtonGroup | Button | buttons | checkedButton | l.reverse()                 | cba b true |
        | ButtonGroup | Button | buttons | checkedButton | l.splice(0, 1)              | bc b true  |
        | ButtonGroup | Button | buttons | checkedButton | l.splice(0, 1, i)           | ibc b true |
        | ButtonGroup | Button | buttons | checkedButton | l.shift()                   | bc b true  |
        | ButtonGroup | Button | buttons | checkedButton | l[0] = i                    | ibc b true |
        | ButtonGroup | Button | buttons | checkedButton | l[0] = b                    | bc b true  |
        | ButtonGroup | Button | buttons | checkedButton | l[1] = b                    | abc b true |
        | ActionGroup | Action | actions | checkedAction | l.sort(by)                  | cba b true |
        | ActionGroup | Action | actions | checkedAction | l.reverse()                 | cba b true |
        | ActionGroup | Action | actions | checkedAction | l.splice(0, 1)              | bc b true  |
        | ActionGroup | Action | actions | checkedAction | l[0] = b                    | bc b true  |

    Scenario: A button taken out leaves the group
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string seen: ""
          ButtonGroup { id: group; buttons: [a, b] }
          Button { id: a; checkable: true; checked: true }
          Button { id: b; checkable: true }
          function act() {
            group.buttons.pop()
            b.checked = true
            seen = group.buttons.length + " " + a.checked + " " + b.checked + " " + (b.ButtonGroup.group === null)
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "seen" of "root" is "1 true true true"

    Scenario: A model loses its rows with its children
      Given the QML:
        """qml
        import QtQuick
        import QtQml.Models
        Item {
          objectName: "root"
          property string seen: ""
          ObjectModel { id: rows; Item { objectName: "a" } Item { objectName: "b" } }
          function act() {
            rows.children.pop()
            seen = rows.count + " " + rows.get(0).objectName + " " + rows.children.length
          }
        }
        """
      When the method "act" of "root" is called
      Then the property "seen" of "root" is "1 a 1"
