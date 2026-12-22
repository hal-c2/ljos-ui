# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-pinchhandler.html
#   https://doc.qt.io/qt-6/qtquick-input-handlers.html
# Verified on Qt 6.11.2 (qml6, offscreen); the three scenarios with an axis
# turned off after a pinch on Qt 6.12.1 (qml6, offscreen).

@qt-parity @api-QtQuick.PinchHandler.persistentScale @api-QtQuick.PinchHandler.persistentRotation
Feature: Two fingers on a PinchHandler
  A PinchHandler takes two fingers once one of them has gone the drag
  threshold. It scales and turns its target from there, and what the first
  finger pressed is cancelled.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        width: 300; height: 300
        property string log: ""
        MouseArea {
          anchors.fill: parent
          onPressed: parent.log += "P "
          onCanceled: parent.log += "C "
        }
        Rectangle {
          objectName: "box"
          x: 50; y: 50; width: 200; height: 200
          PinchHandler { objectName: "pinch" }
        }
      }
      """

  Scenario: Spreading two fingers scales from where the pinch took over
    When the user pinches at 150, 150 from 100 to 300 pixels apart
    Then the property "scale" of "box" is within 0.01 of 2.419
    And the property "persistentScale" of "pinch" is within 0.01 of 2.419
    And the property "active" of "pinch" is false

  Scenario: Turning two fingers rotates clockwise from where the pinch took over
    When the user turns two fingers 100 pixels apart at 150, 150 by 90 degrees
    Then the property "rotation" of "box" is within 0.5 of 75
    And the property "persistentRotation" of "pinch" is within 0.5 of 75

  Scenario: The pinch cancels what the first finger pressed
    When the user pinches at 150, 150 from 100 to 300 pixels apart
    Then the property "log" of "root" is "P C "

  @api-QtQuick.PinchHandler.persistentTranslation @api-QtQuick.PinchHandler.xAxis
  Scenario: An axis turned off keeps what its pinches moved, whatever its limits
    When the user's fingers go through these positions:
      """
      0 at 110, 150; 1 at 190, 150
      0 at 114, 150; 1 at 194, 150
      0 at 118, 150; 1 at 198, 150
      0 at 122, 150; 1 at 202, 150
      0 at 126, 150; 1 at 206, 150
      0 at 130, 150; 1 at 210, 150
      0 at 134, 150; 1 at 214, 150
      0 at 138, 150; 1 at 218, 150
      0 at 142, 150; 1 at 222, 150
      """
    Then the property "persistentTranslation.x" of "pinch" is 20
    And the property "x" of "box" is 70
    When the property "xAxis.enabled" of "pinch" is set to false
    And the property "xAxis.maximum" of "pinch" is set to 10
    And the user's fingers go through these positions:
      """
      0 at 142, 150; 1 at 222, 150
      0 at 142, 154; 1 at 222, 154
      0 at 142, 158; 1 at 222, 158
      0 at 142, 162; 1 at 222, 162
      0 at 142, 166; 1 at 222, 166
      0 at 142, 170; 1 at 222, 170
      0 at 142, 174; 1 at 222, 174
      0 at 142, 178; 1 at 222, 178
      0 at 142, 182; 1 at 222, 182
      """
    Then the property "persistentTranslation.x" of "pinch" is 20
    And the property "persistentTranslation.y" of "pinch" is 20
    And the property "x" of "box" is 70
    And the property "y" of "box" is 70

  @api-QtQuick.PinchHandler.persistentScale @api-QtQuick.PinchHandler.scaleAxis
  Scenario: A scale axis turned off keeps the scale its pinches made, whatever its limits
    When the user pinches at 150, 150 from 100 to 300 pixels apart
    And the property "scaleAxis.enabled" of "pinch" is set to false
    And the property "scaleAxis.maximum" of "pinch" is set to 1.5
    And the user's fingers go through these positions:
      """
      0 at 110, 150; 1 at 190, 150
      0 at 110, 154; 1 at 190, 154
      0 at 110, 158; 1 at 190, 158
      0 at 110, 162; 1 at 190, 162
      0 at 110, 166; 1 at 190, 166
      0 at 110, 170; 1 at 190, 170
      0 at 110, 174; 1 at 190, 174
      0 at 110, 178; 1 at 190, 178
      0 at 110, 182; 1 at 190, 182
      """
    Then the property "persistentScale" of "pinch" is within 0.01 of 2.419
    And the property "scale" of "box" is within 0.01 of 2.419
    And the property "y" of "box" is within 0.01 of 70

  @api-QtQuick.PinchHandler.persistentRotation @api-QtQuick.PinchHandler.rotationAxis
  Scenario: A rotation axis turned off keeps the turn its pinches made, whatever its limits
    When the user turns two fingers 100 pixels apart at 150, 150 by 90 degrees
    And the property "rotationAxis.enabled" of "pinch" is set to false
    And the property "rotationAxis.maximum" of "pinch" is set to 10
    And the user's fingers go through these positions:
      """
      0 at 110, 150; 1 at 190, 150
      0 at 110, 154; 1 at 190, 154
      0 at 110, 158; 1 at 190, 158
      0 at 110, 162; 1 at 190, 162
      0 at 110, 166; 1 at 190, 166
      0 at 110, 170; 1 at 190, 170
      0 at 110, 174; 1 at 190, 174
      0 at 110, 178; 1 at 190, 178
      0 at 110, 182; 1 at 190, 182
      """
    Then the property "persistentRotation" of "pinch" is within 0.5 of 75
    And the property "rotation" of "box" is within 0.5 of 75
    And the property "y" of "box" is within 0.01 of 70
