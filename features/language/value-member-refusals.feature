# Sources: https://doc.qt.io/qt-6/qml-font.html
#          https://doc.qt.io/qt-6/qml-point.html
#          https://doc.qt.io/qt-6/qml-rect.html
#          https://doc.qt.io/qt-6/qml-size.html
#          https://doc.qt.io/qt-6/qml-vector3d.html
#          https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
# Verified on Qt 6.12.1.

@language @qt-parity
Feature: What a member of a value does not take leaves it as it was
  As someone who binds one member of a font, a point or a rectangle
  I want a value it cannot hold to change nothing and to be told of
  So that a model that has no answer yet does not break what is shown

  Rule: A member that holds whole numbers takes a number and a text that is one

    Scenario Outline: A binding gives the pixel size of a font <given>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var v: 11
          property font f
          f.pixelSize: root.v
          property string is: "" + f.pixelSize
          function give() { v = <given> }
        }
        """
      Then the property "is" of "root" is "11"
      When the method "give" of "root" is called
      Then the property "is" of "root" is "11"
      And the log has a warning matching ":7:.*Unable to assign <what> to int"

      Examples:
        | given     | what          |
        | undefined | .undefined. |
        | null      | null          |
        | "x"       | QString       |
        | ""        | QString       |
        | {}        | QJSValue      |
        | [5]       | QJSValue      |
        | NaN       | double        |

    Scenario Outline: A state gives the pixel size of a font <given>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var v: 11
          property font f
          f.pixelSize: 30
          property string is: "" + f.pixelSize
          states: State {
            name: "on"
            PropertyChanges { root.f.pixelSize: root.v }
          }
          function give() { v = <given> }
        }
        """
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "11"
      When the method "give" of "root" is called
      Then the property "is" of "root" is "11"
      And the log has a warning matching ":11:.*Unable to assign <what> to int"

      Examples:
        | given     | what          |
        | undefined | .undefined. |
        | null      | null          |
        | "x"       | QString       |
        | {}        | QJSValue      |
        | NaN       | double        |

    Scenario Outline: The pixel size of a font takes <given> as <is>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var v: 11
          property font f
          f.pixelSize: root.v
          property font g
          property string is: [f.pixelSize, g.pixelSize].join()
          state: "on"
          states: State {
            name: "on"
            PropertyChanges { root.g.pixelSize: root.v }
          }
          function give() { v = <given> }
        }
        """
      When the method "give" of "root" is called
      Then the property "is" of "root" is "<is>,<is>"
      And the log has no warnings

      Examples:
        | given  | is |
        | 3.6    | 4  |
        | 2.5    | 3  |
        | "12"   | 12 |
        | "3.6"  | 4  |
        | true   | 1  |

    Scenario Outline: A font keeps the size it has when it is given <given>, which is none
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var v: 11
          property font f
          f.pixelSize: root.v
          property font g
          property string is: [f.pixelSize, g.pixelSize].join()
          state: "on"
          states: State {
            name: "on"
            PropertyChanges { root.g.pixelSize: root.v }
          }
        }
        """
      When the property "v" of "root" is set to 20
      And the property "v" of "root" is set to <given>
      Then the property "is" of "root" is "20,20"
      And the log has no warnings

      Examples:
        | given |
        | 0     |
        | -1    |
        | 0.4   |

    Scenario Outline: A font keeps the point size it has when it is given <given>, which is none
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var v: 11
          property font f
          f.pointSize: root.v
          property font g
          property string is: [f.pointSize, g.pointSize].join()
          state: "on"
          states: State {
            name: "on"
            PropertyChanges { root.g.pointSize: root.v }
          }
          function give() { v = <given> }
        }
        """
      When the property "v" of "root" is set to 20
      And the method "give" of "root" is called
      Then the property "is" of "root" is "20,20"

      Examples:
        | given |
        | 0     |
        | -1    |
        | NaN   |

  Rule: A member that holds a real number refuses undefined alone

    Scenario Outline: A binding gives <member> of a <type> nothing
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var v: 11
          property <type> value
          value.<member>: root.v
          property string is: "" + value.<member>
          function give() { v = undefined }
        }
        """
      Then the property "is" of "root" is "11"
      When the method "give" of "root" is called
      Then the property "is" of "root" is "11"
      And the log has a warning matching ":7:.*Unable to assign \[undefined\] to double"

      Examples:
        | type     | member        |
        | font     | letterSpacing |
        | point    | x             |
        | rect     | x             |
        | rect     | width         |
        | size     | width         |
        | vector3d | x             |

    Scenario Outline: A state gives <member> of a <type> nothing
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var v: 11
          property <type> value
          value.<member>: 30
          property string is: "" + value.<member>
          states: State {
            name: "on"
            PropertyChanges { root.value.<member>: root.v }
          }
          function give() { v = undefined }
        }
        """
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "11"
      When the method "give" of "root" is called
      Then the property "is" of "root" is "11"
      And the log has a warning matching ":11:.*Unable to assign \[undefined\] to double"

      Examples:
        | type     | member        |
        | font     | letterSpacing |
        | point    | x             |
        | rect     | x             |
        | size     | width         |
        | vector3d | x             |

    Scenario Outline: The member <member> of a <type> takes <given> as <is>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var v: 11
          property <type> value
          value.<member>: root.v
          property <type> other
          property string is: [value.<member>, other.<member>].join()
          state: "on"
          states: State {
            name: "on"
            PropertyChanges { root.other.<member>: root.v }
          }
          function give() { v = <given> }
        }
        """
      When the method "give" of "root" is called
      Then the property "is" of "root" is "<is>,<is>"
      And the log has no warnings

      Examples:
        | type     | member | given | is                 |
        | point    | x      | null  | 0                  |
        | point    | x      | "x"   | NaN                |
        | point    | x      | {}    | NaN                |
        | point    | x      | NaN   | NaN                |
        | point    | x      | 3.6   | 3.6                |
        | point    | x      | "12"  | 12                 |
        | point    | x      | [5]   | 5                  |
        | rect     | x      | null  | 0                  |
        | rect     | x      | "x"   | NaN                |
        | rect     | x      | {}    | NaN                |
        | rect     | x      | NaN   | NaN                |
        | rect     | x      | 3.6   | 3.6                |
        | size     | width  | null  | 0                  |
        | size     | width  | "x"   | NaN                |
        | size     | width  | {}    | NaN                |
        | size     | width  | NaN   | NaN                |
        | size     | width  | 3.6   | 3.6                |
        | vector3d | x      | null  | 0                  |
        | vector3d | x      | "x"   | NaN                |
        | vector3d | x      | {}    | NaN                |
        | vector3d | x      | NaN   | NaN                |
        | vector3d | x      | 3.6   | 3.5999999046325684 |

  Rule: A member of another type refuses what that type does

    Scenario Outline: A binding gives <member> of a font <given>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var v: <first>
          property font f
          f.<member>: root.v
          property string is: "" + f.<member>
          property string was
          function give() { was = is; v = <given> }
          property bool kept: was != "" && was == is
        }
        """
      When the method "give" of "root" is called
      Then the property "kept" of "root" is true
      And the log has a warning matching ":7:.*<why>"

      Examples:
        | member            | first               | given     | why                                                         |
        | bold              | true                | undefined | Unable to assign .undefined. to bool                      |
        | family            | "Mono"              | undefined | Unable to assign .undefined. to QString                   |
        | family            | "Mono"              | {}        | Unable to assign QJSValue to QString                        |
        | weight            | 700                 | "x"       | Unable to assign QString to int                             |
        | capitalization    | Font.AllUppercase   | "x"       | Unable to assign QString to QQuickFontEnums::Capitalization |
        | capitalization    | Font.AllUppercase   | null      | Unable to assign null to QQuickFontEnums::Capitalization    |
        | hintingPreference | Font.PreferNoHinting | {}       | Unable to assign QJSValue to QQuickFontEnums::HintingPreference |
        | pixelSize         | 11                  | give      | Unable to assign a function to a property of any type other than var |
        | bold              | true                | give      | Unable to assign a function to a property of any type other than var |

    Scenario Outline: A binding gives <member> of a font <given>, which is no map
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var v: ({ <first> })
          property font f
          f.<member>: root.v
          property string is: Object.entries(f.<member>).join()
          function give() { v = <given> }
        }
        """
      Then the property "is" of "root" is "<kept>"
      When the method "give" of "root" is called
      Then the property "is" of "root" is "<kept>"
      And the log has a warning matching ":7:.*Unable to assign <what>"

      Examples:
        | member       | first       | kept     | given     | what                                                |
        | features     | "liga": 0   | liga,0   | 5         | int to QVariantMap                                  |
        | features     | "liga": 0   | liga,0   | "x"       | QString to QVariantMap                              |
        | features     | "liga": 0   | liga,0   | true      | bool to QVariantMap                                 |
        | features     | "liga": 0   | liga,0   | null      | null to QVariantMap                                 |
        | features     | "liga": 0   | liga,0   | undefined | .undefined. to QVariantMap                        |
        | features     | "liga": 0   | liga,0   | give      | a function to a property of any type other than var |
        | variableAxes | "wght": 300 | wght,300 | 5         | int to QVariantMap                                  |
        | variableAxes | "wght": 300 | wght,300 | undefined | .undefined. to QVariantMap                        |
        | variableAxes | "wght": 300 | wght,300 | give      | a function to a property of any type other than var |

    Scenario Outline: A state gives <member> of a font <given>, which is no map
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var v: ({ <first> })
          property font f
          property string is: Object.entries(f.<member>).join()
          states: State {
            name: "on"
            PropertyChanges { root.f.<member>: root.v }
          }
          function give() { v = <given> }
        }
        """
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "<kept>"
      When the method "give" of "root" is called
      Then the property "is" of "root" is "<kept>"
      And the log has a warning matching ":10:.*Unable to assign <what> to QVariantMap"

      Examples:
        | member       | first       | kept     | given | what    |
        | features     | "liga": 0   | liga,0   | 5     | int     |
        | features     | "liga": 0   | liga,0   | null  | null    |
        | variableAxes | "wght": 300 | wght,300 | "x"   | QString |

    Scenario Outline: The member <member> of a font, which was <first>, takes <given> as <is>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property var v: <first>
          property font f
          f.<member>: root.v
          property font g
          property string is: [f.<member>, g.<member>].join()
          state: "on"
          states: State {
            name: "on"
            PropertyChanges { root.g.<member>: root.v }
          }
          function give() { v = <given> }
        }
        """
      When the method "give" of "root" is called
      Then the property "is" of "root" is "<is>,<is>"
      And the log has no warnings

      # Of a number no enum has, the bits the font has room for stay.
      Examples:
        | member            | first | given | is    |
        | capitalization    | 1     | 5     | 5     |
        | capitalization    | 1     | 9     | 1     |
        | capitalization    | 1     | 10    | 2     |
        | capitalization    | 1     | -1    | 7     |
        | hintingPreference | 1     | 5     | 1     |
        | hintingPreference | 1     | 10    | 2     |
        | hintingPreference | 1     | -1    | 3     |
        | bold              | false | "x"   | true  |
        | bold              | false | 5     | true  |
        | bold              | true  | null  | false |
        | bold              | true  | 0     | false |

  Rule: A script that writes an alias of a member is told with an error

    Scenario Outline: A script gives an alias of a pixel size <given>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string is
          Text { id: words; font.pixelSize: 11 }
          property alias size: words.font.pixelSize
          Component.onCompleted: {
            try { size = <given> } catch (e) { is = "" + e }
            is += "," + size
          }
        }
        """
      Then the property "is" of "root" is "<is>"

      Examples:
        | given     | is                                             |
        | undefined | Error: Cannot assign [undefined] to int,11     |
        | "x"       | Error: Cannot assign QString to int,11         |
        | {}        | Error: Cannot assign QJSValue to int,11        |
        | "3.6"     | ,4                                             |
        | 3.6       | ,3                                             |
        | NaN       | ,11                                            |
        | 0         | ,11                                            |

    Scenario Outline: A script gives an alias of <member> <given>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string is
          property <type> value
          value.<member>: <first>
          property alias part: root.value.<member>
          id: root
          Component.onCompleted: {
            const was = JSON.stringify(part)
            try { part = <given> } catch (e) { is = "" + e }
            is += "," + (was === JSON.stringify(part))
          }
        }
        """
      Then the property "is" of "root" is "Error: Cannot assign <what>,true"

      Examples:
        | type  | member       | first           | given    | what                           |
        | font  | features     | ({ "liga": 0 }) | 5        | int to QVariantMap             |
        | font  | variableAxes | ({ "wght": 9 }) | "x"      | QString to QVariantMap         |
        | font  | features     | ({ "liga": 0 }) | () => 1  | JavaScript function to QFont   |
        | font  | variableAxes | ({ "wght": 9 }) | () => 1  | JavaScript function to QFont   |
        | font  | pixelSize    | 11              | () => 1  | JavaScript function to QFont   |
        | font  | bold         | true            | () => 1  | JavaScript function to QFont   |
        | point | x            | 11              | () => 1  | JavaScript function to QPointF |

    Scenario: A script gives an alias of a whole value a function
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string is
          Text { id: words; font.pixelSize: 11 }
          property alias whole: words.font
          Component.onCompleted: {
            try { whole = () => 1 } catch (e) { is = "" + e }
            is += "," + whole.pixelSize
          }
        }
        """
      Then the property "is" of "root" is "Error: Cannot assign JavaScript function to QFont,11"

  Rule: A script that writes a member of a property's value is told of a function

    # What is thrown is a text on Qt and an Error on Ljós, which has a place.
    Scenario Outline: A script gives <member> of a <type> a function
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property <type> value
          value.<member>: <first>
          property string was
          property bool kept: was === JSON.stringify(value.<member>)
          property bool go
          onGoChanged: {
            was = JSON.stringify(value.<member>)
            value.<member> = () => 1
            was = "went on"
          }
        }
        """
      When the property "go" of "root" is set to true
      Then the property "kept" of "root" is true
      And the log has a warning matching ":12:.*Cannot assign JavaScript function to value-type property"

      Examples:
        | type  | member       | first           |
        | font  | pixelSize    | 11              |
        | font  | family       | "Mono"          |
        | font  | bold         | true            |
        | font  | features     | ({ "liga": 0 }) |
        | font  | variableAxes | ({ "wght": 9 }) |
        | point | x            | 11              |
        | color | r            | 0.5             |

    Scenario: A script gives a member of a grouped colour a function
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          objectName: "root"
          border.color: "red"
          property string is: "" + border.color
          property bool go
          onGoChanged: border.color.r = () => 1
        }
        """
      When the property "go" of "root" is set to true
      Then the property "is" of "root" is "#ff0000"
      And the log has a warning matching ":7:.*Cannot assign JavaScript function to value-type property"

    Scenario: A script file gives a member of a property of the file that imports it a function
      Given the file "names.js":
        """js
        function write() { face.pixelSize = () => 1 }
        """
      And the QML:
        """qml
        import QtQuick
        import "names.js" as Names
        Item {
          objectName: "root"
          property font face
          face.pixelSize: 11
          property int is: face.pixelSize
          property string said
          property bool go
          // What is thrown is a text on Qt and an Error on Ljós.
          onGoChanged: try { Names.write() } catch (e) { said = e.message ?? e }
        }
        """
      When the property "go" of "root" is set to true
      Then the property "said" of "root" is "Cannot assign JavaScript function to value-type property"
      And the property "is" of "root" is 11

    Scenario: A value of a script's own, and one in a var, make a number of a function
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string is
          property var held: Qt.point(1, 2)
          Component.onCompleted: {
            let own = Qt.point(1, 2)
            own.x = () => 1
            held.x = () => 1
            is = [own.x, held.x].join()
          }
        }
        """
      Then the property "is" of "root" is "NaN,NaN"
      And the log has no warnings
