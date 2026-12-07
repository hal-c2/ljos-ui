# Sources:
#   https://doc.qt.io/qt-6/qml-changes-qt6.html (URL resolution)
#   https://doc.qt.io/qt-6/qml-url.html
#   https://github.com/hal-c2/ljos-ui/issues/1027
# Verified on Qt 6.11.2 (qml6, offscreen), and on Qt 6.12.0 too.
# The todolist demo's build sets the variable: its pages hand its buttons
# their icons through aliases, from another directory than the buttons.
# features/components/url-through-alias.feature pins what happens without it.

@qt-parity @api-QtQml.url
Feature: An address resolved where it is written
  A program that starts with QML_COMPAT_RESOLVE_URLS_ON_ASSIGNMENT set
  makes a relative address written in a file whole against that file, as
  Qt 5 did, when the property it is written to holds a url, also through
  aliases and their chains. Only an address written as it is, not one an
  expression works out or a state sets, is resolved; the variable is off
  when it is empty, `0` or `false`.

  Background:
    Given the file "parts/Field.qml":
      """qml
      import QtQuick
      Item {
        property alias iconSource: icon.source
        property alias image: icon
        Image { id: icon }
      }
      """
    And the file "parts/Outer.qml":
      """qml
      import QtQuick
      Item {
        property alias outerSource: field.iconSource
        property alias field: field
        Field { id: field }
      }
      """
    And the file "parts/Holder.qml":
      """qml
      import QtQuick
      Item { property list<url> urls }
      """
    And the file "pages/Page.qml":
      """qml
      import QtQuick
      import "../parts"
      Item {
        property string name: "dot"
        Field { id: direct; iconSource: "images/dot.png" }
        Outer { id: chain; outerSource: "images/dot.png" }
        Field { id: worked; iconSource: "images/" + name + ".png" }
        Holder { id: listed; urls: ["images/dot.png"] }
        readonly property string here: Qt.resolvedUrl("images/dot.png")
        property int direct: direct.image.status
        property bool directHere: String(direct.iconSource) === here
        property string directText: direct.iconSource
        property int chain: chain.field.image.status
        property bool chainHere: String(chain.outerSource) === here
        property int worked: worked.image.status
        property string workedText: worked.iconSource
        property bool listedHere: String(listed.urls[0]) === here
      }
      """
    And the file "pages/Edge.qml":
      """qml
      import QtQuick
      import "../parts"
      Item {
        property url query: "?v=1"
        property url fragment: "#top"
        readonly property string self: Qt.resolvedUrl("Edge.qml")
        property bool queryHere: String(query) === self + "?v=1"
        property bool fragmentHere: String(fragment) === self + "#top"
        Field { id: stated }
        property string statedText: stated.iconSource
        state: "set"
        states: State {
          name: "set"
          PropertyChanges { target: stated; iconSource: "images/dot.png" }
        }
      }
      """
    And a 4 by 4 image file "pages/images/dot.png" filled with "#0000ff"

  Scenario: An address given through an alias is found beside the file that writes it
    Given the application starts with "QML_COMPAT_RESOLVE_URLS_ON_ASSIGNMENT" set to "1"
    And the QML:
      """qml
      import QtQuick
      import "pages"
      Page { objectName: "page" }
      """
    Then the property "directHere" of "page" is true
    And the property "direct" of "page" is 1

  Scenario: An address given through a chain of aliases is found beside the file that writes it
    Given the application starts with "QML_COMPAT_RESOLVE_URLS_ON_ASSIGNMENT" set to "1"
    And the QML:
      """qml
      import QtQuick
      import "pages"
      Page { objectName: "page" }
      """
    Then the property "chainHere" of "page" is true
    And the property "chain" of "page" is 1

  Scenario: Each address of a list is resolved where it is written
    Given the application starts with "QML_COMPAT_RESOLVE_URLS_ON_ASSIGNMENT" set to "1"
    And the QML:
      """qml
      import QtQuick
      import "pages"
      Page { objectName: "page" }
      """
    Then the property "listedHere" of "page" is true

  Scenario: A query or a fragment alone stays on the file that writes it
    Given the application starts with "QML_COMPAT_RESOLVE_URLS_ON_ASSIGNMENT" set to "1"
    And the QML:
      """qml
      import QtQuick
      import "pages"
      Edge { objectName: "edge" }
      """
    Then the property "queryHere" of "edge" is true
    And the property "fragmentHere" of "edge" is true

  # Qt 6.11: a state's PropertyChanges hands its address on as written, though
  # it is written in the same file (qml6).
  Scenario: An address a state sets stays as it is
    Given the application starts with "QML_COMPAT_RESOLVE_URLS_ON_ASSIGNMENT" set to "1"
    And the QML:
      """qml
      import QtQuick
      import "pages"
      Edge { objectName: "edge" }
      """
    Then the property "statedText" of "edge" is "images/dot.png"

  Scenario: An address an expression works out stays as it is
    Given the application starts with "QML_COMPAT_RESOLVE_URLS_ON_ASSIGNMENT" set to "1"
    And the QML:
      """qml
      import QtQuick
      import "pages"
      Page { objectName: "page" }
      """
    Then the property "workedText" of "page" is "images/dot.png"
    And the property "worked" of "page" is 3

  Scenario Outline: The variable set to "<value>" leaves addresses as written
    Given the application starts with "QML_COMPAT_RESOLVE_URLS_ON_ASSIGNMENT" set to "<value>"
    And the QML:
      """qml
      import QtQuick
      import "pages"
      Page { objectName: "page" }
      """
    Then the property "directText" of "page" is "images/dot.png"
    And the property "direct" of "page" is 3

    Examples:
      | value |
      |       |
      | 0     |
      | false |
