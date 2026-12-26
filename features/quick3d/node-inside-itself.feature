# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick3d-object3d.html#data-prop
#   https://doc.qt.io/qt-6/qml-qtquick3d-object3d.html#parent-prop
#   https://github.com/hal-c2/ljos-ui/issues/1675
# The Qt docs do not say what a node put inside itself does. Measured on Qt 6.12.1 (qml6): it is
# refused with a warning and keeps the parent it had.

@qt-parity
Feature: A node cannot be put inside itself
  The nodes of a 3D scene are a tree. Putting a node in the `data` of
  another moves it there. One that would go into itself, or into a node
  it holds, stays where it is, and what else the list was given goes in.

  Scenario Outline: A script that <what>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick3D
      Item {
        id: root; objectName: "root"
        property string said
        function name(o) { return o ? o.objectName : "none" }
        function tree() { return [outer, inner, a, b].map(o => name(o.parent)).join(" ") }
        function act() { <script>; said = tree() }
        Node {
          id: top; objectName: "top"
          Node {
            id: outer; objectName: "outer"
            Node { id: inner; objectName: "inner" }
          }
          Node { id: a; objectName: "a" }
          Node { id: b; objectName: "b" }
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "said" of "root" is "<parents>"

    Examples:
      | what                                       | script                                      | parents             |
      | puts a node in another                     | a.data.push(b)                              | top outer top a     |
      | puts a node in one it holds                | inner.data.push(outer)                      | top outer top top   |
      | puts a node in itself                      | a.data.push(a)                              | top outer top top   |
      | gives a node one it holds for a parent     | outer.parent = inner                        | top outer top top   |
      | puts two nodes in each other               | a.data.push(b); b.data.push(a)              | top outer top a     |
      | gives a list with a node that cannot go in | inner.data = [outer, a]                     | top outer inner top |
      | takes a node out                           | a.data.push(b); a.data = []                 | top outer top none  |
      | puts a node in one it held before          | a.data.push(b); a.data = []; b.data.push(a) | top outer b none    |

  @qt-diverges
  # Qt takes the entry out and gives the list its other entries again before it finds that the node
  # has no place there, so its list has them twice. Ljós asks first.
  Scenario Outline: A node put in the place of an entry of the data of <what> leaves it as it was
    Given the QML:
      """qml
      import QtQuick
      import QtQuick3D
      Item {
        id: root; objectName: "root"
        property string said
        function name(o) { return o ? o.objectName : "none" }
        function act() {
          <script>
          said = Array.from(outer.data, name).join("") + " " + [outer, a, b].map(o => name(o.parent)).join(" ")
        }
        Node {
          id: top; objectName: "top"
          Node {
            id: outer; objectName: "outer"
            Node { id: a; objectName: "a" }
            Node { id: b; objectName: "b" }
          }
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "said" of "root" is "ab top outer outer"

    Examples:
      | what            | script                |
      | itself          | outer.data[0] = outer |
      | a node it is in | outer.data[1] = top   |

  @qt-diverges
  # Qt lists the refused node in `data` all the same, where a walk down the nodes meets it again.
  Scenario Outline: The data of a node does not list <what>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick3D
      Item {
        id: root; objectName: "root"
        property string said
        function act() { <script>; said = inner.data.length + " " + (outer.parent === top) }
        Node {
          id: top
          Node {
            id: outer
            Node { id: inner }
          }
          Node { id: a }
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "said" of "root" is "<said>"

    Examples:
      | what                           | script                  | said   |
      | itself                         | inner.data.push(inner)  | 0 true |
      | the node it is in              | inner.data.push(outer)  | 0 true |
      | the node it is in, but another | inner.data = [outer, a] | 1 true |
