# Sources:
#   https://doc.qt.io/qt-6/qml-qtwebengine-webengineview.html
#   https://doc.qt.io/qt-6/qtwebengine-platform-notes.html
#   https://developer.android.com/reference/android/webkit/WebView
#   https://developer.android.com/reference/android/webkit/WebViewClient
#   https://developer.android.com/reference/android/webkit/WebChromeClient
#   https://html.spec.whatwg.org/multipage/iframe-embed-object.html#attr-iframe-sandbox
#   https://developer.android.com/reference/android/webkit/JavascriptInterface
#   docs/ARCHITECTURE.md (§7.9: the system's WebView on Android)
#   https://github.com/hal-c2/ljos-ui/issues/1411
# On a phone a WebEngineView shows its page with the system's WebView, the
# same QML as on the desktop, where CEF shows it (web-view.feature). These
# need the phone: `mise run features:android features/webengine/android-web-view.feature`.
# Every page is the QML's own HTML: nothing is fetched from the internet.
# A WebView on an emulator drawing in software takes seconds to start and
# to load, longer on some runs than others, so each scenario waits for what
# it expects to come rather than for a fixed time (#1457).
@ljos-only @android
Feature: A web page in a WebEngineView on a phone
  The application's QML imports QtWebEngine on Android as it does on the
  desktop. The page is the system's WebView's, drawn into the scene as one
  more item; the view says how its loads go, runs scripts in the page and
  hands back what they give, hears what the page writes to its console,
  talks with the page through `ljosHost` as on the desktop
  (host-messages.feature), and keeps a sandboxed frame in its sandbox.

  @api-QtWebEngine.WebEngineView.loadHtml @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineView.loadProgress
  Scenario: Html given to the view loads, says so, and takes its title
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Window {
        visible: true; width: 300; height: 200
        WebEngineView {
          id: view; objectName: "view"
          anchors.fill: parent
          property string seen: ""
          onLoadingChanged: info => seen += (seen ? " " : "") + info.status + ":" + info.errorCode
          Component.onCompleted: loadHtml("<!doctype html><title>On a phone</title><body style='background:#0f0'>")
        }
      }
      """
    Then the property "seen" of "view" becomes "0:0 2:200" within 20000 milliseconds
    And the property "title" of "view" is "On a phone"
    And the property "loading" of "view" is false
    And the property "loadProgress" of "view" is 100

  @api-QtWebEngine.WebEngineView.runJavaScript
  Scenario: A script run in the page hands its result back to its callback
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Window {
        visible: true; width: 300; height: 200
        WebEngineView {
          id: view; objectName: "view"
          anchors.fill: parent
          property string seen: ""
          onLoadingChanged: info => {
            if (info.status !== WebEngineView.LoadSucceededStatus) return
            runJavaScript("document.title", r => seen += r)
            runJavaScript("1 + 2", r => seen += " " + r + " " + typeof r)
            runJavaScript("({a: 1, b: [2, 3]})", r => seen += " " + r.a + "/" + r.b.join("/"))
            runJavaScript("throw new Error('x')", r => seen += " " + String(r))
          }
          Component.onCompleted: loadHtml("<!doctype html><title>Scripted</title>")
        }
      }
      """
    Then the property "seen" of "view" becomes "Scripted 3 number 1/2/3 undefined" within 20000 milliseconds

  @api-QtWebEngine.WebEngineView.javaScriptConsoleMessage
  Scenario: What the page writes to its console reaches the view with its level
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Window {
        visible: true; width: 300; height: 200
        WebEngineView {
          id: view; objectName: "view"
          anchors.fill: parent
          property string seen: ""
          onJavaScriptConsoleMessage: (level, message, line, source) =>
            seen += (seen ? " " : "") + level + ":" + message
          Component.onCompleted: loadHtml("<!doctype html><script>console.log('hi'); console.warn('careful'); console.error('broken')</script>")
        }
      }
      """
    Then the property "seen" of "view" becomes "0:hi 1:careful 2:broken" within 20000 milliseconds

  @api-QtWebEngine.WebEngineView.postMessage @api-QtWebEngine.WebEngineView.messageReceived
  Scenario: A page and its view send each other messages
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Window {
        visible: true; width: 300; height: 200
        WebEngineView {
          id: view; objectName: "view"
          anchors.fill: parent
          property string seen: ""
          onMessageReceived: message => seen += (seen ? " " : "") + ("answer" in message ? message.answer : message.hello)
          function ask() { view.postMessage({ question: 21 }) }
          Component.onCompleted: loadHtml(
            "<!doctype html><title>waiting</title><script>" +
            "ljosHost.addEventListener('message', e => {" +
            "  document.title = 'heard ' + e.data.question;" +
            "  ljosHost.postMessage({ answer: e.data.question * 2 }) });" +
            "ljosHost.postMessage({ hello: 'view' })</script>")
        }
      }
      """
    Then the property "seen" of "view" becomes "view" within 20000 milliseconds
    When the method "ask" of "view" is called
    Then the property "title" of "view" becomes "heard 21" within 20000 milliseconds
    And the property "seen" of "view" becomes "view 42" within 20000 milliseconds

  # The page's pictures come through a reader the view's size, on a thread of
  # their own, and each new size makes a new reader. The old one was closed
  # while that thread was still handing over a picture taken from it, which
  # closed the picture too, and the application died reading it (#1457). A
  # page that keeps drawing while its view keeps changing size meets that.
  Scenario: A view resized again and again while its page draws lives on
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Window {
        visible: true; width: 300; height: 200
        WebEngineView {
          id: view; objectName: "view"
          width: 280; height: 180
          property int resizes: 0
          property string seen: ""
          onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus) sizes.start() }
          Timer {
            id: sizes; interval: 16; repeat: true
            onTriggered: {
              view.width = view.width === 280 ? 200 : 280
              view.height = view.height === 180 ? 120 : 180
              if (++view.resizes === 120) { stop(); view.runJavaScript("document.title", r => view.seen = r) }
            }
          }
          Component.onCompleted: loadHtml("<!doctype html><title>still drawing</title><style>" +
            "@keyframes turn { to { transform: rotate(1turn) } }" +
            "div { width: 80px; height: 80px; background: #08f; animation: turn 0.5s linear infinite }" +
            "</style><div></div>")
        }
      }
      """
    Then the property "seen" of "view" becomes "still drawing" within 30000 milliseconds
    And the property "resizes" of "view" is 120

  # Every frame sees the bridge the system WebView gives a page, but only
  # the page itself holds what a message needs to get through.
  @api-QtWebEngine.WebEngineView.messageReceived
  Scenario: A frame inside the page has no way to the view
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Window {
        visible: true; width: 300; height: 200
        WebEngineView {
          id: view; objectName: "view"
          anchors.fill: parent
          property int heard: 0
          onMessageReceived: heard += 1
          Component.onCompleted: loadHtml(
            "<!doctype html><title>waiting</title><iframe srcdoc=\"<script>" +
            "for (const k of Object.getOwnPropertyNames(globalThis))" +
            "  try { globalThis[k].post('guess', '{}') } catch (e) {}" +
            "parent.document.title = typeof ljosHost</script>\"></iframe>")
        }
      }
      """
    Then the property "title" of "view" becomes "undefined" within 20000 milliseconds
    And the property "heard" of "view" is 0

  # A frame sandboxed with scripts allowed runs them, at an opaque origin:
  # it cannot reach the page around it, and what it posts comes from "null".
  Scenario: A sandboxed frame runs its scripts and cannot reach the page around it
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Window {
        visible: true; width: 300; height: 200
        WebEngineView {
          id: view; objectName: "view"
          anchors.fill: parent
          property string seen: ""
          onJavaScriptConsoleMessage: (level, message, line, source) => seen = message
          Component.onCompleted: loadHtml(
            "<!doctype html><script>window.secret = 'kept';" +
            "addEventListener('message', e => console.log(e.origin + ' ' + e.data))</script>" +
            "<iframe sandbox='allow-scripts' srcdoc=\"<script>" +
            "let reached; try { reached = parent.secret } catch (e) { reached = 'refused' }" +
            "parent.postMessage(reached, '*')</script>\"></iframe>")
        }
      }
      """
    Then the property "seen" of "view" becomes "null refused" within 20000 milliseconds

  @api-QtWebEngine.WebEngineView.loadingChanged
  Scenario: A page that cannot be found fails to load and says why
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Window {
        visible: true; width: 300; height: 200
        WebEngineView {
          id: view; objectName: "view"
          anchors.fill: parent
          property string seen: ""
          onLoadingChanged: info => {
            if (info.status === WebEngineView.LoadFailedStatus)
              seen = info.errorCode + " " + info.errorString + " " + info.errorDomain
          }
          url: "file:///android_asset/not-there.html"
        }
      }
      """
    Then the property "seen" of "view" becomes "-6 net::ERR_FILE_NOT_FOUND 1" within 20000 milliseconds
