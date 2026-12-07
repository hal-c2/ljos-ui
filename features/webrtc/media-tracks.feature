# Sources:
#   https://www.w3.org/TR/webrtc/#rtp-media-api (addTrack, RTCRtpTransceiver, the track event)
#   https://www.w3.org/TR/webrtc/#set-the-session-description (when mid, currentDirection and track change)
#   https://www.w3.org/TR/mediacapture-streams/#mediastreamtrack (kind, id, muted, readyState)
#   https://www.rfc-editor.org/rfc/rfc8829 (JSEP: how an answer's directions follow the offer's)
#   https://www.rfc-editor.org/rfc/rfc8830 (msid: the stream and track ids a section carries)
#   docs/ARCHITECTURE.md §7.10 (Ljos.WebRtc)
# The transceivers' values at each step are Chromium's (Playwright's
# Chromium, 2026-12-06), two RTCPeerConnections in one page with a fake
# microphone and camera: pc1 adds both tracks, pc2 adds none, and each
# value is read once the step's promise has resolved.
# Qt has no WebRTC module: every scenario is `@ljos-only`.

@ljos-only
Feature: WebRTC tracks and transceivers
  A `MediaTrack` is audio or video to send: a camera's pictures, or for
  audio a tone or a source the application gives it. `addTrack` gives it
  to a connection, which keeps it in an `RtpTransceiver`: an `RtpSender`
  for what goes and an `RtpReceiver` for what comes, sharing a media
  section of the descriptions. Each section's `mid` is set when a
  description is applied, its `currentDirection` when both have been. The
  other end makes a transceiver for each section the offer sends on and
  tells the application of its receiver's track through `track`, before
  the request that applied the offer resolves.

  Rule: Transceivers change as a browser's do while a call is set up

    Background:
      Given the file "Peer.qml":
        """ljos
        import Ljos.Core
        import Ljos.WebRtc
        PeerConnection {
          property PeerConnection other
          property int offer: -1
          property int answer: -1
          property int localSet: -1
          property int remoteSet: -1
          property var made: null
          property string log: ""
          function note(step) {
            const seen = getTransceivers().map(t => `${t.mid}/${t.direction}/${t.currentDirection}`).join(" ")
            log += `${log === "" ? "" : "; "}${step}: ${seen}`
          }
          function call(tracks) { for (const t of tracks) addTrack(t, ["call"]); note("added"); offer = createOffer({}) }
          function callTrackless() { addTransceiver("video", { streams: ["call"] }); addTransceiver("audio", { direction: "sendonly" }); offer = createOffer({}) }
          function take(description) { remoteSet = setRemoteDescription(description) }
          onIceCandidate: (candidate) => other.addIceCandidate(candidate)
          onResolved: (request, value) => {
            if (request === offer || request === answer) { note(request === offer ? "offered" : "answered"); made = value; localSet = setLocalDescription(value) }
            else if (request === localSet) { note("local"); other.take(made) }
            else if (request === remoteSet) { note("remote"); if (signalingState === "have-remote-offer") answer = createAnswer({}) }
          }
        }
        """
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.WebRtc
        Item {
          id: root
          objectName: "root"
          MediaTrack { id: voice; kind: "audio" }
          MediaTrack { id: picture; kind: "video" }
          function start() { alice.call([voice, picture]) }
          function startTrackless() { alice.callTrackless() }
          Peer { id: alice; objectName: "alice"; other: bob }
          Peer {
            id: bob; objectName: "bob"; other: alice
            property string heard: ""
            property string out: ""
            property string streamsHeard: ""
            property string states: ""
            property string firstIce: ""
            onConnectionStateChanged: states += `${states === "" ? "" : "; "}${connectionState} ${signalingState}`
            onIceConnectionStateChanged: if (firstIce === "") firstIce = `${iceConnectionState} ${signalingState}`
            function list() { out = getTransceivers().map(t => `${t.receiver.track.kind} ${t.sender.track}`).join("; ") }
            onTrack: (receiver, track, transceiver, streams) => {
              const sent = track.kind === "audio" ? voice : picture
              heard += `${heard === "" ? "" : "; "}${track.kind} ${track.trackId === sent.trackId} ${streams.join(",")} ${transceiver.mid} ${receiver.track === track} ${track.muted} ${signalingState}`
              log += `${log === "" ? "" : "; "}track ${track.kind}`
              streamsHeard += `${streamsHeard === "" ? "" : "; "}${track.kind}:[${streams.join(",")}]`
            }
          }
        }
        """

    Scenario: The offerer's transceivers get their mids when its offer is applied, their current direction from the answer
      When the method "start" of "root" is called
      And 1 second passes
      Then the property "log" of "alice" is "added: null/sendrecv/null null/sendrecv/null; offered: null/sendrecv/null null/sendrecv/null; local: 0/sendrecv/null 1/sendrecv/null; remote: 0/sendrecv/sendonly 1/sendrecv/sendonly"

    Scenario: The answerer makes a receiving transceiver for each section, and hears of each track before the offer is applied
      When the method "start" of "root" is called
      And 1 second passes
      Then the property "log" of "bob" is "track audio; track video; remote: 0/recvonly/null 1/recvonly/null; answered: 0/recvonly/null 1/recvonly/null; local: 0/recvonly/recvonly 1/recvonly/recvonly"

    Scenario: A track the other end hears of has the sent track's kind and id, its streams and its section
      When the method "start" of "root" is called
      And 1 second passes
      Then the property "heard" of "bob" is "audio true call 0 true true have-remote-offer; video true call 1 true true have-remote-offer"

    Scenario: The answerer's transceivers have a receiver and no track to send
      When the method "start" of "root" is called
      And 1 second passes
      And the method "list" of "bob" is called
      Then the property "connectionState" of "bob" is "connected"
      And the property "out" of "bob" is "audio null; video null"

    # JSEP §5.2.1 (RFC 8829): a sending section's `a=msid` names the
    # streams the transceiver was given, or `-` for none, whether or not
    # it has a track yet. Chromium: the video track's one stream is the
    # page's, the audio track has none.
    Scenario: A transceiver added without a track sends the streams it was given, and none when given none
      When the method "startTrackless" of "root" is called
      And 1 second passes
      Then the property "streamsHeard" of "bob" is "video:[call]; audio:[]"

    # W3C WebRTC §4.3.3: `connecting` is an ICE transport checking, and an
    # answerer has nothing to check with before its answer is applied.
    # Chromium's answerer leaves `new` only once both descriptions are.
    Scenario: The answerer's connection leaves new only once its answer is applied
      When the method "start" of "root" is called
      And 1 second passes
      Then the property "states" of "bob" is "connecting stable; connected stable"
      And the property "firstIce" of "bob" is "checking stable"

  Rule: A track is given to a connection once

    Scenario: addTrack returns the sender, and the transceivers and the senders list it
      Given the QML:
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.WebRtc
        Item {
          MediaTrack { id: voice; kind: "audio" }
          PeerConnection {
            objectName: "pc"
            property string out: ""
            Component.onCompleted: {
              const sender = addTrack(voice, [])
              const t = getTransceivers()[0]
              out = t === undefined ? "no transceiver"
                : [sender.track === voice, t.sender === sender, getSenders().length, getReceivers().length,
                   t.receiver.track.kind, t.receiver.track.muted, voice.readyState, voice.trackId.length > 0].join(" ")
            }
          }
        }
        """
      Then the property "out" of "pc" is "true true 1 1 audio true live true"

    Scenario: A track added twice to one connection throws InvalidAccessError
      Given the QML:
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.WebRtc
        Item {
          MediaTrack { id: voice; kind: "audio" }
          PeerConnection {
            objectName: "pc"
            property string thrown: ""
            Component.onCompleted: {
              addTrack(voice, [])
              try { addTrack(voice, []) } catch (e) { thrown = typeof e === "object" && e !== null && "message" in e ? `${e.message}` : "not an Error" }
            }
          }
        }
        """
      Then the property "thrown" of "pc" is "InvalidAccessError: the track is already sent on this connection"

    Scenario: A transceiver added for a kind receives only, and offers to
      Given the QML:
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.WebRtc
        Item {
          PeerConnection {
            objectName: "pc"
            property int offer: -1
            property string out: ""
            Component.onCompleted: {
              const t = addTransceiver("video", { direction: "recvonly" })
              out = `${t.direction} ${t.sender.track} ${t.receiver.track.kind}`
              offer = createOffer({})
            }
            onResolved: (request, value) => {
              if (request === offer && typeof value === "object" && value !== null && "sdp" in value && typeof value.sdp === "string")
                out += ` ${value.sdp.includes("m=video")} ${value.sdp.includes("a=recvonly")}`
            }
          }
        }
        """
      When 1 second passes
      Then the property "out" of "pc" is "recvonly null video true true"

    Scenario: A track that is stopped is ended, and does not signal it
      Given the QML:
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.WebRtc
        Item {
          MediaTrack { id: voice; objectName: "voice"; kind: "audio"; property int ends: 0; onEnded: ends++ }
          Component.onCompleted: voice.stop()
        }
        """
      Then the property "readyState" of "voice" is "ended"
      And the property "ends" of "voice" is 0
