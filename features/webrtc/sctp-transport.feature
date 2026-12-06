# Sources:
#   https://www.w3.org/TR/webrtc/#rtcsctptransport-interface (RTCPeerConnection.sctp and its states)
#   https://www.w3.org/TR/webrtc/#set-the-session-description (the transport made as a description is applied)
#   https://webrtc.github.io/samples/src/content/datachannel/basic/ (sets `pc1.sctp.onstatechange` once its local offer is set)
#   Chromium 158 as a black box: the sample's steps, each state read as each promise resolves and each event fires
#   docs/ARCHITECTURE.md §7.10 (Ljos.WebRtc)
# What Chromium 158 does on the sample's steps, which these scenarios hold
# `sctpState` to (`null` there is `""` here):
#   offerer:  setLocalDescription(offer) resolves with `connecting`, which it
#             already reads in its `signalingstatechange`; then `connected`;
#             `closed` only at `close()`
#   answerer: setRemoteDescription(offer) resolves with `connecting`, then
#             `connected`, then `closed` once the other end closes
#   an offer only made, never set, leaves `sctp` null; so does `close()`
#   before any description; `close()` while connecting makes it `closed`.
# Qt has no WebRTC module: every scenario is `@ljos-only`.

@ljos-only
Feature: The SCTP transport of a connection, as a page reads it from RTCPeerConnection.sctp
  A `PeerConnection`'s `sctpState` is the state of the browser's
  `RTCPeerConnection.sctp`, empty while there is none. A page sets
  `sctp.onstatechange` as soon as its offer is set, so the transport is
  there, `connecting`, by the time that request settles. It then goes to
  `connected` and, only when the connection is closed or its transport
  ends, to `closed`, which is final.

  Rule: A description with a data section makes the transport, local or remote

    Background:
      Given the file "Peer.qml":
        """ljos
        import Ljos.Core
        import Ljos.WebRtc
        PeerConnection {
          property PeerConnection other
          property int offer: -1
          property int answer: -1
          property int local: -1
          property int remote: -1
          property string trail: ""
          property string atSignaling: "unset"
          property string atLocal: "unset"
          property string atRemote: "unset"
          function note(s) { trail += (trail === "" ? "" : ",") + s }
          function call(label) { createDataChannel(label, {}); offer = createOffer({}) }
          onSctpStateChanged: note(sctpState)
          onSignalingStateChanged: if (atSignaling === "unset") atSignaling = sctpState
          onIceCandidate: (candidate) => other.addIceCandidate(candidate)
          onResolved: (request, value) => {
            if (request === local) { atLocal = sctpState; note("set local") }
            if (request === remote) { atRemote = sctpState; note("set remote") }
            if (request === offer) { local = setLocalDescription(value); other.remote = other.setRemoteDescription(value); other.answer = other.createAnswer({}) }
            if (request === answer) { local = setLocalDescription(value); other.remote = other.setRemoteDescription(value) }
          }
        }
        """
      And the QML:
        """ljos
        import Ljos.Ui
        Item {
          Peer { id: alice; objectName: "alice"; other: bob }
          Peer { id: bob; objectName: "bob"; other: alice }
        }
        """

    Scenario: The offerer's transport is connecting when its setLocalDescription settles
      When the method "call" of "alice" is called with "chat"
      And 1 second passes
      Then the property "atLocal" of "alice" is "connecting"
      And the property "atSignaling" of "alice" is "connecting"

    Scenario: The answerer's transport is connecting when its setRemoteDescription settles
      When the method "call" of "alice" is called with "chat"
      And 1 second passes
      Then the property "atRemote" of "bob" is "connecting"
      And the property "atSignaling" of "bob" is "connecting"

    Scenario: Each end's transport goes from connecting to connected, told before the requests it comes with settle
      When the method "call" of "alice" is called with "chat"
      And 1 second passes
      Then the property "trail" of "alice" is "connecting,set local,set remote,connected"
      And the property "trail" of "bob" is "connecting,set remote,set local,connected"

    Scenario: Closed comes with close, at that end and then at the other, and stays
      When the method "call" of "alice" is called with "chat"
      And 1 second passes
      And the method "close" of "alice" is called
      Then the property "trail" of "alice" is "connecting,set local,set remote,connected,closed"
      When 5 seconds pass
      Then the property "trail" of "alice" is "connecting,set local,set remote,connected,closed"
      And the property "trail" of "bob" is "connecting,set remote,set local,connected,closed"

  Rule: Without a description that has a data section there is no transport

    Scenario: An offer made and never set makes no transport
      Given the QML:
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.WebRtc
        Item {
          PeerConnection {
            objectName: "pc"
            property int offer: -1
            property string atOffer: "unset"
            Component.onCompleted: { createDataChannel("chat", {}); offer = createOffer({}) }
            onResolved: (request, value) => { if (request === offer) atOffer = sctpState }
          }
        }
        """
      When 1 second passes
      Then the property "atOffer" of "pc" is ""
      And the property "sctpState" of "pc" is ""

    Scenario: A connection closed before any description has no transport
      Given the QML:
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.WebRtc
        Item {
          PeerConnection {
            objectName: "pc"
            Component.onCompleted: { createDataChannel("chat", {}); close() }
          }
        }
        """
      When 1 second passes
      Then the property "sctpState" of "pc" is ""

    Scenario: A connection closed while its transport connects reads closed
      Given the QML:
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.WebRtc
        Item {
          PeerConnection {
            objectName: "pc"
            property int local: -1
            property string trail: ""
            Component.onCompleted: { createDataChannel("chat", {}); local = setLocalDescription({}) }
            onSctpStateChanged: trail += (trail === "" ? "" : ",") + sctpState
            onResolved: (request, value) => { if (request === local) close() }
          }
        }
        """
      When 1 second passes
      Then the property "trail" of "pc" is "connecting,closed"
