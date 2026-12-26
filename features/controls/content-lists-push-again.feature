# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-pane.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-applicationwindow.html
#   https://github.com/hal-c2/ljos-ui/issues/1872
# The Qt docs do not say what a push of an item that is in the content already does. Every
# scenario was run on Qt.
# Verified on Qt 6.11.2 and 6.12.1

@qt-parity
Feature: An item pushed to the content of a control it is in
  An item a script pushes to the `contentChildren` it is in goes to their
  end, as one pushed to `children` does. Pushed to `contentData` it stays
  where it is. No list has it twice.

  Rule: Panes and popups

    @api-QtQuick.Controls.Pane.contentChildren
    @api-QtQuick.Controls.Popup.contentChildren
    Scenario Outline: <push> on the <list> of a <control>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root
          objectName: "root"
          property string seen
          property string parents
          <control> {
            id: box
            Item { id: a; objectName: "a"; onParentChanged: root.parents += parent ? "in" : "out-" }
            Item { id: b; objectName: "b" }
          }
          Item { id: x; objectName: "x" }
          function names(list) { return Array.from(list).map(o => o.objectName).join("") }
          function push() {
            parents = ""
            const got = box.<list>.<push>
            const all = [box.contentChildren, box.contentData, box.contentItem.children]
            seen = [got, ...all.map(names), parents || "stays"].join(" ")
          }
        }
        """
      When the method "push" of "root" is called
      Then the property "seen" of "root" is "<seen>"
      And the log has <warnings> warnings matching "List didn't append all objects"

      Examples:
        | control  | list            | push       | seen                 | warnings |
        | Pane     | contentChildren | push(a)    | 2 ba ba ba out-in    | 1        |
        | Pane     | contentChildren | push(b)    | 2 ab ab ab stays     | 1        |
        | Pane     | contentChildren | push(a, b) | 2 ab ab ab out-in    | 1        |
        | Pane     | contentChildren | push(x)    | 3 abx abx abx stays  | 0        |
        | Pane     | contentChildren | push(a, x) | 3 bax bax bax out-in | 1        |
        | Pane     | contentData     | push(a)    | 2 ab ab ab stays     | 1        |
        | Pane     | contentData     | push(a, x) | 3 abx abx abx stays  | 1        |
        | Frame    | contentChildren | push(a)    | 2 ba ba ba out-in    | 1        |
        | GroupBox | contentChildren | push(a)    | 2 ba ba ba out-in    | 1        |
        | GroupBox | contentData     | push(a)    | 2 ab ab ab stays     | 1        |
        | Page     | contentChildren | push(a)    | 2 ba ba ba out-in    | 1        |
        | Page     | contentData     | push(a)    | 2 ab ab ab stays     | 1        |
        | Popup    | contentChildren | push(a)    | 2 ba ba ba out-in    | 1        |
        | Popup    | contentChildren | push(a, x) | 3 bax bax bax out-in | 1        |
        | Popup    | contentData     | push(a)    | 2 ab ab ab stays     | 1        |
        | Dialog   | contentChildren | push(a)    | 2 ba ba ba out-in    | 1        |
        | Dialog   | contentData     | push(a)    | 2 ab ab ab stays     | 1        |

  Rule: A window, a view and a box of buttons

    @api-QtQuick.Controls.ApplicationWindow.contentData
    Scenario Outline: <push> on the contentData of a window
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        ApplicationWindow {
          objectName: "win"
          property string seen
          property Item other: Item { objectName: "x" }
          Item { id: a; objectName: "a" }
          Item { id: b; objectName: "b" }
          function names(list) { return Array.from(list).map(o => o.objectName).join("") }
          function push() {
            const got = contentData.<push>
            seen = [got, names(contentData), names(contentItem.children)].join(" ")
          }
        }
        """
      When the method "push" of "win" is called
      Then the property "seen" of "win" is "<seen>"
      And the log has 1 warning matching "List didn't append all objects"

      Examples:
        | push           | seen      |
        | push(a)        | 2 ab ab   |
        | push(a, b, a)  | 2 ab ab   |
        | push(a, other) | 3 abx abx |

    @api-QtQuick.Controls.ScrollView.contentChildren
    Scenario Outline: <push> on the contentChildren of a ScrollView
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        ScrollView {
          objectName: "view"
          property string seen
          property Item other: Item { objectName: "x" }
          Item { id: a; objectName: "a" }
          Item { id: b; objectName: "b" }
          function names(list) { return Array.from(list).map(o => o.objectName).join("") }
          function push() {
            const got = contentChildren.<push>
            seen = [got, names(contentChildren), names(a.parent.children)].join(" ")
          }
        }
        """
      When the method "push" of "view" is called
      Then the property "seen" of "view" is "<seen>"
      And the log has 1 warning matching "List didn't append all objects"

      Examples:
        | push           | seen      |
        | push(a)        | 2 ba ba   |
        | push(b)        | 2 ab ab   |
        | push(a, other) | 3 bax bax |

    # Qt has only one of the two lists here: an `ApplicationWindow` has no `contentChildren`, and
    # the `contentData` of a `ScrollView` is always empty. Ljós has both, and keeps them in one
    # order, as Qt does in a pane and a popup.
    @qt-diverges
    @api-QtQuick.Controls.ApplicationWindow.contentData
    @api-QtQuick.Controls.ScrollView.contentData
    Scenario Outline: After <push> both lists of <control> are in one order
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        <control> {
          objectName: "box"
          property string seen
          property Item other: Item { objectName: "x" }
          Item { id: a; objectName: "a" }
          Item { id: b; objectName: "b" }
          function names(list) { return Array.from(list).map(o => o.objectName).join("") }
          function push() {
            const got = <push>
            const all = [contentChildren, contentData, a.parent.children]
            seen = [got, ...all.map(names)].join(" ")
          }
        }
        """
      When the method "push" of "box" is called
      Then the property "seen" of "box" is "<seen>"
      And the log has 1 warning matching "List didn't append all objects"

      Examples:
        | control           | push                           | seen          |
        | ApplicationWindow | contentChildren.push(a)        | 2 ba ba ba    |
        | ApplicationWindow | contentChildren.push(b)        | 2 ab ab ab    |
        | ApplicationWindow | contentChildren.push(a, other) | 3 bax bax bax |
        | ApplicationWindow | contentData.push(a)            | 2 ab ab ab    |
        | ScrollView        | contentChildren.push(a)        | 2 ba ba ba    |
        | ScrollView        | contentChildren.push(b)        | 2 ab ab ab    |
        | ScrollView        | contentChildren.push(a, other) | 3 bax bax bax |
        | ScrollView        | contentData.push(a)            | 2 ab ab ab    |

    @api-QtQuick.Controls.DialogButtonBox.contentData
    Scenario Outline: <push> on the contentData of a DialogButtonBox
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        DialogButtonBox {
          objectName: "box"
          property string seen
          Button { id: a; objectName: "a" }
          Button { id: b; objectName: "b" }
          function names(list) { return Array.from(list).map(o => o.objectName).join("") }
          function push() {
            const got = contentData.<push>
            seen = [got, names(contentChildren), names(contentData), count].join(" ")
          }
        }
        """
      When the method "push" of "box" is called
      Then the property "seen" of "box" is "<seen>"
      And the log has 1 warning matching "List didn't append all objects"

      Examples:
        | push       | seen      |
        | push(a)    | 2 ab ab 2 |
        | push(b, a) | 2 ab ab 2 |
