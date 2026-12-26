# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodelgroup.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@api-QtQml.Models.DelegateModelGroup.get
Feature: An item of a DelegateModel's group as an object of its own
  A group's get(index) gives the item there: its groups, its place in each of them, and the
  values of its row. The object follows the item, and the item's groups are changed by
  writing to it.

  Background:
    Given the file "Rows.qml":
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        id: root; width: 200; height: 300
        property var g; property var got
        property alias rows: lm; property alias dm: dm; property alias items: dm.items
        property alias sel: sel
        function state(g) {
          return [g.model.a, g.model.index, g.inItems, g.itemsIndex, g.inSelected, g.selectedIndex].join(" ")
        }
        ListModel { id: lm; ListElement { a: "x"; b: 1 } ListElement { a: "y"; b: 2 } ListElement { a: "z"; b: 3 } }
        DelegateModel {
          id: dm; model: lm
          groups: DelegateModelGroup { id: sel; name: "selected" }
          delegate: Item { width: 200; height: 20 }
        }
        ListView { anchors.fill: parent; model: dm }
      }
      """

  @qt-parity
  Scenario Outline: An item says what it is: <read>
    Given the QML:
      """qml
      import QtQuick
      Rows {
        objectName: "root"
        Component.onCompleted: { items.addGroups(1, 1, "selected"); g = items.get(1); got = String(<read>) }
      }
      """
    When 50 milliseconds pass
    Then the property "got" of "root" is "<value>"
    And the log has no warnings

    Examples:
      | read                                              | value                        |
      | g.model.a                                         | y                            |
      | g.model.b                                         | 2                            |
      | g.model.index                                     | 1                            |
      | g.model.hasModelChildren                          | false                        |
      | g.model.zz                                        | undefined                    |
      | g.inItems                                         | true                         |
      | g.itemsIndex                                      | 1                            |
      | g.inPersistedItems                                | false                        |
      | g.persistedItemsIndex                             | 0                            |
      | g.inSelected                                      | true                         |
      | g.selectedIndex                                   | 0                            |
      | items.get(2).selectedIndex                        | 1                            |
      | g.groups                                          | items,selected               |
      | g.isUnresolved                                    | false                        |
      | sel.get(0).model.a                                | y                            |
      | Object.keys(g).length                             | 0                            |
      | 'inSelected' in g                                 | true                         |
      | 'inOther' in g                                    | false                        |
      | 'a' in g.model                                    | true                         |
      | 'zz' in g.model                                   | false                        |
      | items.get(1) === g                                | false                        |
      | g.model === g.model                               | false                        |
      | items.get('1').model.a                            | y                            |
      | items.get(1.6).model.a                            | y                            |
      | items.get(null).model.a                           | x                            |
      | items.get(NaN).model.a                            | x                            |

  @qt-parity
  Scenario Outline: A row that is a value is the item's modelData: <model>
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        objectName: "root"; property string got
        DelegateModel { id: dm; model: <model> }
        Component.onCompleted: { const g = dm.items.get(1); got = g.model.index + " " + <read> }
      }
      """
    Then the property "got" of "root" is "<value>"

    Examples:
      | model                  | read                                | value     |
      | 3                      | g.model.modelData                   | 1 1       |
      | ['p', 'q']             | g.model.modelData                   | 1 q       |
      | [{ k: 'p' }, { k: 'q' }] | g.model.modelData.k               | 1 q       |

  @qt-parity
  Scenario Outline: Writing to an item changes its groups: <write>
    Given the QML:
      """qml
      import QtQuick
      Rows {
        objectName: "root"
        Component.onCompleted: { g = items.get(1); <write>; got = state(g) + " " + g.groups + " " + items.count + " " + sel.count }
      }
      """
    When 50 milliseconds pass
    Then the property "got" of "root" is "<value>"

    Examples:
      | write                                     | value                                   |
      | g.inSelected = true                       | y 1 true 1 true 0 items,selected 3 1    |
      | g.inSelected = true; g.inSelected = false | y 1 true 1 false 0 items 3 0            |
      | g.inItems = false                         | y 1 false 1 false 0  2 0                |
      | g.inItems = false; g.inItems = true       | y 1 true 1 false 0 items 3 0            |
      | g.groups = ['selected']                   | y 1 false 1 true 0 selected 2 1         |
      | g.groups = 'selected'                     | y 1 false 1 true 0 selected 2 1         |
      | g.groups = ['items', 'selected']          | y 1 true 1 true 0 items,selected 3 1    |

  @qt-parity
  Scenario Outline: The rest of an item cannot be written: <write>
    Given the QML:
      """qml
      import QtQuick
      Rows { objectName: "root"; Component.onCompleted: { g = items.get(1); <write>; got = state(g) + " " + g.isUnresolved } }
      """
    When 50 milliseconds pass
    Then the property "got" of "root" is "y 1 true 1 false 0 false"

    Examples:
      | write                 |
      | g.itemsIndex = 2      |
      | g.selectedIndex = 2   |
      | g.isUnresolved = true |
      | g.model = 5           |
      | g.model.index = 2     |

  @qt-parity
  Scenario Outline: An item follows its row: <change>
    Given the QML:
      """qml
      import QtQuick
      Rows {
        objectName: "root"
        Component.onCompleted: { g = items.get(1); <change>; got = state(g) }
      }
      """
    When 50 milliseconds pass
    Then the property "got" of "root" is "<value>"

    Examples:
      | change                          | value                 |
      | rows.insert(0, { a: 'n', b: 0 }) | y 2 true 2 false 0   |
      | rows.remove(0)                  | y 0 true 0 false 0    |
      | rows.move(1, 2, 1)              | y 2 true 2 false 0    |
      | rows.setProperty(1, 'a', 'w')   | w 1 true 1 false 0    |
      | items.move(1, 0, 1)             | y 1 true 0 false 0    |

  @qt-parity
  Scenario: An item whose row is gone is in no group
    Given the QML:
      """qml
      import QtQuick
      Rows {
        objectName: "root"
        Component.onCompleted: {
          g = items.get(1); rows.remove(1)
          got = [String(g.model.a), g.model.index, g.inItems, g.groups.length, g.isUnresolved].join(" ")
        }
      }
      """
    Then the property "got" of "root" is "undefined -1 false 0 false"

  @qt-parity
  Scenario: Data put in a group is an item with no row
    Given the QML:
      """qml
      import QtQuick
      Rows {
        objectName: "root"
        Component.onCompleted: {
          items.insert(1, { a: "syn" }); g = items.get(1)
          got = [g.model.a, g.model.index, g.isUnresolved, g.groups, g.itemsIndex].join(" ")
        }
      }
      """
    Then the property "got" of "root" is "syn -1 true items 1"

  @qt-parity
  Scenario Outline: There is no item at <index> of the items
    Given the QML:
      """qml
      import QtQuick
      Rows { objectName: "root"; Component.onCompleted: got = String(items.get(<index>)) }
      """
    Then the property "got" of "root" is "undefined"
    And the log has 1 warnings matching "QML DelegateModel \(parent or ancestor of DelegateModelGroup\): get: index out of range"

    Examples:
      | index |
      | -1    |
      | 3     |
      | 99    |

  @qt-parity
  Scenario: There is no item in a group that is empty
    Given the QML:
      """qml
      import QtQuick
      Rows { objectName: "root"; Component.onCompleted: got = String(sel.get(0)) }
      """
    Then the property "got" of "root" is "undefined"
    And the log has 1 warnings matching "QML DelegateModelGroup: get: index out of range"

  @qt-parity
  Scenario: The index has to be given
    Given the QML:
      """qml
      import QtQuick
      Rows {
        objectName: "root"
        Component.onCompleted: { try { items.get() } catch (e) { got = String(e) } }
      }
      """
    Then the property "got" of "root" is "Error: Insufficient arguments"

  # Qt drops the write without a word. Ljós writes to the model, as when a delegate assigns
  # to a role of its row.
  @qt-diverges
  Scenario: A role written on an item is written to the model
    Given the QML:
      """qml
      import QtQuick
      Rows {
        objectName: "root"
        Component.onCompleted: { g = items.get(1); g.model.a = "w"; got = g.model.a + " " + rows.get(1).a }
      }
      """
    Then the property "got" of "root" is "w w"

  # In Qt an index that is undefined is 0. Ljós takes it as one that was left out.
  @qt-diverges
  Scenario: An index that is undefined is none
    Given the QML:
      """qml
      import QtQuick
      Rows {
        objectName: "root"
        Component.onCompleted: { try { items.get(undefined) } catch (e) { got = String(e) } }
      }
      """
    Then the property "got" of "root" is "Error: Insufficient arguments"
