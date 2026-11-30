# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#read-only-properties
#   docs/ARCHITECTURE.md section 19.3
# Verified on Qt 6.12.0 (qml6, offscreen).
# qml6 refuses such a file with `Invalid property assignment: "tone" is a read-only property`;
# Ljós's words add the type that declares the property, which the using file may not name.
# A reported column counts the characters of the line as it is in the file, and a file given here is
# written with the eight spaces it is indented by: the first visible column is 9.

Feature: A file cannot assign a read-only property of a type it uses
  A property a component declares `readonly` gets its value where it is
  declared and nowhere else. A file that makes an object of the component
  and writes a value for that property is an error: `ljos check` reports
  it at the assignment, naming the property and the type that declares
  it, and the file does not load.

  Background:
    Given the file "Badge.qml":
      """qml
      import QtQuick
      Rectangle {
        readonly property color tone: "blue"
        readonly property alias label: caption.text
        property int size: 10
        color: tone
        Text { id: caption; text: "new" }
      }
      """
    And the file "WideBadge.qml":
      """qml
      import QtQuick
      Badge { width: 40 }
      """

  @qt-parity
  Scenario Outline: A file that writes <written> on a <type> does not load
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item { <type> { <written> } }
      """
    Then loading "Main.qml" is rejected

    Examples:
      | type      | written               |
      | Badge     | tone: "red"           |
      | Badge     | tone: size > 5 ? "red" : "blue" |
      | Badge     | label: "old"          |
      | WideBadge | tone: "red"           |

  @qt-parity
  Scenario: The component gives its own read-only property its value
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item { Badge { objectName: "badge"; size: 20 } }
      """
    When "Main.qml" is loaded
    Then the property "tone" of "badge" is "#0000ff"

  @ljos-only
  Scenario: The checker names the property and the type that declares it
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        Badge { tone: "red"; size: 20 }
        WideBadge { label: "old" }
      }
      """
    When the files are checked
    Then the check reports:
      """
      Main.qml:3:23: error: Invalid property assignment: "tone" is a read-only property of `Badge` [invalid-assignment]
      Main.qml:4:28: error: Invalid property assignment: "label" is a read-only property of `Badge` [invalid-assignment]
      3 files, 2 errors, 0 warnings
      ljos: 2 errors
      """
