# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html (delegateModel, popup)
#   https://doc.qt.io/qt-6/qml-qtquick-controls-searchfield.html (delegateModel, popup)
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html
#   https://github.com/hal-c2/ljos-ui/issues/1880
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: A view elsewhere shows a popup's rows before the popup opens
  A combo box's or a search field's `delegateModel` can be the model of a
  view that is not in the popup. That view shows the rows from the start.
  The popup makes none while it is closed, and once it opens its list takes
  the rows it shows, as each row is one object in one place.

  `here` is the names of the rows in sight in the view, `there` of those in
  the popup, and `made` how many rows were made.

  Background:
    Given the file "Entry.qml":
      """qml
      import QtQuick.Controls.Basic
      ItemDelegate { objectName: "d" + index; width: 90; height: 20; text: "r" + index }
      """
    And the file "ListPopup.qml":
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Popup {
        id: own
        property var rows: null
        width: 90; height: 300; padding: 0
        contentItem: ListView { model: own.rows }
      }
      """
    And the file "Views.qml":
      """qml
      import QtQuick
      Item {
        property var rows: null; property string kind: ""
        function given(which) { return kind === which ? rows : null }
        ListView { width: 90; height: 70; cacheBuffer: 0; model: parent.given("list") }
        GridView { width: 90; height: 70; cacheBuffer: 0; cellWidth: 90; cellHeight: 20; model: parent.given("grid") }
        PathView {
          width: 90; height: 60; pathItemCount: 3; model: parent.given("path")
          path: Path { startX: 45; startY: 0; PathLine { x: 45; y: 60 } }
        }
        Column { Repeater { id: repeater; model: parent.parent.given("repeater") } readonly property int count: repeater.count }
      }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"; width: 400; height: 400
        property Item box; property int count: -1; property int made: 0
        property string here: ""; property string there: ""
        property alias kind: views.kind; property alias rows: views.rows
        readonly property Item view: views.children[["list", "grid", "path", "repeater"].indexOf(kind)] ?? null
        Views { id: views; x: 200 }
        function names(v, at, size) {
          const all = Array.from((v.contentItem ?? v).children).filter(o => o.objectName.startsWith("d"))
          return all.filter(o => o.y + o.height > at && o.y < at + size).sort((a, b) => a.y - b.y).map(o => o.objectName).join(",")
        }
        function use(which) { box = which; kind = "list"; rows = box.delegateModel }
        function open() { box.popup.open() }
        function close() { box.popup.close() }
        function lookHere() { count = view.count; here = names(view, view.contentY ?? -100, kind === "list" || kind === "grid" ? 70 : 1000) }
        function lookThere() { there = names(box.popup.contentItem, 0, 200) }
        function look() { lookHere(); lookThere() }
      }
      """

  @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel @api-QtQuick.Controls.SearchField.delegateModel
  Scenario Outline: A <view> has its rows from the start while the popup of a <box> is closed
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        id: root; box: c; kind: "<view>"; rows: c.delegateModel
        <box> { id: c; width: 90; <model>: 10; delegate: Entry {} }
      }
      """
    When 100 milliseconds pass
    And the method "lookHere" of "root" is called
    Then the property "here" of "root" is "<rows>"
    And the property "count" of "root" is 10

    Examples:
      | box         | model           | view     | rows                          |
      | ComboBox    | model           | list     | d0,d1,d2,d3                   |
      | ComboBox    | model           | grid     | d0,d1,d2,d3                   |
      | ComboBox    | model           | path     | d0,d1,d2                      |
      | ComboBox    | model           | repeater | d0,d1,d2,d3,d4,d5,d6,d7,d8,d9 |
      | SearchField | suggestionModel | list     | d0,d1,d2,d3                   |
      | SearchField | suggestionModel | grid     | d0,d1,d2,d3                   |
      | SearchField | suggestionModel | path     | d0,d1,d2                      |

  @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
  Scenario: The closed popup of a combo box makes none of the rows a list elsewhere leaves
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        id: root; box: c; kind: "list"; rows: c.delegateModel
        ComboBox { id: c; width: 90; model: 10; delegate: Entry { Component.onCompleted: root.made++ } }
      }
      """
    When 100 milliseconds pass
    Then the property "made" of "root" is 4

  # Qt makes the rows of a search field's closed popup. Ljós's closed popups
  # make none.
  @qt-diverges @api-QtQuick.Controls.SearchField.delegateModel
  Scenario: The closed popup of a search field makes none of the rows a list elsewhere leaves
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        id: root; box: c; kind: "list"; rows: c.delegateModel
        SearchField { id: c; width: 90; suggestionModel: 10; delegate: Entry { Component.onCompleted: root.made++ } }
      }
      """
    When 100 milliseconds pass
    Then the property "made" of "root" is 4

  # On Qt the closed popup has all the rows before a Repeater asks.
  @qt-diverges @api-QtQuick.Controls.SearchField.delegateModel
  Scenario: A Repeater has the rows of a closed search field
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        id: root; box: c; kind: "repeater"; rows: c.delegateModel
        SearchField { id: c; width: 90; suggestionModel: 10; delegate: Entry { Component.onCompleted: root.made++ } }
      }
      """
    When 100 milliseconds pass
    And the method "lookHere" of "root" is called
    Then the property "here" of "root" is "d0,d1,d2,d3,d4,d5,d6,d7,d8,d9"
    And the property "count" of "root" is 10
    And the property "made" of "root" is 10

  @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
  Scenario Outline: The popup of a combo box takes the rows from a <view> when it opens, and keeps them
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        id: root; box: c; kind: "<view>"; rows: c.delegateModel
        ComboBox { id: c; width: 90; model: 10; delegate: Entry { Component.onCompleted: root.made++ } }
      }
      """
    When 100 milliseconds pass
    And the method "open" of "root" is called
    And 400 milliseconds pass
    And the method "look" of "root" is called
    Then the property "there" of "root" is "d0,d1,d2,d3,d4,d5,d6,d7,d8,d9"
    And the property "here" of "root" is ""
    And the property "count" of "root" is 10
    And the property "made" of "root" is 10
    When the method "close" of "root" is called
    And 400 milliseconds pass
    And the method "look" of "root" is called
    Then the property "there" of "root" is "d0,d1,d2,d3,d4,d5,d6,d7,d8,d9"
    And the property "here" of "root" is ""
    When the method "open" of "root" is called
    And 400 milliseconds pass
    And the method "look" of "root" is called
    Then the property "there" of "root" is "d0,d1,d2,d3,d4,d5,d6,d7,d8,d9"
    And the property "made" of "root" is 10

    Examples:
      | view     |
      | list     |
      | grid     |
      | path     |
      | repeater |

  # The list in a search field's popup is made long before it opens on Qt,
  # and takes only the first row when it does: the popup has holes where the
  # view shows the others. Ljós's takes them as a combo box's does.
  @qt-diverges @api-QtQuick.Controls.SearchField.delegateModel
  Scenario Outline: The popup of a search field takes the rows from a <view> when it opens
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        id: root; box: c; kind: "<view>"; rows: c.delegateModel
        SearchField { id: c; width: 90; suggestionModel: 10; delegate: Entry { Component.onCompleted: root.made++ } }
      }
      """
    When 100 milliseconds pass
    And the method "open" of "root" is called
    And 400 milliseconds pass
    And the method "look" of "root" is called
    Then the property "there" of "root" is "d0,d1,d2,d3,d4,d5,d6,d7,d8,d9"
    And the property "here" of "root" is ""
    And the property "made" of "root" is 10

    Examples:
      | view     |
      | list     |
      | grid     |
      | path     |
      | repeater |

  @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
  Scenario Outline: A <view> keeps the rows the popup does not show
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        id: root; box: c; kind: "<view>"; rows: c.delegateModel
        ComboBox { id: c; width: 90; model: 100; delegate: Entry {} }
        function scroll() { view.contentY = 1605 }
      }
      """
    When 100 milliseconds pass
    And the method "scroll" of "root" is called
    And 100 milliseconds pass
    And the method "open" of "root" is called
    And 400 milliseconds pass
    And the method "look" of "root" is called
    Then the property "there" of "root" is "d0,d1,d2,d3,d4,d5,d6,d7,d8,d9"
    And the property "here" of "root" is "d80,d81,d82,d83"

    Examples:
      | view |
      | list |
      | grid |

  @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
  Scenario: A click on a row a view elsewhere shows picks it
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        id: root; box: c; kind: "list"; rows: c.delegateModel
        property int activated: -1
        ComboBox { id: c; objectName: "c"; width: 90; model: 10; delegate: Entry {} onActivated: i => root.activated = i }
        function press() { view.itemAtIndex(2).click() }
      }
      """
    When 100 milliseconds pass
    And the method "press" of "root" is called
    Then the property "currentIndex" of "c" is 2
    And the property "activated" of "root" is 2

  @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
  Scenario Outline: A list is given the rows of a closed combo box, and <then> before the popup opens
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        id: root
        ComboBox { id: c; width: 90; model: 10; delegate: Entry { Component.onCompleted: root.made++ } }
        function give() { use(c) }
        function nothing() {}
        function takeAway() { rows = null }
        function giveAgain() { rows = null; rows = c.delegateModel }
        function lose() { view.destroy() }
      }
      """
    When 100 milliseconds pass
    Then the property "made" of "root" is 0
    When the method "give" of "root" is called
    And 100 milliseconds pass
    And the method "lookHere" of "root" is called
    Then the property "here" of "root" is "d0,d1,d2,d3"
    When the method "<then>" of "root" is called
    And 100 milliseconds pass
    And the method "open" of "root" is called
    And 400 milliseconds pass
    And the method "lookThere" of "root" is called
    Then the property "there" of "root" is "d0,d1,d2,d3,d4,d5,d6,d7,d8,d9"

    Examples:
      | then      |
      | nothing   |
      | takeAway  |
      | giveAgain |
      | lose      |

  # Qt 6.12 takes no `DelegateModel` as the model of a SortFilterProxyModel.
  @ljos-only @api-QtQuick.Controls.ComboBox.delegateModel @api-QtQml.Models.SortFilterProxyModel.model
  Scenario Outline: A list has the rows of a closed combo box through a SortFilterProxyModel that has them <when>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      import QtQml.Models
      Main {
        id: root; box: c; kind: "list"; rows: turned
        SortFilterProxyModel { id: turned; model: <model>; sorters: RoleSorter { roleName: "place"; sortOrder: Qt.DescendingOrder } }
        ListModel { id: places; Component.onCompleted: { for (let i = 0; i < 10; i++) append({ place: i }) } }
        ComboBox { id: c; width: 90; model: places; textRole: "place"; delegate: Entry { objectName: "d" + model.place; Component.onCompleted: root.made++ } }
        function later() { turned.model = c.delegateModel }
        function nothing() {}
      }
      """
    When 100 milliseconds pass
    And the method "<then>" of "root" is called
    And 100 milliseconds pass
    And the method "lookHere" of "root" is called
    Then the property "here" of "root" is "d9,d8,d7,d6"
    When the method "open" of "root" is called
    And 400 milliseconds pass
    And the method "look" of "root" is called
    Then the property "there" of "root" is "d0,d1,d2,d3,d4,d5,d6,d7,d8,d9"
    And the property "here" of "root" is ""

    Examples:
      | when           | model           | then    |
      | from the start | c.delegateModel | nothing |
      | later on       | null            | later   |

  @qt-parity @api-QtQuick.Controls.ComboBox.popup
  Scenario: A list shows the rows of a combo box that declares a popup of its own
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        id: root; box: c; kind: "list"; rows: c.delegateModel
        ComboBox { id: c; width: 90; model: 10; delegate: Entry { Component.onCompleted: root.made++ } popup: ListPopup { rows: c.delegateModel } }
      }
      """
    When 100 milliseconds pass
    And the method "lookHere" of "root" is called
    Then the property "here" of "root" is "d0,d1,d2,d3"
    When the method "open" of "root" is called
    And 400 milliseconds pass
    And the method "look" of "root" is called
    Then the property "there" of "root" is "d0,d1,d2,d3,d4,d5,d6,d7,d8,d9"
    And the property "here" of "root" is ""

  # Such a popup's list is made at once on Qt, and takes only the rows no
  # view shows when it opens, as a search field's does.
  @qt-diverges @api-QtQuick.Controls.ComboBox.popup
  Scenario Outline: A list shows the rows of a combo box that has a popup <when>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        id: root; box: c; kind: "list"; rows: c.delegateModel
        ListPopup { id: other; parent: c; rows: c.delegateModel }
        ComboBox { id: c; width: 90; model: 10; delegate: Entry { Component.onCompleted: root.made++ } <popup> }
        function swap() { c.popup = other }
        function nothing() {}
      }
      """
    When 100 milliseconds pass
    And the method "<then>" of "root" is called
    And 100 milliseconds pass
    And the method "lookHere" of "root" is called
    Then the property "here" of "root" is "d0,d1,d2,d3"
    When the method "open" of "root" is called
    And 400 milliseconds pass
    And the method "look" of "root" is called
    Then the property "there" of "root" is "d0,d1,d2,d3,d4,d5,d6,d7,d8,d9"
    And the property "here" of "root" is ""

    Examples:
      | when                 | popup                                   | then    |
      | declared beside it   | popup: other                            | nothing |
      | given to it later on |                                         | swap    |

  # Qt 6.12 leaves this list the rows it shows when the popup opens, and the
  # popup's list gets only the others.
  @qt-diverges @api-QtQuick.Controls.ComboBox.popup
  Scenario: A list takes the rows that the list of a popup given to the combo box had
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        id: root; box: c
        ListPopup { id: other; parent: c; rows: c.delegateModel }
        ComboBox { id: c; width: 90; model: 10; delegate: Entry {} }
        function swap() { c.popup = other }
        function give() { use(c) }
      }
      """
    When 100 milliseconds pass
    And the method "swap" of "root" is called
    And 100 milliseconds pass
    And the method "give" of "root" is called
    And 100 milliseconds pass
    And the method "lookHere" of "root" is called
    Then the property "here" of "root" is "d0,d1,d2,d3"
    When the method "open" of "root" is called
    And 400 milliseconds pass
    And the method "look" of "root" is called
    Then the property "there" of "root" is "d0,d1,d2,d3,d4,d5,d6,d7,d8,d9"
    And the property "here" of "root" is ""

  @qt-parity @api-QtQuick.Controls.ComboBox.delegateModel
  Scenario: The popup's list starts at its first row whichever rows a list elsewhere had
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        id: root; box: c; kind: "list"; rows: c.delegateModel
        property string starts: ""
        ListModel { id: places; Component.onCompleted: { for (let i = 0; i < 10; i++) append({ place: i }) } }
        ComboBox { id: c; width: 90; model: places; textRole: "place"; delegate: Entry {} }
        function end() { view.currentIndex = -1; view.positionViewAtEnd(); lookHere() }
        function lookAtStart() { const list = c.popup.contentItem; starts = `${list.originY},${list.contentY}` }
      }
      """
    When 100 milliseconds pass
    And the method "end" of "root" is called
    Then the property "here" of "root" is "d6,d7,d8,d9"
    When the method "open" of "root" is called
    And 400 milliseconds pass
    And the method "lookAtStart" of "root" is called
    Then the property "starts" of "root" is "0,0"

  # Qt shows no rows in a content item that is no view.
  @ljos-only @api-QtQuick.Controls.ComboBox.delegateModel
  Scenario: A column in the popup has the rows a list leaves, and all of them once it is done
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Main {
        id: root; box: c; kind: "list"; rows: c.delegateModel
        ComboBox {
          id: c; width: 90; model: 10; delegate: Entry {}
          popup: Popup { width: 90; height: 300; padding: 0; contentItem: Column {} }
        }
        function takeAway() { rows = null }
      }
      """
    When 100 milliseconds pass
    And the method "open" of "root" is called
    And 400 milliseconds pass
    And the method "look" of "root" is called
    Then the property "here" of "root" is "d0,d1,d2,d3"
    And the property "there" of "root" is "d4,d5,d6,d7,d8,d9"
    When the method "takeAway" of "root" is called
    And 100 milliseconds pass
    And the method "lookThere" of "root" is called
    Then the property "there" of "root" is "d0,d1,d2,d3,d4,d5,d6,d7,d8,d9"
