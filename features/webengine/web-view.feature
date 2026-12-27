# Sources:
#   https://doc.qt.io/qt-6/qml-qtwebengine-webengineview.html
#   https://doc.qt.io/qt-6/qml-qtwebengine-webengineloadinginforequest.html
#   https://doc.qt.io/qt-6/qml-qtwebengine-webenginescript.html
#   https://doc.qt.io/qt-6/qml-qtwebengine-webenginescriptcollection.html
#   https://doc.qt.io/qt-6/qtwebengine-index.html
# Verified on Qt 6.11.2 (qml6, offscreen).
# Every page here is a file beside the QML or on the scenario's own web
# server: nothing is fetched from the internet. A run without a web engine
# leaves these scenarios out and says why.

@qt-parity @chromium
Feature: A web page in a WebEngineView
  A WebEngineView shows a live web page as one more item of the scene: it
  is laid out, clipped, moved and stacked like any other. It says where it
  is (url), what the page is called (title), how far a load has come
  (loading, loadProgress) and how each load ended (loadingChanged), keeps
  a history to go back and forward in, and runs scripts in the page.

  Background:
    Given the text file "page.html":
      """
      <!doctype html>
      <html><head><title>Fixture Page</title></head>
      <body style="margin:0; background:#00ff00"></body></html>
      """
    And the text file "second.html":
      """
      <!doctype html>
      <html><head><title>Second Page</title></head>
      <body style="margin:0; background:#0000ff"></body></html>
      """

  @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineView.title @api-QtWebEngine.WebEngineView.loadProgress
  Scenario: A page loads, says so, and takes its title
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => seen += (seen ? " " : "") + info.status + ":" + info.errorCode
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "0:0 2:200"
    And the property "title" of "view" is "Fixture Page"
    And the property "loading" of "view" is false
    And the property "loadProgress" of "view" is 100

  # WebEngineLoadingInfo is a value: a function that keeps it reads it
  # after its handler has returned, as a callback that runs later does.
  @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineLoadingInfo.url
  Scenario: A loading info kept by a function still says how its load went after the handler
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property var later: null
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => {
          if (info.status === WebEngineView.LoadSucceededStatus)
            later = () => String(info.url).endsWith("/page.html") + ":" + info.status + ":" + info.errorCode
        }
        function tell() { seen = later() }
      }
      """
    When 2 seconds pass
    And the method "tell" of "view" is called
    Then the property "seen" of "view" is "true:2:200"

  @api-QtWebEngine.WebEngineProfile.storageName @api-QtWebEngine.WebEngineProfile.offTheRecord
  Scenario: The first page of a new profile kept on disk loads
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        profile: WebEngineProfile { storageName: "FirstPage"; offTheRecord: false }
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => seen += (seen ? " " : "") + info.status + ":" + info.errorCode
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "0:0 2:200"
    And the property "title" of "view" is "Fixture Page"

  @api-QtWebEngine.WebEngineView.userScripts
  Scenario: What a view of a new profile is asked while the profile is made is kept
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        WebEngineProfile { id: kept; storageName: "Waiting"; offTheRecord: false }
        WebEngineView {
          objectName: "one"; width: 200; height: 100
          profile: kept; url: Qt.resolvedUrl("page.html")
        }
        WebEngineView {
          objectName: "two"; width: 200; height: 100
          profile: kept; property string seen: ""
          Component.onCompleted: {
            const s = WebEngine.script()
            s.name = "mark"
            s.sourceCode = "window.marked = 'yes'"
            s.injectionPoint = WebEngineScript.DocumentCreation
            s.worldId = WebEngineScript.MainWorld
            userScripts.insert(s)
            url = Qt.resolvedUrl("second.html")
          }
          onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus)
            runJavaScript("document.title + ' ' + window.marked", r => seen = r) }
        }
      }
      """
    When 2 seconds pass
    Then the property "title" of "one" is "Fixture Page"
    And the property "seen" of "two" is "Second Page yes"

  # The view is hidden as its first page starts: before its new profile is
  # ready, so before its browser is made.
  @api-QtQuick.Item.visible
  Scenario: A view hidden while its new profile is made shows its page hidden
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        width: 200; height: 100
        Item {
          id: box; anchors.fill: parent
          WebEngineView {
            objectName: "view"; anchors.fill: parent
            property string seen: ""
            profile: WebEngineProfile { storageName: "Hidden"; offTheRecord: false }
            url: Qt.resolvedUrl("page.html")
            onLoadingChanged: info => {
              if (info.status === WebEngineView.LoadStartedStatus)
                box.visible = false
              else if (info.status === WebEngineView.LoadSucceededStatus)
                runJavaScript("document.visibilityState", r => seen = r)
            }
          }
        }
      }
      """
    When 1 second passes
    And the storage of profile "Hidden" is ready
    And 1 second passes
    Then the property "seen" of "view" is "hidden"

  # CEF never readies storage it cannot set up, so a view stops waiting
  # for it in the end. A view that waits no time stops at once, before CEF
  # can have readied the storage. Its next page makes its browser again.
  @ljos-only @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineView.url
  Scenario: A view whose new profile was not ready in time fails its first page and loads its next
    Given a web view waits 0 seconds for a new profile's storage
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        objectName: "view"; width: 200; height: 100
        property string seen: ""
        profile: WebEngineProfile { storageName: "NotReady"; offTheRecord: false }
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => seen += (seen ? " " : "") + info.status + ":" + info.errorCode
        function next() { url = Qt.resolvedUrl("second.html") }
      }
      """
    When 1 second passes
    Then the property "seen" of "view" is "0:0 3:-2"
    And the log has a warning matching "cannot show .*page\.html: its profile's storage was not ready after 0 s"
    When the wait for a new profile's storage changes to 10 seconds
    And the method "next" of "view" is called
    And 2 seconds pass
    Then the property "seen" of "view" is "0:0 3:-2 0:0 2:200"
    And the property "title" of "view" is "Second Page"

  # A view waits as long as it was set to when it began: a wait set to no
  # time while it waits fails no page.
  @ljos-only @api-QtWebEngine.WebEngineView.loadingChanged
  Scenario: A view already waiting for its new profile keeps its wait when the wait is set shorter
    Given a new profile's storage is held unready
    And a web view waits 10 seconds for a new profile's storage
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        objectName: "view"; width: 200; height: 100
        property string seen: ""
        profile: WebEngineProfile { storageName: "Shortened"; offTheRecord: false }
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => seen += (seen ? " " : "") + info.status + ":" + info.errorCode
      }
      """
    When the wait for a new profile's storage changes to 0 seconds
    And 1 second passes
    Then the log has no warning matching "was not ready"
    And the property "seen" of "view" is "0:0"
    When the storage of profile "Shortened" is ready
    And 1 second passes
    Then the property "seen" of "view" is "0:0 2:200"
    And the log has no warning matching "was not ready"

  # Its next page fails as its first did, for the same reason, and the
  # view loads the page after the profile is ready.
  @ljos-only @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineView.url
  Scenario: A view asked for its next page while its new profile is still not ready fails it too
    Given a new profile's storage is held unready
    And a web view waits 0 seconds for a new profile's storage
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        objectName: "view"; width: 200; height: 100
        property string seen: ""
        profile: WebEngineProfile { storageName: "StillNotReady"; offTheRecord: false }
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => seen += (seen ? " " : "") + info.status + ":" + info.errorCode
        function next() { url = Qt.resolvedUrl("second.html") }
      }
      """
    When 1 second passes
    Then the property "seen" of "view" is "0:0 3:-2"
    When the method "next" of "view" is called
    And 1 second passes
    Then the property "seen" of "view" is "0:0 3:-2 0:0 3:-2"
    When the storage of profile "StillNotReady" is ready
    And the method "next" of "view" is called
    And 2 seconds pass
    Then the property "seen" of "view" is "0:0 3:-2 0:0 3:-2 0:0 2:200"
    And the property "title" of "view" is "Second Page"

  # Qt runs it on the blank page its view starts with, and hands back 1. A
  # view of Ljós's has no page yet, and says so.
  @qt-diverges @api-QtWebEngine.WebEngineView.runJavaScript
  Scenario: A script asked of a view while its new profile is made has no page to run in
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        objectName: "view"; width: 200; height: 100
        property string early: ""
        profile: WebEngineProfile { storageName: "Early"; offTheRecord: false }
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => {
          if (info.status === WebEngineView.LoadStartedStatus)
            runJavaScript("1", r => early = String(r))
        }
      }
      """
    When 2 seconds pass
    Then the property "early" of "view" is "undefined"
    And the property "title" of "view" is "Fixture Page"

  @api-QtWebEngine.WebEngineView.url
  Scenario: A page is drawn where the view is
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Rectangle {
        width: 200; height: 100
        color: "#ff0000"
        WebEngineView {
          x: 100; width: 100; height: 100
          url: Qt.resolvedUrl("page.html")
        }
      }
      """
    When 2 seconds pass
    Then the pixel at 50, 50 of the window is "#ff0000"
    And the pixel at 150, 50 of the window is "#00ff00"

  @api-QtQuick.Item.grabToImage
  Scenario: A picture of the view holds the page it shows
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Rectangle {
        id: root; objectName: "root"
        width: 200; height: 100
        color: "#ff0000"
        property var asked: "not yet"
        function grab() { asked = view.grabToImage(r => shot.source = r.url) }
        WebEngineView {
          id: view
          width: 100; height: 100
          url: Qt.resolvedUrl("page.html")
        }
        Image { id: shot; x: 100 }
      }
      """
    When 2 seconds pass
    And the method "grab" of "root" is called
    And 1 second passes
    Then the property "asked" of "root" is true
    And the pixel at 150, 50 of the window is "#00ff00"

  @api-QtWebEngine.WebEngineView.url
  Scenario: A page that changes one part at a time is drawn whole after each change
    Given the text file "halves.html":
      """
      <!doctype html>
      <html><body style="margin:0; display:flex">
      <div id="a" style="width:100px; height:100px; background:#000000"></div>
      <div id="b" style="width:100px; height:100px; background:#000000"></div>
      </body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        url: Qt.resolvedUrl("halves.html")
        function paint(id, color) {
          runJavaScript("document.getElementById('" + id + "').style.background = '" + color + "'")
        }
      }
      """
    When 2 seconds pass
    And the method "paint" of "view" is called with "a", "#ff0000"
    And 1 second passes
    Then the pixel at 50, 50 of the window is "#ff0000"
    And the pixel at 150, 50 of the window is "#000000"
    When the method "paint" of "view" is called with "b", "#0000ff"
    And 1 second passes
    Then the pixel at 50, 50 of the window is "#ff0000"
    And the pixel at 150, 50 of the window is "#0000ff"
    When the method "paint" of "view" is called with "a", "#00ff00"
    And 1 second passes
    Then the pixel at 50, 50 of the window is "#00ff00"
    And the pixel at 150, 50 of the window is "#0000ff"
    When the method "paint" of "view" is called with "b", "#ffff00"
    And 1 second passes
    Then the pixel at 50, 50 of the window is "#00ff00"
    And the pixel at 150, 50 of the window is "#ffff00"

  @api-QtWebEngine.WebEngineView.loadingChanged
  Scenario: A file that is not there fails to load and says why
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: Qt.resolvedUrl("missing.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadFailedStatus)
          seen = info.errorCode + " " + info.errorString + " " + info.errorDomain }
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "-6 net::ERR_FILE_NOT_FOUND 1"
    And the property "loading" of "view" is false

  @api-QtWebEngine.WebEngineView.loadingChanged
  Scenario: The first page in a window is loaded once and succeeds
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Window {
        width: 200; height: 100; visible: true
        WebEngineView {
          id: view; objectName: "view"
          anchors.fill: parent
          property string seen: ""
          url: Qt.resolvedUrl("page.html")
          onLoadingChanged: info => seen += info.status
        }
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "02"

  @api-QtWebEngine.WebEngineView.url
  Scenario: A page the view was sent to that fails becomes the view's url
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property bool there: url.toString().endsWith("/missing.html")
        url: Qt.resolvedUrl("page.html")
        function follow() { runJavaScript("location.href = 'missing.html'") }
      }
      """
    When 2 seconds pass
    Then the property "there" of "view" is false
    When the method "follow" of "view" is called
    And 2 seconds pass
    Then the property "there" of "view" is true
    And the property "loading" of "view" is false

  @api-QtWebEngine.WebEngineView.newWindowRequested @api-QtWebEngine.WebEngineNewWindowRequest.destination
  Scenario: A page asking for a new window says what kind of window it asks for
    Given the text file "links.html":
      """
      <!doctype html>
      <html><body style="margin:0">
      <a href="second.html" target="_blank"
         style="display:block; height:50px; background:#ff0000"></a>
      <div onclick="window.open('second.html', '_blank', 'width=200,height=100')"
           style="height:50px; background:#0000ff"></div>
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
        property bool stayed: url.toString().endsWith("/links.html")
        url: Qt.resolvedUrl("links.html")
        onNewWindowRequested: request => seen += request.destination
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 25
    And the user releases the pointer at 100, 25
    And 1 second passes
    And the user presses the pointer at 100, 75
    And the user releases the pointer at 100, 75
    And 1 second passes
    And the user clicks at 100, 25 holding "Ctrl"
    And 1 second passes
    And the user clicks at 100, 25 holding "Shift"
    And 1 second passes
    Then the property "seen" of "view" is "1230"
    And the property "stayed" of "view" is true

  # A page opening a window the view opens in another keeps hold of it:
  # the page in the new view is the one the page opened, and can answer
  # it through window.opener.
  @api-QtWebEngine.WebEngineView.newWindowRequested @api-QtWebEngine.WebEngineNewWindowRequest.openIn
  Scenario: A page opened in another view can reach the page that opened it
    Given the text file "opener.html":
      """
      <!doctype html><html><head><title>waiting</title></head>
      <body style="margin:0"><div onclick="window.open('popup.html')" style="height:100px; background:#ff0000"></div>
      <script>addEventListener("message", m => document.title = m.data)</script></body></html>
      """
    And the text file "popup.html":
      """
      <!doctype html><html><head><title>popup</title></head><body><script>
      if (window.opener) window.opener.postMessage("heard", "*"); else document.title = "no opener"
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        WebEngineView {
          id: opener; width: 200; height: 100
          url: Qt.resolvedUrl("opener.html")
          onNewWindowRequested: request => request.openIn(popup)
        }
        WebEngineView { id: popup; y: 100; width: 200; height: 100 }
        property string seen: opener.title + " " + popup.title + " "
          + (popup.url.toString() === Qt.resolvedUrl("popup.html").toString())
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    And 2 seconds pass
    Then the property "seen" of "root" is "heard popup true"

  # The page that asked goes while the new window is being made: the view
  # it was to open in is given the page's address, as a view opened in
  # later is, so it shows the page on its own. Neither page reaches the
  # other: the one that asked gets no window to name, and the one opened
  # has no opener, however the browser orders the first one's going and
  # the second one's first script. On Qt that order decides: the window
  # may have its name, its opener, or neither.
  @qt-diverges @api-QtWebEngine.WebEngineView.newWindowRequested @api-QtWebEngine.WebEngineNewWindowRequest.openIn
  Scenario: A page opened in another view shows even when the page that opened it goes at once
    Given the text file "opener.html":
      """
      <!doctype html><html><head><title>waiting</title></head>
      <body style="margin:0"><div onclick="var w = window.open('popup.html'); if (w) w.name = 'named'" style="height:100px; background:#ff0000"></div></body></html>
      """
    And the text file "popup.html":
      """
      <!doctype html><html><head><title>popup</title></head><body><script>
      document.title = (window.opener ? "opener" : "no opener") + ", " + (window.name || "not named")
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        Loader {
          id: holder; width: 200; height: 100
          sourceComponent: WebEngineView {
            url: Qt.resolvedUrl("opener.html")
            onNewWindowRequested: request => { request.openIn(popup); holder.active = false }
          }
        }
        WebEngineView { id: popup; y: 100; width: 200; height: 100 }
        property string seen: holder.active + " " + popup.title + " "
          + (popup.url.toString() === Qt.resolvedUrl("popup.html").toString())
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    And 2 seconds pass
    Then the property "seen" of "root" is "false no opener, not named true"

  # A page lives in one profile: asked to open in a view of another, the
  # view stays as it was, and the page that asked gets no window.
  @api-QtWebEngine.WebEngineNewWindowRequest.openIn @api-QtWebEngine.WebEngineView.profile
  Scenario: A page asked to open in a view of another profile is not shown there
    Given the text file "opener.html":
      """
      <!doctype html><html><head><title>waiting</title></head>
      <body style="margin:0"><div onclick="document.title = window.open('popup.html') ? 'opened' : 'refused'" style="height:100px; background:#ff0000"></div></body></html>
      """
    And the text file "popup.html":
      """
      <!doctype html><html><head><title>popup</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        WebEngineProfile { id: other; storageName: "other"; offTheRecord: true }
        WebEngineView {
          id: opener; width: 200; height: 100
          profile: WebEngineProfile { storageName: "mine"; offTheRecord: true }
          url: Qt.resolvedUrl("opener.html")
          onNewWindowRequested: request => request.openIn(popup)
        }
        WebEngineView { id: popup; y: 100; width: 200; height: 100; profile: other }
        property string seen: popup.title + "|" + popup.url + "|" + (popup.profile === other)
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    And 2 seconds pass
    Then the property "seen" of "root" is "||true"

  # A view that is a row of a ListView or a Repeater goes with its row,
  # and the row can go in the handler. A Repeater destroys the row there
  # and then, a ListView at its next layout. Either way the page's own view
  # is going as it asks, so it gets no window. On Qt, as above, the order
  # the browser does it in decides.
  @qt-diverges @api-QtWebEngine.WebEngineView.newWindowRequested @api-QtWebEngine.WebEngineNewWindowRequest.openIn
  Scenario: A page whose ListView row goes as it opens a window gets none
    Given the text file "opener.html":
      """
      <!doctype html><html><head><title>waiting</title></head>
      <body style="margin:0"><div onclick="var w = window.open('popup.html'); if (w) w.name = 'named'" style="height:100px; background:#ff0000"></div></body></html>
      """
    And the text file "popup.html":
      """
      <!doctype html><html><head><title>popup</title></head><body><script>
      document.title = (window.opener ? "opener" : "no opener") + ", " + (window.name || "not named")
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        ListModel { id: tabs; ListElement { page: "opener.html" } }
        ListView {
          width: 200; height: 100; model: tabs
          delegate: WebEngineView {
            required property string page
            required property int index
            width: 200; height: 100
            url: Qt.resolvedUrl(page)
            onNewWindowRequested: request => { request.openIn(popup); tabs.remove(index) }
          }
        }
        WebEngineView { id: popup; y: 100; width: 200; height: 100 }
        property string seen: tabs.count + " " + popup.title
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    And 2 seconds pass
    Then the property "seen" of "root" is "0 no opener, not named"

  # The same of a row that is destroyed in the handler: on Qt the order the
  # browser does it in decides.
  @qt-diverges @api-QtWebEngine.WebEngineView.newWindowRequested @api-QtWebEngine.WebEngineNewWindowRequest.openIn
  Scenario: A page whose Repeater row goes as it opens a window gets none
    Given the text file "opener.html":
      """
      <!doctype html><html><head><title>waiting</title></head>
      <body style="margin:0"><div onclick="var w = window.open('popup.html'); if (w) w.name = 'named'" style="height:100px; background:#ff0000"></div></body></html>
      """
    And the text file "popup.html":
      """
      <!doctype html><html><head><title>popup</title></head><body><script>
      document.title = (window.opener ? "opener" : "no opener") + ", " + (window.name || "not named")
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        ListModel { id: tabs; ListElement { page: "opener.html" } }
        Repeater {
          width: 200; height: 100; model: tabs
          delegate: WebEngineView {
            required property string page
            required property int index
            width: 200; height: 100
            url: Qt.resolvedUrl(page)
            onNewWindowRequested: request => { request.openIn(popup); tabs.remove(index) }
          }
        }
        WebEngineView { id: popup; y: 100; width: 200; height: 100 }
        property string seen: tabs.count + " " + popup.title
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    And 2 seconds pass
    Then the property "seen" of "root" is "0 no opener, not named"

  # A row can be out of the model long before its delegate goes: while
  # `ListView.delayRemove` is true, and to the end of a remove transition.
  # Its page is there all that time, and opens windows as any other.
  @api-QtWebEngine.WebEngineView.newWindowRequested @api-QtWebEngine.WebEngineNewWindowRequest.openIn @api-QtQuick.ListView.remove
  Scenario: A page whose ListView row is still animating out opens a window as any other
    Given the text file "opener.html":
      """
      <!doctype html><html><head><title>waiting</title></head>
      <body style="margin:0"><div onclick="document.title = 'clicked'; setTimeout(function () { var w = window.open('popup.html'); if (w) w.name = 'named' }, 300)" style="height:100px; background:#ff0000"></div></body></html>
      """
    And the text file "popup.html":
      """
      <!doctype html><html><head><title>popup</title></head><body><script>
      document.title = (window.opener ? "opener" : "no opener") + ", " + (window.name || "not named")
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        ListModel { id: tabs; ListElement { page: "opener.html" } }
        ListView {
          width: 200; height: 100; model: tabs
          remove: Transition { NumberAnimation { property: "opacity"; to: 0; duration: 60000 } }
          delegate: WebEngineView {
            required property string page
            required property int index
            width: 200; height: 100
            url: Qt.resolvedUrl(page)
            onTitleChanged: if (title === "clicked") tabs.remove(index)
            onNewWindowRequested: request => request.openIn(popup)
          }
        }
        WebEngineView { id: popup; y: 100; width: 200; height: 100 }
        property string seen: tabs.count + " " + popup.title
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    And 2 seconds pass
    Then the property "seen" of "root" is "0 opener, named"

  # The remove transition is turned off once the row has left, so nothing
  # shows the row out and it goes at the next layout. On Qt, as above, the
  # order the browser does it in decides.
  @qt-diverges @api-QtWebEngine.WebEngineView.newWindowRequested @api-QtWebEngine.WebEngineNewWindowRequest.openIn @api-QtQuick.ListView.remove
  Scenario: A page whose ListView row goes without its remove transition gets no window
    Given the text file "opener.html":
      """
      <!doctype html><html><head><title>waiting</title></head>
      <body style="margin:0"><div onclick="var w = window.open('popup.html'); if (w) w.name = 'named'" style="height:100px; background:#ff0000"></div></body></html>
      """
    And the text file "popup.html":
      """
      <!doctype html><html><head><title>popup</title></head><body><script>
      document.title = (window.opener ? "opener" : "no opener") + ", " + (window.name || "not named")
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        ListModel { id: tabs; ListElement { page: "opener.html" } }
        ListView {
          width: 200; height: 100; model: tabs
          remove: Transition { id: exit; NumberAnimation { property: "opacity"; to: 0; duration: 60000 } }
          delegate: WebEngineView {
            required property string page
            required property int index
            width: 200; height: 100
            url: Qt.resolvedUrl(page)
            onNewWindowRequested: request => { request.openIn(popup); tabs.remove(index); exit.enabled = false }
          }
        }
        WebEngineView { id: popup; y: 100; width: 200; height: 100 }
        property string seen: tabs.count + " " + popup.title
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    And 2 seconds pass
    Then the property "seen" of "root" is "0 no opener, not named"

  @api-QtWebEngine.WebEngineView.newWindowRequested @api-QtWebEngine.WebEngineNewWindowRequest.openIn @api-QtQuick.ListView.delayRemove
  Scenario: A page whose ListView row is held by delayRemove opens a window as any other
    Given the text file "opener.html":
      """
      <!doctype html><html><head><title>waiting</title></head>
      <body style="margin:0"><div onclick="document.title = 'clicked'; setTimeout(function () { var w = window.open('popup.html'); if (w) w.name = 'named' }, 300)" style="height:100px; background:#ff0000"></div></body></html>
      """
    And the text file "popup.html":
      """
      <!doctype html><html><head><title>popup</title></head><body><script>
      document.title = (window.opener ? "opener" : "no opener") + ", " + (window.name || "not named")
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        ListModel { id: tabs; ListElement { page: "opener.html" } }
        ListView {
          width: 200; height: 100; model: tabs
          delegate: WebEngineView {
            required property string page
            required property int index
            ListView.delayRemove: true
            width: 200; height: 100
            url: Qt.resolvedUrl(page)
            onTitleChanged: if (title === "clicked") tabs.remove(index)
            onNewWindowRequested: request => request.openIn(popup)
          }
        }
        WebEngineView { id: popup; y: 100; width: 200; height: 100 }
        property string seen: tabs.count + " " + popup.title
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    And 2 seconds pass
    Then the property "seen" of "root" is "0 opener, named"

  # Going as it asks changes nothing of that: the view of another profile
  # is not given the page's address either.
  @api-QtWebEngine.WebEngineNewWindowRequest.openIn @api-QtWebEngine.WebEngineView.profile
  Scenario: A page that goes as it asks to open in a view of another profile is not shown there
    Given the text file "opener.html":
      """
      <!doctype html><html><head><title>waiting</title></head>
      <body style="margin:0"><div onclick="window.open('popup.html')" style="height:100px; background:#ff0000"></div></body></html>
      """
    And the text file "popup.html":
      """
      <!doctype html><html><head><title>popup</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        WebEngineProfile { id: other; storageName: "other"; offTheRecord: true }
        Loader {
          id: holder; width: 200; height: 100
          sourceComponent: WebEngineView {
            profile: WebEngineProfile { storageName: "mine"; offTheRecord: true }
            url: Qt.resolvedUrl("opener.html")
            onNewWindowRequested: request => { request.openIn(popup); holder.active = false }
          }
        }
        WebEngineView { id: popup; y: 100; width: 200; height: 100; profile: other }
        property string seen: holder.active + "|" + popup.title + "|" + popup.url + "|" + (popup.profile === other)
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    And 2 seconds pass
    Then the property "seen" of "root" is "false|||true"

  @api-QtWebEngine.WebEngineView.triggerWebAction @api-QtWebEngine.WebEngineNewWindowRequest.requestedUrl
  Scenario: Viewing a page's source asks for a new window showing it
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus)
          triggerWebAction(WebEngineView.ViewSource) }
        onNewWindowRequested: request => seen = WebEngineView.ViewSource + " "
          + (request.requestedUrl.toString() === "view-source:" + url) + " "
          + request.destination + " " + request.userInitiated
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "32 true 1 true"
    And the property "title" of "view" is "Fixture Page"

  # As in Qt, the view asks even with no page: the request is the
  # application's to turn down.
  @api-QtWebEngine.WebEngineView.triggerWebAction @api-QtWebEngine.WebEngineNewWindowRequest.requestedUrl
  Scenario: Viewing the source of a view showing no page asks for an empty source
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: "nothing"
        Timer { interval: 500; running: true; onTriggered: view.triggerWebAction(WebEngineView.ViewSource) }
        onNewWindowRequested: request => seen = request.requestedUrl.toString()
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "view-source:"

  # Chromium shows a page's source at the page's own address. The view
  # keeps the address it was given, so its URL and its history tell the
  # source from the page, as Qt's do (qml6 6.12).
  @api-QtWebEngine.WebEngineView.url @api-QtWebEngine.WebEngineView.loadingChanged
  Scenario: A view showing a page's source keeps view-source in its url
    Given the web server serves the text file "served.html":
      """
      <!doctype html><html><head><title>Served Page</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property bool loaded: false
        url: "view-source:$SERVER/served.html"
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus)
          loaded = url.toString() === "view-source:$SERVER/served.html" }
        property bool titled: title.startsWith("view-source:")
        property string seen: loaded + " " + titled
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "true true"

  # A file of the application's is named from the application's root,
  # its source too.
  @api-QtWebEngine.WebEngineView.url
  Scenario: A view showing a file's source names the file as the application does
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        url: "view-source:" + Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus)
          seen = url.toString() === "view-source:" + Qt.resolvedUrl("page.html") }
        property bool seen: false
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is true

  # Chromium shows a page's source in place of the page in the history,
  # as Qt does: back goes to the page before, and forward to the source.
  @api-QtWebEngine.WebEngineView.url @api-QtWebEngine.WebEngineView.goBack
  Scenario: Back from a page's source goes back through the view's history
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
        property int step: 0
        url: "$SERVER/a.html"
        Timer { interval: 1000; repeat: true; running: view.step < 5; onTriggered: {
          view.seen += (view.seen ? " " : "") + view.url.toString().replace("$SERVER", "S")
          view.step += 1
          if (view.step === 1) view.url = "$SERVER/b.html"
          else if (view.step === 2) view.url = "view-source:$SERVER/b.html"
          else if (view.step === 3) view.goBack()
          else if (view.step === 4) view.goForward() } }
      }
      """
    When 6 seconds pass
    Then the property "seen" of "view" is "S/a.html S/b.html view-source:S/b.html S/a.html view-source:S/b.html"

  # A failed load is reported once and stays failed: the view does not
  # try the page again by itself, and a test waits for nothing more (a
  # wait given up on says so in the log). With error pages off, the view
  # stays titled as it was before the load.
  @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineSettings.errorPageEnabled
  Scenario: A page whose server refuses the connection fails to load and says why
    Given the web server serves the text file "served.html":
      """
      <!doctype html><html><head><title>Served Page</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        property string failure: ""
        settings.errorPageEnabled: false
        url: "$SERVER/served.html"
        function goAway() { url = "$SERVER/refused" }
        onLoadingChanged: info => { seen += (seen ? " " : "") + info.status
          if (info.status === WebEngineView.LoadFailedStatus)
            failure = info.errorCode + " " + info.errorString + " " + info.errorDomain + " [" + title + "]" }
      }
      """
    When 2 seconds pass
    And the method "goAway" of "view" is called
    And 2 seconds pass
    And 2 seconds pass
    And 2 seconds pass
    Then the property "failure" of "view" is "-102 net::ERR_CONNECTION_REFUSED 2 [Served Page]"
    And the property "seen" of "view" is "0 2 0 3"
    And the property "title" of "view" is "Served Page"
    And the property "loading" of "view" is false
    And the log has no warning matching "gave up waiting"

  @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineSettings.errorPageEnabled
  Scenario: A page that redirects to itself fails to load and says why
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        property string failure: ""
        settings.errorPageEnabled: false
        url: "$SERVER/loop"
        onLoadingChanged: info => { seen += (seen ? " " : "") + info.status
          if (info.status === WebEngineView.LoadFailedStatus)
            failure = info.errorCode + " " + info.errorString + " " + info.errorDomain + " [" + title + "]" }
      }
      """
    When 2 seconds pass
    And 2 seconds pass
    And 2 seconds pass
    Then the property "failure" of "view" is "-310 net::ERR_TOO_MANY_REDIRECTS 4 []"
    And the property "seen" of "view" is "0 3"
    And the property "title" of "view" is ""
    And the property "loading" of "view" is false
    And the log has no warning matching "gave up waiting"

  Scenario: A port a browser does not visit fails to load and says why
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: "http://127.0.0.1:1/page.html"
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadFailedStatus)
          seen = info.errorCode + " " + info.errorString + " " + info.errorDomain }
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "-312 net::ERR_UNSAFE_PORT 4"

  Scenario: A page from a web server loads as one from a file does
    Given the web server serves the text file "served.html":
      """
      <!doctype html><html><head><title>Served Page</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: "$SERVER/served.html"
        onLoadingChanged: info => seen += (seen ? " " : "") + info.status + ":" + info.errorCode + ":" + info.errorDomain
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "0:0:0 2:200:7"
    And the property "title" of "view" is "Served Page"

  # The profile is made for the view: its first page loads as soon as the
  # profile can hold what the page keeps, not before, and does not fail.
  @api-QtWebEngine.WebEngineView.profile @api-QtWebEngine.WebEngineProfile.offTheRecord
  Scenario: The first page of a profile kept on disk loads
    Given the web server serves the text file "served.html":
      """
      <!doctype html><html><head><title>Served Page</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        profile: WebEngineProfile { storageName: "FirstPage"; offTheRecord: false }
        url: "$SERVER/served.html"
        onLoadingChanged: info => seen += (seen ? " " : "") + info.status + ":" + info.errorCode + ":" + info.errorDomain
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "0:0:0 2:200:7"
    And the property "title" of "view" is "Served Page"

  Scenario: A page the server does not have fails with the status it replied
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: "$SERVER/status/404/Not%20Found"
        onLoadingChanged: info => { if (info.status !== WebEngineView.LoadStartedStatus)
          seen = info.status + ":" + info.errorCode + ":" + info.errorDomain }
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "3:404:7"

  @api-QtWebEngine.WebEngineView.stop
  Scenario: A load stopped as it starts says it was stopped
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => {
          if (info.status === WebEngineView.LoadStartedStatus) view.stop()
          else seen = info.status + " " + info.errorCode + " " + info.errorString + " " + info.errorDomain
        }
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "1 -3 net::ERR_ABORTED 1"
    And the log has no warning matching "gave up waiting"

  # A load that stops shows what it got that far; time passing waits for
  # that picture, as it does for a page that loaded, and for no more.
  # How long time passing waits is Ljós's own: Qt's offscreen view is not
  # drawn the same way.
  @ljos-only @api-QtWebEngine.WebEngineView.stop
  Scenario: A page stopped while it loads is drawn as far as it got
    Given the web server serves the text file "stopping.html":
      """
      <!doctype html>
      <html><head><title>Stopping</title></head>
      <body style="margin:0; background:#00ff00">
      <script>window.stop()</script>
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
        url: "$SERVER/stopping.html"
        onLoadingChanged: info => seen += (seen ? " " : "") + info.status
      }
      """
    When 1 millisecond passes
    Then the property "seen" of "view" is "0 1"
    And the pixel at 50, 50 of the window is "#00ff00"
    And the log has no warning matching "gave up waiting"

  # A load another replaces stopped: time passing waits for the new page's
  # picture, not for the one that never came. The first page is never
  # answered, so it is still loading when the view goes elsewhere.
  @ljos-only @api-QtWebEngine.WebEngineView.loadingChanged
  Scenario: A load replaced while it loads says it stopped and the next page is drawn
    Given the web server serves the text file "green.html":
      """
      <!doctype html>
      <html><head><title>Green</title></head>
      <body style="margin:0; background:#00ff00"></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: "$SERVER/held"
        onLoadingChanged: info => seen += (seen ? " " : "") + info.status
        onLoadProgressChanged: if (loadProgress > 0 && url.toString().endsWith("/held"))
          url = "$SERVER/green.html"
      }
      """
    When 1 millisecond passes
    Then the property "seen" of "view" is "0 1 0 2"
    And the property "title" of "view" is "Green"
    And the pixel at 50, 50 of the window is "#00ff00"
    And the log has no warning matching "gave up waiting"

  # The page before is still loading (its image is never answered) as the
  # view goes on to one that is never answered either; then it is done, and
  # says so on the console. Only the last page the view goes to loads.
  @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineView.loading
  Scenario: A page done while the next one is on its way does not end the next one's load
    Given the web server serves the text file "late.html":
      """
      <!doctype html><html><head><title>Late</title></head><body><img src="/held">
      <script>
      setTimeout(() => document.images[0].removeAttribute("src"), 300)
      onload = () => setTimeout(() => console.log("done"), 200)
      </script></body></html>
      """
    And the web server serves the text file "last.html":
      """
      <!doctype html><html><head><title>Last</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string loaded: ""
        property string whenDone: ""
        url: "$SERVER/late.html"
        onTitleChanged: if (title === "Late") url = "$SERVER/held"
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus)
          loaded += info.url.toString().replace("$SERVER", "") }
        onJavaScriptConsoleMessage: (level, message) => {
          whenDone = message + " " + loading + " [" + loaded + "]"
          url = "$SERVER/last.html" }
      }
      """
    Then the property "title" of "view" becomes "Last" within 10000 milliseconds
    And the property "loading" of "view" becomes false within 10000 milliseconds
    And the property "whenDone" of "view" is "done true []"
    And the property "loaded" of "view" is "/last.html"

  # Two loads of one address: the first page is still loading (its image is
  # never answered), and how that ends is not how the second one does.
  @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineView.reload
  Scenario: A page reloaded before it is done loads
    Given the web server serves the text file "again.html":
      """
      <!doctype html><html><head><title>First</title></head><body><script>
      if (sessionStorage.again) document.title = "Second"
      else document.write("<img src='/held'>")
      sessionStorage.again = "yes"
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property bool asked: false
        property string last: ""
        url: "$SERVER/again.html"
        onTitleChanged: if (title === "First" && !asked) { asked = true; reload() }
        onLoadingChanged: info => last = info.status + " " + info.url.toString().replace("$SERVER", "")
      }
      """
    Then the property "title" of "view" becomes "Second" within 10000 milliseconds
    And the property "last" of "view" becomes "2 /again.html" within 10000 milliseconds
    And the property "loading" of "view" becomes false within 10000 milliseconds

  @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineView.url
  Scenario: A page whose URL is given again before it is done loads
    Given the web server serves the text file "again.html":
      """
      <!doctype html><html><head><title>First</title></head><body><script>
      if (sessionStorage.again) document.title = "Second"
      else document.write("<img src='/held'>")
      sessionStorage.again = "yes"
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property bool asked: false
        property string last: ""
        url: "$SERVER/again.html"
        onTitleChanged: if (title === "First" && !asked) { asked = true; url = "$SERVER/again.html" }
        onLoadingChanged: info => last = info.status + " " + info.url.toString().replace("$SERVER", "")
      }
      """
    Then the property "title" of "view" becomes "Second" within 10000 milliseconds
    And the property "last" of "view" becomes "2 /again.html" within 10000 milliseconds
    And the property "loading" of "view" becomes false within 10000 milliseconds

  @api-QtWebEngine.WebEngineView.loadingChanged
  Scenario: A link's load is of the page it goes to from its start
    Given the web server serves the text file "from.html":
      """
      <!doctype html><html><head><title>From</title></head><body></body></html>
      """
    And the web server serves the text file "to.html":
      """
      <!doctype html><html><head><title>To</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: "$SERVER/from.html"
        onLoadingChanged: info => {
          seen += (seen ? " " : "") + info.status + info.url.toString().replace("$SERVER", "")
          if (seen === "0/from.html 2/from.html") runJavaScript("location.href = 'to.html'") }
      }
      """
    Then the property "title" of "view" becomes "To" within 10000 milliseconds
    And the property "loading" of "view" becomes false within 10000 milliseconds
    And the property "seen" of "view" is "0/from.html 2/from.html 0/to.html 2/to.html"

  # A script sends the page on while its own image is not answered yet.
  @api-QtWebEngine.WebEngineView.loadingChanged
  Scenario: The page a page goes on to before it is done loads as any other
    Given the web server serves the text file "from.html":
      """
      <!doctype html><html><head><title>From</title></head><body><img src="/held">
      <script>setTimeout(() => location.href = "to.html", 200)</script></body></html>
      """
    And the web server serves the text file "to.html":
      """
      <!doctype html><html><head><title>To</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string last: ""
        url: "$SERVER/from.html"
        onLoadingChanged: info => last = info.status + " " + info.url.toString().replace("$SERVER", "")
      }
      """
    Then the property "title" of "view" becomes "To" within 10000 milliseconds
    And the property "last" of "view" becomes "2 /to.html" within 10000 milliseconds
    And the property "loading" of "view" becomes false within 10000 milliseconds

  @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineView.url
  Scenario Outline: <what> is no load of the view's
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        property string at: url.toString().split("/").pop()
        url: Qt.resolvedUrl("page.html")
        function frame() {
          runJavaScript("const f = document.createElement('iframe'); f.src = 'second.html'; " +
            "f.onload = () => document.title = 'Moved'; document.body.append(f)") }
        function move() { runJavaScript("location.hash = 'below'; document.title = 'Moved'") }
        onLoadingChanged: info => {
          seen += info.status
          if (info.status === WebEngineView.LoadSucceededStatus) <run> }
      }
      """
    Then the property "title" of "view" becomes "Moved" within 10000 milliseconds
    When 2 seconds pass
    Then the property "seen" of "view" is "02"
    And the property "at" of "view" is "<at>"
    And the property "loading" of "view" is false

    Examples:
      | what                               | run     | at              |
      | An address a page gives itself     | move()  | page.html#below |
      | A frame a page adds after its load | frame() | page.html       |

  # The program writes `url` in a handler that runs because the page came
  # in: that is somewhere to go, as at any other time.
  @api-QtWebEngine.WebEngineView.url
  Scenario Outline: A URL written as the view says <what> is gone to
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property int loads: 0
        property bool away: url.toString().endsWith("/second.html")
        property string at: url.toString().split("/").pop()
        url: Qt.resolvedUrl("page.html")
        function back() { url = Qt.resolvedUrl("page.html") }
        <handler>
        Connections {
          target: view
          function onLoadingChanged(info) {
            if (info.status !== WebEngineView.LoadSucceededStatus || !info.url.toString().endsWith("/page.html"))
              return
            view.loads++
            if (view.loads === 1) view.runJavaScript("location.href = 'second.html'") }
        }
      }
      """
    Then the property "loads" of "view" becomes 2 within 10000 milliseconds
    And the property "title" of "view" becomes "Fixture Page" within 5000 milliseconds
    And the property "at" of "view" is "page.html"
    And the property "loading" of "view" becomes false within 10000 milliseconds

    Examples:
      | what                       | handler                                                                                                                                     |
      | where it is                | onUrlChanged: if (url.toString().endsWith("/second.html")) back()                                                                           |
      | what a binding makes of it | onAwayChanged: if (away) back()                                                                                                             |
      | what its page is called    | onTitleChanged: if (title === "Second Page") back()                                                                                         |
      | that its load ended        | onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus && info.url.toString().endsWith("/second.html")) back() } |

  @api-QtWebEngine.WebEngineView.stop @api-QtWebEngine.WebEngineView.url
  Scenario: A load that is stopped leaves the view at the page it shows
    Given the web server serves the text file "from.html":
      """
      <!doctype html><html><head><title>From</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        property string at: url.toString().replace("$SERVER", "")
        url: "$SERVER/from.html"
        onLoadingChanged: info => {
          seen += info.status
          if (seen === "02") url = "$SERVER/held"
          else if (seen === "020") stop() }
      }
      """
    Then the property "seen" of "view" becomes "0201" within 10000 milliseconds
    And the property "at" of "view" is "/from.html"
    And the property "title" of "view" is "From"
    And the property "loading" of "view" becomes false within 10000 milliseconds

  # A page that answers at once is done by the time the event loop turns: the
  # handler is in time only when it runs as the address changes. On Qt all of
  # the page may have come before the stop gets there, and the view then says
  # that it loaded.
  @qt-diverges @api-QtWebEngine.WebEngineView.stop @api-QtWebEngine.WebEngineView.url
  Scenario Outline: A load reached by <what> is stopped as its address changes
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        function where() { return url.toString().split("/").pop().replace(".html", "") }
        function say(what) { seen += (seen ? " " : "") + what }
        function link(to) { runJavaScript("location.href = '" + to + "'") }
        url: Qt.resolvedUrl("page.html")
        property int loads: 0
        onUrlChanged: if (loads === <loads> && where() === "<to>") { say("stop"); stop() }
        onLoadingChanged: info => { say(info.status)
          if (info.status === WebEngineView.LoadSucceededStatus) { loads++
            if (loads === 1) <first>
            else if (loads === 2) goBack() } }
      }
      """
    Then the property "seen" of "view" becomes "<seen>" within 10000 milliseconds
    When 1 second passes
    Then the property "seen" of "view" is "<seen>"
    And the property "loading" of "view" is false

    Examples:
      | what       | loads | to     | first                               | seen             |
      | a link     | 1     | second | link("second.html")                 | 0 2 0 stop 1     |
      | going back | 2     | page   | url = Qt.resolvedUrl("second.html") | 0 2 0 2 0 stop 1 |

  # What a script writes is gone to once the script is done.
  @api-QtWebEngine.WebEngineView.stop @api-QtWebEngine.WebEngineView.reload @api-QtWebEngine.WebEngineView.url
  Scenario Outline: A URL written and <what> in the same breath is not gone to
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
        url: Qt.resolvedUrl("page.html")
        property int loads: 0
        onNavigationRequested: request => say("ask:" + request.navigationType)
        onLoadingChanged: info => { say(info.status)
          if (info.status === WebEngineView.LoadSucceededStatus && ++loads === 1) go.start() }
        Timer { id: go; interval: 0; onTriggered: { view.say("/"); view.url = Qt.resolvedUrl("second.html"); <then> } }
      }
      """
    Then the property "seen" of "view" becomes "<seen>" within 10000 milliseconds
    When 1 second passes
    Then the property "seen" of "view" is "<seen>"
    And the property "title" of "view" is "Fixture Page"
    When the method "look" of "view" is called
    Then the property "at" of "view" is "page"
    And the property "loading" of "view" is false

    Examples:
      | what     | then          | seen                  |
      | stopped  | view.stop()   | ask:1 0 2 /           |
      | reloaded | view.reload() | ask:1 0 2 / ask:4 0 2 |

  # What dropped the URL reads it still; the page's is back once that is done.
  @api-QtWebEngine.WebEngineView.stop @api-QtWebEngine.WebEngineView.reload @api-QtWebEngine.WebEngineView.url
  Scenario Outline: A <kind> url dropped by <how> is read until that is done
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string page: "page.html"
        property int loaded: 0
        property string there: ""
        property string at: where()
        function where() { return url.toString().split("/").pop().replace(".html", "") }
        url: Qt.resolvedUrl(page)
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus) loaded++ }
        function drop() { <gives>; <how>; there = where() }
      }
      """
    Then the property "loaded" of "view" becomes 1 within 10000 milliseconds
    When the method "drop" of "view" is called
    Then the property "there" of "view" is "second"
    And the property "at" of "view" becomes "page" within 5000 milliseconds
    When 1 second passes
    Then the property "at" of "view" is "page"
    And the property "title" of "view" is "Fixture Page"

    Examples:
      | kind    | how      | gives                               |
      | written | stop()   | url = Qt.resolvedUrl("second.html") |
      | written | reload() | url = Qt.resolvedUrl("second.html") |
      | bound   | stop()   | page = "second.html"                |
      | bound   | reload() | page = "second.html"                |

  @api-QtWebEngine.WebEngineView.url
  Scenario Outline: A bound url is still followed after <what>
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string page: "page.html"
        property string arrived: ""
        property bool rejects: false
        url: Qt.resolvedUrl(page)
        onNavigationRequested: request => { if (rejects) request.reject() }
        onLoadingChanged: info => {
          if (info.status === WebEngineView.LoadSucceededStatus) arrived = url.toString().split("/").pop()
        }
        function leave() { <leave> }
        function turn() { rejects = false; page = "page.html?last" }
      }
      """
    Then the property "arrived" of "view" becomes "page.html" within 10000 milliseconds
    When the method "leave" of "view" is called
    And 2 seconds pass
    Then the property "arrived" of "view" is "<at>"
    When the method "turn" of "view" is called
    Then the property "arrived" of "view" becomes "page.html?last" within 10000 milliseconds

    Examples:
      | what                       | leave                                             | at          |
      | the page went elsewhere    | runJavaScript("location.href = 'second.html'")    | second.html |
      | what it gave was stopped   | page = "second.html"; stop()                      | page.html   |
      | a reload in place of it    | page = "second.html"; reload()                    | page.html   |
      | what it gave was rejected  | rejects = true; page = "second.html"              | page.html   |

  @api-QtWebEngine.WebEngineView.stop @api-QtWebEngine.WebEngineView.loadProgress
  Scenario: A load that is stopped is over when the view is back at its page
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
        function where() { return url.toString().replace("$SERVER/", "").replace(".html", "") }
        function say(what) { seen += (seen ? " " : "") + what }
        url: "$SERVER/a.html"
        onUrlChanged: say(where() + ":" + loading)
        onLoadingChanged: info => { say(info.status + ":" + loading + ":" + where() + ":" + loadProgress)
          if (info.status === WebEngineView.LoadSucceededStatus) { seen = ""; url = "$SERVER/held" }
          else if (seen.startsWith("held:false 0:")) stop() }
      }
      """
    Then the property "seen" of "view" becomes "held:false 0:true:held:0 a:false 1:false:a:100" within 10000 milliseconds
    And the property "loading" of "view" becomes false within 5000 milliseconds
    And the property "title" of "view" is "A"

  # `$SERVER/refused` sends the view to a port nothing listens on.
  @api-QtWebEngine.WebEngineSettings.errorPageEnabled @api-QtWebEngine.WebEngineView.url
  Scenario: With error pages off, a failed load of a URL given leaves the view at the page it shows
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
        settings.errorPageEnabled: false
        property int loads: 0
        property string page: ""
        function ask() { runJavaScript("location.pathname + ' ' + document.title", r => page = r) }
        onLoadingChanged: info => { say(info.status)
          if (info.status === WebEngineView.LoadSucceededStatus && ++loads === 1) url = "$SERVER/refused"
          if (info.status === WebEngineView.LoadFailedStatus) say(info.errorCode + ":" + where()) }
      }
      """
    Then the property "seen" of "view" becomes "0 2 0 3 -102:a" within 10000 milliseconds
    When the method "ask" of "view" is called
    Then the property "page" of "view" becomes "/a.html A" within 10000 milliseconds
    When the method "look" of "view" is called
    Then the property "at" of "view" is "a"
    And the property "title" of "view" is "A"
    And the property "loading" of "view" becomes false within 5000 milliseconds
    When the method "reload" of "view" is called
    Then the property "seen" of "view" becomes "0 2 0 3 -102:a 0 2" within 10000 milliseconds
    When the method "look" of "view" is called
    Then the property "at" of "view" is "a"

  @api-QtWebEngine.WebEngineSettings.errorPageEnabled @api-QtWebEngine.WebEngineView.url
  Scenario: With error pages off, a failed load of a link leaves the view at the page it shows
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
        function link(to) { runJavaScript("location.href = '" + to + "'") }
        url: "$SERVER/a.html"
        settings.errorPageEnabled: false
        property int loads: 0
        property string page: ""
        function ask() { runJavaScript("location.pathname + ' ' + document.title", r => page = r) }
        onLoadingChanged: info => { say(info.status)
          if (info.status === WebEngineView.LoadSucceededStatus && ++loads === 1) link("refused")
          if (info.status === WebEngineView.LoadFailedStatus) say(info.errorCode + ":" + where()) }
      }
      """
    Then the property "seen" of "view" becomes "0 2 0 3 -102:a" within 10000 milliseconds
    When the method "ask" of "view" is called
    Then the property "page" of "view" becomes "/a.html A" within 10000 milliseconds
    When the method "look" of "view" is called
    Then the property "at" of "view" is "a"
    And the property "title" of "view" is "A"
    And the property "loading" of "view" becomes false within 5000 milliseconds
    When the method "reload" of "view" is called
    Then the property "seen" of "view" becomes "0 2 0 3 -102:a 0 2" within 10000 milliseconds
    When the method "look" of "view" is called
    Then the property "at" of "view" is "a"

  @api-QtWebEngine.WebEngineSettings.errorPageEnabled @api-QtWebEngine.WebEngineView.goBack
  Scenario: With error pages off, going back after a failed load goes to the page before the one shown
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
        settings.errorPageEnabled: false
        property int loads: 0
        onLoadingChanged: info => {
          if (info.status === WebEngineView.LoadSucceededStatus) { loads++
            if (loads === 1) url = "$SERVER/b.html"
            else if (loads === 2) url = "$SERVER/refused" }
          if (info.status === WebEngineView.LoadFailedStatus) { say(title); goBack() } }
      }
      """
    Then the property "loads" of "view" becomes 3 within 10000 milliseconds
    And the property "title" of "view" becomes "A" within 5000 milliseconds
    And the property "seen" of "view" is "B"
    When the method "look" of "view" is called
    Then the property "at" of "view" is "a"
    And the property "canGoBack" of "view" is false

  # The setting is the view's from the moment it is written, a page of
  # another kind that fails later or not.
  @api-QtWebEngine.WebEngineSettings.errorPageEnabled
  Scenario: Error pages turned off once a page is shown keep the next failed load from taking it away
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
        onLoadingChanged: info => { say(info.status)
          if (info.status === WebEngineView.LoadSucceededStatus) { settings.errorPageEnabled = false; url = "$SERVER/refused" } }
      }
      """
    Then the property "seen" of "view" becomes "0 2 0 3" within 10000 milliseconds
    When 1 second passes
    Then the property "title" of "view" is "A"
    When the method "look" of "view" is called
    Then the property "at" of "view" is "a"

  @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineView.url
  Scenario: A link to a page the server has nothing to show for makes its address the view's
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
        function link(to) { runJavaScript("location.href = '" + to + "'") }
        url: "$SERVER/a.html"
        onLoadingChanged: info => { say(info.status + ":" + info.errorCode)
          if (info.status === WebEngineView.LoadSucceededStatus) link("status/404/Gone") }
      }
      """
    Then the property "seen" of "view" becomes "0:0 2:200 0:0 3:404" within 10000 milliseconds
    When 1 second passes
    When the method "look" of "view" is called
    Then the property "at" of "view" is "status/404/Gone"
    And the property "loading" of "view" is false

  # Only the page scrolls. Nobody is asked, and nothing loads.
  @api-QtWebEngine.WebEngineView.url @api-QtWebEngine.WebEngineView.navigationRequested
  Scenario: A URL that adds a fragment to the page shown is no load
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
        function where() { return url.toString().replace("$SERVER/", "").replace(".html", "") }
        function say(what) { seen += (seen ? " " : "") + what }
        url: "$SERVER/a.html"
        property int loads: 0
        onNavigationRequested: request => say("ask")
        onUrlChanged: if (loads > 0) say(where())
        onLoadingChanged: info => { say(info.status)
          if (info.status === WebEngineView.LoadSucceededStatus && ++loads === 1) go() }
        function go() { url = "$SERVER/a.html#x" }
      }
      """
    Then the property "seen" of "view" becomes "ask 0 2 a#x" within 10000 milliseconds
    When 1 second passes
    Then the property "seen" of "view" is "ask 0 2 a#x"
    And the property "loading" of "view" is false
    When the method "go" of "view" is called
    And 1 second passes
    Then the property "seen" of "view" is "ask 0 2 a#x"

  @api-QtWebEngine.WebEngineView.url @api-QtWebEngine.WebEngineView.loadingChanged
  Scenario: A URL that adds a fragment to the page shown stops the load on its way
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
        property int loads: 0
        onNavigationRequested: request => say("ask")
        onLoadingChanged: info => { say(info.status)
          if (info.status === WebEngineView.LoadSucceededStatus) url = "$SERVER/held"
          else if (where() === "held") url = "$SERVER/a.html#x" }
      }
      """
    Then the property "seen" of "view" becomes "ask 0 2 ask 0 1" within 10000 milliseconds
    When 1 second passes
    Then the property "seen" of "view" is "ask 0 2 ask 0 1"
    When the method "look" of "view" is called
    Then the property "at" of "view" is "a#x"
    And the property "title" of "view" is "A"
    And the property "loading" of "view" is false

  @api-QtWebEngine.WebEngineView.reload @api-QtWebEngine.WebEngineView.stop
  Scenario: Reloading a first page that was stopped loads it
    Given the web server serves the text file "from.html":
      """
      <!doctype html><html><head><title>From</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: "$SERVER/from.html"
        onLoadingChanged: info => {
          seen += info.status
          if (seen === "0") stop()
          else if (seen === "01") again.start() }
        Timer { id: again; interval: 200; onTriggered: view.reload() }
      }
      """
    Then the property "seen" of "view" becomes "0102" within 10000 milliseconds
    And the property "title" of "view" becomes "From" within 10000 milliseconds
    And the property "canGoBack" of "view" is false
    And the property "loading" of "view" becomes false within 10000 milliseconds

  # The first request for the page is never answered, so only a reload that
  # asks for it again brings it. The other view's page comes once the server
  # has that first request.
  @api-QtWebEngine.WebEngineView.reload @api-QtWebEngine.WebEngineView.loadingChanged
  Scenario: A first page reloaded while it is on its way is asked for again
    Given the web server serves the text file "from.html":
      """
      <!doctype html><html><head><title>From</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        width: 200; height: 200
        WebEngineView {
          id: view; objectName: "view"; width: 200; height: 100
          property string seen: ""
          url: "$SERVER/held-once/from.html"
          onLoadingChanged: info => { seen += info.status; if (seen === "0") other.url = "$SERVER/when-held/from.html" }
        }
        WebEngineView {
          id: other; y: 100; width: 200; height: 100
          onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus) view.reload() }
        }
      }
      """
    Then the property "seen" of "view" becomes "02" within 10000 milliseconds
    And the property "title" of "view" becomes "From" within 10000 milliseconds
    And the property "canGoBack" of "view" is false

  # The page would come if it was asked for again. Qt 6 crashes when a view is
  # stopped from its navigationRequested.
  @qt-diverges @api-QtWebEngine.WebEngineView.reload @api-QtWebEngine.WebEngineView.stop @api-QtWebEngine.WebEngineView.navigationRequested
  Scenario Outline: A first page stopped as its reload is asked for stays stopped, <when>
    Given the web server serves the text file "from.html":
      """
      A page
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        width: 200; height: 200
        WebEngineView {
          id: view; objectName: "view"; width: 200; height: 100
          property string seen: ""
          url: "$SERVER/held-once/from.html"
          onNavigationRequested: request => { if (request.navigationType === WebEngineNavigationRequest.ReloadNavigation) { seen += "r"; stop() } }
          onLoadingChanged: info => { seen += info.status; if (seen === "0") { <then> } }
        }
        WebEngineView {
          id: other; y: 100; width: 200; height: 100
          onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus) view.reload() }
        }
      }
      """
    Then the property "seen" of "view" becomes "0r1" within 10000 milliseconds
    When 1 second passes
    Then the property "seen" of "view" is "0r1"
    And the property "loading" of "view" is false

    Examples:
      | when                     | then                                      |
      | reloaded as it starts    | reload()                                  |
      | once the server is asked | other.url = "$SERVER/when-held/from.html" |

  # Qt 6 says first that the blank page a new window starts on is loaded, a
  # load the program never asked for, and Ljós does not: "202" there. The
  # reload itself is the same on both.
  @qt-diverges @api-QtWebEngine.WebEngineView.reload @api-QtWebEngine.WebEngineView.newWindowRequested
  Scenario: A window a page opened that is reloaded while its page is on its way asks for it again
    Given the web server serves the text file "opener.html":
      """
      <!doctype html><html><head><title>Opener</title></head>
      <body style="margin:0"><div onclick="window.open('/held-once/popup.html')" style="height:100px; background:#ff0000"></div></body></html>
      """
    And the web server serves the text file "popup.html":
      """
      <!doctype html><html><head><title>Popup</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        width: 200; height: 300
        WebEngineView {
          id: opener; objectName: "opener"; width: 200; height: 100
          url: "$SERVER/opener.html"
          onNewWindowRequested: request => { request.openIn(popup) }
        }
        WebEngineView {
          id: popup; objectName: "popup"; y: 100; width: 200; height: 100
          property string seen: ""
          onLoadingChanged: info => { seen += info.status; if (seen === "0") other.url = "$SERVER/when-held/popup.html" }
        }
        WebEngineView {
          id: other; y: 200; width: 200; height: 100
          onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus) popup.reload() }
        }
      }
      """
    Then the property "title" of "opener" becomes "Opener" within 10000 milliseconds
    When 1 second passes
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    Then the property "seen" of "popup" becomes "02" within 10000 milliseconds
    And the property "title" of "popup" becomes "Popup" within 10000 milliseconds

  # The first page is in and not done, its image answered by nobody and
  # given up after a second: there is no page before it, whatever the
  # browser started on.
  @api-QtWebEngine.WebEngineView.goBack @api-QtWebEngine.WebEngineView.canGoBack
  Scenario: Going back from the first page before it is done leaves it there
    Given the web server serves the text file "from.html":
      """
      <!doctype html><html><head><title>From</title></head><body><img src="/held">
      <script>setTimeout(() => document.images[0].removeAttribute("src"), 1000)</script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        property string at: url.toString().replace("$SERVER", "")
        url: "$SERVER/from.html"
        onLoadingChanged: info => seen += info.status
        onTitleChanged: if (title === "From") { seen += " " + canGoBack + " "; goBack() }
      }
      """
    Then the property "seen" of "view" becomes "0 false 2" within 10000 milliseconds
    When 1 second passes
    Then the property "seen" of "view" is "0 false 2"
    And the property "title" of "view" is "From"
    And the property "at" of "view" is "/from.html"
    And the property "canGoBack" of "view" is false

  @api-QtWebEngine.WebEngineView.goBack @api-QtWebEngine.WebEngineView.canGoBack
  Scenario: A first page the view left before it was done is there to go back to
    Given the web server serves the text file "from.html":
      """
      <!doctype html><html><head><title>From</title></head><body><img src="/held">
      <script>setTimeout(() => document.images[0].removeAttribute("src"), 1000)</script></body></html>
      """
    And the web server serves the text file "to.html":
      """
      <!doctype html><html><head><title>To</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property bool onward: false
        url: "$SERVER/from.html"
        onTitleChanged: if (title === "From" && !onward) { onward = true; url = "$SERVER/to.html" }
      }
      """
    Then the property "title" of "view" becomes "To" within 10000 milliseconds
    And the property "loading" of "view" becomes false within 10000 milliseconds
    And the property "canGoBack" of "view" is true
    When the method "goBack" of "view" is called
    Then the property "title" of "view" becomes "From" within 10000 milliseconds
    And the property "loading" of "view" becomes false within 10000 milliseconds
    And the property "canGoBack" of "view" is false

  @api-QtWebEngine.WebEngineView.goBack @api-QtWebEngine.WebEngineView.goForward @api-QtWebEngine.WebEngineView.canGoBack @api-QtWebEngine.WebEngineView.canGoForward
  Scenario: The view goes back and forward through the pages it showed
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        url: Qt.resolvedUrl("page.html")
        function show(name) { url = Qt.resolvedUrl(name) }
      }
      """
    When 2 seconds pass
    Then the property "canGoBack" of "view" is false
    When the method "show" of "view" is called with "second.html"
    And 2 seconds pass
    Then the property "title" of "view" is "Second Page"
    And the property "canGoBack" of "view" is true
    And the property "canGoForward" of "view" is false
    When the method "goBack" of "view" is called
    And 2 seconds pass
    Then the property "title" of "view" is "Fixture Page"
    And the property "canGoBack" of "view" is false
    And the property "canGoForward" of "view" is true
    When the method "goForward" of "view" is called
    And 2 seconds pass
    Then the property "title" of "view" is "Second Page"

  @api-QtWebEngine.WebEngineView.reload
  Scenario: Reloading loads the page again
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property int loads: 0
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus) loads++ }
      }
      """
    When 2 seconds pass
    And the method "reload" of "view" is called
    And 2 seconds pass
    Then the property "loads" of "view" is 2
    And the property "canGoBack" of "view" is false

  @api-QtWebEngine.WebEngineView.runJavaScript
  Scenario: A script run in the page hands its result back
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus) {
          runJavaScript("document.title", r => seen += r)
          runJavaScript("1 + 2", r => seen += " " + r + " " + typeof r)
          runJavaScript("({a: 1, b: [2, 3]})", r => seen += " " + r.a + "/" + r.b.join("/"))
        } }
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "Fixture Page 3 number 1/2/3"

  Scenario: A script that throws hands back nothing
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: "?"
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus)
          runJavaScript("throw new Error('x')", r => seen = String(r)) }
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "undefined"

  Scenario: A script in another world sees the page but not the page's scripts
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus) {
          runJavaScript("window.shared = 5")
          runJavaScript("document.title + ' ' + window.shared", WebEngineScript.ApplicationWorld, r => seen = r)
        } }
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "Fixture Page undefined"

  @api-QtWebEngine.WebEngineView.userScripts
  Scenario: Scripts declared with the view run in its first page
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        userScripts.collection: [{ name: "mark", sourceCode: "window.marked = 'yes'",
          injectionPoint: WebEngineScript.DocumentCreation, worldId: WebEngineScript.MainWorld }]
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus)
          runJavaScript("window.marked", r => seen += (seen ? " " : "") + r) }
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "yes"
    And the property "userScripts.collection.length" of "view" is 1

  # A list the view's scripts are bound to is followed after a script was
  # put in beside it, and after they were cleared.
  @api-QtWebEngine.WebEngineView.userScripts
  Scenario: A bound list of the view's scripts is followed whatever else changed them
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""; property string counted: ""
        property var list: []
        userScripts.collection: list
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus)
          runJavaScript("String(window.marked)", r => seen = r) }
        function marks(what) {
          return Object.assign(WebEngine.script(), { name: what, sourceCode: "window.marked = '" + what + "'",
            injectionPoint: WebEngineScript.DocumentCreation, worldId: WebEngineScript.MainWorld })
        }
        function turn() {
          const all = [], count = () => all.push(userScripts.collection.length)
          count()
          list = [marks("one")]; count()
          userScripts.insert(marks("two")); count()
          userScripts.clear(); count()
          list = [marks("three")]; count()
          counted = all.join(" ")
          url = Qt.resolvedUrl("page.html")
        }
      }
      """
    When the method "turn" of "view" is called
    Then the property "counted" of "view" is "0 1 2 0 1"
    And the property "seen" of "view" becomes "three" within 10000 milliseconds

  # The view's first page waits for the blank one, and for its scripts to
  # reach the renderer: one that began before they did says so, so a page
  # that missed them names why.
  @api-QtWebEngine.WebEngineView.userScripts
  Scenario: A script given to the view runs in every page it loads
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: Qt.resolvedUrl("page.html")
        Component.onCompleted: userScripts.collection = [{ name: "mark",
          sourceCode: "window.marked = 'yes'",
          injectionPoint: WebEngineScript.DocumentCreation, worldId: WebEngineScript.MainWorld }]
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus)
          runJavaScript("window.marked", r => seen += (seen ? " " : "") + r) }
        function show(name) { url = Qt.resolvedUrl(name) }
      }
      """
    When 2 seconds pass
    And the method "show" of "view" is called with "second.html"
    And 2 seconds pass
    Then the log has no warning matching "before .* of its scripts reached the renderer"
    And the property "seen" of "view" is "yes yes"

  # A script set once the view's url made its browser is told to the
  # renderer after the blank page: the first page waits for it too. A
  # method step only settles; CEF's work runs when a wait delivers it, so
  # the blank page cannot load between the two steps.
  @api-QtWebEngine.WebEngineView.userScripts
  Scenario: A script given after the view's url still runs in its first page
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus)
          runJavaScript("window.marked", r => seen += (seen ? " " : "") + r) }
        function show(name) { url = Qt.resolvedUrl(name) }
        function mark() {
          userScripts.collection = [{ name: "mark", sourceCode: "window.marked = 'yes'",
            injectionPoint: WebEngineScript.DocumentCreation, worldId: WebEngineScript.MainWorld }]
        }
      }
      """
    When the method "show" of "view" is called with "page.html"
    And the method "mark" of "view" is called
    And 2 seconds pass
    Then the log has no warning matching "before .* of its scripts reached the renderer"
    And the property "seen" of "view" is "yes"

  @api-QtWebEngine.WebEngineView.javaScriptConsoleMessage
  Scenario: What the page writes to its console reaches the view with its level
    Given the text file "console.html":
      """
      <!doctype html><html><head><title>C</title>
      <script>console.log('hi'); console.warn('careful'); console.error('broken')</script>
      </head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: Qt.resolvedUrl("console.html")
        onJavaScriptConsoleMessage: (level, message, line, source) =>
          seen += (seen ? " " : "") + level + ":" + message + ":" + line
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" is "0:hi:3 1:careful:3 2:broken:3"

  @api-QtWebEngine.WebEngineView.zoomFactor
  Scenario: The zoom factor keeps to what a page can be zoomed to
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        url: Qt.resolvedUrl("page.html")
      }
      """
    When 2 seconds pass
    And the property "zoomFactor" of "view" is set to 3
    Then the property "zoomFactor" of "view" is 3
    When the property "zoomFactor" of "view" is set to 10
    Then the property "zoomFactor" of "view" is 3
    When the property "zoomFactor" of "view" is set to 0.1
    Then the property "zoomFactor" of "view" is 3

  @ljos-only
  Scenario: A page that has loaded and does not move leaves the application idle
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        width: 200; height: 100
        url: Qt.resolvedUrl("page.html")
      }
      """
    When 2 seconds pass
    Then the application has nothing scheduled

  @ljos-only
  Scenario: A moving page in a view nobody can see leaves the application idle
    Given the text file "moving.html":
      """
      <!doctype html>
      <html><head><style>
      @keyframes spin { to { transform: rotate(360deg) } }
      div { width: 40px; height: 40px; background: #0000ff; animation: spin 1s linear infinite }
      </style></head><body><div></div></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        width: 200; height: 100
        Item {
          anchors.fill: parent
          visible: false
          WebEngineView {
            anchors.fill: parent
            url: Qt.resolvedUrl("moving.html")
          }
        }
      }
      """
    When 2 seconds pass
    Then the application has nothing scheduled

  # A page whose scripts never stop keeps the browser working for good.
  # Time passing waits for what the scene asked of it, not for that work
  # to end, and the page still answers what it is asked.
  @api-QtWebEngine.WebEngineView.runJavaScript
  Scenario: A page that never stops working lets time pass and still answers
    Given the text file "busy.html":
      """
      <!doctype html>
      <html><head><title>Busy</title></head><body><script>
      let n = 0;
      setInterval(() => { n += 1; document.body.textContent = String(n); }, 1);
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
        url: Qt.resolvedUrl("busy.html")
        Timer {
          interval: 2500; running: true
          onTriggered: view.runJavaScript("n > 0", r => view.seen = String(r))
        }
      }
      """
    When 2 seconds pass
    And 1 second passes
    And 1 second passes
    Then the property "seen" of "view" is "true"
    And the property "title" of "view" is "Busy"
    And the log has no warning matching "gave up waiting"

  # A load that fails shows the browser's error page, which is not always
  # drawn: time passing does not wait for its picture.
  @api-QtWebEngine.WebEngineView.loadingChanged @api-QtWebEngine.WebEngineSettings.errorPageEnabled
  Scenario Outline: A page that fails to load with error pages on lets time pass
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string failure: ""
        url: "$SERVER/<path>"
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadFailedStatus)
          failure = info.errorCode + " " + info.errorString + " " + info.errorDomain }
      }
      """
    When 2 seconds pass
    And 2 seconds pass
    And 2 seconds pass
    Then the property "failure" of "view" is "<failure>"
    And the property "loading" of "view" is false
    And the log has no warning matching "gave up waiting"

    Examples:
      | path     | failure                             |
      | refused  | -102 net::ERR_CONNECTION_REFUSED 2  |
      | loop     | -310 net::ERR_TOO_MANY_REDIRECTS 4  |

  # Qt shows a different page of the DevTools front end from Chromium's,
  # so only where the page comes from is checked.
  @api-QtWebEngine.WebEngineView.devToolsView @api-QtWebEngine.WebEngineView.inspectedView
  Scenario: A view given another for its DevTools shows them there
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        WebEngineView {
          id: page; width: 200; height: 100
          url: Qt.resolvedUrl("page.html")
          devToolsView: tools
        }
        WebEngineView { id: tools; y: 100; width: 200; height: 100 }
        property string seen: (tools.inspectedView === page) + " "
          + tools.url.toString().startsWith("devtools://devtools/") + " "
          + (tools.title === "DevTools - " + page.url)
      }
      """
    When 4 seconds pass
    Then the property "seen" of "root" is "true true true"

  @api-QtWebEngine.WebEngineView.devToolsView @api-QtWebEngine.WebEngineView.inspectedView
  Scenario: A view told to inspect another is its DevTools view
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        WebEngineView { id: page; width: 200; height: 100; url: Qt.resolvedUrl("page.html") }
        WebEngineView { id: tools; y: 100; width: 200; height: 100; inspectedView: page }
        property string seen: (tools.inspectedView === page) + " " + (page.devToolsView === tools)
          + " " + tools.url.toString().startsWith("devtools://devtools/")
      }
      """
    When 4 seconds pass
    Then the property "seen" of "root" is "true true true"

  @api-QtWebEngine.WebEngineView.devToolsView @api-QtWebEngine.WebEngineView.inspectedView
  Scenario: A DevTools view let go of inspects nothing more
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        WebEngineView { id: page; width: 200; height: 100; url: Qt.resolvedUrl("page.html") }
        WebEngineView { id: tools; y: 100; width: 200; height: 100; inspectedView: page }
        property string after: ""
        Timer {
          interval: 3000; running: true
          onTriggered: {
            page.devToolsView = null
            root.after = (tools.inspectedView === page) + " " + (page.devToolsView === tools)
          }
        }
      }
      """
    When 4 seconds pass
    Then the property "after" of "root" is "false false"

  @api-QtWebEngine.WebEngineView.profile
  Scenario: A bound profile is still followed after the view was given the default one
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 100
        property var which: null
        property string seen: ""
        function name() {
          return view.profile === mine ? "mine" : view.profile === other ? "other"
            : view.profile === WebEngine.defaultProfile ? "default" : "none"
        }
        function turn() {
          const all = [name()]
          for (const next of [mine, other]) { which = next; all.push(name()) }
          seen = all.join(" ")
        }
        WebEngineProfile { id: mine }
        WebEngineProfile { id: other }
        WebEngineView { id: view; width: 200; height: 100; profile: root.which }
      }
      """
    When 1 second passes
    And the method "turn" of "root" is called
    Then the property "seen" of "root" is "default mine other"

  # The page is loaded again in the other profile: a view has no page of the
  # one it left, nor a way back to one.
  @api-QtWebEngine.WebEngineView.profile @api-QtWebEngine.WebEngineProfile.httpUserAgent
  Scenario Outline: A view given another profile, <how>, loads its page again in that one
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 100
        property var which: first
        property string seen: ""; property string there: ""; property string agent: ""
        function say(what) { seen += (seen ? " " : "") + what }
        function turn() {
          say("/"); <turn>
          there = "[" + view.title + "] " + view.canGoBack + " " + view.url.toString().split("/").pop()
        }
        WebEngineProfile { id: first; httpUserAgent: "first" }
        WebEngineProfile { id: other; httpUserAgent: "other" }
        WebEngineView {
          id: view; objectName: "view"
          width: 200; height: 100; profile: root.which; url: Qt.resolvedUrl("page.html")
          onNavigationRequested: request => root.say("ask:" + request.navigationType)
          onLoadingChanged: info => { root.say(info.status)
            if (info.status !== WebEngineView.LoadSucceededStatus) return
            if (title === "Fixture Page") url = Qt.resolvedUrl("second.html")
            else runJavaScript("navigator.userAgent", r => root.agent = r) }
        }
      }
      """
    Then the property "seen" of "root" becomes "ask:1 0 2 ask:1 0 2" within 10000 milliseconds
    And the property "agent" of "root" becomes "first" within 5000 milliseconds
    And the property "canGoBack" of "view" is true
    When the method "turn" of "root" is called
    Then the property "there" of "root" is "[] false second.html"
    And the property "seen" of "root" becomes "ask:1 0 2 ask:1 0 2 / ask:1 0 2" within 10000 milliseconds
    And the property "agent" of "root" becomes "other" within 5000 milliseconds
    And the property "title" of "view" is "Second Page"
    When 1 second passes
    Then the property "seen" of "root" is "ask:1 0 2 ask:1 0 2 / ask:1 0 2"
    And the property "canGoBack" of "view" is false

    Examples:
      | how     | turn                 |
      | written | view.profile = other |
      | bound   | which = other        |

  # What the view is told in the same breath is what it does.
  @api-QtWebEngine.WebEngineView.profile @api-QtWebEngine.WebEngineProfile.httpUserAgent
  Scenario Outline: A view given another profile and <what> in the same breath does that alone
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        property string agent: ""
        property string at: url.toString().split("/").pop()
        function say(what) { seen += (seen ? " " : "") + what }
        function turn() { seen = ""; <turn> }
        property WebEngineProfile first: WebEngineProfile { httpUserAgent: "first" }
        property WebEngineProfile other: WebEngineProfile { httpUserAgent: "other" }
        profile: first
        url: Qt.resolvedUrl("page.html")
        onNavigationRequested: request => say("ask:" + request.navigationType)
        onLoadingChanged: info => { say(info.status)
          if (info.status === WebEngineView.LoadSucceededStatus) runJavaScript("navigator.userAgent", r => agent = r) }
      }
      """
    Then the property "seen" of "view" becomes "ask:1 0 2" within 10000 milliseconds
    And the property "agent" of "view" becomes "first" within 5000 milliseconds
    When the method "turn" of "view" is called
    And 2 seconds pass
    Then the property "seen" of "view" is "<seen>"
    And the property "title" of "view" is "<title>"
    And the property "at" of "view" is "<at>"
    And the property "agent" of "view" is "<agent>"

    Examples:
      | what                 | turn                                                 | seen      | title        | at          | agent |
      | a url after it       | profile = other; url = Qt.resolvedUrl("second.html") | ask:1 0 2 | Second Page  | second.html | other |
      | a url before it      | url = Qt.resolvedUrl("second.html"); profile = other | ask:1 0 2 | Second Page  | second.html | other |
      | told to reload       | profile = other; reload()                            | ask:4 0 2 | Fixture Page | page.html   | other |
      | told to stop         | profile = other; stop()                              |           |              | page.html   | first |
      | then its own again   | profile = other; profile = first                     | ask:1 0 2 | Fixture Page | page.html   | first |
      | the profile it is in | profile = first                                      |           | Fixture Page | page.html   | first |

  # The load under way goes with the profile, and nobody hears that it ended.
  # The first request for the page is never answered, and the other view's
  # page comes once the server has it.
  @api-QtWebEngine.WebEngineView.profile @api-QtWebEngine.WebEngineView.loading
  Scenario: A view given another profile while a page is on its way loads that page in it
    Given the web server serves the text file "from.html":
      """
      <!doctype html><html><head><title>From</title></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        width: 200; height: 200
        WebEngineView {
          id: view; objectName: "view"; width: 200; height: 100
          property string seen: ""
          function say(what) { seen += (seen ? " " : "") + what }
          property WebEngineProfile mine: WebEngineProfile {}
          url: "$SERVER/held-once/from.html"
          onLoadingChanged: info => { if (seen === "") other.url = "$SERVER/when-held/from.html"; say(info.status) }
        }
        WebEngineView {
          id: other; y: 100; width: 200; height: 100
          onLoadingChanged: info => { if (info.status !== WebEngineView.LoadSucceededStatus) return
            view.profile = view.mine
            view.say(view.loading + ":" + view.url.toString().split("/").pop()) }
        }
      }
      """
    Then the property "seen" of "view" becomes "0 true:from.html 0 2" within 10000 milliseconds
    And the property "title" of "view" becomes "From" within 10000 milliseconds
    And the property "canGoBack" of "view" is false

  # What a profile calls itself reaches the page shown, which stays.
  @api-QtWebEngine.WebEngineProfile.httpUserAgent @api-QtWebEngine.WebEngineProfile.httpAcceptLanguage
  Scenario: A profile that calls itself something else does so to the page shown
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        property int loads: 0
        property WebEngineProfile mine: WebEngineProfile { httpUserAgent: "first"; httpAcceptLanguage: "en" }
        profile: mine
        url: Qt.resolvedUrl("page.html")
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus) loads++ }
        function look() { runJavaScript("navigator.userAgent + ' ' + navigator.language", r => seen = r) }
        function turn() { mine.httpUserAgent = "other"; mine.httpAcceptLanguage = "is" }
      }
      """
    Then the property "loads" of "view" becomes 1 within 10000 milliseconds
    When the method "look" of "view" is called
    Then the property "seen" of "view" becomes "first en" within 5000 milliseconds
    When the method "turn" of "view" is called
    And 1 second passes
    And the method "look" of "view" is called
    Then the property "seen" of "view" becomes "other is" within 5000 milliseconds
    And the property "loads" of "view" is 1

  # The page shown stays where it is kept, and the next one is kept anew.
  # A page says whether this run's cookie is there: Qt's runs are many, and
  # each finds what the one before it kept. Qt moves the cookies alone:
  # localStorage stays where the profile's first page had it.
  @api-QtWebEngine.WebEngineProfile.storageName
  Scenario: A profile given another storageName keeps the pages after that there
    Given the web server serves the text file "visits.html":
      """
      <!doctype html><html><head><script>
      const run = "run=" + location.search.slice(1).split("/")[0]
      document.title = document.cookie.includes(run) ? "known" : "new"; document.cookie = run + "; max-age=1000"
      </script></head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        property WebEngineProfile mine: WebEngineProfile { storageName: "Here"; offTheRecord: false }
        property string page: "$SERVER/visits.html?" + Date.now()
        profile: mine
        url: page + "/1"
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus) after.start() }
        Timer { id: after; interval: 300; onTriggered: view.seen += view.title + ", " }
        function again(name) { mine.storageName = name; url = page + "/" + seen.length }
      }
      """
    Then the property "seen" of "view" becomes "new, " within 10000 milliseconds
    When the method "again" of "view" is called with "Here"
    Then the property "seen" of "view" becomes "new, known, " within 10000 milliseconds
    When the method "again" of "view" is called with "There"
    Then the property "seen" of "view" becomes "new, known, new, " within 10000 milliseconds

  # The page shown keeps what its scripts made of it; loaded again, it runs
  # them or not. Nor does a view whose pages run no scripts run its own.
  @api-QtWebEngine.WebEngineView.settings @api-QtWebEngine.WebEngineSettings.javascriptEnabled
  Scenario Outline: A view whose pages <first> run scripts, and then <then>, loads its page again so
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        property string answer: "none"
        settings.javascriptEnabled: <on>
        url: "data:text/html,%3Ctitle%3Ewithout%3C/title%3E%3Cscript%3Edocument.title='with'%3C/script%3E"
        onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus) after.start() }
        Timer { id: after; interval: 300; onTriggered: view.seen += view.title + " " }
        function turn() { settings.javascriptEnabled = !settings.javascriptEnabled }
        function ask() { runJavaScript("1 + 1", r => answer = String(r)) }
        function again() { reload() }
      }
      """
    Then the property "seen" of "view" becomes "<before> " within 10000 milliseconds
    When the method "turn" of "view" is called
    And 1 second passes
    Then the property "title" of "view" is "<before>"
    When the method "again" of "view" is called
    Then the property "seen" of "view" becomes "<before> <after> " within 10000 milliseconds
    When the method "ask" of "view" is called
    Then the property "answer" of "view" becomes "<answer>" within 5000 milliseconds

    Examples:
      | first  | then   | on    | before  | after   | answer    |
      | do     | do not | true  | with    | without | undefined |
      | do not | do     | false | without | with    | 2         |

  # On Ljós a view made on an opaque colour does not become see-through (Qt's
  # does): it stays on the colour it had, and the log says so.
  @api-QtWebEngine.WebEngineView.backgroundColor
  Scenario Outline: A page with no background of its own is drawn on <what>, and so is the next
    Given the web server serves the text file "plain.html":
      """html
      1
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Rectangle {
        width: 200; height: 100; color: "#00ff00"
        WebEngineView {
          id: view; objectName: "view"
          width: 200; height: 100
          property int shown: 0
          backgroundColor: "<start>"
          url: "data:text/plain,1"
          onLoadingChanged: info => { if (info.status === WebEngineView.LoadSucceededStatus) shown++ }
          function turn(color) { backgroundColor = color }
          function next() { url = "$SERVER/plain.html" }
        }
      }
      """
    Then the property "shown" of "view" becomes 1 within 10000 milliseconds
    When 1 second passes
    Then the pixel at 100, 50 of the window is "<first>"
    When the method "turn" of "view" is called with "#0000ff"
    And 1 second passes
    Then the pixel at 100, 50 of the window is "#0000ff"
    When the method "turn" of "view" is called with "<color>"
    And 1 second passes
    Then the pixel at 100, 50 of the window is "<seen>"
    When the method "next" of "view" is called
    Then the property "shown" of "view" becomes 2 within 10000 milliseconds
    When 1 second passes
    Then the pixel at 100, 50 of the window is "<seen>"

    Examples:
      | what                             | start       | first   | color       | seen    |
      | another colour than it began on  | #ff0000     | #ff0000 | #ffff00     | #ffff00 |
      | a colour once it is see-through  | transparent | #00ff00 | #ffff00     | #ffff00 |
      | what is behind it when it was so | transparent | #00ff00 | transparent | #00ff00 |

  # Chromium's own canvas for one, which a see-through view does without.
  @api-QtWebEngine.WebEngineView.backgroundColor
  Scenario: A page whose color scheme is dark is drawn on a dark canvas, whatever opaque colour the view has
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property bool shown: false
        url: "data:text/html,%3Cmeta name=color-scheme content=dark%3E1"
        onLoadingChanged: info => shown = info.status === WebEngineView.LoadSucceededStatus
        function turn() { backgroundColor = "#0000ff" }
      }
      """
    Then the property "shown" of "view" becomes true within 10000 milliseconds
    When 1 second passes
    Then the pixel at 100, 50 of the window is "#121212"
    When the method "turn" of "view" is called
    And 1 second passes
    Then the pixel at 100, 50 of the window is "#121212"

  @api-QtWebEngine.WebEngineView.devToolsView @api-QtWebEngine.WebEngineView.inspectedView
  Scenario Outline: A bound <property> is still followed after the other side changed it
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 300
        property int which: 1
        property string seen: ""
        function shown() {
          return tools.inspectedView === one ? "one" : tools.inspectedView === two ? "two" : "none"
        }
        function turn() {
          seen = shown()
          <change>
          seen += " " + shown()
          for (const next of [2, 1]) { which = next; seen += " " + shown() }
        }
        WebEngineView { id: one; width: 200; height: 100; <page> }
        WebEngineView { id: two; y: 100; width: 200; height: 100; <other> }
        WebEngineView { id: tools; y: 200; width: 200; height: 100; <tools> }
      }
      """
    When 1 second passes
    And the method "turn" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | property      | change                     | page                                          | other                                         | tools                                       | seen             |
      | devToolsView  | tools.inspectedView = null | devToolsView: root.which === 1 ? tools : null | devToolsView: root.which === 2 ? tools : null |                                             | one none two one |
      | inspectedView | one.devToolsView = null    | url: "about:blank"                            | url: "about:blank"                            | inspectedView: root.which === 1 ? one : two | one none two one |

  @api-QtWebEngine.WebEngineView.devToolsView @api-QtWebEngine.WebEngineView.inspectedView
  Scenario: Two views bound to swap the views of their DevTools do so each time
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 400
        property bool swapped: false
        property string seen: ""
        function name(view) { return view === one ? "one" : view === two ? "two" : "none" }
        function turn() {
          const all = []
          for (const on of [true, false, true]) {
            swapped = on
            all.push(name(left.inspectedView) + " " + name(right.inspectedView))
          }
          seen = all.join(", ")
        }
        WebEngineView { id: one; width: 200; height: 100; devToolsView: root.swapped ? right : left }
        WebEngineView { id: two; y: 100; width: 200; height: 100; devToolsView: root.swapped ? left : right }
        WebEngineView { id: left; y: 200; width: 200; height: 100 }
        WebEngineView { id: right; y: 300; width: 200; height: 100 }
      }
      """
    When 1 second passes
    And the method "turn" of "root" is called
    Then the property "seen" of "root" is "two one, one two, two one"

  # A front end stops a page at a `debugger` statement: once it goes,
  # nobody is left to go on from there, so the page goes on by itself.
  # A worker it would have held at its start runs too.
  @api-QtWebEngine.WebEngineView.devToolsView
  Scenario: A page stopped by its DevTools goes on once they are let go
    Given the text file "stops.html":
      """
      <!doctype html>
      <html><head><title>Stops</title>
      <script>
      function go() { debugger; document.title = "went on" }
      function work() {
        const w = new Worker(URL.createObjectURL(new Blob(["postMessage('worked')"])));
        w.onmessage = e => document.title += ", " + e.data;
      }
      </script>
      </head><body></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 200
        WebEngineView {
          id: page; objectName: "page"; width: 200; height: 100
          url: Qt.resolvedUrl("stops.html")
          devToolsView: tools
        }
        WebEngineView { id: tools; y: 100; width: 200; height: 100 }
        property string stopped: ""
        Timer {
          id: stop; interval: 4000; running: true
          onTriggered: { page.runJavaScript("setTimeout(go, 0)"); release.start() }
        }
        Timer {
          id: release; interval: 1500
          onTriggered: { root.stopped = page.title; page.devToolsView = null; work.start() }
        }
        Timer { id: work; interval: 1000; onTriggered: page.runJavaScript("work()") }
      }
      """
    When 10 seconds pass
    Then the property "stopped" of "root" is "Stops"
    And the property "title" of "page" is "went on, worked"

  # On macOS Chromium reads the key that encrypts cookies from the login
  # keychain as it starts, and macOS asks the person for their password
  # for it (#586). A view whose profiles keep nothing on disk has no key to
  # ask for. The runner has no macOS surface yet: the decision is
  # ljos_webengine's unit test, and a run of examples/webbrowser on a Mac
  # shows no prompt.
  @backlog @ljos-only @api-QtWebEngine.WebEngineProfile.offTheRecord
  Scenario: A view off the record on macOS starts with no keychain access
    Given the web engine runs on "macOS"
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        objectName: "view"; width: 200; height: 100
        url: Qt.resolvedUrl("page.html")
      }
      """
    When 2 seconds pass
    Then the property "title" of "view" is "Fixture Page"
    And the web engine has not read the login keychain
