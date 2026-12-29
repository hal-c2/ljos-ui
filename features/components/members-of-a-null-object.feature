# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#grouped-properties
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#createObject-method
#   https://doc.qt.io/qt-6/qml-qtquick-loader.html#status-prop
# Verified on Qt 6.11.2 and Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: Members given through a property that holds no object
  A file that gives a member through a property (`contentItem.z: 2`) gives
  it to the object the property holds. Where the property holds none when
  the file is applied there is nothing to give it to, and what the file was
  to make is refused: the error names the property and is at its name.

  Background:
    Given the file "Panel.qml":
      """qml
      import QtQuick
      Item {
        id: p
        property Item sub
        property QtObject obj
        property Item given: Item { objectName: "given" }
        property alias other: p.sub
      }
      """
    And the file "Outer.qml":
      """qml
      import QtQuick
      Item { property Panel mid: Panel { objectName: "mid" } }
      """
    And the file "Inner.qml":
      """qml
      import QtQuick
      Panel { sub.x: 5 }
      """

  Rule: A file that does so is not made

    Scenario Outline: <case> is refused at <place>
      Given the file "Case.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        <case>
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          Loader { objectName: "loader"; source: "Case.qml" }
        }
        """
      When 50 milliseconds pass
      Then the property "status" of "loader" is 3
      And the property "item" of "loader" is null
      And the log has 1 warnings matching "Cannot set properties on"
      And the log has a warning matching "<place>: Cannot set properties on <name> as it is null$"

      Examples: Controls that make no such item
        | case                                                       | place         | name        |
        | Slider { contentItem.z: 2 }                                | Case.qml:3:18 | contentItem |
        | Container { contentItem.z: 2 }                             | Case.qml:3:21 | contentItem |
        | ListView { ScrollBar.vertical.policy: ScrollBar.AlwaysOn } | Case.qml:3:30 | vertical    |

      Examples: A property a file declares
        | case                           | place         | name  |
        | Panel { sub.x: 5 }             | Case.qml:3:17 | sub   |
        | Panel { sub { x: 5; y: 6 } }   | Case.qml:3:17 | sub   |
        | Panel { obj.objectName: "o" }  | Case.qml:3:17 | obj   |
        | Panel { other.x: 5 }           | Case.qml:3:17 | other |
        | Outer { mid.sub.x: 5 }         | Case.qml:3:21 | sub   |
        | Outer { mid { sub { x: 5 } } } | Case.qml:3:23 | sub   |

      Examples: Whatever the member is given
        | case                                         | place         | name |
        | Panel { sub.x: width + 1 }                   | Case.qml:3:17 | sub  |
        | Panel { sub.onXChanged: width = 1 }          | Case.qml:3:17 | sub  |
        | Panel { sub.data: [ Item {} ] }              | Case.qml:3:17 | sub  |
        | Panel { sub.anchors.margins: 5 }             | Case.qml:3:17 | sub  |
        | Panel { NumberAnimation on sub.x { to: 5 } } | Case.qml:3:36 | sub  |

      Examples: In another file
        | case               | place          | name |
        | Inner { }          | Inner.qml:2:15 | sub  |
        | Item { Inner { } } | Inner.qml:2:15 | sub  |

    # A build that has only Ljós's own table of types makes the object to find this out, as that
    # table may lack a name Qt has; with Qt's table the file is refused as it is read (below).
    @no-qt-table
    Scenario: A member through a Label's contentItem names no property
      A Label has no contentItem, which is another error than a contentItem
      that is null.
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property bool made: false
          function make() {
            try {
              Qt.createQmlObject("import QtQuick.Controls.Basic\nLabel { contentItem.z: 2 }", this)
              made = true
            } catch (e) { console.warn(e.qmlErrors[0].message) }
          }
        }
        """
      When the method "make" of "root" is called
      Then the property "made" of "root" is false
      And the log has a warning matching "Cannot assign to non-existent property .contentItem.$"

    # The compiler says it in its own words, with the whole path; Qt's are `Cannot assign to
    # non-existent property "contentItem"`.
    @qt-table @qt-diverges
    Scenario: A member through a Label's contentItem names no property to Qt's table
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property bool made: false
          function make() {
            try {
              Qt.createQmlObject("import QtQuick.Controls.Basic\nLabel { contentItem.z: 2 }", this)
              made = true
            } catch (e) { console.warn(e.qmlErrors[0].message) }
          }
        }
        """
      When the method "make" of "root" is called
      Then the property "made" of "root" is false
      And the log has a warning matching "`contentItem.z`: `Label` has no property `contentItem`$"

  Rule: Whoever asked for the object is told

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property string said
          Component { id: comp; Panel { objectName: "made"; sub.x: 5 } }
          Item { id: any }
          function create(given) {
            const made = comp.createObject(root, given ? { sub: any } : {})
            said = [made, comp.status, comp.errorString().replace(/^.*\//, "").trim()].join(" | ")
          }
          function incubate() {
            const made = comp.incubateObject(root, {}, Qt.Synchronous)
            said = [made.status, made.object, comp.status, comp.errorString()].join(" | ")
          }
          function text() {
            try { Qt.createQmlObject("import QtQuick; Panel { sub.x: 5 }", root); said = "made" }
            catch (e) { said = [e.qmlErrors.length, e.qmlErrors[0].columnNumber, e.qmlErrors[0].message].join(" | ") }
          }
        }
        """

    Scenario Outline: createObject gives null and leaves the Component in error
      When the method "create" of "root" is called with <given>
      Then the property "said" of "root" is " | 3 | Scenario.qml:6:61: Cannot set properties on sub as it is null"
      And the object "made" does not exist

      Examples: What a script gives comes after what the file gives
        | given |
        | false |
        | true  |

    Scenario: incubateObject's Incubator is in error
      When the method "incubate" of "root" is called
      Then the property "said" of "root" is "3 |  | 1 | "
      And the object "made" does not exist
      And the log has no warnings

    Scenario: Qt.createQmlObject throws
      When the method "text" of "root" is called
      Then the property "said" of "root" is "1 | 25 | Cannot set properties on sub as it is null"

  Rule: A view has no item for such a delegate

    Scenario Outline: A <view> tells of each row
      Given the QML:
        """qml
        import QtQuick
        Item {
          <view> {
            objectName: "view"
            width: 50; height: 50
            model: 2
            delegate: Panel { objectName: "row"; height: 10; sub.x: 5 }
          }
        }
        """
      When 100 milliseconds pass
      Then the property "count" of "view" is 2
      And the object "row" does not exist
      And the log has an info matching "Scenario\.qml:7:23: QML Component: Cannot create delegate$"
      And the log has a warning matching "Scenario\.qml:7:62: Cannot set properties on sub as it is null$"

      Examples:
        | view     |
        | Repeater |
        | ListView |

  Rule: A property that holds an object by then takes the member

    Scenario Outline: <case> is made
      Given the file "Full.qml":
        """qml
        import QtQuick
        Item {
          id: f
          property bool on: true
          property Item own: Item { }
          property Item named: itm
          property Item bound: on ? itm : null
          Item { id: itm }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          Full { id: full; objectName: "full"; <case> }
          property real got: full.<through>.x
          objectName: "root"
        }
        """
      Then the property "got" of "root" is 5
      And the log has no warnings

      Examples:
        | case         | through |
        | own.x: 5     | own     |
        | own { x: 5 } | own     |
        | named.x: 5   | named   |
        | bound.x: 5   | bound   |

  Rule: A reload

    @ljos-only
    Scenario: An edit that gives a member through a null property keeps what runs
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int taps: 0
          Panel { objectName: "panel"; width: 10 }
        }
        """
      When the property "taps" of "root" is set to 3
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int taps: 0
          Panel { objectName: "panel"; width: 20; sub.x: 5 }
        }
        """
      And a reload happens
      Then the reload error is in "Scenario.qml" at line 5
      And the reload error matches "^Cannot set properties on sub as it is null$"
      And the property "taps" of "root" is 3
      And the property "width" of "panel" is 10

    @ljos-only
    Scenario: An edit that adds an animation of a member of a null property keeps what runs
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int taps: 0
          Panel { objectName: "panel"; width: 10 }
        }
        """
      When the property "taps" of "root" is set to 3
      And the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int taps: 0
          Panel { objectName: "panel"; width: 10; NumberAnimation on sub.x { to: 5 } }
        }
        """
      And a reload happens
      Then the reload error is in "Scenario.qml" at line 5
      And the reload error matches "^Cannot set properties on sub as it is null$"
      And the property "taps" of "root" is 3
