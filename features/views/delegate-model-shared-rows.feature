# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html
#   https://doc.qt.io/qt-6/qml-qtqml-models-objectmodel.html
#   https://doc.qt.io/qt-6/qml-qtquick-repeater.html
#   https://doc.qt.io/qt-6/qml-qtqml-instantiator.html
# Verified on Qt 6.12.1 (qml6, offscreen). The scenarios count children,
# which is where a row is shown.

@qt-parity @api-QtQml.Models.DelegateModel.model @api-QtQml.Models.DelegateModel.delegate
Feature: The rows of a DelegateModel are shared by the views given it
  A DelegateModel makes one object for each of its rows, however many views
  are given it, and an object is in one place at a time. A Repeater shows a
  row that no other view shows; one that another view shows stays there. A
  list shows every row it is asked for and takes it from where it was. An
  object goes when the last view lets go of it.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        id: root; objectName: "root"; width: 400; height: 400
        DelegateModel { id: dm; model: 3; delegate: Rectangle { width: 10; height: 10 } }
        ObjectModel { id: om; Rectangle { width: 10; height: 10 } Rectangle { width: 10; height: 10 } }
        Component { id: column; Column { property alias repeater: r; Repeater { id: r; model: dm } } }
        Component { id: objects; Column { Repeater { model: om } } }
        Component { id: list; ListView { width: 100; height: 100; model: dm } }
        Component { id: instantiator; Instantiator { model: dm } }
        property var a; property var b; property var c
        property int inA: -1; property int inB: -1; property int inC: -1; property int made: -1
        function columnA() { a = column.createObject(root) }
        function columnB() { b = column.createObject(root) }
        function columnC() { c = column.createObject(root) }
        function listA() { a = list.createObject(root) }
        function listB() { b = list.createObject(root) }
        function objectsA() { a = objects.createObject(root) }
        function instantiatorA() { a = instantiator.createObject(root) }
        function letGoA() { a.repeater.model = 0 }
        function letGoB() { b.repeater.model = 0 }
        function listLetsGo() { b.model = null }
        function shown(v) { return v instanceof ListView ? v.contentItem.children.length : v.children.length }
        function look() { inA = a instanceof Instantiator ? -1 : shown(a); inB = b ? shown(b) : -1; inC = c ? shown(c) : -1; made = a instanceof Instantiator ? a.count : -1 }
      }
      """

  Scenario: A Repeater shows every row of a DelegateModel
    When the method "columnA" of "root" is called
    And the method "look" of "root" is called
    Then the property "inA" of "root" is 4

  Scenario: A second Repeater over the same DelegateModel shows none
    When the method "columnA" of "root" is called
    And the method "columnB" of "root" is called
    And the method "look" of "root" is called
    Then the property "inA" of "root" is 4
    And the property "inB" of "root" is 1

  Scenario: A row stays out of the second Repeater when the first lets go
    When the method "columnA" of "root" is called
    And the method "columnB" of "root" is called
    And the method "letGoA" of "root" is called
    And the method "look" of "root" is called
    Then the property "inA" of "root" is 1
    And the property "inB" of "root" is 1

  Scenario: A Repeater made after the one that showed the rows let go shows them
    When the method "columnA" of "root" is called
    And the method "columnB" of "root" is called
    And the method "letGoA" of "root" is called
    And the method "columnC" of "root" is called
    And the method "look" of "root" is called
    Then the property "inC" of "root" is 4

  Scenario: A Repeater made after every view let go shows every row
    When the method "columnA" of "root" is called
    And the method "columnB" of "root" is called
    And the method "letGoA" of "root" is called
    And the method "letGoB" of "root" is called
    And the method "columnC" of "root" is called
    And the method "look" of "root" is called
    Then the property "inC" of "root" is 4

  @api-QtQml.Models.ObjectModel.children
  Scenario: A Repeater shows the objects of an ObjectModel
    When the method "objectsA" of "root" is called
    And the method "look" of "root" is called
    Then the property "inA" of "root" is 3

  Scenario: A Repeater given the model of a list that shows the rows shows none
    When the method "listA" of "root" is called
    And 100 milliseconds pass
    And the method "columnB" of "root" is called
    And the method "look" of "root" is called
    Then the property "inB" of "root" is 1

  Scenario: A list given the model of a Repeater takes the rows
    When the method "columnA" of "root" is called
    And the method "listB" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "inA" of "root" is 1
    And the property "inB" of "root" is 4

  Scenario: The rows a list took leave with it
    When the method "columnA" of "root" is called
    And the method "listB" of "root" is called
    And 100 milliseconds pass
    And the method "listLetsGo" of "root" is called
    And the method "look" of "root" is called
    Then the property "inA" of "root" is 1

  @api-QtQml.Instantiator.model
  Scenario: A Repeater given the model of an Instantiator shows none
    When the method "instantiatorA" of "root" is called
    And the method "columnB" of "root" is called
    And the method "look" of "root" is called
    Then the property "made" of "root" is 3
    And the property "inB" of "root" is 1
