# Sources:
#   https://doc.qt.io/qt-6/qml-qtmultimedia-audioinput.html
#   https://doc.qt.io/qt-6/qml-qtmultimedia-capturesession.html#audioInput-prop
#   https://doc.qt.io/qt-6/qml-qtmultimedia-mediadevices.html#audioInputs-prop
#   https://doc.qt.io/qt-6/qml-qtmultimedia-audiodevice.html
#   https://doc.qt.io/qt-6/permissions.html
#   docs/ARCHITECTURE.md §7.6
# Not yet verified on Qt: qml6 6.12.0 on the machine that wrote it hangs in
# its GPU driver loading QtMultimedia, before any AudioInput is made. The
# first scenario's expectations come from the documentation; it becomes
# a parity scenario once a Qt with QtMultimedia runs it.

Feature: AudioInput
  An AudioInput is the microphone sound is captured from, and the volume
  it is captured at: from 0 (silence) to 1, where it starts, with what is
  written outside brought inside. A CaptureSession holds it. Nothing
  records yet, so what is captured goes to the program's own code, which
  taps the input: the microphone captures only while it is tapped, scaled
  by the volume and silent while the input is muted.

  @ljos-only
  @api-QtMultimedia.AudioInput.volume @api-QtMultimedia.AudioInput.muted
  @api-QtMultimedia.AudioInput.setVolume @api-QtMultimedia.AudioInput.setMuted
  @api-QtMultimedia.CaptureSession.audioInput
  Scenario: An input starts at full volume and keeps its volume between 0 and 1
    Given the QML:
      """qml
      import QtQuick
      import QtMultimedia
      Item {
        objectName: "root"
        property string out: ""
        AudioInput { id: input }
        CaptureSession { id: session; audioInput: input }
        function check() {
          const start = [input.volume, input.muted]
          input.volume = 2
          const high = input.volume
          input.volume = -1
          const low = input.volume
          input.setVolume(0.25)
          input.setMuted(true)
          out = start.concat([high, low, input.volume, input.muted,
                              session.audioInput === input]).join(" ")
        }
      }
      """
    When the method "check" of "root" is called
    Then the property "out" of "root" is "1 false 1 0 0.25 true true"

  # A microphone the scenario gives the system: the oracle's machine has
  # none, and what a microphone hears goes to the program's Rust.
  @ljos-only
  Rule: A microphone the system has

    Background:
      Given the system has a microphone named "Desk microphone" that hears a 440 Hz tone at level 0.5
      And the file "Recorder.qml":
        """qml
        import QtQuick
        import QtMultimedia
        Item {
          objectName: "root"
          property alias input: input
          AudioInput { id: input; objectName: "input" }
          CaptureSession { audioInput: input }
        }
        """

    @api-QtMultimedia.MediaDevices.audioInputs @api-QtMultimedia.MediaDevices.defaultAudioInput
    @api-QtMultimedia.AudioInput.device @api-QtMultimedia.AudioDevice.mode
    Scenario: The system's microphone is listed, and an input uses it
      Given the QML:
        """qml
        import QtQuick
        import QtMultimedia
        Recorder {
          MediaDevices { id: devices }
          property string out: [devices.audioInputs.length, devices.defaultAudioInput.description,
                                devices.defaultAudioInput.isDefault,
                                devices.defaultAudioInput.mode === AudioDevice.Input,
                                input.device === devices.defaultAudioInput].join(" ")
        }
        """
      Then the property "out" of "root" is "1 Desk microphone true true true"

    Scenario: A tapped input hears its microphone
      Given the QML:
        """qml
        import QtQuick
        Recorder { }
        """
      When the program taps the microphone of "input"
      And 100 milliseconds pass
      Then the program's tap has heard 100 milliseconds of sound
      And the program's tap has heard a 440 Hz tone
      And the loudest sound the program's tap has heard is 0.5

    Scenario: The microphone captures only while the program taps it
      Given the QML:
        """qml
        import QtQuick
        Recorder { }
        """
      When 100 milliseconds pass
      Then the microphone "Desk microphone" is not capturing
      When the program taps the microphone of "input"
      Then the microphone "Desk microphone" is capturing
      When the program stops tapping the microphone
      Then the microphone "Desk microphone" is not capturing

    Scenario: The volume scales what the tap hears
      Given the QML:
        """qml
        import QtQuick
        Recorder { input.volume: 0.5 }
        """
      When the program taps the microphone of "input"
      And 100 milliseconds pass
      Then the loudest sound the program's tap has heard is 0.25

    Scenario: A muted input is heard as silence, for as long as it captures
      Given the QML:
        """qml
        import QtQuick
        Recorder { }
        """
      When the program taps the microphone of "input"
      And 50 milliseconds pass
      And the property "muted" of "input" is set to true
      And the program's tap forgets what it heard
      And 50 milliseconds pass
      Then the program's tap has heard 50 milliseconds of sound
      And the loudest sound the program's tap has heard is 0
      When the property "muted" of "input" is set to false
      And the program's tap forgets what it heard
      And 50 milliseconds pass
      Then the loudest sound the program's tap has heard is 0.5

    @api-QtMultimedia.AudioInput.setDevice
    Scenario: An input captures from the device it is given
      Given the system has a microphone named "Headset" that hears a 220 Hz tone at level 0.8
      And the QML:
        """qml
        import QtQuick
        import QtMultimedia
        Recorder {
          MediaDevices { id: devices }
          Component.onCompleted: input.setDevice(devices.audioInputs[1])
        }
        """
      When the program taps the microphone of "input"
      And 100 milliseconds pass
      Then the microphone "Headset" is capturing
      And the microphone "Desk microphone" is not capturing
      And the program's tap has heard a 220 Hz tone
      And the loudest sound the program's tap has heard is 0.8

    Scenario: A microphone lost while it captures stops and says so
      Given the QML:
        """qml
        import QtQuick
        Recorder { }
        """
      When the program taps the microphone of "input"
      And 50 milliseconds pass
      And the microphone "Desk microphone" is disconnected
      And the program's tap forgets what it heard
      And 50 milliseconds pass
      Then the microphone "Desk microphone" is not capturing
      And the program's tap has heard 0 milliseconds of sound
      And the log has a warning matching "AudioInput: The microphone was disconnected"

    # On a system that asks, a microphone is heard only once the user
    # grants its permission (doc.qt.io/qt-6/permissions.html).
    Scenario: Without the microphone permission, the program cannot tap an input
      Given the system asks the user before it grants a permission
      And the QML:
        """qml
        import QtQuick
        Recorder { }
        """
      Then the program cannot tap the microphone of "input" without the microphone permission
      And the microphone "Desk microphone" is not capturing
