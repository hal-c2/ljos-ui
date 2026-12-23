# Sources:
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
#   https://doc.qt.io/qt-6/qml-font.html
#   https://doc.qt.io/qt-6/qtqml-syntax-propertybinding.html
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#property-attributes
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#createObject-method
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: Members of a value given by a component and by its use
  Each member of a value a property holds (`font.pixelSize`, `sourceSize.width`) is bound on its
  own. What a use of a component gives replaces the component's same member only, and the
  component's other members go on following what they are bound to.

  @qt-parity
  Scenario Outline: A component's font size follows beside <given>
    Given the file "Plain.qml":
      """qml
      import QtQuick
      Text { property int size: 12; font.pixelSize: size }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int size: 12
        property bool on: true
        Plain { id: label; size: root.size; <given> }
        readonly property int is: label.font.pixelSize
        readonly property bool marked: label.font.bold
      }
      """
    Then the property "is" of "root" is 12
    And the property "marked" of "root" is true
    When the property "size" of "root" is set to 24
    Then the property "is" of "root" is 24
    And the property "marked" of "root" is true

    Examples:
      | given                                |
      | font.bold: true                      |
      | font.bold: root.on                   |
      | font { bold: true; italic: root.on } |

  @qt-parity
  Scenario Outline: A use's own font size replaces the component's: <given>
    Given the file "Plain.qml":
      """qml
      import QtQuick
      Text { property int size: 12; property bool slant: false; font.pixelSize: size; font.italic: slant }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int size: 12
        Plain { id: label; size: root.size; slant: root.size > 20; font.pixelSize: <given> }
        readonly property int is: label.font.pixelSize
        readonly property bool slanted: label.font.italic
      }
      """
    When the property "size" of "root" is set to 24
    Then the property "is" of "root" is <is>
    And the property "slanted" of "root" is true

    Examples:
      | given         | is |
      | 40            | 40 |
      | root.size * 2 | 48 |

  @qt-parity
  Scenario: The members of a component of a component, and of its use, all follow
    Given the file "Plain.qml":
      """qml
      import QtQuick
      Text { property int size: 12; font.pixelSize: size }
      """
    And the file "Mid.qml":
      """qml
      import QtQuick
      Plain { property bool on: false; font.italic: on }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int size: 12
        Mid { id: label; size: root.size; on: root.size > 20; font.bold: root.size > 20 }
        readonly property string is: [label.font.pixelSize, label.font.italic, label.font.bold].join()
      }
      """
    Then the property "is" of "root" is "12,false,false"
    When the property "size" of "root" is set to 24
    Then the property "is" of "root" is "24,true,true"

  @qt-parity
  Scenario Outline: A font a component shows as an alias keeps its own size beside <given>
    Given the file "Boxed.qml":
      """qml
      import QtQuick
      Item {
        property int size: 12
        property alias font: label.font
        property alias heavy: label.font.bold
        Text { id: label; font.pixelSize: size }
      }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int size: 12
        Boxed { id: box; size: root.size; <given> }
        readonly property string is: [box.font.pixelSize, box.font.bold].join()
      }
      """
    When the property "size" of "root" is set to 24
    Then the property "is" of "root" is "24,true"

    Examples:
      | given                   |
      | font.bold: true         |
      | font.bold: root.size    |
      | heavy: true             |
      | heavy: root.size > 0    |

  @qt-parity
  Scenario Outline: The width of a <type> follows beside a height a use gives
    Given the file "Sized.qml":
      """qml
      import QtQuick
      Item { property int by: 12; property <type> v; v.<first>: by }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int by: 12
        Sized { id: fixed; by: root.by; v.<second>: 5 }
        Sized { id: bound; by: root.by; v.<second>: root.by }
        readonly property string is: [fixed.v.<first>, fixed.v.<second>, bound.v.<first>, bound.v.<second>].join()
      }
      """
    When the property "by" of "root" is set to 24
    Then the property "is" of "root" is "24,5,24,24"

    Examples:
      | type     | first | second |
      | size     | width | height |
      | point    | x     | y      |
      | rect     | x     | width  |
      | vector2d | x     | y      |
      | vector3d | x     | z      |
      | vector4d | x     | w      |

  @qt-parity
  Scenario: The members of a group follow beside the ones a use gives
    Given the file "Framed.qml":
      """qml
      import QtQuick
      Rectangle { property int by: 12; border.width: by; anchors.leftMargin: by; layer.enabled: by > 20 }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int by: 12
        Framed { id: box; by: root.by; border.color: "green"; anchors.rightMargin: 5; layer.smooth: true }
        readonly property string is: [box.border.width, box.anchors.leftMargin, box.anchors.rightMargin, box.layer.enabled].join()
      }
      """
    When the property "by" of "root" is set to 24
    Then the property "is" of "root" is "24,24,5,true"

  @qt-parity
  Scenario: A font a use gives whole replaces every member the component binds
    Given the file "Plain.qml":
      """qml
      import QtQuick
      Text { property int size: 12; font.pixelSize: size }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int size: 12
        property font whole: Qt.font({ pixelSize: 9 })
        Plain { id: label; size: root.size; font: root.whole }
        readonly property int is: label.font.pixelSize
        Plain { id: other; size: root.size; font.bold: true }
        readonly property string beside: [other.font.pixelSize, other.font.bold].join()
      }
      """
    When the property "size" of "root" is set to 24
    Then the property "is" of "root" is 9
    And the property "beside" of "root" is "24,true"

  @qt-parity
  Scenario: A control's font size follows beside a member its use gives
    Given the file "Tag.qml":
      """qml
      import QtQuick.Controls
      Label { property int size: 12; font.pixelSize: size }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int size: 12
        Tag { id: label; size: root.size; font.bold: true }
        readonly property string is: [label.font.pixelSize, label.font.bold].join()
      }
      """
    When the property "size" of "root" is set to 24
    Then the property "is" of "root" is "24,true"

  @qt-parity
  Scenario Outline: A member <how> is given a value for leaves the component's others bound
    Given the file "Sized.qml":
      """qml
      import QtQuick
      Text { objectName: "made"; property int size: 12; font.pixelSize: size }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property var made
        Component { id: c; Sized {} }
        function created() { made = c.createObject(root, { "font.bold": true }) }
        function incubated() { made = c.incubateObject(root, { "font.bold": true }, Qt.Synchronous).object }
        function grow() { made.size = 24 }
      }
      """
    When the method "<method>" of "root" is called
    And the method "grow" of "root" is called
    Then the property "font.pixelSize" of "root/made" is 24
    And the property "font.bold" of "root/made" is true

    Examples:
      | how            | method    |
      | createObject   | created   |
      | incubateObject | incubated |

  # On Qt the use's one member takes the component's whole binding away before it ever runs, and
  # the label has the default font but for that member. Here the component's font goes on being
  # followed under it, as each of its members is.
  @qt-diverges
  Scenario Outline: A member a use gives stands on the whole font its component binds
    Given the file "Styled.qml":
      """qml
      import QtQuick
      Text { property font face; font: face }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int size: 12
        Styled { id: label; face: Qt.font({ pixelSize: root.size }); font.bold: <given> }
        readonly property string is: [label.font.pixelSize, label.font.bold].join()
      }
      """
    Then the property "is" of "root" is "12,true"
    When the property "size" of "root" is set to 24
    Then the property "is" of "root" is "24,true"

    Examples:
      | given         |
      | true          |
      | root.size > 0 |

  @qt-parity
  Scenario Outline: A member a use gives is there while the component's whole font is <refused>
    Given the file "Styled.qml":
      """qml
      import QtQuick
      Text { property var face; function fail() { throw new Error("no face") } font: <whole> }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property bool on: false
        Styled { id: label; font.italic: true; font.bold: root.on }
        readonly property string is: [label.font.italic, label.font.bold].join()
      }
      """
    Then the property "is" of "root" is "true,false"
    When the property "on" of "root" is set to true
    Then the property "is" of "root" is "true,true"
    When the property "on" of "root" is set to false
    Then the property "is" of "root" is "true,false"

    Examples:
      | refused         | whole     |
      | one that throws | fail()    |
      | undefined       | face      |
      | no font at all  | face ?? 7 |

  # Qt has nothing to say here: the use's member took the component's binding away.
  @qt-diverges
  Scenario: A whole font that is refused is told of once and leaves the font as it was
    Given the file "Styled.qml":
      """qml
      import QtQuick
      Text { property var face; font: face }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property bool on: false
        property var face: Qt.font({ pixelSize: 31 })
        Styled { id: label; face: root.face; font.bold: root.on }
        readonly property string is: [label.font.pixelSize, label.font.bold].join()
      }
      """
    Then the property "is" of "root" is "31,false"
    When the property "face" of "root" is set to 7
    And the property "on" of "root" is set to true
    Then the property "is" of "root" is "31,true"
    And the log has 1 warning matching "Styled.qml:2:33: Unable to assign int to QFont"
    When the property "on" of "root" is set to false
    Then the property "is" of "root" is "31,false"
    And the log has 1 warning matching "Styled.qml:2:33: Unable to assign int to QFont"

  # Qt has nothing to say here either, for the same reason.
  @qt-diverges
  Scenario: A whole font still refused when its creation is complete is told of once, however often it ran
    Given the file "Styled.qml":
      """qml
      import QtQuick
      Text { property var face; font: face }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property bool on: false
        property string seen
        Styled { id: label; face: 7; font.bold: root.on }
        Component.onCompleted: {
          for (const now of [false, true, false, true]) {
            on = now
            seen += label.font.bold + " "
          }
        }
      }
      """
    Then the property "seen" of "root" is "false true false true "
    And the log has 1 warning matching "Styled.qml:2:33: Unable to assign int to QFont"
    When the property "on" of "root" is set to false
    Then the log has 1 warning matching "Styled.qml:2:33: Unable to assign int to QFont"
