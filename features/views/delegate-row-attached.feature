# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html (attached properties)
#   https://doc.qt.io/qt-6/qml-qtquick-drag.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQml.Models.DelegateModel.itemsIndex @api-QtQml.Models.DelegateModel.inItems
Feature: DelegateModel's attached properties in a delegate of a view that has no DelegateModel
  A view given a ListModel keeps its rows as a DelegateModel does, so a delegate, and anything
  written inside one, finds its row under DelegateModel. That is how a drop knows which row
  was dragged.

  Scenario Outline: A delegate of a <view> says its row after <change>
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        id: root; objectName: "root"; width: 300; height: 300; property string said; property var rows: []
        function look() { said = rows.slice().sort((a, b) => a.index - b.index).map(d => d.s + " " + d.inside()).join(", ") }
        function none() { }
        function removed() { lm.remove(0) }
        function inserted() { lm.insert(1, { name: "n" }) }
        function rowMoved() { lm.move(0, 2, 1) }
        ListModel { id: lm; ListElement { name: "a" } ListElement { name: "b" } ListElement { name: "c" } }
        <view> {
          <set>
          model: lm
          delegate: Item {
            id: d; required property int index; required property string name; width: 20; height: 20
            property var at: DelegateModel
            property string s: [name, index, at.itemsIndex, at.inItems, at.groups, at.inPersistedItems].join(" ")
            function inside() { return inner.DelegateModel.itemsIndex }
            Item { id: inner }
            Component.onCompleted: root.rows.push(d)
            Component.onDestruction: root.rows = root.rows.filter(r => r !== d)
          }
        }
      }
      """
    When 100 milliseconds pass
    And the method "<change>" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "said" of "root" is "<said>"

    Examples:
      | view         | set                                                            | change   | said                                                                                                   |
      | ListView     | width: 100; height: 100                                        | none     | a 0 0 true items false 0, b 1 1 true items false 1, c 2 2 true items false 2                           |
      | ListView     | width: 100; height: 100                                        | removed  | b 0 0 true items false 0, c 1 1 true items false 1                                                     |
      | ListView     | width: 100; height: 100                                        | inserted | a 0 0 true items false 0, n 1 1 true items false 1, b 2 2 true items false 2, c 3 3 true items false 3 |
      | ListView     | width: 100; height: 100                                        | rowMoved | b 0 0 true items false 0, c 1 1 true items false 1, a 2 2 true items false 2                           |
      | GridView     | width: 100; height: 100                                        | rowMoved | b 0 0 true items false 0, c 1 1 true items false 1, a 2 2 true items false 2                           |
      | PathView     | path: Path { startX: 0; startY: 0; PathLine { x: 100; y: 0 } } | rowMoved | b 0 0 true items false 0, c 1 1 true items false 1, a 2 2 true items false 2                           |
      | Repeater     |                                                                | removed  | b 0 0 true items false 0, c 1 1 true items false 1                                                     |
      | Repeater     |                                                                | inserted | a 0 0 true items false 0, n 1 1 true items false 1, b 2 2 true items false 2, c 3 3 true items false 3 |
      | Repeater     |                                                                | rowMoved | b 0 0 true items false 0, c 1 1 true items false 1, a 2 2 true items false 2                           |
      | Instantiator |                                                                | rowMoved | b 0 0 true items false 0, c 1 1 true items false 1, a 2 2 true items false 2                           |

  Scenario Outline: <what> in the last of three delegates reads <said>
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        id: root; objectName: "root"; width: 300; height: 300; property string said
        function say(o) { said += o.DelegateModel.itemsIndex + " " + o.DelegateModel.inItems + ";" }
        Item { id: elsewhere }
        Component { id: apart; Item { Component.onCompleted: root.say(this) } }
        Repeater {
          model: 3
          Item {
            id: d; required property int index; width: 100; height: 100
            function tell(o) { if (index === 2) root.say(o) }
            <written>
          }
        }
      }
      """
    When 100 milliseconds pass
    Then the property "said" of "root" is "<said>"

    Examples:
      | what                       | written                                                                                                                                             | said           |
      | An item of an item         | Item { Item { Component.onCompleted: d.tell(this) } }                                                                                               | 2 true;        |
      | A timer                    | Timer { Component.onCompleted: d.tell(this) }                                                                                                       | 2 true;        |
      | What a Loader made         | Loader { sourceComponent: Item { Component.onCompleted: d.tell(this) } }                                                                            | 2 true;        |
      | An item shown elsewhere    | Item { parent: elsewhere; Component.onCompleted: d.tell(this) }                                                                                     | 2 true;        |
      | A delegate of a Repeater   | Repeater { model: 2; Item { Component.onCompleted: d.tell(this) } }                                                                                 | 0 true;1 true; |
      | The header of a list       | ListView { width: 50; height: 50; model: 1; header: Item { height: 5; Component.onCompleted: d.tell(this) } delegate: Item { height: 5 } }          | 2 true;        |
      | An item of an ObjectModel  | ListView { width: 50; height: 50; model: ObjectModel { Item { height: 5; Component.onCompleted: d.tell(this) } } }                                  | 2 true;        |
      | A cell of a table          | TableView { width: 50; height: 50; model: 1; delegate: Item { implicitWidth: 9; implicitHeight: 9; Component.onCompleted: d.tell(this) } }          | -1 false;      |
      | An item in a cell          | TableView { width: 50; height: 50; model: 1; delegate: Item { implicitWidth: 9; implicitHeight: 9; Item { Component.onCompleted: d.tell(this) } } } | -1 false;      |
      | An item written outside it | Component.onCompleted: if (index === 2) apart.createObject(d)                                                                                       | -1 false;      |

  Scenario Outline: The delegate of a row that left <view> still says which it was
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        id: root; objectName: "root"; width: 100; height: 100; property string said; property Item gone
        function say(when, o) {
          const at = o.DelegateModel
          said += [when, at.itemsIndex, at.inItems, at.persistedItemsIndex, at.groups.length].join(" ") + ";"
        }
        function removed() { lm.remove(1) }
        function letGo() { if (!gone) return; say("held", gone); gone.ListView.delayRemove = false }
        ListModel { id: lm; ListElement { name: "a" } ListElement { name: "b" } ListElement { name: "c" } }
        Component {
          id: row
          Item {
            id: d; width: 20; height: 20; property int seen: <seen>
            ListView.delayRemove: true
            ListView.onRemove: { root.say("removed", d); root.gone = d }
            Component.onDestruction: root.say("destroyed", d)
          }
        }
        <written>
      }
      """
    When 100 milliseconds pass
    And the method "removed" of "root" is called
    And 100 milliseconds pass
    And the method "letGo" of "root" is called
    And 100 milliseconds pass
    Then the property "said" of "root" is "<said>"

    Examples:
      | view                       | written                                                                                 | seen                     | said                                                        |
      | a ListView                 | ListView { width: 100; height: 100; model: lm; delegate: row }                          | 0                        | removed 1 false 0 0;held 1 false 0 0;destroyed 1 false 0 0; |
      | a ListView, once read      | ListView { width: 100; height: 100; model: lm; delegate: row }                          | DelegateModel.itemsIndex | removed 1 false 0 0;held 1 false 0 0;destroyed 1 false 0 0; |
      | a DelegateModel            | ListView { width: 100; height: 100; model: DelegateModel { model: lm; delegate: row } } | 0                        | removed 1 false 0 0;held 1 false 0 0;destroyed 1 false 0 0; |
      | a DelegateModel, once read | ListView { width: 100; height: 100; model: DelegateModel { model: lm; delegate: row } } | DelegateModel.itemsIndex | removed 1 false 0 0;held 1 false 0 0;destroyed 1 false 0 0; |
      | a Repeater                 | Repeater { model: lm; delegate: row }                                                   | 0                        | destroyed 1 false 0 0;                                      |
      | a Repeater, once read      | Repeater { model: lm; delegate: row }                                                   | DelegateModel.itemsIndex | destroyed 1 false 0 0;                                      |

  Scenario: What is written inside a delegate moves its row between groups
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        id: root; objectName: "root"; width: 100; height: 100; property string said; property Item inner; property Item row
        function keep() {
          inner.DelegateModel.inPersistedItems = true
          said += [rows.persistedItems.count, row.DelegateModel.inPersistedItems, row.DelegateModel.groups].join(" ") + ";"
          inner.DelegateModel.groups = ["items"]
          said += [rows.persistedItems.count, row.DelegateModel.inPersistedItems, inner.DelegateModel.groups].join(" ") + ";"
        }
        ListView {
          width: 100; height: 100
          model: DelegateModel {
            id: rows; model: 3
            delegate: Item {
              id: d; required property int index; width: 20; height: 20
              Item { id: inside }
              Component.onCompleted: if (index === 1) { root.row = d; root.inner = inside }
            }
          }
        }
      }
      """
    When 100 milliseconds pass
    And the method "keep" of "root" is called
    Then the property "said" of "root" is "1 true items,persistedItems;0 false items;"
