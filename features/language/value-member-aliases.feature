# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#property-aliases
#   https://doc.qt.io/qt-6/qml-font.html
#   https://doc.qt.io/qt-6/qml-geocoordinate.html
#   https://doc.qt.io/qt-6/qml-georectangle.html
#   https://doc.qt.io/qt-6/qml-geocircle.html
# Verified on Qt 6.11.2 (qml6, offscreen), and what the bindings of single members keep on 6.12.1.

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

    Scenario: A member whose new binding fails stays what it was
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int size: 24
          property var nothing
          property string is
          Pill {
            id: pill
            Component.onCompleted: {
              px = Qt.binding(() => root.size); const all = [px]
              px = Qt.binding(() => root.nothing.x); all.push(px)
              px = 30; px = Qt.binding(() => root.nothing.x); all.push(px)
              root.is = all.join()
            }
          }
        }
        """
      Then the property "is" of "root" is "24,24,30"

    Scenario: What a binding gives as it is replaced is not the member's
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 1
          property var nothing
          property string is
          function size() {
            if (n !== 2) return 10
            pill.px = Qt.binding(() => root.n < 9 ? root.nothing.x : 30)
            return 50
          }
          Pill { id: pill; mono: "serif" + root.n; px: root.size() }
          Component.onCompleted: {
            const all = [pill.px]
            for (const to of [2, 3, 9]) { n = to; all.push(pill.px, pill.mono) }
            is = all.join()
          }
        }
        """
      Then the property "is" of "root" is "10,10,serif2,10,serif3,30,serif9"

    Scenario: A member another's binding gives a value keeps it
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 1
          property string is
          function size() {
            if (n !== 2) return 10
            pill.mono = "mono"
            return 50
          }
          Pill { id: pill; px: root.size(); mono: "serif" + root.n }
          Component.onCompleted: {
            const all = [pill.px, pill.mono]
            for (const to of [2, 3, 9]) { n = to; all.push(pill.px, pill.mono) }
            is = all.join()
          }
        }
        """
      Then the property "is" of "root" is "10,serif1,50,mono,10,mono,10,mono"
      And the log has no warnings

    Scenario: A member another's binding binds follows the new binding
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int n: 1
          property string is
          function size() {
            if (n !== 2) return 10
            pill.mono = Qt.binding(() => "mono" + root.n)
            return 50
          }
          Pill { id: pill; px: root.size(); mono: "serif" + root.n }
          Component.onCompleted: {
            const all = [pill.px, pill.mono]
            for (const to of [2, 3, 9]) { n = to; all.push(pill.px, pill.mono) }
            is = all.join()
          }
        }
        """
      Then the property "is" of "root" is "10,serif1,50,mono2,10,mono3,10,mono9"
      And the log has no warnings

    Scenario: A member whose binding fails only while the file loads is not told of
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          property var o
          Text { objectName: "text"; font.pixelSize: root.o.x; font.bold: true }
          Component.onCompleted: o = { x: 13 }
        }
        """
      Then the property "font.pixelSize" of "text" is 13
      And the property "font.bold" of "text" is true
      And the log has no warnings

  Rule: The other members keep their bindings while a member is written

    Background:
      Given the file "Tag.qml":
        """qml
        import QtQuick
        Item {
          id: tag
          property int size: 20
          property bool flag: true
          property var change: null
          property alias px: named.font.pixelSize
          property alias bold: named.font.bold
          readonly property string is: [px, bold].join()
          Text {
            id: named
            font.pixelSize: 10
            font.bold: tag.flag
            onFontChanged: { const f = tag.change; tag.change = null; if (f) f(named) }
          }
          states: State { name: "on"; PropertyChanges { named.font.italic: true } }
        }
        """

    Scenario: A member bound while a state is on keeps its binding, and so do the others
      Given the QML:
        """qml
        import QtQuick
        Tag {
          id: tag
          objectName: "tag"
          property string did
          Component.onCompleted: {
            state = "on"; px = Qt.binding(() => tag.size); const all = [is]
            size = 21; all.push(is)
            state = ""; px = 40; all.push(is)
            flag = false; all.push(is)
            size = 22; all.push(is)
            px = Qt.binding(() => tag.size); all.push(is)
            flag = true; all.push(is)
            did = all.join(" ")
          }
        }
        """
      Then the property "did" of "tag" is "20,true 21,true 40,true 40,false 40,false 22,false 22,true"

    Scenario Outline: What a handler of the change gives <what> stays
      Given the QML:
        """qml
        import QtQuick
        Tag {
          id: tag
          objectName: "tag"
          property string did
          Component.onCompleted: {
            change = named => { <given> }
            px = 30; const all = [is]
            size = 21; all.push(is)
            flag = false; all.push(is)
            did = all.join(" ")
          }
        }
        """
      Then the property "did" of "tag" is "<is>"

      Examples:
        | what                      | given                                                           | is                         |
        | the whole value           | named.font = Qt.font({ pixelSize: 50 })                         | 50,false 50,false 50,false |
        | the whole value to follow | named.font = Qt.binding(() => Qt.font({ pixelSize: tag.size })) | 20,false 21,false 21,false |
        | the member to follow      | tag.px = Qt.binding(() => tag.size)                             | 20,true 21,true 21,false   |
        | another member to follow  | tag.bold = Qt.binding(() => !tag.flag)                          | 30,false 30,false 30,true  |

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

  Rule: A member bound while a Binding holds the whole value stays when it lets go

    # What was given over the Binding's value takes the place of all that was under it, the
    # bindings of the members it did not give among them.

    Background:
      Given the file "Held.qml":
        """qml
        import QtQuick
        Item {
          id: held
          property int own: 10
          property int given: 30
          property bool slant: true
          property bool low: false
          property bool high: false
          property alias px: label.font.pixelSize
          property alias bold: label.font.bold
          property alias italic: label.font.italic
          readonly property string is: [px, bold, italic].join()
          Text { id: label; font.pixelSize: held.own }
          Binding { target: label; property: "font"; value: Qt.font({ pixelSize: 50 }); when: held.low }
          Binding { target: label; property: "font"; value: Qt.font({ pixelSize: 60 }); when: held.high }
        }
        """

    Scenario Outline: <what>
      Given the QML:
        """qml
        import QtQuick
        Held {
          id: held
          objectName: "held"
          property string did
          Component.onCompleted: {
            <held>; const all = [is]
            <let go> = false; all.push(is)
            own = 11; all.push(is)
            given = 31; all.push(is)
            bold = true; all.push(is)
            given = 32; slant = false; all.push(is)
            px = Qt.binding(() => held.own); all.push(is)
            own = 12; slant = true; all.push(is)
            px = 7; own = 13; all.push(is)
            did = all.join(" ")
          }
        }
        """
      Then the property "did" of "held" is "<did>"

      Examples:
        | what                                 | held                                                                                              | let go | did                                                                                                                              |
        | The member the object binds too      | low = true; px = Qt.binding(() => held.given)                                                     | low    | 30,false,false 30,false,false 30,false,false 31,false,false 31,true,false 32,true,false 11,true,false 12,true,false 7,true,false |
        | Another member than the object binds | low = true; italic = Qt.binding(() => held.slant)                                                 | low    | 50,false,true 50,false,true 50,false,true 50,false,true 50,true,true 50,true,false 11,true,false 12,true,true 7,true,true        |
        | The same member over two Bindings    | low = true; px = Qt.binding(() => held.given); high = true; px = Qt.binding(() => held.given + 5) | high   | 35,false,false 35,false,false 35,false,false 36,false,false 36,true,false 37,true,false 11,true,false 12,true,false 7,true,false |
        | Another member over two Bindings     | low = true; px = Qt.binding(() => held.given); high = true; italic = Qt.binding(() => held.slant) | high   | 60,false,true 60,false,true 60,false,true 60,false,true 60,true,true 60,true,false 11,true,false 12,true,true 7,true,true        |
