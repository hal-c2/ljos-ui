# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-pane.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-applicationwindow.html
#   https://doc.qt.io/qt-6/qml-list.html
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A script puts an item in the place of another in the content of a control
  An entry of the content of a pane, a popup or a window can be assigned.
  The new item goes into the content item where the old one was, and the
  old one is the child of nothing. The lists of a plain item do not take
  this.

  Rule: A Pane and a Popup

    @api-QtQuick.Controls.Pane.contentChildren
    @api-QtQuick.Controls.Popup.contentChildren
    Scenario Outline: <edit> on the <list> of a <control>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string seen
          <control> { id: box; Item { id: a; objectName: "a" } Item { id: b; objectName: "b" } }
          Item { id: c; objectName: "c" }
          function names(list) { return Array.from(list).map(o => o.objectName).join("") || "none" }
          function edit() {
            const l = box.<list>
            <edit>
            const all = [box.contentChildren, box.contentData, box.contentItem.children]
            seen = all.map(names).join(" ") + " " + (a.parent === null) + " " + (b.parent === null)
          }
        }
        """
      When the method "edit" of "root" is called
      Then the property "seen" of "root" is "<seen>"
      And the log has no warnings

      Examples:
        | control  | list            | edit              | seen                 |
        | Pane     | contentChildren | l[0] = c          | cb cb cb true false  |
        | Pane     | contentChildren | l[1] = c          | ac ac ac false true  |
        | Pane     | contentChildren | l.splice(0, 1, c) | cb cb cb true false  |
        | Pane     | contentChildren | l[0] = a          | ab ab ab false false |
        | Pane     | contentData     | l[0] = c          | cb cb cb true false  |
        | Pane     | contentData     | l.splice(1, 1, c) | ac ac ac false true  |
        | GroupBox | contentChildren | l[0] = c          | cb cb cb true false  |
        | Page     | contentData     | l[0] = c          | cb cb cb true false  |
        | Popup    | contentChildren | l[0] = c          | cb cb cb true false  |
        | Popup    | contentChildren | l.splice(0, 1, c) | cb cb cb true false  |
        | Popup    | contentData     | l[1] = c          | ac ac ac false true  |

      Examples: Qt replaces the entries of a control's list one after the other when they move, and drops the rest
        | control  | list            | edit              | seen                     |
        | Pane     | contentChildren | l.splice(0, 0, c) | c c c true true          |
        | Pane     | contentChildren | l.splice(0, 1)    | none none none true true |
        | Pane     | contentChildren | l[l.length] = c   | ab ab ab false false     |
        | Pane     | contentData     | l.splice(0, 0, c) | c c c true true          |
        | Pane     | contentData     | l.splice(0, 1)    | none none none true true |
        | Pane     | contentData     | l[l.length] = c   | ab ab ab false false     |
        | Frame    | contentChildren | l.splice(0, 0, c) | c c c true true          |
        | Frame    | contentChildren | l.splice(0, 1)    | none none none true true |
        | Frame    | contentChildren | l[l.length] = c   | ab ab ab false false     |
        | GroupBox | contentData     | l.splice(0, 0, c) | c c c true true          |
        | GroupBox | contentData     | l.splice(0, 1)    | none none none true true |
        | GroupBox | contentData     | l[l.length] = c   | ab ab ab false false     |
        | Page     | contentChildren | l.splice(0, 0, c) | c c c true true          |
        | Page     | contentChildren | l.splice(0, 1)    | none none none true true |
        | Page     | contentChildren | l[l.length] = c   | ab ab ab false false     |
        | Popup    | contentChildren | l.splice(0, 0, c) | c c c true true          |
        | Popup    | contentChildren | l.splice(0, 1)    | none none none true true |
        | Popup    | contentChildren | l[l.length] = c   | ab ab ab false false     |
        | Popup    | contentData     | l.splice(0, 0, c) | c c c true true          |
        | Popup    | contentData     | l.splice(0, 1)    | none none none true true |
        | Popup    | contentData     | l[l.length] = c   | ab ab ab false false     |

    Scenario Outline: <edit> on the <list> of a pane with three
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string seen
          Pane {
            id: box
            Item { objectName: "a" }
            Item { objectName: "b" }
            Item { objectName: "c" }
          }
          Item { id: i; objectName: "i" }
          function names(list) { return Array.from(list).map(o => o.objectName).join("") || "none" }
          function edit() {
            const l = box.<list>
            <edit>
            seen = names(l) + " " + names(box.contentItem.children)
          }
        }
        """
      When the method "edit" of "root" is called
      Then the property "seen" of "root" is "<seen>"

      Examples: The entries that stay are replaced one after the other here as well
        | list            | edit              | seen      |
        | contentChildren | l.splice(0, 1)    | none none |
        | contentChildren | l.splice(0, 2)    | none none |
        | contentChildren | l.splice(1, 1)    | a a       |
        | contentChildren | l.splice(0, 0, i) | i i       |
        | contentChildren | l.splice(0, 1, i) | ibc ibc   |
        | contentChildren | l.shift()         | none none |
        | contentData     | l.splice(0, 1)    | none none |
        | contentData     | l.splice(1, 1)    | a a       |
        | contentData     | l.splice(0, 0, i) | i i       |
        | contentData     | l.splice(0, 1, i) | ibc ibc   |

    Scenario Outline: A <control> put in its own <list> leaves it as it is
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string seen
          <control> { id: box; Item { objectName: "a" } Item { objectName: "b" } }
          function names(list) { return Array.from(list).map(o => o.objectName).join("") || "none" }
          function edit() {
            box.<list>[0] = box
            seen = names(box.<list>) + " " + names(box.contentItem.children)
          }
        }
        """
      When the method "edit" of "root" is called
      Then the property "seen" of "root" is "ab ab"

      # Qt takes the old entry out before it finds that the new one has no place.
      @qt-diverges
      Examples:
        | control | list            |
        | Pane    | contentChildren |
        | Pane    | contentData     |

  Rule: An ApplicationWindow

    @api-QtQuick.Controls.ApplicationWindow.contentData
    Scenario Outline: <edit> on the contentData of a window
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        ApplicationWindow {
          id: win
          objectName: "win"
          property string seen
          property Item c: Item { objectName: "c" }
          Item { id: a; objectName: "a" }
          Item { id: b; objectName: "b" }
          function names(list) { return Array.from(list).map(o => o.objectName).join("") }
          function edit() {
            const l = win.contentData
            <edit>
            seen = names(l) + " " + names(contentItem.children) + " " + (a.parent === null)
          }
        }
        """
      When the method "edit" of "win" is called
      Then the property "seen" of "win" is "<seen>"
      And the log has no warnings

      Examples:
        | edit              | seen        |
        | l[0] = c          | cb cb true  |
        | l.splice(0, 1, c) | cb cb true  |
        | l[1] = c          | ac ac false |

  Rule: A plain Item

    @api-QtQuick.Item.data
    Scenario Outline: <list> keeps its entries
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string seen
          property Item c: Item { objectName: "c" }
          Item { id: a; objectName: "a" }
          Item { objectName: "b" }
          function edit() {
            const l = root.<list>
            l[0] = c
            let threw = false
            try { l.splice(0, 1, c) } catch (e) { threw = e instanceof TypeError }
            seen = threw + " " + l[0].objectName + " " + l.length + " " + (a.parent === root)
          }
        }
        """
      When the method "edit" of "root" is called
      Then the property "seen" of "root" is "true a 2 true"

      Examples:
        | list     |
        | children |
        | data     |
