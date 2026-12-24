# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-container.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-tabbar.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-swipeview.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-splitview.html
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity @api-QtQuick.Controls.Container.contentChildren @api-QtQuick.Controls.Container.count
Feature: What a container tells when its items change
  An item that comes or goes changes the number of a container's items and
  the list of them. Each is told of once, the number first, and whoever is
  told of the one finds the other changed too.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"; width: 400; height: 400
        property string log: ""; property Item host: null
        property int followed: host ? host.contentChildren.length : -1
        function use(name) { host = { box, tabs, pages, panes }[name]; log = "" }
        function said(what) { log += (log ? " " : "") + what + " " + host.contentChildren.length + "/" + host.count }
        function one() { return (host === tabs ? tab : item).createObject(null) }
        function add() { host.addItem(one()) } function insert() { host.insertItem(0, one()) }
        function push() { host.contentData.push(one()) } function move() { host.moveItem(0, 1) }
        function take() { host.takeItem(0) } function remove() { host.removeItem(host.itemAt(1)) }
        function pushAgain() { host.contentData.push(host.itemAt(0)) }
        function pushObject() { host.contentData.push(plain) }
        Component { id: item; Rectangle { } } Component { id: tab; TabButton { } } QtObject { id: plain }
        Connections {
          target: root.host
          function onCountChanged() { root.said("count") }
          function onContentChildrenChanged() { root.said("children") }
        }
        Container { id: box; contentItem: Row { } Rectangle { } Rectangle { } Rectangle { } }
        TabBar { id: tabs; TabButton { } TabButton { } TabButton { } }
        SwipeView { id: pages; Rectangle { } Rectangle { } Rectangle { } }
        SplitView { id: panes; Rectangle { } Rectangle { } Rectangle { } }
      }
      """

  @api-QtQuick.Controls.Container.addItem
  Scenario Outline: An item added to a <type> is told of once
    When the method "use" of "root" is called with "<name>"
    And the method "add" of "root" is called
    Then the property "log" of "root" is "count 4/4 children 4/4"
    And the property "followed" of "root" is 4

    Examples:
      | type      | name  |
      | Container | box   |
      | TabBar    | tabs  |
      | SwipeView | pages |
      | SplitView | panes |

  @api-QtQuick.Controls.Container.insertItem
  Scenario Outline: An item put in before those of a <type> is told of once
    When the method "use" of "root" is called with "<name>"
    And the method "insert" of "root" is called
    Then the property "log" of "root" is "count 4/4 children 4/4"
    And the property "followed" of "root" is 4

    Examples:
      | type      | name  |
      | Container | box   |
      | TabBar    | tabs  |
      | SwipeView | pages |
      | SplitView | panes |

  @api-QtQuick.Controls.Container.contentData
  Scenario Outline: An item pushed into the data of a <type> is told of once
    When the method "use" of "root" is called with "<name>"
    And the method "push" of "root" is called
    Then the property "log" of "root" is "count 4/4 children 4/4"
    And the property "followed" of "root" is 4

    Examples:
      | type      | name  |
      | Container | box   |
      | TabBar    | tabs  |
      | SwipeView | pages |
      | SplitView | panes |

  @api-QtQuick.Controls.Container.moveItem
  Scenario Outline: An item of a <type> that moves changes the list and not the number
    When the method "use" of "root" is called with "<name>"
    And the method "move" of "root" is called
    Then the property "log" of "root" is "children 3/3"
    And the property "followed" of "root" is 3

    Examples:
      | type      | name  |
      | Container | box   |
      | TabBar    | tabs  |
      | SwipeView | pages |
      | SplitView | panes |

  @api-QtQuick.Controls.Container.takeItem
  Scenario Outline: An item taken out of a <type> is told of once
    When the method "use" of "root" is called with "<name>"
    And the method "take" of "root" is called
    Then the property "log" of "root" is "count 2/2 children 2/2"
    And the property "followed" of "root" is 2

    Examples:
      | type      | name  |
      | Container | box   |
      | TabBar    | tabs  |
      | SwipeView | pages |
      | SplitView | panes |

  @api-QtQuick.Controls.Container.removeItem
  Scenario Outline: An item removed from a <type> is told of once
    When the method "use" of "root" is called with "<name>"
    And the method "remove" of "root" is called
    Then the property "log" of "root" is "count 2/2 children 2/2"
    And the property "followed" of "root" is 2

    Examples:
      | type      | name  |
      | Container | box   |
      | TabBar    | tabs  |
      | SwipeView | pages |
      | SplitView | panes |

  Scenario Outline: An item that a <type> has already is not told of again
    When the method "use" of "root" is called with "<name>"
    And the method "pushAgain" of "root" is called
    Then the property "log" of "root" is ""
    And the property "followed" of "root" is 3

    Examples:
      | type      | name  |
      | Container | box   |
      | TabBar    | tabs  |
      | SwipeView | pages |
      | SplitView | panes |

  Scenario Outline: An object that is no item does not change the items of a <type>
    When the method "use" of "root" is called with "<name>"
    And the method "pushObject" of "root" is called
    Then the property "log" of "root" is ""
    And the property "followed" of "root" is 3

    Examples:
      | type      | name  |
      | Container | box   |
      | TabBar    | tabs  |
      | SwipeView | pages |
      | SplitView | panes |
