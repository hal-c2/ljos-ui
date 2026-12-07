# Sources:
#   https://www.w3.org/TR/webrtc/#rtp-media-api (addTrack, the track event)
#   https://www.w3.org/TR/webrtc-stats/ (packetsSent, packetsReceived, framesDecoded, audioLevel)
#   https://www.rfc-editor.org/rfc/rfc7742 (WebRTC video: H.264 constrained baseline)
#   https://www.rfc-editor.org/rfc/rfc6184 (H.264 over RTP, packetization-mode 1)
#   https://www.rfc-editor.org/rfc/rfc7874 (WebRTC audio: Opus)
#   https://www.rfc-editor.org/rfc/rfc7587 (Opus over RTP, 20 ms frames at 48 kHz)
#   docs/ARCHITECTURE.md §7.10 (Ljos.WebRtc)
# Qt has no WebRTC module: every scenario is `@ljos-only`. Both connections
# are in one application, on a network inside it, on the scenario's clock;
# the encoders and decoders run on their own threads, which the scenario
# waits for.

@ljos-only
Feature: WebRTC audio and video between two connections
  A camera's pictures and a tone or a microphone's sound go from one
  connection to the other: the pictures as H.264, the sound as Opus. A
  received track is muted until its first picture or sound is decoded.
  The receiving track shows its pictures in a `VideoOutput`, plays its
  sound on an `AudioOutput`, and says how loud its sound is in its
  receiver's `audioLevel`. Encoding and decoding happen away from the
  application's thread, which only hands packets on.

  Rule: A call carries a camera's pictures and a tone while it lasts

    Background:
      Given the system has a camera named "Front camera"
      And the file "Peer.qml":
        """ljos
        import Ljos.Core
        import Ljos.WebRtc
        PeerConnection {
          property PeerConnection other
          property int offer: -1
          property int answer: -1
          property RtpReceiver heard: null
          property RtpReceiver seen: null
          property RtpSender spoke: null
          property RtpSender showed: null
          function call(tracks) {
            for (const t of tracks) { const s = addTrack(t, ["call"]); if (t.kind === "audio") spoke = s; else showed = s }
            offer = createOffer({})
          }
          onIceCandidate: (candidate) => other.addIceCandidate(candidate)
          onTrack: (receiver, track) => {
            if (track.kind === "video") { track.videoOutput = shown; seen = receiver }
            else heard = receiver
          }
          onResolved: (request, value) => {
            if (request === offer) { setLocalDescription(value); other.setRemoteDescription(value); other.answer = other.createAnswer({}) }
            if (request === answer) { setLocalDescription(value); other.setRemoteDescription(value) }
          }
        }
        """
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.WebRtc
        import QtMultimedia
        Item {
          id: root
          objectName: "root"
          width: 64; height: 48
          Camera { id: lens; active: true }
          MediaTrack { id: picture; camera: lens }
          MediaTrack { id: voice; tone: 1000 }
          function start() { alice.call([voice, picture]) }
          function hangUp() { alice.close(); bob.close() }
          Peer { id: alice; objectName: "alice"; other: bob }
          Peer { id: bob; objectName: "bob"; other: alice }
          VideoOutput { id: shown; anchors.fill: parent }
          property int frames: 0
          Connections { target: shown.videoSink; function onVideoFrameChanged() { root.frames++ } }
          readonly property string size: shown.videoSink.videoSize.width + "x" + shown.videoSink.videoSize.height
          function hush() { voice.stop() }
          property int sentAt: -1
          function mark() { sentAt = alice.spoke?.packetsSent ?? -1 }
          readonly property int sentSince: (alice.spoke?.packetsSent ?? 0) - sentAt
        }
        """

    Scenario: The camera's pictures are shown at the other end
      When the method "start" of "root" is called
      And 1 second passes
      And the camera "Front camera" captures a 64 by 48 picture
      And 100 milliseconds pass
      And the camera "Front camera" captures a 64 by 48 picture
      And 100 milliseconds pass
      Then the property "size" of "root" is "64x48"
      And the property "frames" of "root" is at least 1
      And the pixel at 32, 24 of the window is within 8 of "#2080e0"
      And the property "seen.track.muted" of "bob" is false
      And the property "showed.framesEncoded" of "alice" is at least 1
      And the property "showed.bytesSent" of "alice" is at least 1
      And the property "seen.framesDecoded" of "bob" is at least 1
      And the property "seen.bytesReceived" of "bob" is at least 1

    # A full-scale 1 kHz sine at half amplitude has an RMS of 0.354; Opus
    # keeps a tone's level to well within 0.05.
    Scenario: The tone is heard at the other end at its level
      When the method "start" of "root" is called
      And 3 seconds pass
      Then the property "spoke.packetsSent" of "alice" is at least 40
      And the property "spoke.framesEncoded" of "alice" is at least 40
      And the property "spoke.bytesSent" of "alice" is at least 1
      And the property "heard.packetsReceived" of "bob" is at least 40
      And the property "heard.framesDecoded" of "bob" is at least 40
      And the property "heard.bytesReceived" of "bob" is at least 1
      And the property "heard.audioLevel" of "bob" is within 0.05 of 0.354
      And the property "heard.track.muted" of "bob" is false

    # What was on the encoder's thread when the track stopped may still be
    # counted: the count is taken once that has had time to come back.
    Scenario: A track that is stopped in a call is sent no more
      When the method "start" of "root" is called
      And 1 second passes
      And the method "hush" of "root" is called
      And 100 milliseconds pass
      And the method "mark" of "root" is called
      And 1 second passes
      Then the property "sentAt" of "root" is at least 25
      And the property "sentSince" of "root" is 0
      And the property "connectionState" of "bob" is "connected"

    Scenario: Connections with media that are closed leave nothing scheduled
      When the method "start" of "root" is called
      And 1 second passes
      And the camera "Front camera" captures a 64 by 48 picture
      And 100 milliseconds pass
      And the method "hangUp" of "root" is called
      And 1 second passes
      Then the property "connectionState" of "bob" is "closed"
      And the application has nothing scheduled
      When the application's wakes are counted
      And 60 seconds pass
      Then the application woke at most 0 times since its wakes were counted

  Rule: A call carries a microphone, and what is received plays on an output

    Background:
      Given the system has a microphone named "Desk microphone" that hears a 440 Hz tone at level 0.5
      And the scenario listens to the system's speaker
      And the file "Peer.qml":
        """ljos
        import Ljos.Core
        import Ljos.WebRtc
        PeerConnection {
          property PeerConnection other
          property int offer: -1
          property int answer: -1
          property RtpReceiver heard: null
          property RtpSender spoke: null
          property var speaker: null
          function call(tracks) {
            for (const t of tracks) spoke = addTrack(t, ["call"])
            offer = createOffer({})
          }
          onIceCandidate: (candidate) => other.addIceCandidate(candidate)
          onTrack: (receiver, track) => { track.audioOutput = speaker; heard = receiver }
          onResolved: (request, value) => {
            if (request === offer) { setLocalDescription(value); other.setRemoteDescription(value); other.answer = other.createAnswer({}) }
            if (request === answer) { setLocalDescription(value); other.setRemoteDescription(value) }
          }
        }
        """
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.WebRtc
        import QtMultimedia
        Item {
          objectName: "root"
          AudioInput { id: mic }
          MediaTrack { id: voice; objectName: "voice"; microphone: mic }
          AudioOutput { id: out; objectName: "out" }
          function start() { alice.call([voice]) }
          function unplug() { bob.heard.track.audioOutput = undefined }
          Peer { id: alice; objectName: "alice"; other: bob }
          Peer { id: bob; objectName: "bob"; other: alice; speaker: out }
        }
        """

    # A sine peaking at half of full scale has an RMS of 0.354.
    Scenario: The microphone is heard at the other end at its level
      When the method "start" of "root" is called
      And 3 seconds pass
      Then the property "kind" of "voice" is "audio"
      And the microphone "Desk microphone" is capturing
      And the property "spoke.packetsSent" of "alice" is at least 40
      And the property "heard.framesDecoded" of "bob" is at least 40
      And the property "heard.audioLevel" of "bob" is within 0.05 of 0.354

    Scenario: What is received plays on the track's audio output
      When the method "start" of "root" is called
      And 3 seconds pass
      Then the speaker is playing sound at a level within 0.05 of 0.354
      And the speaker is playing a 440 Hz tone

    Scenario: A muted output plays silence
      When the method "start" of "root" is called
      And the property "muted" of "out" is set to true
      And 3 seconds pass
      Then the speaker is playing sound at a level within 0.01 of 0

    Scenario: A track taken from its output plays there no more
      When the method "start" of "root" is called
      And 3 seconds pass
      And the method "unplug" of "root" is called
      Then the speaker is playing nothing

    Scenario: A track that is no longer sent leaves the microphone alone
      When the method "start" of "root" is called
      And 1 second passes
      And the method "close" of "alice" is called
      And the method "close" of "bob" is called
      And 100 milliseconds pass
      Then the microphone "Desk microphone" is not capturing

  Rule: A track costs nothing until it is sent

    Scenario: A track no connection sends costs nothing
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.WebRtc
        Item { MediaTrack { tone: 1000 } }
        """
      Then the application has nothing scheduled
