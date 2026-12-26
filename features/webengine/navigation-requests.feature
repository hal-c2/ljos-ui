# Sources:
#   https://doc.qt.io/qt-6/qml-qtwebengine-webengineview.html
#   https://doc.qt.io/qt-6/qml-qtwebengine-webenginenavigationrequest.html
#   https://doc.qt.io/qt-6/qwebenginenavigationrequest.html
# Verified on Qt 6.12.0 (qml6, offscreen).
# Every page here is a file beside the QML or on the scenario's own web
# server: nothing is fetched from the internet. A run without a web engine
# leaves these scenarios out and says why.

@qt-parity @chromium
Feature: A view is asked before its page goes somewhere
  Before a page goes anywhere, a WebEngineView emits navigationRequested
  with a WebEngineNavigationRequest: where it goes (url), whether the
  page itself or a frame in it goes (isMainFrame) and why
  (navigationType). The handler accepts or rejects it there and then; a
  request nobody rejects is accepted. A rejected request leaves the page
  where it was.

  Background:
    Given the text file "page.html":
      """
      <!doctype html>
      <html><head><title>Fixture Page</title></head>
      <body style="margin:0">
      <a href="second.html" style="display:block; height:50px; background:#ff0000"></a>
      <form action="second.html"><button style="display:block; width:200px; height:50px"></button></form>
      </body></html>
      """
    And the text file "second.html":
      """
      <!doctype html>
      <html><head><title>Second Page</title></head><body></body></html>
      """

  @api-QtWebEngine.WebEngineView.navigationRequested @api-QtWebEngine.WebEngineNavigationRequest.navigationType @api-QtWebEngine.WebEngineNavigationRequest.isMainFrame @api-QtWebEngine.WebEngineNavigationRequest.url
  Scenario: A URL given to the view is asked for before its load starts
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        onNavigationRequested: request => seen += "ask:" + request.navigationType + ":"
          + request.isMainFrame + ":" + request.url.toString().endsWith("/page.html")
        onLoadingChanged: info => seen += " load:" + info.status
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "ask:1:true:true load:0 load:2"

  @api-QtWebEngine.WebEngineNavigationRequest.navigationType
  Scenario Outline: A page asked to go somewhere says why
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property bool loaded: false
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus) loaded = true }
        onNavigationRequested: request => { if (loaded) seen += request.navigationType }
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, <y>
    And the user releases the pointer at 100, <y>
    And 2 seconds pass
    Then the property "seen" of "view" is "<type>"
    And the property "title" of "view" is "Second Page"

    Examples:
      | what            | y  | type |
      | a link clicked  | 25 | 0    |
      | a form sent     | 75 | 2    |

  @api-QtWebEngine.WebEngineNavigationRequest.navigationType
  Scenario: Reloading asks as a reload
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property int loads: 0
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus && ++loads === 1) reload() }
        onNavigationRequested: request => seen += (seen ? " " : "") + request.navigationType
      }
      """
    Then the property "loads" of "view" becomes 2 within 10000 milliseconds
    And the property "seen" of "view" is "1 4"

  @api-QtWebEngine.WebEngineNavigationRequest.isMainFrame
  Scenario: A frame in the page asks as a frame of the page
    Given the text file "framed.html":
      """
      <!doctype html>
      <html><body><iframe src="second.html" width="50" height="20"></iframe></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: Qt.resolvedUrl("framed.html")
        onNavigationRequested: request => { if (!request.isMainFrame)
          seen = request.navigationType + ":" + request.url.toString().endsWith("/second.html") }
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "5:true"

  @api-QtWebEngine.WebEngineNavigationRequest.reject
  Scenario: A link whose request is rejected leaves the page where it was
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property bool loaded: false
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (loaded) seen += (seen ? " " : "") + info.status + ":" + info.errorCode
          if (info.status === WebEngineView.LoadSucceededStatus) loaded = true }
        onNavigationRequested: request => { if (loaded) request.reject() }
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 25
    And the user releases the pointer at 100, 25
    And 2 seconds pass
    Then the property "seen" of "view" is "0:0 1:-3"
    And the property "title" of "view" is "Fixture Page"

  # The page's image comes only after its script asked to go elsewhere, so
  # its own load is still going then.
  @api-QtWebEngine.WebEngineNavigationRequest.reject @api-QtWebEngine.WebEngineView.loadingChanged
  Scenario: A page kept from going elsewhere before it is done goes on loading
    Given the web server serves the text file "goes.html":
      """
      <!doctype html><html><head><title>Goes</title></head><body><img src="/held"><script>
      setTimeout(() => location.href = "elsewhere.html", 200)
      setTimeout(() => document.images[0].removeAttribute("src"), 600)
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
        url: "$SERVER/goes.html"
        onLoadingChanged: info => seen += (seen ? " " : "") + info.status
        onNavigationRequested: request => { if (request.url.toString().endsWith("/elsewhere.html")) {
          seen += " asked"; request.reject() } }
      }
      """
    Then the property "seen" of "view" becomes "0 asked 2" within 10000 milliseconds
    And the property "title" of "view" becomes "Goes" within 10000 milliseconds
    And the property "loading" of "view" becomes false within 10000 milliseconds

  @api-QtWebEngine.WebEngineNavigationRequest.reject @api-QtWebEngine.WebEngineView.url
  Scenario: A link after a URL within the same page is still asked for
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property bool moved: false
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus && !moved) {
          moved = true; url = Qt.resolvedUrl("page.html#below") } }
        onNavigationRequested: request => { if (request.url.toString().endsWith("/second.html")) {
          seen = "asked"; request.reject() } }
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 25
    And the user releases the pointer at 100, 25
    And 2 seconds pass
    Then the property "seen" of "view" is "asked"
    And the property "title" of "view" is "Fixture Page"

  @api-QtWebEngine.WebEngineNavigationRequest.navigationType
  Scenario: Reloading after a URL within the same page is asked for
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property bool moved: false
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus && !moved) {
          moved = true; url = Qt.resolvedUrl("page.html#below") } }
        onNavigationRequested: request => {
          if (request.navigationType === WebEngineNavigationRequest.ReloadNavigation) seen = "asked" }
      }
      """
    When 2 seconds pass
    And the method "reload" of "view" is called
    And 2 seconds pass
    Then the property "seen" of "view" is "asked"
    And the property "loading" of "view" is false

  # The page is never answered, so the view has shown none when it is asked;
  # a load that goes on all the same is given up, for the text to show it.
  @api-QtWebEngine.WebEngineNavigationRequest.navigationType @api-QtWebEngine.WebEngineNavigationRequest.reject @api-QtWebEngine.WebEngineView.reload
  Scenario Outline: Reloading a first page <when> is asked for, and does not load when rejected
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: "$SERVER/held"
        onNavigationRequested: request => {
          seen += (seen ? " " : "") + "ask:" + request.navigationType + ":" + request.isMainFrame + ":" + request.url.toString().endsWith("/held")
          if (request.navigationType === WebEngineNavigationRequest.ReloadNavigation) request.reject() }
        onLoadingChanged: info => {
          seen += " load:" + info.status
          news.start() }
        Timer { id: news; interval: 0; onTriggered: { <then> } }
        Timer { id: given; interval: 0; onTriggered: view.stop() }
      }
      """
    Then the property "seen" of "view" becomes "<seen>" within 10000 milliseconds
    When 1 second passes
    Then the property "seen" of "view" is "<seen>"
    And the property "loading" of "view" is false

    Examples:
      | when                   | then                                                                    | seen                                                        |
      | while it is on its way | if (view.loading) { view.reload(); given.start() }                      | ask:1:true:true load:0 ask:4:true:true load:1               |
      | that was stopped       | if (view.loading) view.stop(); else if (seen.length < 40) view.reload() | ask:1:true:true load:0 load:1 ask:4:true:true load:0 load:1 |

  @api-QtWebEngine.WebEngineNavigationRequest.reject @api-QtWebEngine.WebEngineView.url
  Scenario: A URL whose request is rejected leaves the view at the page before
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property bool loaded: false
        property bool stayed: url.toString().endsWith("/page.html")
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus && !loaded) {
          loaded = true; url = Qt.resolvedUrl("second.html") } }
        onNavigationRequested: request => { if (loaded) request.reject() }
      }
      """
    When 3 seconds pass
    Then the property "stayed" of "view" is true
    And the property "title" of "view" is "Fixture Page"

  # Its load never ran: the view says it began and that it was stopped, and
  # by then is back where it was.
  @api-QtWebEngine.WebEngineNavigationRequest.reject @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineView.loadProgress
  Scenario Outline: A navigation <what> that is rejected says so once the view is back
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        property string at: ""
        function look() { at = where() }
        function where() { return url.toString().split("/").pop().replace(".html", "") }
        function say(what) { seen += (seen ? " " : "") + what }
        function link(to) { runJavaScript("location.href = '" + to + "'") }
        url: Qt.resolvedUrl("page.html")
        property int loads: 0
        onNavigationRequested: request => { if (loads > 0) { say("ask"); request.reject() } }
        onUrlChanged: if (loads > 0) say(where())
        onLoadingChanged: info => {
          if (loads > 0) say(info.status + ":" + loading + ":" + where() + ":" + info.url.toString().split("/").pop())
          if (info.status === WebEngineView.LoadSucceededStatus) loads++ }
        function go() { <go> }
      }
      """
    Then the property "loads" of "view" becomes 1 within 10000 milliseconds
    When 1 second passes
    And the method "go" of "view" is called
    Then the property "seen" of "view" becomes "<seen>" within 10000 milliseconds
    When 1 second passes
    Then the property "seen" of "view" is "<seen>"
    When the method "look" of "view" is called
    Then the property "at" of "view" is "page"
    And the property "title" of "view" is "Fixture Page"
    And the property "loading" of "view" is false
    And the property "loadProgress" of "view" is 100

    Examples:
      | what           | go                                  | seen                                                                |
      | to a URL given | url = Qt.resolvedUrl("second.html") | second ask 0:false:second:second.html page 1:false:page:second.html |
      | by a link      | link("second.html")                 | ask 0:false:page:second.html 1:false:page:second.html               |

  @api-QtWebEngine.WebEngineNavigationRequest.reject @api-QtWebEngine.WebEngineView.url
  Scenario: A redirect that is rejected leaves the view at the page before
    Given the web server serves the text file "a.html":
      """
      <!doctype html><html><head><title>A</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        property string at: ""
        function look() { at = where() }
        function where() { return url.toString().replace("$SERVER/", "").replace(".html", "") }
        function say(what) { seen += (seen ? " " : "") + what }
        url: "$SERVER/a.html"
        onNavigationRequested: request => { if (request.navigationType === WebEngineNavigationRequest.RedirectNavigation) request.reject() }
        onLoadingChanged: info => { say(info.status + ":" + loading + ":" + where())
          if (info.status === WebEngineView.LoadSucceededStatus) url = "$SERVER/refused" }
      }
      """
    Then the property "seen" of "view" becomes "0:true:a 2:false:a 0:true:refused 1:false:a" within 10000 milliseconds
    When the method "look" of "view" is called
    Then the property "at" of "view" is "a"
    And the property "title" of "view" is "A"
    And the property "loading" of "view" is false
    And the property "loadProgress" of "view" is 100

  # There is no page to go back to, so the URL is what a reload asks for.
  @api-QtWebEngine.WebEngineNavigationRequest.reject @api-QtWebEngine.WebEngineView.reload
  Scenario: A view whose first URL is rejected keeps it, and loads it when reloaded
    Given the web server serves the text file "a.html":
      """
      <!doctype html><html><head><title>A</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        property string at: ""
        function look() { at = where() }
        function where() { return url.toString().replace("$SERVER/", "").replace(".html", "") }
        function say(what) { seen += (seen ? " " : "") + what }
        url: "$SERVER/a.html"
        property bool may: false
        onNavigationRequested: request => { say("ask:" + request.navigationType); if (!may) request.reject() }
        onLoadingChanged: info => say(info.status)
      }
      """
    Then the property "seen" of "view" becomes "ask:1 0 1" within 10000 milliseconds
    When the method "look" of "view" is called
    Then the property "at" of "view" is "a"
    And the property "title" of "view" is ""
    When the property "may" of "view" is set to true
    And the method "reload" of "view" is called
    Then the property "seen" of "view" becomes "ask:1 0 1 ask:4 0 2" within 10000 milliseconds
    And the property "title" of "view" becomes "A" within 10000 milliseconds
    When the method "look" of "view" is called
    Then the property "at" of "view" is "a"

  # The view had left for the page on its way; it stays with the one it shows.
  @api-QtWebEngine.WebEngineNavigationRequest.reject @api-QtWebEngine.WebEngineView.url
  Scenario: A URL that is rejected while another load waits ends that one
    Given the web server serves the text file "a.html":
      """
      <!doctype html><html><head><title>A</title></head><body></body></html>
      """
    And the web server serves the text file "b.html":
      """
      <!doctype html><html><head><title>B</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        property string at: ""
        function look() { at = where() }
        function where() { return url.toString().replace("$SERVER/", "").replace(".html", "") }
        function say(what) { seen += (seen ? " " : "") + what }
        url: "$SERVER/a.html"
        onNavigationRequested: request => { if (request.url.toString().endsWith("/b.html")) { say("ask"); request.reject() } }
        onLoadingChanged: info => { say(info.status + ":" + info.url.toString().split("/").pop())
          if (info.status === WebEngineView.LoadSucceededStatus) url = "$SERVER/held"
          else if (where() === "held") url = "$SERVER/b.html" }
      }
      """
    Then the property "seen" of "view" becomes "0:a.html 2:a.html 0:held ask 1:b.html" within 10000 milliseconds
    When 1 second passes
    Then the property "seen" of "view" is "0:a.html 2:a.html 0:held ask 1:b.html"
    When the method "look" of "view" is called
    Then the property "at" of "view" is "a"
    And the property "title" of "view" is "A"
    And the property "loading" of "view" is false

  # A script given as the URL runs in the page the view shows. It is no
  # navigation: a handler that rejects what it does not know is not asked,
  # and there is no load to hear of.
  @api-QtWebEngine.WebEngineView.navigationRequested @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineView.url
  Scenario Outline: A script given as the URL <what> runs, and nobody is asked
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property bool loaded: false
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        onNavigationRequested: request => { if (loaded) { seen += " asked"; request.reject() } }
        onLoadingChanged: info => {
          if (loaded) seen += " " + info.status
          else if (info.status === WebEngineView.LoadSucceededStatus) { loaded = true; go.start() }
        }
        Timer { id: go; interval: 1; onTriggered: view.url = "javascript:<script>" }
      }
      """
    Then the property "title" of "view" becomes "Ran" within 10000 milliseconds
    When 1 second passes
    Then the property "seen" of "view" is ""
    And the property "loading" of "view" is false

    Examples:
      | what                    | script                       |
      | that changes the page   | void(document.title = 'Ran') |
      | that gives another page | '<title>Ran</title>'         |

  @api-QtWebEngine.WebEngineView.url @api-QtWebEngine.WebEngineView.loadingChanged
  Scenario: A first URL that is a script runs in an empty page
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: "javascript:void(document.title = 'Ran')"
        onNavigationRequested: request => { seen += " asked"; request.reject() }
        onLoadingChanged: info => seen += " " + info.status
      }
      """
    Then the property "title" of "view" becomes "Ran" within 10000 milliseconds
    When 1 second passes
    Then the property "seen" of "view" is ""
    And the property "url" of "view" is ""

  @api-QtWebEngine.WebEngineView.url @api-QtWebEngine.WebEngineView.loadingChanged
  Scenario: A script given as the URL while a page is on its way lets it come
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property bool loaded: false
        property string seen: ""
        property string said: ""
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => {
          if (loaded) seen += " " + info.status + " " + info.url.toString().split("/").pop()
          else if (info.status === WebEngineView.LoadSucceededStatus) { loaded = true; go.start() }
        }
        onJavaScriptConsoleMessage: (level, message) => said += message
        Timer {
          id: go; interval: 1
          onTriggered: {
            view.url = Qt.resolvedUrl("second.html")
            view.url = "javascript:console.log('ran')"
          }
        }
      }
      """
    Then the property "seen" of "view" becomes " 0 second.html 2 second.html" within 10000 milliseconds
    And the property "title" of "view" becomes "Second Page" within 10000 milliseconds
    And the property "said" of "view" is "ran"

  @api-QtWebEngine.WebEngineNavigationRequest.action @api-QtWebEngine.WebEngineNavigationRequest.accept
  Scenario: A request nobody answers is accepted
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property bool loaded: false
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus) loaded = true }
        onNavigationRequested: request => { if (loaded) seen = "" + request.action }
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 25
    And the user releases the pointer at 100, 25
    And 2 seconds pass
    Then the property "seen" of "view" is "0"
    And the property "title" of "view" is "Second Page"

  # Qt hands a link to another application (mailto:) past
  # navigationRequested; a view here is asked about it first, so an
  # application can hand the link on itself or keep it from the system.
  @qt-diverges @api-QtWebEngine.WebEngineView.navigationRequested
  Scenario: A link to another application is asked for as a link
    Given the text file "mail.html":
      """
      <!doctype html>
      <html><head><title>Mail Page</title></head><body style="margin:0">
      <a href="mailto:someone@example.com" style="display:block; height:100px; background:#ff0000"></a>
      </body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: Qt.resolvedUrl("mail.html")
        onNavigationRequested: request => { if (request.url.toString().startsWith("mailto:")) {
          seen = request.url + " " + request.navigationType; request.reject() } }
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    And 1 second passes
    Then the property "seen" of "view" is "mailto:someone@example.com 0"
    And the property "title" of "view" is "Mail Page"
