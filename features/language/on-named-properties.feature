# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#property-attributes
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#signal-handler-attributes
# Verified on Qt 6.12.0 (qmltestrunner, offscreen): a type that declares
# `property string onIcon` is given it by `onIcon: "moon"`, and a handler
# written under that name is a property value set twice. Its change handler
# is called for the first value a binding gives too: twice from "sun" to
# "moon" and back (qml6 6.11.2, offscreen). Only a property is set so: on a
# type with `signal onFoo()` and `signal foo()`, `onFoo:` handles `foo`, and
# `onBar:` on a type with `function onBar()` is "Cannot assign to
# non-existent property" (qml6 6.12.0, offscreen).

@qt-parity
Feature: A property whose name begins with on
  A property may be named `on` and a capital, as a handler is. Written on an
  object that has that property, the name sets the property; it handles a
  signal only on an object without one.

  Background:
    Given the file "Swap.qml":
      """qml
      import QtQuick
      Item { property string onIcon: "sun" }
      """

  Scenario: A property named like a handler is set by its name
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Swap { id: swap; onIcon: "moon" }
        property string seen: swap.onIcon
      }
      """
    Then the property "seen" of "root" is "moon"

  Scenario: A property named like a handler is bound by its name and says when it changes
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property bool dark: true
        property int changes: 0
        Swap { id: swap; onIcon: root.dark ? "moon" : "sun"; onOnIconChanged: root.changes++ }
        property string seen: swap.onIcon
      }
      """
    Then the property "seen" of "root" is "moon"
    When the property "dark" of "root" is set to false
    Then the property "seen" of "root" is "sun"
    And the property "changes" of "root" is 2

  Scenario: A signal named like a handler is not set by its name
    Given the file "Ping.qml":
      """qml
      import QtQuick
      Item { signal onFoo(); signal foo() }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int handled: 0
        Ping { id: ping; onFoo: root.handled++ }
        Component.onCompleted: ping.foo()
      }
      """
    Then the property "handled" of "root" is 1

  @ljos-only @headless
  Scenario: The check finds nothing wrong with it
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        Swap { onIcon: "moon" }
      }
      """
    When the files are checked
    Then the check reports:
      """
      2 files, 0 errors, 0 warnings
      """

  @ljos-only @headless
  Scenario: The check reads a signal named like a handler as the handler it names
    Given the file "Ping.qml":
      """qml
      import QtQuick
      Item { signal onFoo(); signal foo(int n) }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      Item {
        property int seen: 0
        Ping { onFoo: seen = n }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Swap.qml: hint: nothing reaches this file from Main [unreached-file]
      3 files, 0 errors, 0 warnings
      """
