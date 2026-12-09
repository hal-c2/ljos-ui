# Sources:
#   https://doc.qt.io/qt-6/qml-qtwebsockets-websocket.html
#   https://doc.qt.io/qt-6/qtwebsockets-index.html
#   https://www.rfc-editor.org/rfc/rfc6455 (the opening handshake, text and binary frames, the closing handshake)
#   docs/ARCHITECTURE.md (§8.2: a source such as a WebSocket follows the application's lifecycle)
#   https://github.com/hal-c2/ljos-ui/issues/1140
# Verified on Qt 6.12.1 (qml6, offscreen).
#
# The server is the scenario's own, on the loopback interface: `$WS_SERVER`
# is its `ws://127.0.0.1:<port>`. A socket opened at `/echo` is sent back
# every message it sends, text as text and bytes as bytes; sent the text
# "bye", the server closes the connection instead. It agrees to the first
# subprotocol the client asks for, and answers a ping with a pong of the
# same payload. `/plain` is the same, but agrees to no subprotocol,
# whatever the client asks for. Any other path refuses the opening
# handshake.

Feature: WebSocket: a connection that both ends send messages on
  A `WebSocket` of `QtWebSockets` connects to its `url` while it is
  `active`, and its `status` says how far it got: Connecting, Open,
  Closing, Closed, or Error, with the reason in `errorString` until the
  socket is closed after it. Messages arrive as `textMessageReceived` and
  `binaryMessageReceived`. The connection runs on a thread of the
  platform and what arrives wakes the application, which does no work
  while it waits.

  Rule: An active socket with a url opens, and carries messages both ways

    @qt-parity
    Scenario: An active socket opens
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        Item {
          id: root; objectName: "root"
          property bool open: ws.status === WebSocket.Open
          WebSocket { id: ws; url: "$WS_SERVER/echo"; active: true }
        }
        """
      Then the property "open" of "root" becomes true within 3000 milliseconds

    @qt-parity
    Scenario: A text message sent comes back as text
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"; active: true
          property bool open: status === WebSocket.Open
          property string got: ""
          onTextMessageReceived: (message) => got = message
        }
        """
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      When the method "sendTextMessage" of "ws" is called with "héllo"
      Then the property "got" of "ws" becomes "héllo" within 3000 milliseconds

    @qt-parity
    Scenario: Bytes sent come back as bytes
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"; active: true
          property bool open: status === WebSocket.Open
          property string got: ""
          function sendBytes() { sendBinaryMessage(new Uint8Array([0, 7, 255]).buffer) }
          onBinaryMessageReceived: (message) => got = Array.from(new Uint8Array(message)).join(",")
        }
        """
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      When the method "sendBytes" of "ws" is called
      Then the property "got" of "ws" becomes "0,7,255" within 3000 milliseconds

    @qt-parity
    Scenario: A socket made active later opens then
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"
          property bool open: status === WebSocket.Open
          function start() { active = true }
        }
        """
      When 200 milliseconds pass
      Then the property "open" of "ws" is false
      When the method "start" of "ws" is called
      Then the property "open" of "ws" becomes true within 3000 milliseconds

    @qt-parity
    Scenario: A string sent as bytes is its UTF-8, and what is not bytes is not sent
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"; active: true
          property bool open: status === WebSocket.Open
          property string sent: ""
          property string got: ""
          function sendAll() { sent = [sendBinaryMessage(42), sendBinaryMessage({}), sendBinaryMessage("é")].join(" ") }
          onBinaryMessageReceived: (message) => got += Array.from(new Uint8Array(message)).join(",") + " "
        }
        """
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      When the method "sendAll" of "ws" is called
      Then the property "got" of "ws" becomes "195,169 " within 3000 milliseconds
      And the property "sent" of "ws" is "0 0 2"
      And the property "open" of "ws" is true

    @qt-parity
    Scenario: An answer comes back before a later timer fires
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        Item {
          id: root; objectName: "root"
          property bool open: ws.status === WebSocket.Open
          property string got: ""
          property string verdict: ""
          function start() { ping.start(); deadline.start() }
          WebSocket { id: ws; url: "$WS_SERVER/echo"; active: true; onTextMessageReceived: (message) => root.got = message }
          Timer { id: ping; interval: 100; onTriggered: ws.sendTextMessage("ping") }
          Timer { id: deadline; interval: 400; onTriggered: root.verdict = root.got === "ping" ? "answered" : "timed out" }
        }
        """
      Then the property "open" of "root" becomes true within 3000 milliseconds
      When the method "start" of "root" is called
      And 500 milliseconds pass
      Then the property "verdict" of "root" is "answered"

  Rule: A change signal carries the new value

    @qt-parity
    Scenario: statusChanged says the status the socket is in now
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"; active: true
          property string seen: ""
          onStatusChanged: (status) => seen += status + " "
        }
        """
      Then the property "seen" of "ws" becomes "0 1 " within 3000 milliseconds

    @qt-parity
    Scenario: activeChanged says whether the socket is active now
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"
          property string seen: ""
          onActiveChanged: (isActive) => seen += isActive + " "
          function toggle() { active = !active }
        }
        """
      When the method "toggle" of "ws" is called
      And the method "toggle" of "ws" is called
      Then the property "seen" of "ws" is "true false "

  Rule: A socket asks for subprotocols, and says which one the server chose

    @qt-parity
    Scenario: The server chooses one of the subprotocols asked for
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"; active: true
          requestedSubprotocols: ["v2.echo", "v1.echo"]
          property bool open: status === WebSocket.Open
        }
        """
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      And the property "negotiatedSubprotocol" of "ws" is "v2.echo"

    # Qt's description of its types has `requestedSubprotocols` as a
    # `QStringList`, which a single string written for it is the list of.
    @qt-parity @qt-table
    Scenario: One subprotocol written as a string is asked for
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"; active: true
          requestedSubprotocols: "v1.echo"
          property bool open: status === WebSocket.Open
        }
        """
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      And the property "negotiatedSubprotocol" of "ws" is "v1.echo"

    @qt-parity
    Scenario: A socket that asks for none has none
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"; active: true
          property bool open: status === WebSocket.Open
        }
        """
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      And the property "negotiatedSubprotocol" of "ws" is ""

    # `requestedSubprotocols` is a `list<string>`: one value a script gives
    # it is the list of that value, made text.
    @qt-parity
    Scenario: A script that gives one subprotocol asks for that one
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"
          property bool open: status === WebSocket.Open
          property string asked
          Component.onCompleted: {
            requestedSubprotocols = 7
            asked = requestedSubprotocols.length + " " + typeof requestedSubprotocols[0]
            requestedSubprotocols = "v1.echo"
            active = true
          }
        }
        """
      Then the property "asked" of "ws" is "1 string"
      And the property "open" of "ws" becomes true within 3000 milliseconds
      And the property "negotiatedSubprotocol" of "ws" is "v1.echo"

    @qt-parity
    Scenario: A socket whose server chooses none of those asked for opens with none
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/plain"; active: true
          requestedSubprotocols: ["v2.echo", "v1.echo"]
          property bool open: status === WebSocket.Open
        }
        """
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      And the property "negotiatedSubprotocol" of "ws" is ""

  Rule: A ping is answered with a pong, which says how long it took

    @qt-parity
    Scenario: A ping's payload comes back with its pong
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"; active: true
          property bool open: status === WebSocket.Open
          property string got: ""
          function pingBytes() { ping(new Uint8Array([1, 2, 3]).buffer) }
          onPong: (elapsedTime, payload) => got = (elapsedTime >= 0) + " " + Array.from(new Uint8Array(payload)).join(",")
        }
        """
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      When the method "pingBytes" of "ws" is called
      Then the property "got" of "ws" becomes "true 1,2,3" within 3000 milliseconds

    @qt-parity
    Scenario: A ping without a payload has a pong without one
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"; active: true
          property bool open: status === WebSocket.Open
          property int got: -1
          onPong: (elapsedTime, payload) => got = payload.byteLength
        }
        """
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      When the method "ping" of "ws" is called
      Then the property "got" of "ws" becomes 0 within 3000 milliseconds

  Rule: A socket closes when it is made inactive, or when its server closes it

    @qt-parity
    Scenario: Made inactive, an open socket closes
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"; active: true
          property bool open: status === WebSocket.Open
          property bool closed: status === WebSocket.Closed
          function stop() { active = false }
        }
        """
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      When the method "stop" of "ws" is called
      Then the property "closed" of "ws" becomes true within 3000 milliseconds

    @qt-parity
    Scenario: The server closing the connection closes the socket
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"; active: true
          property bool open: status === WebSocket.Open
          property string seen: ""
          onStatusChanged: if (status !== WebSocket.Connecting && status !== WebSocket.Open) seen += ["Closing", "Closed"][status - WebSocket.Closing] + " "
        }
        """
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      When the method "sendTextMessage" of "ws" is called with "bye"
      Then the property "seen" of "ws" becomes "Closing Closed " within 3000 milliseconds

    @qt-parity
    Scenario: Made inactive while another url opens, the socket forgets what was negotiated
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"; active: true
          requestedSubprotocols: ["v1.echo"]
          property bool open: status === WebSocket.Open
          property bool closed: status === WebSocket.Closed
          function elsewhereThenStop() { url = "$WS_SERVER/echo?elsewhere"; active = false }
        }
        """
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      And the property "negotiatedSubprotocol" of "ws" is "v1.echo"
      When the method "elsewhereThenStop" of "ws" is called
      Then the property "closed" of "ws" is true
      And the property "negotiatedSubprotocol" of "ws" is ""

    # What a handler that opens the socket again while it closes sees is
    # Ljós's own, as for a failed connection below: nothing said after the
    # handler undoes what it opened.
    @ljos-only
    Scenario: A handler of the forgotten subprotocol that opens another url keeps the socket opening
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"; active: true
          requestedSubprotocols: ["v1.echo"]
          property bool open: status === WebSocket.Open
          property string seen: ""
          onStatusChanged: seen += ["Connecting", "Open", "Closing", "Closed", "Error"][status] + " "
          onNegotiatedSubprotocolChanged: if (negotiatedSubprotocol === "" && seen.indexOf("Closing") >= 0) ws.url = "$WS_SERVER/echo?again"
        }
        """
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      When the method "sendTextMessage" of "ws" is called with "bye"
      Then the property "seen" of "ws" becomes "Connecting Open Closing Connecting Open " within 3000 milliseconds

  Rule: A socket that cannot open says why, then is closed

    @qt-parity
    Scenario: A server that refuses the opening handshake
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/nobody-here"; active: true
          property string seen: ""
          property bool said: false
          onStatusChanged: {
            seen += ["Connecting", "Open", "Closing", "Closed", "Error"][status] + " "
            if (status === WebSocket.Error) said = errorString.length > 0
          }
        }
        """
      Then the property "seen" of "ws" becomes "Connecting Error Closed " within 3000 milliseconds
      And the property "said" of "ws" is true
      And the property "errorString" of "ws" is ""

    # Qt 6.11 says a failed connection in another order (Closed, then the
    # reason, then Error), so what a handler that opens the socket again
    # sees is Ljós's own.
    @ljos-only
    Scenario: A handler of the reason that opens another url keeps the socket opening
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/nobody-here"; active: true
          property string seen: ""
          onStatusChanged: seen += ["Connecting", "Open", "Closing", "Closed", "Error"][status] + " "
          onErrorStringChanged: if (ws.errorString.length > 0) ws.url = "$WS_SERVER/echo"
        }
        """
      Then the property "seen" of "ws" becomes "Connecting Open " within 3000 milliseconds

  Rule: What is sent on a socket that is not open is not sent, and the socket says why

    @qt-parity
    Scenario Outline: <call> on a socket that was never made active
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"
          property string seen: ""
          property string sent: ""
          onStatusChanged: (status) => seen += ["Connecting", "Open", "Closing", "Closed", "Error"][status] + " "
          function sendText() { sent = sendTextMessage("héllo") }
          function sendBytes() { sent = sendBinaryMessage(new Uint8Array([1, 2]).buffer) }
          function pingBytes() { ping(new Uint8Array([1, 2, 3]).buffer) }
        }
        """
      When the method "<call>" of "ws" is called
      Then the property "seen" of "ws" is "Error "
      And the property "errorString" of "ws" is "Messages can only be sent when the socket is open."
      And the property "sent" of "ws" is "<sent>"
      When 300 milliseconds pass
      Then the property "seen" of "ws" is "Error "
      And the property "active" of "ws" is false

      Examples:
        | call      | sent |
        | sendText  | 0    |
        | sendBytes | 0    |
        | pingBytes |      |

    # As for a failed connection above, what a handler that opens the
    # socket sees here is Ljós's own.
    @ljos-only
    Scenario: A handler of the reason that makes the socket active keeps it opening
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"
          property string seen: ""
          onStatusChanged: seen += ["Connecting", "Open", "Closing", "Closed", "Error"][status] + " "
          onErrorStringChanged: if (errorString.length > 0) active = true
          function sendText() { sendTextMessage("héllo") }
        }
        """
      When the method "sendText" of "ws" is called
      Then the property "seen" of "ws" becomes "Connecting Open " within 3000 milliseconds

  # Qt has no application lifecycle for a WebSocket to follow: it stays
  # connected while the application is hidden, until the system ends it.
  @ljos-only
  Rule: A socket follows the application's lifecycle

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtWebSockets
        WebSocket {
          id: ws; objectName: "ws"; url: "$WS_SERVER/echo"; active: true
          property bool open: status === WebSocket.Open
          property bool closed: status === WebSocket.Closed
          property string got: ""
          onTextMessageReceived: (message) => got = message
        }
        """

    Scenario: Hidden, the application closes its socket
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      When the system says the application is "hidden"
      Then the property "closed" of "ws" becomes true within 3000 milliseconds
      And the property "active" of "ws" is true

    Scenario: Shown again, the application opens its socket again
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      When the system says the application is "hidden"
      Then the property "closed" of "ws" becomes true within 3000 milliseconds
      When the system says the application is "active"
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      When the method "sendTextMessage" of "ws" is called with "back"
      Then the property "got" of "ws" becomes "back" within 3000 milliseconds

    Scenario: Behind another window, the application keeps its socket open
      Then the property "open" of "ws" becomes true within 3000 milliseconds
      When the system says the application is "inactive"
      And 200 milliseconds pass
      Then the property "open" of "ws" is true

  @ljos-only
  Rule: A file in Ljós's dialect connects as one in Qt's does

    # It imports the socket from Ljos.Net: QtWebSockets, whose place
    # Ljos.Net takes, is `ljos-qt-import` in a `.ljos` file
    # (features/language/ljos-files.feature).
    Scenario: Ljós's own module has the socket
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Net
        Item {
          objectName: "root"
          property bool open: ws.status === WebSocket.Open
          WebSocket { id: ws; url: "$WS_SERVER/echo"; active: true }
        }
        """
      Then the property "open" of "root" becomes true within 3000 milliseconds
