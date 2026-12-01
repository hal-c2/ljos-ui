# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html
#   https://doc.qt.io/qt-6/qtqml-syntax-signals.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A function value ends at its closing brace
  A binding or handler whose value is a function with a block body, written
  with `function` or as an arrow, ends at the brace that closes the block, as
  a block does. Another member may follow it on the same line without a
  semicolon. Any other value still needs one.

  Scenario Outline: A member follows <value> on the same line
    Given the QML:
      """qml
      import QtQuick
      Item { objectName: "root"; <value> width: 3 }
      """
    Then the property "width" of "root" is 3

    Examples:
      | value                                |
      | Keys.onPressed: (event) => { }       |
      | onHeightChanged: function () { }     |
      | onHeightChanged: { }                 |
      | property var f: () => { }            |
      | property var g: function () { }      |

  Scenario Outline: A member after <value> on the same line is an error
    Given the file "Bad.qml":
      """qml
      import QtQuick
      Item { <value> width: 3 }
      """
    Then loading "Bad.qml" is rejected

    Examples:
      | value                               |
      | Keys.onPressed: (event) => 1        |
      | property int w: 3                   |
      | property var f: async () => { }     |
      | property var f: (function () { })   |
