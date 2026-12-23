# Sources:
#   https://doc.qt.io/qt-6/qml-geocoordinate.html
#   https://doc.qt.io/qt-6/qml-qtpositioning-qtpositioning.html
# Verified on Qt 6.11.2 (qml6, offscreen), and members given one by one on 6.12.1.

@qt-parity
Feature: A coordinate on the Earth
  A `geoCoordinate` is a latitude and a longitude in degrees and an
  altitude in metres. It is valid when the latitude is within ±90 and the
  longitude within ±180; the altitude may be left out, and is then NaN.
  Distances are along a great circle of a sphere the Earth's size, and the
  altitude plays no part in them. As text it is degrees, minutes and
  seconds with the hemisphere.

  Scenario: A coordinate made by QtPositioning.coordinate
    Given the QML:
      """qml
      import QtQuick
      import QtPositioning
      Item {
        objectName: "root"
        property var c: QtPositioning.coordinate(64.1466, -21.9426, 10)
        property real latitude: c.latitude
        property real longitude: c.longitude
        property real altitude: c.altitude
        property bool valid: c.isValid
        property string text: c.toString()
        property string json: JSON.stringify(c)
        property bool flat: isNaN(QtPositioning.coordinate(1, 2).altitude)
      }
      """
    Then the property "latitude" of "root" is 64.1466
    And the property "longitude" of "root" is -21.9426
    And the property "altitude" of "root" is 10
    And the property "valid" of "root" is true
    And the property "text" of "root" is "64° 8' 47.8\" N, 21° 56' 33.4\" W, 10m"
    And the property "json" of "root" is "{\"latitude\":64.1466,\"longitude\":-21.9426,\"altitude\":10,\"isValid\":true}"
    And the property "flat" of "root" is true

  Scenario: A coordinate property starts invalid
    Given the QML:
      """qml
      import QtQuick
      import QtPositioning
      Item {
        objectName: "root"
        property geoCoordinate none
        property bool valid: none.isValid
        property bool unknown: isNaN(none.latitude) && isNaN(none.longitude) && isNaN(none.altitude)
        property string text: none.toString()
        property bool tooFar: QtPositioning.coordinate(91, 0).isValid
          || QtPositioning.coordinate(0, 181).isValid
        property bool edge: QtPositioning.coordinate(-90, 180).isValid
      }
      """
    Then the property "valid" of "root" is false
    And the property "unknown" of "root" is true
    And the property "text" of "root" is ""
    And the property "tooFar" of "root" is false
    And the property "edge" of "root" is true

  Scenario: Coordinates with the same parts are the same
    Given the QML:
      """qml
      import QtQuick
      import QtPositioning
      Item {
        objectName: "root"
        property bool same: QtPositioning.coordinate(1, 2) === QtPositioning.coordinate(1, 2)
        property bool higher: QtPositioning.coordinate(1, 2) === QtPositioning.coordinate(1, 2, 3)
        property bool unset: QtPositioning.coordinate() === QtPositioning.coordinate()
      }
      """
    Then the property "same" of "root" is true
    And the property "higher" of "root" is false
    And the property "unset" of "root" is true

  Scenario: A coordinate's parts are written one at a time
    Given the QML:
      """qml
      import QtQuick
      import QtPositioning
      Item {
        objectName: "root"
        property geoCoordinate c: QtPositioning.coordinate(10, 20)
        property real latitude: c.latitude
        function move() { c.latitude = 30; c.altitude = 5 }
      }
      """
    When the method "move" of "root" is called
    Then the property "latitude" of "root" is 30
    And the property "c" of "root" is {"latitude": 30, "longitude": 20, "altitude": 5, "isValid": true}

  Scenario: Text rounds the seconds and shows the altitude as it is
    Given the QML:
      """qml
      import QtQuick
      import QtPositioning
      Item {
        objectName: "root"
        property string pole: QtPositioning.coordinate(89.99999, 0).toString()
        property string equator: QtPositioning.coordinate(0, 0, 1.5).toString()
        property string below: QtPositioning.coordinate(-33.5, 151.25, -3).toString()
      }
      """
    Then the property "pole" of "root" is "90° 0' 0.0\" N, 0° 0' 0.0\""
    And the property "equator" of "root" is "0° 0' 0.0\", 0° 0' 0.0\", 1.5m"
    And the property "below" of "root" is "33° 30' 0.0\" S, 151° 15' 0.0\" E, -3m"

  Rule: Distances and bearings are along a great circle

    Scenario: The distance and the azimuth to another coordinate
      Given the QML:
        """qml
        import QtQuick
        import QtPositioning
        Item {
          objectName: "root"
          property var origin: QtPositioning.coordinate(0, 0)
          property real degree: origin.distanceTo(QtPositioning.coordinate(0, 1))
          property real across: QtPositioning.coordinate(64.1466, -21.9426)
            .distanceTo(QtPositioning.coordinate(51.5074, -0.1278))
          property real half: origin.distanceTo(QtPositioning.coordinate(0, 180))
          property real high: QtPositioning.coordinate(0, 0, 1000).distanceTo(QtPositioning.coordinate(0, 1))
          property var bearings: [origin.azimuthTo(QtPositioning.coordinate(0, 1)),
            origin.azimuthTo(QtPositioning.coordinate(1, 0)),
            origin.azimuthTo(QtPositioning.coordinate(0, -1)),
            origin.azimuthTo(origin)]
          property real toNowhere: origin.distanceTo(QtPositioning.coordinate())
        }
        """
      Then the property "degree" of "root" is within 0.001 of 111195.0523
      And the property "across" of "root" is within 0.001 of 1889740.4543
      And the property "half" of "root" is within 0.001 of 20015109.4155
      And the property "high" of "root" is within 0.001 of 111195.0523
      And the property "bearings" of "root" is [90, 0, 270, 0]
      And the property "toNowhere" of "root" is 0

    Scenario: The coordinate a distance away in a direction
      Given the QML:
        """qml
        import QtQuick
        import QtPositioning
        Item {
          objectName: "root"
          property var there: QtPositioning.coordinate(0, 0, 5).atDistanceAndAzimuth(1000, 45)
          property string text: there.toString()
          property real back: there.distanceTo(QtPositioning.coordinate(0, 0))
          property bool fromNowhere: QtPositioning.coordinate().atDistanceAndAzimuth(1000, 45).isValid
        }
        """
      Then the property "text" of "root" is "0° 0' 22.9\" N, 0° 0' 22.9\" E, 5m"
      And the property "back" of "root" is within 0.001 of 1000
      And the property "fromNowhere" of "root" is false

  Rule: QtPositioning turns coordinates into Web Mercator and back

    Scenario: To Mercator and back
      Given the QML:
        """qml
        import QtQuick
        import QtPositioning
        Item {
          objectName: "root"
          property var m: QtPositioning.coordToMercator(QtPositioning.coordinate(45, 90))
          property real mx: m.x
          property real my: m.y
          property var c: QtPositioning.mercatorToCoord(Qt.point(0.25, 0.4))
          property real latitude: c.latitude
          property real longitude: c.longitude
          property real altitude: c.altitude
        }
        """
      Then the property "mx" of "root" is 0.75
      And the property "my" of "root" is within 0.0000001 of 0.3597250
      And the property "latitude" of "root" is within 0.0000001 of 33.8412203
      And the property "longitude" of "root" is -90
      And the property "altitude" of "root" is 0

  Scenario: The members of a coordinate are given one by one
    Given the file "Place.qml":
      """qml
      import QtQuick
      import QtPositioning
      Item {
        property real north: 3
        property geoCoordinate c
        c.altitude: north
      }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property real by: 3
        Place { id: place; c.latitude: 5; c.longitude: root.by; north: root.by * 2 }
        property string is: [place.c.latitude, place.c.longitude, place.c.altitude].join()
      }
      """
    Then the property "is" of "root" is "5,3,6"
    When the property "by" of "root" is set to 4
    Then the property "is" of "root" is "5,4,8"

  Scenario: A member bound to nothing stays as it is, and the others go on
    Given the QML:
      """qml
      import QtQuick
      import QtPositioning
      Item {
        id: root
        objectName: "root"
        property var none
        property real by: 5
        property geoCoordinate c
        c.latitude: none
        c.longitude: by
        property string is: [isNaN(c.latitude), c.longitude].join()
      }
      """
    When the property "by" of "root" is set to 6
    Then the property "is" of "root" is "true,6"
    And the log has a warning matching ":9:.*Unable to assign \[undefined\] to double"

  Scenario: A member bound to nothing only while the file loads is not told of
    Given the QML:
      """qml
      import QtQuick
      import QtPositioning
      Item {
        id: root
        objectName: "root"
        property var north
        property real east: 1
        property geoCoordinate c
        c.latitude: root.north
        c.longitude: root.east
        property string is: [c.latitude, c.longitude].join()
        Component.onCompleted: { east = 2; east = 3; north = 5 }
      }
      """
    Then the property "is" of "root" is "5,3"
    And the log has no warnings

  Scenario Outline: <what> of a coordinate is refused
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property string is
        Component.onCompleted: {
          const text = 'import QtQuick; import QtPositioning; Item { property geoCoordinate c; <given> }'
          try {
            Qt.createQmlObject(text, root)
            is = "made"
          } catch (e) {
            const said = e.qmlErrors[0].message
            is = said.match(/<why>/)?.[0] ?? said
          }
        }
      }
      """
    Then the property "is" of "root" is "<why>"

    Examples:
      | what                       | given                                  | why                     |
      | A member it does not have  | c.nope: 1                              | non-existent property   |
      | A member that is only read | c.isValid: true                        | is a read-only property |
      | An animation of such a one | NumberAnimation on c.isValid { to: 1 } | is a read-only property |
      | Text for a number          | c.latitude: "x"                        | number expected         |

  # Qt does not load the file. Ljós makes a file's object without what a value cannot be given and
  # says so, for a coordinate as for a font.
  @qt-diverges
  Scenario Outline: A file that gives <what> loads without it
    Given the file "Place.qml":
      """qml
      import QtQuick
      import QtPositioning
      Item {
        property geoCoordinate c
        c.latitude: 5
        <given>
        property string is: [c.latitude, c.isValid].join()
      }
      """
    And the QML:
      """qml
      import QtQuick
      Loader { objectName: "loader"; property string is: item?.is ?? ""; source: "Place.qml" }
      """
    Then the property "is" of "loader" is "5,false"
    And the log has a warning matching "Place\.qml:6:.*.isValid. is a read-only property"

    Examples:
      | what                          | given                                  |
      | a member that is only read    | c.isValid: true                        |
      | an animation of such a member | NumberAnimation on c.isValid { to: 1 } |

  Scenario: A state gives members of a coordinate and takes them back
    Given the QML:
      """qml
      import QtQuick
      import QtPositioning
      Item {
        id: root
        objectName: "root"
        property real by: 3
        property geoCoordinate c: QtPositioning.coordinate(1, 2)
        property string is: [c.latitude, c.longitude].join()
        states: State {
          name: "away"
          PropertyChanges { root.c.latitude: root.by; root.c.longitude: 40 }
        }
      }
      """
    When the property "state" of "root" is set to "away"
    Then the property "is" of "root" is "3,40"
    When the property "by" of "root" is set to 6
    Then the property "is" of "root" is "6,40"
    When the property "state" of "root" is set to ""
    Then the property "is" of "root" is "1,2"

  Scenario: What a state gives a member that does not take it leaves the member as it was
    Given the QML:
      """qml
      import QtQuick
      import QtPositioning
      Item {
        id: root
        objectName: "root"
        property var north: 3
        property real east: 4
        property geoCoordinate c: QtPositioning.coordinate(1, 2)
        property string is: [c.latitude, c.longitude].join()
        states: State {
          name: "away"
          PropertyChanges { root.c.latitude: root.north; root.c.longitude: root.east }
        }
        function lose() { north = undefined }
      }
      """
    When the property "state" of "root" is set to "away"
    And the method "lose" of "root" is called
    Then the property "is" of "root" is "3,4"
    And the log has a warning matching ":12:.*Unable to assign \[undefined\] to double"
    When the property "east" of "root" is set to 6
    Then the property "is" of "root" is "3,6"
    When the property "north" of "root" is set to 7
    Then the property "is" of "root" is "7,6"
    When the property "state" of "root" is set to ""
    Then the property "is" of "root" is "1,2"

  Scenario: A state that is on as the file loads tells only of what stays refused
    Given the QML:
      """qml
      import QtQuick
      import QtPositioning
      Item {
        id: root
        objectName: "root"
        property var north
        property real east: 1
        property geoCoordinate c
        property string is: [c.latitude, c.longitude].join()
        state: "away"
        states: State {
          name: "away"
          PropertyChanges { root.c.latitude: root.north; root.c.longitude: root.east }
        }
        Component.onCompleted: { east = 2; east = 3; north = 5 }
      }
      """
    Then the property "is" of "root" is "5,3"
    And the log has no warnings

  Scenario: An explicit change that gives a member what it does not take says nothing
    Given the QML:
      """qml
      import QtQuick
      import QtPositioning
      Item {
        id: root
        objectName: "root"
        property var north
        property geoCoordinate c: QtPositioning.coordinate(1, 2)
        property string is: [c.latitude, c.longitude].join()
        states: State {
          name: "away"
          PropertyChanges { explicit: true; root.c.latitude: root.north; root.c.longitude: 5 }
        }
      }
      """
    When the property "state" of "root" is set to "away"
    Then the property "is" of "root" is "1,5"
    And the log has no warnings

  Scenario: An animation runs on a member of a coordinate
    Given the QML:
      """qml
      import QtQuick
      import QtPositioning
      Item {
        objectName: "root"
        property geoCoordinate c: QtPositioning.coordinate(1, 2)
        NumberAnimation on c.latitude { from: 1; to: 5; duration: 100 }
        property real is: c.latitude
      }
      """
    When 500 milliseconds pass
    Then the property "is" of "root" is 5

  Scenario: An object is created with members of a coordinate
    Given the file "Place.qml":
      """qml
      import QtQuick
      import QtPositioning
      Item { property geoCoordinate c }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property string is
        Component { id: place; Place {} }
        Component.onCompleted: {
          const made = place.createObject(root, { "c.latitude": 5, "c.longitude": 6 })
          is = [made.c.latitude, made.c.longitude, place.createObject(root, { "c.latitude": undefined })].join()
        }
      }
      """
    Then the property "is" of "root" is "5,6,"
    And the log has a warning matching "Could not set initial property c.latitude"
