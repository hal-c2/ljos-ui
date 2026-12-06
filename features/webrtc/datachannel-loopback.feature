# Sources:
#   https://www.w3.org/TR/webrtc/ (RTCPeerConnection, RTCDataChannel, the operations chain)
#   https://www.rfc-editor.org/rfc/rfc8829 (JSEP: offers, answers and the signaling states)
#   https://www.rfc-editor.org/rfc/rfc8838 (trickle ICE: candidates sent as they are found)
#   https://www.rfc-editor.org/rfc/rfc8831 (WebRTC data channels)
#   https://www.rfc-editor.org/rfc/rfc8832 (the data channel establishment protocol)
#   https://www.rfc-editor.org/rfc/rfc7675 (ICE consent freshness, the timer a connected pair keeps)
#   https://webrtc.github.io/samples/src/content/datachannel/basic/ (two connections in one page)
#   docs/ARCHITECTURE.md §7.10 (Ljos.WebRtc)
# Qt has no WebRTC module: every scenario is `@ljos-only`. Both connections
# are in one application, on a network inside it, on the scenario's clock.

@ljos-only
Feature: WebRTC data channels between two connections
  `Ljos.WebRtc` gives QML the W3C peer connection and its data channels.
  What a browser does through promises a `PeerConnection` does through
  request ids: each asynchronous method returns one and later emits
  `resolved(request, value)` or `rejected(request, name, message)`, the
  name a DOMException's. The application carries the offer, the answer
  and each candidate from one connection to the other itself; here the
  `Peer` file does that for two connections in one application.

  Rule: Two connections connect and their channel carries text and bytes both ways

    Background:
      Given the file "Peer.qml":
        """ljos
        import Ljos.Core
        import Ljos.WebRtc
        PeerConnection {
          property PeerConnection other
          property int offer: -1
          property int answer: -1
          property var channel: null
          property string got: ""
          property string seen: ""
          property int candidates: 0
          property bool gathered: false
          function call(label) { channel = createDataChannel(label, {}); listen(channel); offer = createOffer({}) }
          function listen(c) { c.message.connect((data, binary) => got += binary ? `[${new Uint8Array(data).join(",")}]` : data) }
          function say(text) { channel.send(text) }
          function sayBytes(bytes) { channel.sendBinary(new Uint8Array(bytes).buffer) }
          function hangUp() { channel.close() }
          onSignalingStateChanged: seen += (seen === "" ? "" : ",") + signalingState
          onIceCandidate: (candidate) => { candidate ? (candidates += 1) : (gathered = true); other.addIceCandidate(candidate) }
          onDataChannel: (c) => { channel = c; listen(c) }
          onResolved: (request, value) => {
            if (request === offer) { setLocalDescription(value); other.setRemoteDescription(value); other.answer = other.createAnswer({}) }
            if (request === answer) { setLocalDescription(value); other.setRemoteDescription(value) }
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

    Scenario: An offer, an answer and the candidates trickled between them connect the two
      When the method "call" of "alice" is called with "chat"
      And 1 second passes
      Then the property "seen" of "alice" is "have-local-offer,stable"
      And the property "seen" of "bob" is "have-remote-offer,stable"
      And the property "connectionState" of "alice" is "connected"
      And the property "connectionState" of "bob" is "connected"
      And the property "iceConnectionState" of "bob" is "connected"
      And the property "sctpState" of "alice" is "connected"
      And the property "candidates" of "alice" is at least 1
      And the property "gathered" of "alice" is true
      And the property "iceGatheringState" of "bob" is "complete"

    Scenario: The other connection is told of the channel, and it opens at both ends
      When the method "call" of "alice" is called with "chat"
      And 1 second passes
      Then the property "channel.readyState" of "alice" is "open"
      And the property "channel.readyState" of "bob" is "open"
      And the property "channel.label" of "bob" is "chat"

    Scenario: Text goes both ways
      When the method "call" of "alice" is called with "chat"
      And 1 second passes
      And the method "say" of "alice" is called with "hello, bob"
      And the method "say" of "bob" is called with "hi, alice"
      And 1 second passes
      Then the property "got" of "bob" is "hello, bob"
      And the property "got" of "alice" is "hi, alice"

    Scenario: Bytes go both ways, and arrive as an ArrayBuffer
      When the method "call" of "alice" is called with "chat"
      And 1 second passes
      And the method "sayBytes" of "alice" is called with [0, 1, 255]
      And the method "sayBytes" of "bob" is called with [7]
      And 1 second passes
      Then the property "got" of "bob" is "[0,1,255]"
      And the property "got" of "alice" is "[7]"

    Scenario: A channel closed at one end closes at the other
      When the method "call" of "alice" is called with "chat"
      And 1 second passes
      And the method "hangUp" of "alice" is called
      And 1 second passes
      Then the property "channel.readyState" of "alice" is "closed"
      And the property "channel.readyState" of "bob" is "closed"

    Scenario: Connections that are closed leave nothing scheduled
      When the method "call" of "alice" is called with "chat"
      And 1 second passes
      And the method "close" of "alice" is called
      And the method "close" of "bob" is called
      And 1 second passes
      Then the property "connectionState" of "alice" is "closed"
      And the property "signalingState" of "bob" is "closed"
      And the property "channel.readyState" of "bob" is "closed"
      And the application has nothing scheduled
      When the application's wakes are counted
      And 60 seconds pass
      Then the application woke at most 0 times since its wakes were counted

    # Blocked on rtc-ice 0.21.2, https://github.com/webrtc-rs/rtc/issues/351:
    # a connected agent still ticks every 200 ms, its check interval, not
    # every 2 s, its keepalive interval (`Agent::get_timeout_interval` starts
    # from the check interval and only lowers it). Two connections tick
    # together: 296 wakes in these 60 s.
    @blocked
    Scenario: A connected pair left alone wakes only for the protocol's own timers
      When the method "call" of "alice" is called with "chat"
      And 1 second passes
      And the application's wakes are counted
      And 60 seconds pass
      Then the application woke at most 40 times since its wakes were counted
      And the property "connectionState" of "alice" is "connected"
      And the property "channel.readyState" of "bob" is "open"

  Rule: What cannot be done is refused as a browser refuses it

    Scenario: An answer asked for before any offer is rejected with InvalidStateError
      Given the QML:
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.WebRtc
        Item {
          PeerConnection {
            objectName: "pc"
            property int asked: -1
            property string refused: ""
            Component.onCompleted: asked = createAnswer({})
            onRejected: (request, name, message) => refused = request === asked ? name : "another request"
          }
        }
        """
      When 1 second passes
      Then the property "refused" of "pc" is "InvalidStateError"

    Scenario: Text sent before the channel opens throws InvalidStateError
      Given the QML:
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.WebRtc
        Item {
          PeerConnection {
            objectName: "pc"
            property string thrown: ""
            Component.onCompleted: {
              const channel = createDataChannel("early", {})
              try { channel.send("too soon") } catch (e) { thrown = typeof e === "object" && e !== null && "message" in e ? `${e.message}` : "not an Error" }
            }
          }
        }
        """
      Then the property "thrown" of "pc" is "InvalidStateError: the channel is not open"

    Scenario: A closed connection refuses new channels
      Given the QML:
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.WebRtc
        Item {
          PeerConnection {
            objectName: "pc"
            property string thrown: ""
            Component.onCompleted: {
              close()
              try { createDataChannel("late", {}) } catch (e) { thrown = typeof e === "object" && e !== null && "message" in e ? `${e.message}` : "not an Error" }
            }
          }
        }
        """
      Then the property "thrown" of "pc" is "InvalidStateError: the connection is closed"
      And the property "connectionState" of "pc" is "closed"

  Rule: The module says whether WebRTC is there

    Scenario: WebRtc.available is true where the module is registered
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.WebRtc
        Item { objectName: "o"; property bool there: WebRtc.available }
        """
      Then the property "there" of "o" is true
