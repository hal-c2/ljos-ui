# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick3d-loader3d.html
#   https://doc.qt.io/qt-6/qml-qtquick-loader.html
# Not yet verified on Qt: QtQuick3D is not installed beside qml6 on the
# reference machine. The expectations come from the documentation; each
# Rule is tagged as checked against Qt once qml6 has checked it.

Feature: Loader3D
  A Loader3D is a node that makes one node, from a component or from the
  QML file named by its source, when it is active, and lets it go when it
  is not. It says how the load went in status (Null, Ready, Loading or
  Error), gives the node it made as item, and tells when one is loaded.
  The node it made is its child: it moves with the Loader3D. Given
  asynchronous, it makes the node in the background and is Loading until
  the node is ready.

  # An orthographic camera draws one unit a pixel. The cube is red, 20
  # units across, at the middle of the view.
  Background:
    Given the file "Cube.qml":
      """qml
      import QtQuick
      import QtQuick3D
      Model {
        objectName: "cube"; source: "#Cube"
        property color tint: "red"
        scale: Qt.vector3d(0.2, 0.2, 0.2)
        materials: DefaultMaterial { lighting: DefaultMaterial.NoLighting; diffuseColor: tint }
      }
      """
    And the QML:
      """qml
      import QtQuick
      import QtQuick3D
      View3D {
        id: view; objectName: "view"; width: 100; height: 100
        property string log: ""
        property bool on: true
        property bool slow: false
        property string file: ""
        readonly property string made: loader.item ? loader.item.objectName : "none"
        function load(url, props) { fromFile.setSource(url, props) }
        environment: SceneEnvironment { clearColor: "black"; backgroundMode: SceneEnvironment.Color }
        OrthographicCamera { z: 300 }
        Component { id: green; Model {
          objectName: "made"; source: "#Cube"; scale: Qt.vector3d(0.2, 0.2, 0.2)
          materials: DefaultMaterial { lighting: DefaultMaterial.NoLighting; diffuseColor: "lime" } } }
        Loader3D {
          id: loader; objectName: "loader"
          active: view.on; asynchronous: view.slow; sourceComponent: green
          onStatusChanged: view.log += "s" + status
          onLoaded: view.log += "L"
        }
        Loader3D { id: fromFile; objectName: "fromFile"; source: view.file }
      }
      """

  Rule: It makes its node from a component

    Scenario: The node is made, drawn, and is its item
      Then the property "status" of "loader" is 1
      And the object "made" exists
      And the property "made" of "view" is "made"
      And the pixel at 50, 50 of the window is within 2 of "#00ff00"

    Scenario: Moving the Loader3D moves its node
      When the property "x" of "loader" is set to 30
      Then the pixel at 50, 50 of the window is within 2 of "#000000"
      And the pixel at 80, 50 of the window is within 2 of "#00ff00"

  Rule: It makes its node only while it is active

    Scenario: Switching it off lets the node go
      When the property "on" of "view" is set to false
      Then the object "made" does not exist
      And the property "status" of "loader" is 0
      And the property "item" of "loader" is null
      And the pixel at 50, 50 of the window is within 2 of "#000000"

    Scenario: Switching it on again makes the node again
      When the property "on" of "view" is set to false
      And the property "on" of "view" is set to true
      Then the object "made" exists
      And the pixel at 50, 50 of the window is within 2 of "#00ff00"

  Rule: It makes its node from a file

    Scenario: A source names the file the node is made from
      When the property "on" of "view" is set to false
      And the property "file" of "view" is set to "Cube.qml"
      Then the object "cube" exists
      And the property "status" of "fromFile" is 1
      And the pixel at 50, 50 of the window is within 2 of "#ff0000"

    Scenario: A file that is not there is an error
      When the property "file" of "view" is set to "Missing.qml"
      Then the property "status" of "fromFile" is 3
      And the property "item" of "fromFile" is null

    Scenario: setSource gives the node its first properties
      When the property "on" of "view" is set to false
      And the method "load" of "view" is called with "Cube.qml", {"tint": "blue", "x": -30}
      Then the property "tint" of "cube" is "#0000ff"
      And the pixel at 20, 50 of the window is within 2 of "#0000ff"
      And the pixel at 50, 50 of the window is within 2 of "#000000"

  Rule: It tells when its node is loaded

    Scenario: Each load says Ready, then loaded
      When the property "on" of "view" is set to false
      And the property "on" of "view" is set to true
      Then the property "log" of "view" is "s1Ls0s1L"

  Rule: Asynchronous, it makes its node in the background

    Scenario: It is Loading until the node is made, then Ready
      When the property "on" of "view" is set to false
      And the property "slow" of "view" is set to true
      And the property "log" of "view" is set to ""
      And the property "on" of "view" is set to true
      Then the property "log" of "view" is "s2s1L"
      And the object "made" exists
      And the pixel at 50, 50 of the window is within 2 of "#00ff00"
