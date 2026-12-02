# Sources:
#   https://doc.qt.io/qt-6/qml-font.html
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#value-assignment-on-initialization
# Verified on Qt 6.12.0 (qml6, offscreen), except where a scenario is @ljos-only: qml6 refuses a
# file that gives one object's font both whole and a member (`Property has already been assigned a
# value`), and Ljós lets a file do that, the member standing on the font it is given.

Feature: A font given whole replaces every member
  A font is a value. Giving a property a whole font, by a binding or by an
  assignment, gives it every member of that font, not only the ones that
  font was written with: what the property held before is gone. A member
  written on its own, after the whole font or beside it, still wins.

  @qt-parity
  Scenario: A font assigned whole replaces a member set before it
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property font face: Qt.font({ pixelSize: 18 })
        property int size: 0
        Component.onCompleted: {
          face.pixelSize = 20
          face = Qt.font({ pixelSize: 30 })
          size = face.pixelSize
        }
      }
      """
    Then the property "size" of "root" is 30

  @qt-parity
  Scenario: A font assigned from another is a copy of it
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property font source
        property font saved
        property int size: 0
        Component.onCompleted: {
          source.pixelSize = 18
          saved = source
          source.pixelSize = 24
          size = saved.pixelSize
        }
      }
      """
    Then the property "size" of "root" is 18

  @qt-parity
  Scenario: A font bound whole follows every member of what it is bound to
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property bool big: true
        property font chosen: big ? Qt.font({ pixelSize: 40, bold: true }) : Qt.font({ italic: true })
        Text { id: label; text: "x"; font: root.chosen }
        readonly property int size: label.font.pixelSize
        readonly property bool bold: label.font.bold
        readonly property bool italic: label.font.italic
      }
      """
    When the property "big" of "root" is set to false
    Then the property "size" of "root" is 12
    And the property "bold" of "root" is false
    And the property "italic" of "root" is true

  @qt-parity
  Scenario: A font given whole where an object is made replaces the members its type binds
    Given the file "Caption.qml":
      """qml
      import QtQuick
      Item {
        property real fontSize: 14
        property font font
        font.pixelSize: fontSize
        font.underline: true
      }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property bool big: true
        property font chosen: big ? Qt.font({ pixelSize: 40 }) : Qt.font({ italic: true })
        Caption { id: caption; font: root.chosen }
        readonly property int size: caption.font.pixelSize
        readonly property bool underline: caption.font.underline
      }
      """
    When "Main.qml" is loaded
    Then the property "size" of "root" is 40
    And the property "underline" of "root" is false
    When the property "big" of "root" is set to false
    Then the property "size" of "root" is 12
    And the property "underline" of "root" is false

  @ljos-only
  Scenario Outline: A member written beside a whole font stands on the font it is given
    Given the QML:
      """ljos
      import Ljos.Ui
      Item {
        id: root
        objectName: "root"
        property bool big: true
        property bool marked: true
        property font chosen: big ? Font.of({ pixelSize: 40, bold: true }) : Font.of({ italic: true })
        Text { id: label; text: "x"; font: root.chosen; font.underline: <underline> }
        readonly property int size: label.font.pixelSize
        readonly property bool bold: label.font.bold
        readonly property bool italic: label.font.italic
        readonly property bool underline: label.font.underline
      }
      """
    Then the property "size" of "root" is 40
    And the property "bold" of "root" is true
    And the property "underline" of "root" is true
    When the property "big" of "root" is set to false
    Then the property "size" of "root" is 12
    And the property "bold" of "root" is false
    And the property "italic" of "root" is true
    And the property "underline" of "root" is true

    Examples:
      | underline   |
      | true        |
      | root.marked |
