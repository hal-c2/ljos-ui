# Sources:
#   docs/ARCHITECTURE.md (sections 12.1 and 19.4)
#   features/language/own-names.feature (what a file's own names mean, which Qt answers the same)
# Qt does not reload files as they run, so this runs on Ljós only.
# https://github.com/hal-c2/ljos-ui/issues/1703

@ljos-only
Feature: An edit gives a derived file a property of its base's name, or takes it away
  A running application keeps its state as its files are edited. A property
  added to a derived file under a name its base file uses is a second one:
  what the base file's own held stays the base file's, and goes back to
  being what everyone sees when the added one is taken away.

  Background:
    Given the file "Base.qml":
      """qml
      import QtQuick
      Item {
        property int p: 1
        readonly property int own: p
        function write(v: int) { p = v }
      }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Derived { id: used }
        property string got: used.own + " " + used.p
        function write() { used.write(3) }
        function writeOutside() { used.p = 6 }
      }
      """

  Scenario: The derived file gains the property
    Given the file "Derived.qml":
      """qml
      import QtQuick
      Base { }
      """
    When "Main.qml" is loaded
    Then the property "got" of "root" is "1 1"
    When the method "write" of "root" is called
    Then the property "got" of "root" is "3 3"
    When the file "Derived.qml" is changed to:
      """qml
      import QtQuick
      Base { property int p: 5 }
      """
    And a reload happens
    Then there is no reload error
    And the property "got" of "root" is "3 5"
    When the method "writeOutside" of "root" is called
    Then the property "got" of "root" is "3 6"

  Scenario: The derived file loses the property
    Given the file "Derived.qml":
      """qml
      import QtQuick
      Base { property int p: 5 }
      """
    When "Main.qml" is loaded
    And the method "write" of "root" is called
    Then the property "got" of "root" is "3 5"
    When the file "Derived.qml" is changed to:
      """qml
      import QtQuick
      Base { }
      """
    And a reload happens
    Then there is no reload error
    And the property "got" of "root" is "3 3"

  Scenario: An edit elsewhere keeps what each of the two holds
    Given the file "Derived.qml":
      """qml
      import QtQuick
      Base { property int p: 5 }
      """
    When "Main.qml" is loaded
    And the method "write" of "root" is called
    And the method "writeOutside" of "root" is called
    Then the property "got" of "root" is "3 6"
    When the file "Derived.qml" is changed to:
      """qml
      import QtQuick
      Base { property int p: 5; property int other: 2 }
      """
    And a reload happens
    Then there is no reload error
    And the property "got" of "root" is "3 6"
    When the file "Base.qml" is changed to:
      """qml
      import QtQuick
      Item {
        property int p: 1
        readonly property int own: p * 10
        function write(v: int) { p = v }
      }
      """
    And a reload happens
    Then there is no reload error
    And the property "got" of "root" is "30 6"

  Scenario: A var that holds the base's list goes on holding it
    Given the file "Base.qml":
      """qml
      import QtQuick
      Item {
        property list<Item> p: [Item {}]
        property var kept
        function hold() { kept = p }
        function grow() { p.push(kept[0]) }
        function lengths(): string { return p.length + " " + kept.length }
      }
      """
    And the file "Derived.qml":
      """qml
      import QtQuick
      Base { property list<Item> p: [Item {}, Item {}, Item {}] }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string got
        Derived { id: used }
        function hold() { used.hold() }
        function look() { used.grow(); got = used.lengths() + " " + used.p.length }
      }
      """
    When "Main.qml" is loaded
    And the method "hold" of "root" is called
    And the file "Derived.qml" is changed to:
      """qml
      import QtQuick
      Base { property int other: 2; property list<Item> p: [Item {}, Item {}, Item {}] }
      """
    And a reload happens
    Then there is no reload error
    When the method "look" of "root" is called
    Then the property "got" of "root" is "2 2 3"

  Scenario: An inline component keeps the property it is made with
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        objectName: "root"
        component Plain: Item {
          id: plain
          property int p: 1
          property int mine: p
          property bool on: false
          Binding { target: plain; property: "p"; value: 3; when: plain.on }
        }
        component More: Plain { property int p: 5 }
        More { id: used }
        property int other: 1
        property string got: used.mine + " " + used.p
        function enable() { used.on = true }
      }
      """
    When "Main.qml" is loaded
    Then the property "got" of "root" is "1 5"
    When the file "Main.qml" is changed to:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        component Plain: Item {
          id: plain
          property int p: 1
          property int mine: p
          property bool on: false
          Binding { target: plain; property: "p"; value: 3; when: plain.on }
        }
        component More: Plain { property int p: 5 }
        More { id: used }
        property int other: 2
        property string got: used.mine + " " + used.p
        function enable() { used.on = true }
      }
      """
    And a reload happens
    Then there is no reload error
    When the method "enable" of "root" is called
    Then the property "got" of "root" is "3 5"

  Scenario: An edit gives the base's property an object in place of the added one
    Given the file "Base.qml":
      """qml
      import QtQuick
      Item {
        property var p
        readonly property var own: p
        function keep(v: int) { p = v }
      }
      """
    And the file "Derived.qml":
      """qml
      import QtQuick
      Base { property int p: 5 }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Derived { id: used }
        property string got: [used.own, used.p].map(v => v && v.objectName ? v.objectName : v).join(" ")
        function keep() { used.keep(3) }
      }
      """
    When "Main.qml" is loaded
    And the method "keep" of "root" is called
    Then the property "got" of "root" is "3 5"
    When the file "Derived.qml" is changed to:
      """qml
      import QtQuick
      Base { p: Rectangle { objectName: "edited" } }
      """
    And a reload happens
    Then there is no reload error
    And the property "got" of "root" is "edited edited"
