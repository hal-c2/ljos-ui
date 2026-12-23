# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#property-aliases
#   https://doc.qt.io/qt-6/qml-font.html
#   https://doc.qt.io/qt-6/qml-geocoordinate.html
#   https://doc.qt.io/qt-6/qml-georectangle.html
#   https://doc.qt.io/qt-6/qml-geocircle.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: An alias of a member of a value property
  An alias can name one member of a property whose value has members, `label.font.family` or
  `image.sourceSize.width`, as it names a property of a group, `box.border.width`. Reading the
  alias reads that member; giving the alias a value changes that member and keeps the others.

  Background:
    Given the file "Pill.qml":
      """qml
      import QtQuick
      Item {
        property alias mono: label.font.family
        property alias px: label.font.pixelSize
        property alias bw: box.border.width
        property alias wide: picture.sourceSize.width
        Text { id: label; objectName: "label"; text: "x"; font.pixelSize: 11; font.italic: true }
        Rectangle { id: box; objectName: "box" }
        Image { id: picture; objectName: "picture" }
        function grow() { label.font.pixelSize = 30 }
        function shrink() { px = 17 }
      }
      """

  Rule: The alias reads and writes the member it names

    Scenario: What the alias is given is the member's value
      Given the QML:
        """qml
        import QtQuick
        Item {
          Pill { objectName: "pill"; px: 20; mono: "monospace"; bw: 3; wide: 64 }
        }
        """
      Then the property "px" of "pill" is 20
      And the property "mono" of "pill" is "monospace"
      And the property "bw" of "pill" is 3
      And the property "wide" of "pill" is 64
      And the property "font.pixelSize" of "label" is 20
      And the property "font.family" of "label" is "monospace"
      And the property "border.width" of "box" is 3
      And the property "sourceSize.width" of "picture" is 64

    Scenario: The other members keep their values
      Given the QML:
        """qml
        import QtQuick
        Item {
          Pill { objectName: "pill"; mono: "monospace" }
        }
        """
      Then the property "font.pixelSize" of "label" is 11
      And the property "font.italic" of "label" is true

    Scenario: A change of the member is seen through the alias
      Given the QML:
        """qml
        import QtQuick
        Item {
          Pill {
            objectName: "pill"
            property int heard: 0
            onPxChanged: heard = px
          }
        }
        """
      When the method "grow" of "pill" is called
      Then the property "px" of "pill" is 30
      And the property "heard" of "pill" is 30

    Scenario: A script that writes the alias writes the member
      Given the QML:
        """qml
        import QtQuick
        Item {
          Pill { objectName: "pill" }
        }
        """
      When the method "shrink" of "pill" is called
      Then the property "font.pixelSize" of "label" is 17
      And the property "font.italic" of "label" is true

    Scenario: A binding on the alias follows what it reads
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int size: 12
          Pill { objectName: "pill"; px: root.size * 2 }
        }
        """
      Then the property "font.pixelSize" of "label" is 24
      When the property "size" of "root" is set to 15
      Then the property "font.pixelSize" of "label" is 30

  Rule: Each member an alias binds keeps its own binding

    Scenario: Two aliases of one font are both bound
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int size: 12
          property string face: "serif"
          Pill { objectName: "pill"; px: root.size * 2; mono: root.face }
        }
        """
      When the property "size" of "root" is set to 15
      And the property "face" of "root" is set to "sans"
      Then the property "font.pixelSize" of "label" is 30
      And the property "font.family" of "label" is "sans"

    Scenario: A write through one alias ends its binding, not the other's
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int size: 12
          property string face: "serif"
          Pill { objectName: "pill"; px: root.size * 2; mono: root.face }
        }
        """
      When the method "shrink" of "pill" is called
      And the property "size" of "root" is set to 20
      And the property "face" of "root" is set to "sans"
      Then the property "font.pixelSize" of "label" is 17
      And the property "font.family" of "label" is "sans"

    Scenario: A binding a script gives an alias is the member's alone
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int size: 12
          Pill { objectName: "pill"; Component.onCompleted: px = Qt.binding(() => root.size * 2) }
        }
        """
      When the property "size" of "root" is set to 15
      Then the property "font.pixelSize" of "label" is 30
      And the property "font.italic" of "label" is true

    Scenario: A binding an object is created with is the member's alone
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int size: 12
          Component { id: pill; Pill {} }
          Component.onCompleted: pill.createObject(root, { px: Qt.binding(() => root.size * 2) })
        }
        """
      When the property "size" of "root" is set to 15
      Then the property "font.pixelSize" of "label" is 30
      And the property "font.italic" of "label" is true

  Rule: The value may be of a type a module brings

    Background:
      Given the file "Spot.qml":
        """qml
        import QtQuick
        import QtPositioning
        Item {
          id: me
          property geoCoordinate c: QtPositioning.coordinate(10, 20)
          property alias lat: me.c.latitude
          property alias lon: me.c.longitude
          property alias valid: me.c.isValid
          function text() { return [lat, lon, valid].join() }
          function tried(name, value) { try { me[name] = value; return "taken" } catch (e) { return String(e) } }
        }
        """

    Scenario: An alias reads and writes a member of a coordinate
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string is
          Spot { id: spot }
          Component.onCompleted: { is = spot.text(); spot.lat = 30; is += " " + spot.text() + " " + spot.c.latitude }
        }
        """
      Then the property "is" of "root" is "10,20,true 30,20,true 30"

    Scenario: Two aliases of one coordinate are both bound
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property real one: 1
          property real two: 2
          Spot { id: spot; lat: root.one; lon: root.two }
          property string is: spot.lat + "," + spot.lon
        }
        """
      Then the property "is" of "root" is "1,2"
      When the property "one" of "root" is set to 5
      And the property "two" of "root" is set to 6
      Then the property "is" of "root" is "5,6"

    Scenario: A script binds an alias of a coordinate's member
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property real by: 3
          Spot { id: spot; Component.onCompleted: lon = Qt.binding(() => root.by * 2) }
          property string is: spot.lat + "," + spot.lon
        }
        """
      When the property "by" of "root" is set to 4
      Then the property "is" of "root" is "10,8"

    Scenario: What the member does not take leaves it as it was
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string is
          property string kept
          Spot { id: spot; Component.onCompleted: { is = tried("lat", undefined); kept = spot.text() } }
        }
        """
      Then the property "is" of "root" is "Error: Cannot assign [undefined] to double"
      And the property "kept" of "root" is "10,20,true"

    Scenario: A binding that gives what the member does not take leaves it as it was
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var one: 1
          property real two: 2
          Spot { id: spot; lon: root.two; lat: root.one }
          property string is: spot.lat + "," + spot.lon
          Component.onCompleted: { one = undefined; two = 6 }
        }
        """
      Then the property "is" of "root" is "1,6"
      And the log has a warning matching "Unable to assign \[undefined\] to double"

    Scenario: An alias of a member that is only read is only read
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string is
          Spot { id: spot; Component.onCompleted: is = tried("valid", false) }
          property bool valid: spot.valid
        }
        """
      Then the property "is" of "root" is "TypeError: Cannot assign to read-only property \"valid\""
      And the property "valid" of "root" is true

    Scenario: Aliases of the members of shapes, which are coordinates too
      Given the QML:
        """qml
        import QtQuick
        import QtPositioning
        Item {
          id: me
          objectName: "root"
          property geoRectangle box: QtPositioning.rectangle(QtPositioning.coordinate(10, 20), 4, 2)
          property geoCircle ring: QtPositioning.circle(QtPositioning.coordinate(1, 2), 3)
          property alias wide: me.box.width
          property alias corner: me.box.topRight
          property alias radius: me.ring.radius
          property alias mid: me.ring.center
          property string is
          Component.onCompleted: {
            wide = 6; radius = 9; mid = QtPositioning.coordinate(7, 8)
            is = [box.width, corner.latitude, corner.longitude, ring.radius, ring.center.latitude].join()
            corner = QtPositioning.coordinate(12, 25)
            is += " " + [wide, box.topLeft.latitude, box.bottomRight.longitude].join()
          }
        }
        """
      Then the property "is" of "root" is "6,11,23,9,7 8,12,25"
