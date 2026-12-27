# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-component.html
#   https://github.com/hal-c2/ljos-ui/issues/2163
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: What createObject and incubateObject say of arguments they do not take
  `createObject` takes the object the new one belongs to, or null, and an object of initial
  values. Of anything else it warns, and still makes the object unless there is no reading
  the values.

  Scenario Outline: createObject(<arguments>) makes the object without a word
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int n: -1
        Component { id: comp; QtObject { property int n: 1 } }
        Rectangle { id: rect }
        function run() { n = comp.createObject(<arguments>).n }
      }
      """
    When the method "run" of "root" is called
    Then the property "n" of "root" is <n>
    And the log has no warnings

    Examples:
      | arguments              | n |
      |                        | 1 |
      | null                   | 1 |
      | root, undefined        | 1 |
      | undefined, undefined   | 1 |
      | rect.border            | 1 |
      | null, { n: 3 }         | 3 |
      | root, () => 1          | 1 |

  Scenario Outline: createObject(<arguments>) warns, and makes the object
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int n: -1
        Component { id: comp; QtObject { property int n: 1 } }
        function run() { n = comp.createObject(<arguments>).n }
      }
      """
    When the method "run" of "root" is called
    Then the property "n" of "root" is <n>
    And the log has 1 warning matching "QML Component: Unsuitable arguments passed to createObject\(\)\. The first argument should be a QObject\* or null, and the second argument should be a JavaScript object or a QVariantMap"
    And the log has 1 warning matching "."

    Examples:
      | arguments             | n |
      | {}                    | 1 |
      | { n: 3 }              | 1 |
      | 5                     | 1 |
      | "text"                | 1 |
      | [root]                | 1 |
      | () => 1               | 1 |
      | undefined, { n: 3 }   | 3 |
      | 5, { n: 3 }           | 3 |
      | root, new Date(5)     | 1 |
      | root, /a/             | 1 |

  Scenario Outline: createObject given <values> for the values warns, and makes the object
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int n: -1
        Component { id: comp; QtObject { property int n: 1; property real x: 5 } }
        function run() { n = comp.createObject(root, <values>).n }
      }
      """
    When the method "run" of "root" is called
    Then the property "n" of "root" is 1
    And the log has 1 warning matching "QML Component: Unsuitable arguments passed to createObject\(\)"
    And the log has no warning matching "value is not an object"

    Examples:
      | values         |
      | Qt.point(1, 2) |
      | comp           |

  Scenario Outline: createObject(<arguments>) warns twice, and gives null
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property bool none: false
        Component { id: comp; QtObject { } }
        function run() { none = comp.createObject(<arguments>) === null }
      }
      """
    When the method "run" of "root" is called
    Then the property "none" of "root" is true
    And the log has 1 warning matching "QML Component: Unsuitable arguments passed to createObject\(\)"
    And the log has 1 warning matching "QML Component: createObject: value is not an object"

    Examples:
      | arguments       |
      | root, null      |
      | root, 5         |
      | root, true      |
      | root, "text"    |
      | root, []        |
      | undefined, null |
      | 5, 5            |

  Scenario Outline: incubateObject(<arguments>) says nothing of a parent it does not take
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int n: -1
        Component { id: comp; QtObject { property int n: 1 } }
        function run() { n = comp.incubateObject(<arguments>, Qt.Synchronous).object.n }
      }
      """
    When the method "run" of "root" is called
    Then the property "n" of "root" is <n>
    And the log has no warnings

    Examples:
      | arguments           | n |
      | {}, { n: 3 }        | 3 |
      | 5, {}               | 1 |
      | undefined, { n: 3 } | 3 |
      | root, null          | 1 |
      | root, () => 1       | 1 |

  Scenario Outline: incubateObject(root, <values>) warns, and gives null
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property bool none: false
        Component { id: comp; QtObject { } }
        function run() { none = comp.incubateObject(root, <values>, Qt.Synchronous) === null }
      }
      """
    When the method "run" of "root" is called
    Then the property "none" of "root" is true
    And the log has 1 warning matching "QML Component: createObject: value is not an object"
    And the log has 1 warning matching "."

    Examples:
      | values |
      | 5      |
      | true   |
      | "text" |
      | []     |

  Scenario Outline: The warning names the place of <component>
    Given the file "Kid.qml":
      """qml
      import QtQuick
      QtObject { }
      """
    And the file "Maker.qml":
      """qml
      import QtQuick
      Item {
        property Component declared: Component { QtObject { } }
        property Component around: QtObject { }
        property Component ofFile: Qt.createComponent("Kid.qml")
      }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Maker { id: maker }
        function run() { maker.<component>.createObject({}) }
      }
      """
    When the method "run" of "root" is called
    Then the log has 1 warning matching "<place>: QML Component: Unsuitable arguments passed"

    Examples:
      | component | place            |
      | declared  | Maker.qml:3:38   |
      | around    | Maker.qml:4:36   |
      | ofFile    | ^<Unknown File>  |
