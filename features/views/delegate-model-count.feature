# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html#count-prop
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html#delegate-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQml.Models.DelegateModel.count @api-QtQml.Models.DelegateModel.delegate
Feature: How many rows a DelegateModel has
  A DelegateModel makes delegates of its rows, and has none to give without a delegate to make
  them from. Its group of all items has the rows either way.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        id: root; objectName: "root"; width: 200; height: 100
        property string told
        ListModel { id: rows; ListElement { n: 0 } ListElement { n: 1 } ListElement { n: 2 } ListElement { n: 3 } }
        Component { id: cell; Item { width: 20; height: 20 } }
        DelegateModel { id: bare; objectName: "bare"; model: rows; onCountChanged: root.told += count + ";" }
        DelegateModel { objectName: "whole"; model: rows; delegate: cell }
        function give() { bare.delegate = cell }
        function take() { bare.delegate = null }
        function add() { rows.append({ n: 4 }) }
        function show() { list.model = bare }
        ListView { id: list; objectName: "list"; width: 99; height: 99 }
      }
      """

  Scenario: Without a delegate there are none
    Then the property "count" of "bare" is 0
    And the property "items.count" of "bare" is 4
    And the property "count" of "whole" is 4

  Scenario: The delegate comes and goes, and the rows with it
    When the property "told" of "root" is set to ""
    And the method "give" of "root" is called
    Then the property "count" of "bare" is 4
    And the property "told" of "root" is "4;"
    When the method "add" of "root" is called
    Then the property "told" of "root" is "4;5;"
    When the method "take" of "root" is called
    Then the property "count" of "bare" is 0
    And the property "items.count" of "bare" is 5
    And the property "told" of "root" is "4;5;0;"

  Scenario: Rows that come while there is no delegate are not told of
    When the property "told" of "root" is set to ""
    And the method "add" of "root" is called
    Then the property "count" of "bare" is 0
    And the property "items.count" of "bare" is 5
    And the property "told" of "root" is ""

  Scenario: A list shows the rows when the delegate comes
    When the method "show" of "root" is called
    And 50 milliseconds pass
    Then the property "count" of "list" is 0
    When the method "give" of "root" is called
    And 50 milliseconds pass
    Then the property "count" of "list" is 4
