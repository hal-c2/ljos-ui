# Sources:
#   docs/ARCHITECTURE.md (section 7.9, "Messages")
#   https://html.spec.whatwg.org/multipage/comms.html#messageevent
# Ljós's own: Qt's way between a page and its QML is QtWebChannel, which
# this is not.
# Every page here is a file beside the QML: nothing is fetched from the
# internet. A run without a web engine leaves these scenarios out and
# says why.

@ljos-only @chromium
Feature: A page and its view send each other messages
  A page in a WebEngineView reaches the QML that shows it through the
  `ljosHost` object every top-level document gets: `ljosHost.postMessage(value)`
  emits the view's `messageReceived(message)`, and the view's
  `postMessage(value)` comes to the page as a `message` event on
  `ljosHost`, its `data` the value. A value goes as JSON does, so what
  arrives is a copy. Nothing goes through the console, and only the page
  the view shows takes part: a frame inside it has no `ljosHost`.

  Background:
    Given the text file "talk.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      ljosHost.addEventListener("message", e => {
        document.title = "heard " + e.data.question
        ljosHost.postMessage({ answer: e.data.question * 2 })
      })
      ljosHost.postMessage({ hello: "view", list: [1, "two", true, null] })
      </script></body></html>
      """

  @api-QtWebEngine.WebEngineView.messageReceived
  Scenario: What a page posts reaches its view as a value
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        objectName: "view"
        width: 200; height: 100
        property string seen: ""
        property int consoled: 0
        url: Qt.resolvedUrl("talk.html")
        onMessageReceived: message => seen += (seen ? " " : "") + message.hello + ":" + message.list.join(",")
        onJavaScriptConsoleMessage: consoled += 1
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "view:1,two,true,"
    And the property "consoled" of "view" is 0

  @api-QtWebEngine.WebEngineView.postMessage @api-QtWebEngine.WebEngineView.messageReceived
  Scenario: What the view posts reaches its page, which answers
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: Qt.resolvedUrl("talk.html")
        onMessageReceived: message => seen += (seen ? " " : "") + ("answer" in message ? message.answer : message.hello)
        function ask() { view.postMessage({ question: 21 }) }
      }
      """
    When 2 seconds pass
    And the method "ask" of "view" is called
    And 1 second passes
    Then the property "title" of "view" is "heard 21"
    And the property "seen" of "view" is "view 42"

  @api-QtWebEngine.WebEngineView.postMessage
  Scenario: Messages arrive in the order they were posted
    Given the text file "order.html":
      """
      <!doctype html>
      <html><head><title></title></head><body><script>
      ljosHost.onmessage = e => {
        document.title += e.data
        if (document.title.length === 3) ljosHost.postMessage(document.title)
      }
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: Qt.resolvedUrl("order.html")
        onMessageReceived: message => seen = message
        function send() { view.postMessage("a"); view.postMessage("b"); view.postMessage("c") }
      }
      """
    When 2 seconds pass
    And the method "send" of "view" is called
    And 1 second passes
    Then the property "seen" of "view" is "abc"

  @api-QtWebEngine.WebEngineView.postMessage
  Scenario: A value that cannot go as JSON is refused where it is posted
    Given the text file "refuse.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      try { ljosHost.postMessage(() => 1); document.title = "sent" }
      catch (e) { document.title = e.name }
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string refused: ""
        property int seen: 0
        url: Qt.resolvedUrl("refuse.html")
        onMessageReceived: seen += 1
        function send() {
          try { view.postMessage(undefined) } catch (e) { refused = "refused" }
        }
      }
      """
    When 2 seconds pass
    And the method "send" of "view" is called
    Then the property "title" of "view" is "TypeError"
    And the property "seen" of "view" is 0
    And the property "refused" of "view" is "refused"

  Scenario: A frame inside the page has no way to the view
    Given the text file "framed.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body>
      <iframe srcdoc="<script>parent.document.title = typeof ljosHost</script>"></iframe>
      </body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        objectName: "view"
        width: 200; height: 100
        url: Qt.resolvedUrl("framed.html")
      }
      """
    When 2 seconds pass
    Then the property "title" of "view" is "undefined"
