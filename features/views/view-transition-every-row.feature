# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-viewtransition.html
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html (populate, add, remove, displaced)
#   https://doc.qt.io/qt-6/qml-qtquick-transition.html#running-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQuick.ItemView.add @api-QtQuick.ItemView.remove @api-QtQuick.ItemView.populate
Feature: A view's transition runs for every row in view
  `populate`, `add` and `remove` run once for each row the change is about that is in view, all at
  the same time. Each run is told its own row, and all of them the same rows of the change: those
  in view. Rows that are out of view, made for the `cacheBuffer` or not, are there, or gone, at once.

  Background:
    Given the file "Rows.qml":
      """qml
      import QtQuick
      Item {
        id: root; width: 100; height: 100
        property var runs: []; property string told: runs.join(" "); property int alive; property int fading; property string places
        property int start: 20; property bool ready; property Item view; property bool on; property alias model: m
        function add(i, n) { runs = []; for (let k = 0; k < n; k++) m.insert(i + k, { n: 100 + k }) }
        function drop(i, n) { runs = []; m.remove(i, n) }
        function look() {
          let n = 0; const at = []
          for (const c of view.contentItem.children) if (c.n !== undefined) { if (c.opacity > 0 && c.opacity < 1) n++; at.push(c) }
          fading = n; at.sort((a, b) => a.y - b.y || a.x - b.x)
          places = at.filter(c => c.opacity > 0 && c.y + c.height > view.contentY && c.y < view.contentY + view.height).map(c => c.n + "@" + Math.round(c.y)).join(" ")
        }
        ListModel { id: m; Component.onCompleted: { for (let i = 0; i < root.start; i++) append({ n: i }); root.ready = true } }
      }
      """
    And the file "Row1.qml":
      """qml
      import QtQuick
      Rectangle { required property int n; property var root; width: 100; height: 20; Component.onCompleted: root.alive++; Component.onDestruction: root.alive-- }
      """
    And the file "Fade.qml":
      """qml
      import QtQuick
      Transition {
        id: t; property var root; property int ms: 400; property real to: 1
        onRunningChanged: root.on = running
        SequentialAnimation {
          ScriptAction { script: root.runs = root.runs.concat([t.ViewTransition.index + "/" + t.ViewTransition.item.n + "[" + t.ViewTransition.targetIndexes + "]" + t.ViewTransition.targetItems.length]) }
          NumberAnimation { property: "opacity"; from: 1 - t.to; to: t.to; duration: t.ms }
        }
      }
      """

  Scenario Outline: The rows a <view> starts with that are in view all run populate
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v
        <view> { id: v; anchors.fill: parent; <cells> model: root.ready ? root.model : null
          delegate: Row1 { root: v.parent } populate: Fade { root: v.parent } }
      }
      """
    When 150 milliseconds pass
    And the method "look" of "root" is called
    Then the property "told" of "root" is "0/0[0,1,2,3,4]5 1/1[0,1,2,3,4]5 2/2[0,1,2,3,4]5 3/3[0,1,2,3,4]5 4/4[0,1,2,3,4]5"
    And the property "on" of "root" is true
    And the property "fading" of "root" is 5
    When 600 milliseconds pass
    And the method "look" of "root" is called
    Then the property "on" of "root" is false
    And the property "fading" of "root" is 0

    Examples:
      | view     | cells                           |
      | ListView |                                 |
      | GridView | cellWidth: 100; cellHeight: 20; |

  Scenario Outline: Each of <count> rows added to a <view> at <at> that is in view runs add
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v; start: <start>
        <view> { id: v; anchors.fill: parent; <cells> model: root.ready ? root.model : null; cacheBuffer: <buffer>
          delegate: Row1 { root: v.parent } add: Fade { root: v.parent } }
      }
      """
    When 700 milliseconds pass
    And the method "add" of "root" is called with <at>, <count>
    And 150 milliseconds pass
    And the method "look" of "root" is called
    Then the property "told" of "root" is "<told>"
    And the property "on" of "root" is <on>
    And the property "fading" of "root" is <runs>
    When 600 milliseconds pass
    And the method "look" of "root" is called
    Then the property "on" of "root" is false
    And the property "fading" of "root" is 0

    Examples:
      | view     | cells                           | start | at | count | buffer | on    | runs | told                                                                                      |
      | ListView |                                 | 2     | 1  | 2     | 320    | true  | 2    | 1/100[1,2]2 2/101[1,2]2                                                                   |
      | ListView |                                 | 0     | 0  | 20    | 320    | true  | 5    | 0/100[0,1,2,3,4]5 1/101[0,1,2,3,4]5 2/102[0,1,2,3,4]5 3/103[0,1,2,3,4]5 4/104[0,1,2,3,4]5 |
      | ListView |                                 | 20    | 1  | 10    | 0      | true  | 4    | 1/100[1,2,3,4]4 2/101[1,2,3,4]4 3/102[1,2,3,4]4 4/103[1,2,3,4]4                           |
      | ListView |                                 | 20    | 9  | 2     | 320    | false | 0    |                                                                                           |
      | GridView | cellWidth: 100; cellHeight: 20; | 2     | 1  | 2     | 320    | true  | 2    | 1/100[1,2]2 2/101[1,2]2                                                                   |
      | GridView | cellWidth: 50; cellHeight: 50;  | 0     | 0  | 9     | 320    | true  | 4    | 0/100[0,1,2,3]4 1/101[0,1,2,3]4 2/102[0,1,2,3]4 3/103[0,1,2,3]4                           |

  Scenario Outline: Each of <count> rows removed from a <view> at <at> that is in view runs remove
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v; start: <start>
        <view> { id: v; anchors.fill: parent; <cells> model: root.ready ? root.model : null
          delegate: Row1 { root: v.parent } remove: Fade { root: v.parent; to: 0 } }
      }
      """
    When 100 milliseconds pass
    And the method "drop" of "root" is called with <at>, <count>
    And 150 milliseconds pass
    And the method "look" of "root" is called
    Then the property "told" of "root" is "<told>"
    And the property "on" of "root" is true
    And the property "fading" of "root" is <runs>
    And the property "alive" of "root" is <stay>
    When 600 milliseconds pass
    And the method "look" of "root" is called
    Then the property "fading" of "root" is 0
    And the property "alive" of "root" is <left>

    Examples:
      | view     | cells                           | start | at | count | runs | stay | left | told                                                                                      |
      | ListView |                                 | 5     | 1  | 2     | 2    | 5    | 3    | 2/2[2,1]2 1/1[2,1]2                                                                       |
      | ListView |                                 | 8     | 2  | 6     | 3    | 5    | 2    | 4/4[4,3,2]3 3/3[4,3,2]3 2/2[4,3,2]3                                                       |
      | ListView |                                 | 3     | 0  | 3     | 3    | 3    | 0    | 2/2[2,1,0]3 1/1[2,1,0]3 0/0[2,1,0]3                                                       |
      | GridView | cellWidth: 100; cellHeight: 20; | 8     | 2  | 6     | 3    | 5    | 2    | 4/4[4,3,2]3 3/3[4,3,2]3 2/2[4,3,2]3                                                       |

  Scenario Outline: A touch where a row is on its way out goes to <whom>
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v; start: 3
        function swap() { model.clear(); model.append({ n: 7 }) }
        <view> { id: v; anchors.fill: parent; <cells> model: root.ready ? root.model : null
          delegate: Row1 { id: r; root: v.parent; TapHandler { onTapped: r.root.runs = r.root.runs.concat([r.n]) } }
          remove: Transition { <first> NumberAnimation { property: "opacity"; to: 0; duration: 400 } } }
      }
      """
    When 100 milliseconds pass
    And the method "swap" of "root" is called
    And 100 milliseconds pass
    And the user touches 50, 10
    Then the property "told" of "root" is "<during>"
    When 600 milliseconds pass
    And the user touches 50, 10
    Then the property "told" of "root" is "<during> 7"

    Examples:
      | whom                        | view     | cells                           | first                                                | during |
      | it and the row in its place | ListView |                                 |                                                      | 7 0    |
      | it and the row in its place | GridView | cellWidth: 100; cellHeight: 20; |                                                      | 7 0    |
      | the row in its place        | ListView |                                 | PropertyAction { property: "enabled"; value: false } | 7      |
      | the row in its place        | GridView | cellWidth: 100; cellHeight: 20; | PropertyAction { property: "enabled"; value: false } | 7      |

  Scenario: Rows removed out of view are gone at once
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v; start: 10
        ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent } remove: Fade { root: v.parent; to: 0 } }
      }
      """
    When 100 milliseconds pass
    And the method "drop" of "root" is called with 6, 3
    And 50 milliseconds pass
    Then the property "told" of "root" is ""
    And the property "on" of "root" is false
    And the property "alive" of "root" is 7

  Scenario: Rows added and removed before what is in view run nothing
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v
        ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent }
          add: Fade { root: v.parent } remove: Fade { root: v.parent; to: 0 } }
        function down() { v.contentY = 200 }
      }
      """
    When 50 milliseconds pass
    And the method "down" of "root" is called
    And 100 milliseconds pass
    And the method "add" of "root" is called with 0, 1
    And 100 milliseconds pass
    Then the property "told" of "root" is ""
    When the method "drop" of "root" is called with 3, 2
    And 100 milliseconds pass
    Then the property "told" of "root" is ""

  Scenario: The rows pushed aside in view run displaced, told the rows in view
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v
        ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent }
          displaced: Transition { id: t; ScriptAction { script: root.runs = root.runs.concat([t.ViewTransition.index + "/" + t.ViewTransition.item.n + "[" + t.ViewTransition.targetIndexes + "]" + t.ViewTransition.targetItems.length]) } } }
      }
      """
    When 100 milliseconds pass
    And the method "add" of "root" is called with 3, 9
    And 100 milliseconds pass
    Then the property "told" of "root" is "12/3[3,4]2 13/4[3,4]2"

  Scenario Outline: A row moved <where> runs <name> for the rows that are, or were, in view
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v
        component Told: Transition { id: t; ScriptAction { script: root.runs = root.runs.concat([t.ViewTransition.index + "/" + t.ViewTransition.item.n + "[" + t.ViewTransition.targetIndexes + "]" + t.ViewTransition.destination.y]) } }
        ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent } <name>: Told {} }
        function shift(from, to) { runs = []; model.move(from, to, 1) }
      }
      """
    When 100 milliseconds pass
    And the method "shift" of "root" is called with <from>, <to>
    And 100 milliseconds pass
    Then the property "told" of "root" is "<told>"

    Examples:
      | where                           | name      | from | to | told                                            |
      | out of view                     | move      | 1    | 15 | 15/1[15]300                                     |
      | out of view                     | displaced | 1    | 15 | 1/2[15]20 2/3[15]40 3/4[15]60 4/5[15]80         |
      | into view                       | move      | 15   | 1  | 1/15[1]20                                       |
      | into view                       | displaced | 15   | 1  | 2/1[1]40 3/2[1]60 4/3[1]80 5/4[1]100            |
      | from one place below to another | move      | 10   | 15 |                                                 |
      | from one place below to another | displaced | 10   | 15 |                                                 |

  Scenario Outline: A row whose add still runs goes on when <what>
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v; start: 2
        ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent } add: Fade { root: v.parent } }
      }
      """
    When 700 milliseconds pass
    And the method "add" of "root" is called with 1, 1
    And 150 milliseconds pass
    And the method "<method>" of "root" is called with <at>, 1
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "fading" of "root" is <fading>
    And the property "on" of "root" is true
    When 600 milliseconds pass
    And the method "look" of "root" is called
    Then the property "on" of "root" is false
    And the property "fading" of "root" is 0

    Examples:
      | what                    | method | at | fading |
      | a row is added after it | add    | 3  | 2      |
      | a row after it goes     | drop   | 2  | 1      |

  Scenario: A row that is removed while its add runs is shown out from there
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v; start: 2
        ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent }
          add: Fade { root: v.parent; ms: 60000 } remove: Fade { root: v.parent; to: 0; ms: 300 } }
      }
      """
    When 100 milliseconds pass
    And the method "add" of "root" is called with 1, 1
    And 100 milliseconds pass
    Then the property "told" of "root" is "1/100[1]1"
    When the method "drop" of "root" is called with 1, 1
    And 100 milliseconds pass
    Then the property "told" of "root" is "1/100[1]1"
    And the property "alive" of "root" is 3
    When 600 milliseconds pass
    Then the property "alive" of "root" is 2

  # Qt 6.11's `running` stays true for good once the row it showed out is gone; it says here what it says of
  # every other transition.
  @qt-diverges
  Scenario: A remove transition no longer runs once the rows it showed out are gone
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v; start: 5
        ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent } remove: Fade { root: v.parent; to: 0 } }
      }
      """
    When 100 milliseconds pass
    And the method "drop" of "root" is called with 1, 2
    And 150 milliseconds pass
    Then the property "on" of "root" is true
    When 600 milliseconds pass
    Then the property "on" of "root" is false
    And the property "alive" of "root" is 3

  Scenario: A row whose add still runs is taken over by displaced
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v; start: 2; property real shown
        function insert() { add(1, 1) }
        function before() { model.insert(0, { n: 200 }) }
        function now() { const r = v.itemAtIndex(2); shown = r.opacity; places = r.n + "@" + r.y }
        ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent }
          add: Fade { root: v.parent } displaced: Transition { NumberAnimation { property: "y"; duration: 100 } } }
      }
      """
    When 100 milliseconds pass
    And the method "insert" of "root" is called
    And 200 milliseconds pass
    And the method "before" of "root" is called
    And 800 milliseconds pass
    And the method "now" of "root" is called
    Then the property "places" of "root" is "100@40"
    And the property "shown" of "root" is at least 0.1
    And the property "shown" of "root" is at most 0.9

  # Qt 6.11 ends the fade where it is and leaves the row half transparent for good; it goes on here, as
  # nothing else shows the row.
  @qt-diverges
  Scenario: A row that is pushed aside while it fades in, by a view with no displaced, fades in to the end
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v; start: 2
        ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent } add: Fade { root: v.parent } }
      }
      """
    When 100 milliseconds pass
    And the method "add" of "root" is called with 1, 1
    And 150 milliseconds pass
    And the method "drop" of "root" is called with 0, 1
    And 50 milliseconds pass
    And the method "look" of "root" is called
    Then the property "places" of "root" is "100@0 1@20"
    And the property "fading" of "root" is 1
    When 600 milliseconds pass
    And the method "look" of "root" is called
    Then the property "fading" of "root" is 0
    And the property "on" of "root" is false

  Scenario: Every row that arrived is told so before the first add runs
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v; start: 2
        ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null
          delegate: Row1 { id: r; root: v.parent; ListView.onAdd: root.runs = root.runs.concat(["+" + r.n]) }
          add: Fade { root: v.parent } }
      }
      """
    When 100 milliseconds pass
    And the method "add" of "root" is called with 1, 2
    And 100 milliseconds pass
    Then the property "told" of "root" is "+100 +101 1/100[1,2]2 2/101[1,2]2"

  Scenario: The rows of a model given later run populate again
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v; start: 2
        function other() { runs = []; v.model = more }
        ListModel { id: more; ListElement { n: 7 } ListElement { n: 8 } ListElement { n: 9 } }
        ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent } populate: Fade { root: v.parent } }
      }
      """
    When 100 milliseconds pass
    Then the property "told" of "root" is "0/0[0,1]2 1/1[0,1]2"
    When the method "other" of "root" is called
    And 100 milliseconds pass
    Then the property "told" of "root" is "0/7[0,1,2]3 1/8[0,1,2]3 2/9[0,1,2]3"

  Scenario: A transition that is not enabled leaves every row where it belongs
    Given the QML:
      """qml
      import QtQuick
      Rows {
        id: root; objectName: "root"; view: v; start: 2
        ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent }
          add: Transition { enabled: false; NumberAnimation { properties: "x,y"; from: 300; duration: 300 } } }
      }
      """
    When 100 milliseconds pass
    And the method "add" of "root" is called with 1, 2
    And 50 milliseconds pass
    And the method "look" of "root" is called
    Then the property "places" of "root" is "0@0 100@20 101@40 1@60"

  Rule: An animation of a row's place ends where the view has the row

    Scenario Outline: A row added with <animation> comes to its place
      Given the QML:
        """qml
        import QtQuick
        Rows {
          id: root; objectName: "root"; view: v; start: 2; height: 400
          property var row: null; property real low: 1000; property real high: -1000; property real y1; property real x1
          function insert() { add(1, 1) }
          function now() { const r = v.itemAtIndex(1); y1 = Math.round(r.y); x1 = Math.round(r.x) }
          ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null
            delegate: Row1 { root: v.parent; onYChanged: if (n >= 100) { root.low = Math.min(root.low, y); root.high = Math.max(root.high, y) } }
            add: Transition { <animation> } }
        }
        """
      When 100 milliseconds pass
      And the method "insert" of "root" is called
      And 1500 milliseconds pass
      And the method "now" of "root" is called
      Then the property "y1" of "root" is <y>
      And the property "x1" of "root" is <x>
      And the property "high" of "root" is at least <high>

      Examples:
        | animation                                                                                 | x  | y  | high |
        | NumberAnimation { property: "y"; from: 300; duration: 200 }                               | 0  | 20 | 200  |
        | NumberAnimation { properties: "x,y"; from: 300; duration: 200 }                           | 0  | 20 | 200  |
        | NumberAnimation { properties: "opacity,y"; from: 100; duration: 200 }                     | 0  | 20 | 50   |
        | YAnimator { from: 300; duration: 200 }                                                    | 0  | 20 | 20   |
        | SequentialAnimation { PropertyAction { property: "y"; value: 200 } PauseAnimation { duration: 50 } PropertyAction { property: "y" } } | 0 | 20 | 200 |
        | SequentialAnimation { PropertyAction { property: "y"; value: 200 } SpringAnimation { property: "y"; spring: 5; damping: 0.5 } } | 0 | 20 | 150 |
        | NumberAnimation { property: "y"; from: 300; to: 80; duration: 200 }                       | 0  | 80 | 200  |
        | NumberAnimation { property: "x"; to: 30; duration: 200 }                                  | 30 | 20 | 20   |

    Scenario: Every row a list starts with comes in to its own place
      Given the QML:
        """qml
        import QtQuick
        Rows {
          id: root; objectName: "root"; view: v; start: 4
          ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent }
            populate: Transition { NumberAnimation { properties: "x,y"; from: 90; duration: 300 } } }
        }
        """
      When 800 milliseconds pass
      And the method "look" of "root" is called
      Then the property "places" of "root" is "0@0 1@20 2@40 3@60"

    Scenario: A row that is pushed aside on its way in is at its new place
      Given the QML:
        """qml
        import QtQuick
        Rows {
          id: root; objectName: "root"; view: v; start: 2
          ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent }
            add: Transition { NumberAnimation { property: "y"; from: 90; duration: 60000 } } }
        }
        """
      When 100 milliseconds pass
      And the method "add" of "root" is called with 1, 1
      And 100 milliseconds pass
      And the method "drop" of "root" is called with 0, 1
      And 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "places" of "root" is "100@0 1@20"

    # Qt 6.11 leaves the row where it was on its way to, over the row that grew.
    @qt-diverges
    Scenario: A row on its way in whose place moves without a change of rows ends at the new place
      Given the QML:
        """qml
        import QtQuick
        Rows {
          id: root; objectName: "root"; view: v; start: 2; property real tall: 20
          function grow() { tall = 50 }
          ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null
            delegate: Row1 { root: v.parent; height: n === 0 ? root.tall : 20 }
            add: Transition { NumberAnimation { property: "y"; from: 90; duration: 300 } NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 300 } } }
        }
        """
      When 100 milliseconds pass
      And the method "add" of "root" is called with 1, 1
      And 100 milliseconds pass
      And the method "grow" of "root" is called
      And 600 milliseconds pass
      And the method "look" of "root" is called
      Then the property "places" of "root" is "0@0 100@50 1@70"
      And the property "fading" of "root" is 0

    Scenario: The cells of a grid come in to their own places
      Given the QML:
        """qml
        import QtQuick
        Rows {
          id: root; objectName: "root"; view: v; start: 2; property string cells
          function now() { cells = [0, 1, 2, 3].map(i => { const r = v.itemAtIndex(i); return r.n + "@" + r.x + "," + r.y }).join(" ") }
          GridView { id: v; anchors.fill: parent; cellWidth: 50; cellHeight: 30; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent }
            add: Transition { NumberAnimation { properties: "x,y"; from: 200; duration: 200 } } }
        }
        """
      When 100 milliseconds pass
      And the method "add" of "root" is called with 1, 2
      And 600 milliseconds pass
      And the method "now" of "root" is called
      Then the property "cells" of "root" is "0@0,0 100@50,0 101@0,30 1@50,30"

  @ljos-only
  Rule: With reduced motion a row that comes, goes or is pushed aside does not slide

    Background:
      Given the system setting "reduced motion" is true
      And the QML:
        """qml
        import QtQuick
        Rows {
          id: root; objectName: "root"; view: v; start: 2
          component Slide: Transition { onRunningChanged: root.on = running; NumberAnimation { property: "y"; from: 90; duration: 60000 } }
          ListView { id: v; anchors.fill: parent; model: root.ready ? root.model : null; delegate: Row1 { root: v.parent }
            add: Slide {} remove: Slide {} displaced: Transition { NumberAnimation { property: "y"; duration: 60000 } } }
        }
        """
      When 100 milliseconds pass

    Scenario: A row that is added fades in where it belongs, and the row it pushes aside is there at once
      When the method "add" of "root" is called with 1, 1
      And 50 milliseconds pass
      And the method "look" of "root" is called
      Then the property "places" of "root" is "0@0 100@20 1@40"
      And the property "fading" of "root" is 1
      When 300 milliseconds pass
      And the method "look" of "root" is called
      Then the property "fading" of "root" is 0
      And the property "on" of "root" is false

    Scenario: A row that is removed fades out where it is
      When the method "drop" of "root" is called with 0, 1
      And 50 milliseconds pass
      And the method "look" of "root" is called
      Then the property "fading" of "root" is 1
      And the property "alive" of "root" is 2
      When 300 milliseconds pass
      Then the property "alive" of "root" is 1
      And the property "on" of "root" is false
