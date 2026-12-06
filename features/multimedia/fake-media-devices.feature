# Sources:
#   Chromium's `--use-fake-device-for-media-stream`, as `enumerateDevices()`
#   lists its devices (HeadlessChrome 158.0.8127.18, read 2026-12-06):
#   audioinput "Fake Default Audio Input" (deviceId "default"), "Fake Audio
#   Input 1", "Fake Audio Input 2"; videoinput "fake_device_0"
#   https://doc.qt.io/qt-6/qml-qtmultimedia-mediadevices.html
#   docs/ARCHITECTURE.md §7.6
# Qt has no fake devices: every scenario is `@ljos-only`.

@ljos-only
Feature: Fake cameras and microphones
  `--fake-media-devices` (or `LJOS_FAKE_MEDIA_DEVICES=1`) on `ljos run`,
  `render`, `test` and `audit` puts fake devices where the system's are,
  as Chromium's `--use-fake-device-for-media-stream` does: for tests and
  CI on a machine with no camera and no microphone. They are listed with
  Chromium's names, in its order: one camera, whose picture moves, so that
  a picture decoded at the other end of a call can be told from one that
  is stuck, and three microphones, each hearing a tone. A shipped
  application has no such switch.

  Rule: The fakes are what the system has

    Background:
      Given the system has Ljós's fake media devices

    @api-QtMultimedia.MediaDevices.videoInputs @api-QtMultimedia.MediaDevices.audioInputs
    @api-QtMultimedia.MediaDevices.defaultVideoInput @api-QtMultimedia.MediaDevices.defaultAudioInput
    Scenario: The fakes are listed with Chromium's names and in its order
      Given the QML:
        """qml
        import QtQuick
        import QtMultimedia
        Item {
          objectName: "root"
          MediaDevices { id: devices }
          readonly property string cameras: devices.videoInputs.map(d => d.id + "=" + d.description).join(", ")
          readonly property string microphones: devices.audioInputs.map(d => d.id + "=" + d.description).join(", ")
          readonly property string defaults: devices.defaultVideoInput.description + ", " + devices.defaultAudioInput.description
        }
        """
      Then the property "cameras" of "root" is "fake_device_0=fake_device_0"
      And the property "microphones" of "root" is "default=Fake Default Audio Input, 1=Fake Audio Input 1, 2=Fake Audio Input 2"
      And the property "defaults" of "root" is "fake_device_0, Fake Default Audio Input"

    # 640 by 480 at 20 pictures a second, as Chromium's fake camera gives
    # them; a white band a tenth as wide as the picture crosses it every
    # four seconds, over colour bars at three quarters.
    Scenario: The fake camera's picture moves
      Given the QML:
        """ljos
        import Ljos.Ui
        import QtMultimedia
        Item {
          id: root
          objectName: "root"
          width: 64; height: 48
          Camera { id: camera; active: true }
          CaptureSession { camera: camera; videoOutput: output }
          VideoOutput { id: output; anchors.fill: parent }
          property int frames: 0
          Connections { target: output.videoSink; function onVideoFrameChanged() { root.frames++ } }
          readonly property string size: output.videoSink.videoSize.width + "x" + output.videoSink.videoSize.height
        }
        """
      When 10 milliseconds pass
      Then the property "size" of "root" is "640x480"
      And the pixel at 3, 20 of the window is within 8 of "#ffffff"
      And the pixel at 19, 20 of the window is not "#ffffff"
      When 1 second passes
      Then the property "frames" of "root" is at least 20
      And the pixel at 19, 20 of the window is within 8 of "#ffffff"
      And the pixel at 3, 20 of the window is within 8 of "#bfbfbf"

    Scenario: A camera that stops leaves nothing scheduled
      Given the QML:
        """ljos
        import Ljos.Ui
        import QtMultimedia
        Item {
          objectName: "root"
          Camera { id: camera; objectName: "camera"; active: true }
        }
        """
      When 100 milliseconds pass
      And the property "active" of "camera" is set to false
      Then the application has nothing scheduled

    Scenario: The default fake microphone hears a 440 Hz tone at half of full scale
      Given the QML:
        """ljos
        import Ljos.Ui
        import QtMultimedia
        Item { AudioInput { objectName: "input" } }
        """
      When the program taps the microphone of "input"
      And 100 milliseconds pass
      Then the program's tap has heard 100 milliseconds of sound
      And the program's tap has heard a 440 Hz tone
      And the loudest sound the program's tap has heard is 0.5
      And the microphone "default" is capturing

  Rule: The switch puts the fakes in

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtMultimedia
        Item {
          width: 10; height: 10
          MediaDevices { id: devices }
          Component.onCompleted: console.warn("cameras: " + devices.videoInputs.map(d => d.description).join(", ")
                                              + "; microphones: " + devices.audioInputs.map(d => d.description).join(", "))
        }
        """

    @headless
    Scenario: ljos render lists the fakes with the switch
      When the author runs "ljos render . --out fake.png --settle 0 --fake-media-devices"
      Then the command's output mentions "cameras: fake_device_0; microphones: Fake Default Audio Input, Fake Audio Input 1, Fake Audio Input 2"

    @headless
    Scenario: The environment says the same as the switch
      Given the author's environment has "LJOS_FAKE_MEDIA_DEVICES" set to "1"
      When the author runs "ljos render . --out fake.png --settle 0"
      Then the command's output mentions "cameras: fake_device_0;"

    # A CI job's variable is often set to nothing rather than left out.
    @headless
    Scenario Outline: The environment set to <value> leaves the fakes out
      Given the author's environment has "LJOS_FAKE_MEDIA_DEVICES" set to "<value>"
      When the author runs "ljos render . --out off.png --settle 0"
      Then the command exits with status 0
      And the command's output does not mention "fake_device_0"

      Examples:
        | value |
        |       |
        | 0     |
        | false |

    @headless
    Scenario: Without the switch, no fake is listed
      Given the author's environment has no "LJOS_FAKE_MEDIA_DEVICES"
      When the author runs "ljos render . --out real.png --settle 0"
      Then the command's output does not mention "fake_device_0"
      And the command's output does not mention "Fake Default Audio Input"
