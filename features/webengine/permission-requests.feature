# Sources:
#   https://doc.qt.io/qt-6/qml-qtwebengine-webengineview.html
#   https://doc.qt.io/qt-6/qwebenginepermission.html
#   https://doc.qt.io/qt-6/qwebengineprofile.html
# Verified on Qt 6.12.0 (qml6, offscreen).
# Every page here is a file beside the QML or on the scenario's own web
# server (loopback): nothing is fetched from the internet. A run without a web engine
# leaves these scenarios out and says why.

@qt-parity @chromium
Feature: A view answers what a page asks permission for
  A page that wants to show notifications, know where it is, read the
  clipboard or use a camera asks first. The WebEngineView emits
  permissionRequested with a WebEnginePermission: who asks (origin), for
  what (permissionType) and how it stands (state, isValid). grant() or
  deny() answers the page, then or later; a request nobody answers keeps
  the page waiting. An answer to what a page keeps being allowed
  (notifications, its location, the clipboard, local fonts) is kept for
  the profile, so the page is not asked again. A question whose view went
  unanswered is not an answer: the page is asked again.

  Background:
    Given the web server serves the text file "notify.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      Notification.requestPermission().then(answer => document.title = answer)
      </script></body></html>
      """
    And the web server serves the text file "policy.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      const again = location.search === "?again"
      navigator.geolocation.getCurrentPosition(asked, asked, { timeout: 1000 })
      function asked() {
        Notification.requestPermission().then(() => {
          if (again) document.title = "asked twice"
          else location.search = "again"
        })
      }
      </script></body></html>
      """

  @api-QtWebEngine.WebEngineView.permissionRequested @api-QtWebEngine.WebEnginePermission.grant @api-QtWebEngine.WebEnginePermission.deny @api-QtWebEngine.WebEnginePermission.permissionType @api-QtWebEngine.WebEnginePermission.origin @api-QtWebEngine.WebEnginePermission.isValid
  Scenario Outline: A page asking to show notifications hears the view's answer
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string seen: ""
        url: "$SERVER/notify.html"
        onPermissionRequested: permission => {
          seen = permission.permissionType + " " + permission.state + " " + permission.isValid
          permission.<answer>()
          seen += " " + permission.state }
      }
      """
    When 2 seconds pass
    Then the property "seen" of "view" becomes "7 1 true <state>" within 10000 milliseconds
    And the property "title" of "view" becomes "<page hears>" within 10000 milliseconds

    Examples:
      | answer | state | page hears |
      | grant  | 2     | granted    |
      | deny   | 3     | denied     |

  @api-QtWebEngine.WebEnginePermission.deny
  Scenario: A page refused its location hears it was refused
    Given the text file "where.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      navigator.geolocation.getCurrentPosition(() => document.title = "found",
        error => document.title = "error " + error.code)
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property int asked: -1
        url: Qt.resolvedUrl("where.html")
        onPermissionRequested: permission => { asked = permission.permissionType; permission.deny() }
      }
      """
    # The view is asked before the page hears, so the wait is for the
    # question and then the page's answer; a page refused unasked fails at
    # the first, with the log saying which way it went.
    Then the property "asked" of "view" becomes 8 within 10000 milliseconds
    And the property "title" of "view" becomes "error 1" within 10000 milliseconds

  # A page from a web server asks the view to read the clipboard after a
  # click. The off-screen Qt oracle never shows this page: its title stays
  # the host and nothing is asked, so it cannot say what the page read.
  # A page that is refused says which call was, and whether it had the
  # focus as it was clicked and as it was refused (#1836).
  # With a display (the desktop sandbox, LJOS_WEBENGINE_CHROMIUM_FLAGS set
  # empty) Chromium reads the clipboard through its connection to the
  # display, a glib source the pump dispatches. Undispatched, the read
  # never came back and the title stayed "waiting".
  @ljos-only @api-QtWebEngine.WebEngineView.permissionRequested @api-QtWebEngine.WebEnginePermission.grant
  Scenario: A page granted the clipboard reads it
    Given the web server serves the text file "paste.html":
      """
      <!doctype html>
      <html><head><title>waiting</title><script>
      let focusAtClick
      const refused = call => error => { throw `${call} (focus ${focusAtClick}, then ${document.hasFocus()}): ${error}` }
      </script></head>
      <body style="margin:0"><div style="height:100px; background:#00ff00" onclick="
        focusAtClick = document.hasFocus()
        navigator.clipboard.writeText('copied').catch(refused('write'))
          .then(() => navigator.clipboard.readText().catch(refused('read')))
          .then(text => document.title = 'read ' + text, error => document.title = error)"></div>
      </body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        focus: true
        property int asked: -1
        property string heard: asked + ", " + title
        url: "$SERVER/paste.html"
        onPermissionRequested: permission => { asked = permission.permissionType; permission.grant() }
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    And 2 seconds pass
    Then the property "heard" of "view" becomes "9, read copied" within 10000 milliseconds

  # Asking takes the focus away from the page, as a question the view
  # shows does when the user answers it. The page had the focus when it
  # asked, so what it was allowed still reads the clipboard.
  @ljos-only @api-QtWebEngine.WebEngineView.permissionRequested @api-QtWebEngine.WebEnginePermission.grant
  Scenario: A page granted the clipboard after the focus left it still reads it
    Given the web server serves the text file "paste.html":
      """
      <!doctype html>
      <html><head><title>waiting</title><script>
      let focusAtClick
      const refused = call => error => { throw `${call} (focus ${focusAtClick}, then ${document.hasFocus()}): ${error}` }
      </script></head>
      <body style="margin:0"><div style="height:100px; background:#00ff00" onclick="
        focusAtClick = document.hasFocus()
        navigator.clipboard.writeText('copied').catch(refused('write'))
          .then(() => navigator.clipboard.readText().catch(refused('read')))
          .then(text => document.title = 'read ' + text, error => document.title = error)"></div>
      </body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        width: 200; height: 140
        WebEngineView {
          id: view; objectName: "view"
          width: 200; height: 100
          focus: true
          property int asked: -1
          property string heard: asked + ", " + title
          property var kept: null
          url: "$SERVER/paste.html"
          onPermissionRequested: permission => {
            asked = permission.permissionType
            kept = permission
            answer.forceActiveFocus()
            later.start()
          }
        }
        TextInput { id: answer; objectName: "answer"; y: 100; width: 200; height: 40 }
        Timer { id: later; interval: 500; onTriggered: view.kept.grant() }
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    And 2 seconds pass
    Then the property "heard" of "view" becomes "9, read copied" within 10000 milliseconds
    And the property "activeFocus" of "answer" is true

  # Focus emulation is one switch for the page: a read that has its
  # answer leaves it on while another one still waits for Chromium's.
  @ljos-only @api-QtWebEngine.WebEngineView.permissionRequested @api-QtWebEngine.WebEnginePermission.grant
  Scenario: A page granted two clipboard reads at once after the focus left it reads both
    Given the web server serves the text file "paste.html":
      """
      <!doctype html>
      <html><head><title>waiting</title><script>
      let focusAtClick
      const refused = call => error => { throw `${call} (focus ${focusAtClick}, then ${document.hasFocus()}): ${error}` }
      </script></head>
      <body style="margin:0"><div style="height:100px; background:#00ff00" onclick="
        focusAtClick = document.hasFocus()
        navigator.clipboard.writeText('copied').catch(refused('write'))
          .then(() => Promise.all([navigator.clipboard.readText(), navigator.clipboard.readText()])
            .catch(refused('read')))
          .then(texts => document.title = 'read ' + texts.join(' '), error => document.title = error)"></div>
      </body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        width: 200; height: 140
        WebEngineView {
          id: view; objectName: "view"
          width: 200; height: 100
          focus: true
          property int asked: 0
          property string heard: asked + ", " + title
          property var kept: []
          url: "$SERVER/paste.html"
          onPermissionRequested: permission => {
            asked++
            kept = kept.concat([permission])
            answer.forceActiveFocus()
            later.restart()
          }
        }
        TextInput { id: answer; objectName: "answer"; y: 100; width: 200; height: 40 }
        Timer { id: later; interval: 500; onTriggered: view.kept.forEach(permission => permission.grant()) }
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    And 2 seconds pass
    Then the property "heard" of "view" becomes "2, read copied copied" within 10000 milliseconds
    And the property "activeFocus" of "answer" is true

  @api-QtWebEngine.WebEngineView.permissionRequested @api-QtWebEngine.WebEnginePermission.grant
  Scenario: A page from a web server is asked for its location
    Given the web server serves the text file "where.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      navigator.geolocation.getCurrentPosition(() => document.title = "found",
        error => document.title = "error " + error.code, { timeout: 1000 })
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property int asked: -1
        url: "$SERVER/where.html"
        onPermissionRequested: permission => { asked = permission.permissionType; permission.grant() }
      }
      """
    When 3 seconds pass
    Then the property "asked" of "view" becomes 8 within 10000 milliseconds

  # A page that watches where it is asks as one asking where it is once
  # does, and hears the view's answer through its watch.
  @api-QtWebEngine.WebEngineView.permissionRequested @api-QtWebEngine.WebEnginePermission.deny
  Scenario: A page watching its location is asked and hears the answer
    Given the web server serves the text file "watch.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      navigator.geolocation.watchPosition(() => document.title = "found",
        error => document.title = "error " + error.code)
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property int asked: 0
        url: "$SERVER/watch.html"
        onPermissionRequested: permission => { asked++; permission.deny() }
      }
      """
    When 3 seconds pass
    Then the property "title" of "view" becomes "error 1" within 10000 milliseconds
    And the property "asked" of "view" is 1

  # A watch the page clears before the view answers never starts: the
  # page hears nothing, whatever the answer. A page that keeps the id in
  # the DOM clears it by its text, which is the same watch.
  @api-QtWebEngine.WebEngineView.permissionRequested @api-QtWebEngine.WebEnginePermission.deny
  Scenario: A page that clears its watch before the view answers hears nothing
    Given the web server serves the text file "cleared.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      const heard = what => () => document.title = what
      const first = navigator.geolocation.watchPosition(heard("first found"), heard("first refused"))
      const second = navigator.geolocation.watchPosition(heard("second found"), heard("second refused"))
      navigator.geolocation.clearWatch(first)
      navigator.geolocation.clearWatch(String(second))
      document.title = "cleared"
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        url: "$SERVER/cleared.html"
        onPermissionRequested: permission => permission.deny()
      }
      """
    When 3 seconds pass
    Then the property "title" of "view" is "cleared"

  # As with the clipboard granted, the off-screen Qt oracle never shows
  # this page, so it cannot say what the page heard.
  @ljos-only @api-QtWebEngine.WebEngineView.permissionRequested @api-QtWebEngine.WebEnginePermission.deny
  Scenario: A page refused the clipboard hears it was refused
    Given the web server serves the text file "paste.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head>
      <body style="margin:0"><div style="height:100px; background:#00ff00" onclick="
        navigator.clipboard.readText().then(text => document.title = 'read ' + text, error => document.title = error.name)"></div>
      </body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        focus: true
        property int asked: -1
        url: "$SERVER/paste.html"
        onPermissionRequested: permission => { asked = permission.permissionType; permission.deny() }
      }
      """
    When 2 seconds pass
    And the user presses the pointer at 100, 50
    And the user releases the pointer at 100, 50
    And 2 seconds pass
    Then the property "title" of "view" becomes "NotAllowedError" within 10000 milliseconds
    And the property "asked" of "view" is 9

  # A view that goes leaves its question unanswered, not refused: the
  # next view of the same page is asked again, however many went before.
  # Each view goes once it is asked (a moment later, not while it says
  # so), so how long a page takes to ask is not what is counted. One that
  # is never asked says how far it came (#1835).
  @api-QtWebEngine.WebEngineView.permissionRequested
  Scenario: A page whose views went without answering is asked by the next one
    Given the web server serves the text file "where.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      navigator.geolocation.getCurrentPosition(() => document.title = "found",
        error => document.title = "error " + error.code, { timeout: 5000 })
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 100
        property int asked: 0
        property int views: 1
        property string last: ""
        property string heard: `${asked} of ${views} asked, the last ${last}, loading ${loader.item?.loading}`
        Component {
          id: page
          WebEngineView {
            url: "$SERVER/where.html"
            property var kept: null
            onPermissionRequested: permission => { root.asked++; kept = permission; if (root.views < 5) next.start() }
            onTitleChanged: root.last = title
          }
        }
        Loader { id: loader; anchors.fill: parent; sourceComponent: page }
        Timer {
          id: next; interval: 1
          onTriggered: { loader.active = false; loader.active = true; root.views++ }
        }
      }
      """
    Then the property "heard" of "root" becomes "5 of 5 asked, the last waiting, loading false" within 30000 milliseconds

  # Seen once hearing "denied" (#542). A title read that fails prints the
  # log's last lines: on Ljós they say whether the view was asked (debug,
  # "the view is asked") and whether the page began without the script
  # that asks it, and how the view stood then (info, "began without").
  @api-QtWebEngine.WebEngineView.permissionRequested
  Scenario: A request nobody answers keeps the page waiting
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        url: "$SERVER/notify.html"
      }
      """
    When 3 seconds pass
    Then the log has no info matching "the view is not asked"
    And the property "title" of "view" is "waiting"

  # The view notes the page's title as it grants: a look after a bounded
  # wait lands when it lands (on Qt, up to one widening gap late), so a
  # read of "waiting" there could come after the grant.
  @api-QtWebEngine.WebEnginePermission.grant
  Scenario: A request kept and answered later answers the page then
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property var kept: null
        property int asked: 0
        property string beforeGrant: ""
        url: "$SERVER/notify.html"
        onPermissionRequested: permission => { asked++; kept = permission; later.start() }
        Timer { id: later; interval: 1500; onTriggered: { view.beforeGrant = view.title; view.kept.grant() } }
      }
      """
    When 1 second passes
    Then the property "asked" of "view" becomes 1 within 10000 milliseconds
    And the log has no info matching "the view is not asked"
    When 1 second passes
    Then the property "title" of "view" becomes "granted" within 10000 milliseconds
    And the property "beforeGrant" of "view" is "waiting"

  @api-QtWebEngine.WebEngineView.permissionRequested
  Scenario: A page granted notifications is not asked again
    Given the web server serves the text file "twice.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      Notification.requestPermission()
        .then(first => Notification.requestPermission().then(second => document.title = first + " " + second))
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property int asked: 0
        url: "$SERVER/twice.html"
        onPermissionRequested: permission => { asked++; permission.grant() }
      }
      """
    When 2 seconds pass
    Then the property "asked" of "view" becomes 1 within 10000 milliseconds
    And the property "title" of "view" becomes "granted granted" within 10000 milliseconds
    And the property "asked" of "view" is 1

  # A question that goes on to Chromium without the view asked says why on
  # the log, so a page refused where its view should have been asked
  # names the way it went: here the page's own answer, and the view's
  # answer before. The view is asked first, so a page that heard
  # "denied" fails there when it began without the script that asks the
  # view, and at its title when Chromium did not follow the view's answer.
  @ljos-only @api-QtWebEngine.WebEngineView.permissionRequested
  Scenario: The log says a page with its answer goes on without its view asked
    Given the web server serves the text file "twice.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      Notification.requestPermission()
        .then(first => Notification.requestPermission().then(second => document.title = first + " " + second))
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property int asked: 0
        url: "$SERVER/twice.html"
        onPermissionRequested: permission => { asked++; permission.grant() }
      }
      """
    Then the property "asked" of "view" becomes 1 within 10000 milliseconds
    And the log has no info matching "began without the script that asks the view first"
    And the property "title" of "view" becomes "granted granted" within 10000 milliseconds
    And the log has 1 info matching "asked for notifications, and the view is not asked: the page had an answer already: Notification.permission was not .default."

  @ljos-only @api-QtWebEngine.WebEngineView.permissionRequested @api-QtWebEngine.WebEngineProfile.persistentPermissionsPolicy
  Scenario: The log says a page its view answered before goes on without its view asked
    Given the web server serves the text file "twice.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      Notification.requestPermission()
        .then(first => Notification.requestPermission().then(second => document.title = first + " " + second))
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property int asked: 0
        profile: WebEngineProfile {
          storageName: "AskedBefore"; offTheRecord: false
          persistentPermissionsPolicy: WebEngineProfile.AskEveryTime
        }
        url: "$SERVER/twice.html"
        onPermissionRequested: permission => { asked++; permission.grant() }
      }
      """
    Then the property "asked" of "view" becomes 1 within 10000 milliseconds
    And the property "title" of "view" becomes "granted granted" within 10000 milliseconds
    And the property "asked" of "view" is 1
    And the log has 1 info matching "asked for notifications, and the view is not asked: the view allowed it before"

  # A srcdoc frame's address is about:srcdoc, whose origin is "null"; its
  # document has its page's origin, and that is the one the log names.
  @ljos-only @api-QtWebEngine.WebEngineView.permissionRequested
  Scenario: The log names the origin a srcdoc frame has from its page
    Given the web server serves the text file "framed.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      Notification.requestPermission().then(() => {
        const frame = document.createElement("iframe");
        frame.srcdoc = "<script>Notification.requestPermission()"
          + ".then(answer => parent.document.title = 'framed ' + answer)<" + "/script>";
        document.body.append(frame);
      })
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        url: "$SERVER/framed.html"
        onPermissionRequested: permission => permission.grant()
      }
      """
    Then the property "title" of "view" becomes "framed granted" within 10000 milliseconds
    And the log has 1 info matching "^WebEngineView: .http://127\.0\.0\.1:[0-9]+. asked for notifications, and the view is not asked: the page had an answer already"
    And the log has no info matching "null. asked for"

  # A profile whose policy is AskEveryTime keeps no answer: each view is
  # asked, and remembers what it was told for every page it shows. One
  # that stores answers is asked once, by the first view.
  @api-QtWebEngine.WebEngineProfile.persistentPermissionsPolicy
  Scenario Outline: A profile keeps the view's answer as long as its policy says
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      Item {
        id: root; objectName: "root"
        width: 200; height: 100
        property string asked: ""
        function ask(who, permission) { asked += (asked ? " " : "") + who + permission.permissionType; permission.grant() }
        WebEngineProfile {
          id: shared; storageName: "<name>"; offTheRecord: false
          persistentPermissionsPolicy: WebEngineProfile.<policy>
        }
        WebEngineView {
          width: 100; height: 100; profile: shared; url: "$SERVER/policy.html"
          onPermissionRequested: permission => root.ask("a", permission)
          onTitleChanged: if (title === "asked twice") later.active = true
        }
        Loader {
          id: later; x: 100; active: false
          sourceComponent: WebEngineView {
            objectName: "second"; width: 100; height: 100; profile: shared; url: "$SERVER/policy.html"
            onPermissionRequested: permission => root.ask("b", permission)
          }
        }
      }
      """
    When 8 seconds pass
    Then the property "title" of "second" becomes "asked twice" within 10000 milliseconds
    And the property "asked" of "root" is "<asked>"

    Examples:
      | name    | policy        | asked       |
      | Asking  | AskEveryTime  | a8 a7 b8 b7 |
      | Keeping | StoreInMemory | a8 a7       |

  @api-QtWebEngine.WebEnginePermission.origin
  Scenario: A page from a web server asks as its origin
    Given the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string asked: "nobody"
        url: "$SERVER/notify.html"
        onPermissionRequested: permission => {
          const origin = permission.origin.toString()
          asked = origin === "$SERVER/" ? "its origin" : origin
          permission.grant() }
      }
      """
    When 2 seconds pass
    Then the property "title" of "view" becomes "granted" within 10000 milliseconds
    And the property "asked" of "view" is "its origin"

  @api-QtWebEngine.WebEnginePermission.origin
  Scenario: A page from a file asks as the files' origin
    Given the text file "local.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      Notification.requestPermission().then(answer => document.title = answer)
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property string origin: ""
        url: Qt.resolvedUrl("local.html")
        onPermissionRequested: permission => { origin = permission.origin.toString(); permission.deny() }
      }
      """
    When 2 seconds pass
    Then the property "title" of "view" becomes "denied" within 10000 milliseconds
    And the property "origin" of "view" is "file:///"

  # Chromium lets a page of its own accord wait to hear it was refused
  # until the page has been seen for a while; what the view answered is
  # heard at once.
  @api-QtWebEngine.WebEnginePermission.deny
  Scenario: A page from a file nobody sees hears that it was refused
    Given the text file "local.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      Notification.requestPermission().then(answer => document.title = answer)
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property int asked: 0
        url: Qt.resolvedUrl("local.html")
        onPermissionRequested: permission => { asked++; visible = false; permission.deny() }
      }
      """
    Then the property "title" of "view" becomes "denied" within 10000 milliseconds
    And the property "asked" of "view" is 1
    And the property "visible" of "view" is false

  # Qt lets a page from a file show notifications once the view grants
  # them. Chromium as CEF builds it never lets a file's page show them, so
  # such a page hears that it was refused whatever the view answers, seen
  # or not.
  @qt-diverges @api-QtWebEngine.WebEnginePermission.grant
  Scenario: A page from a file granted notifications still hears it was refused
    Given the text file "local.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      Notification.requestPermission().then(answer => document.title = answer)
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property int asked: 0
        url: Qt.resolvedUrl("local.html")
        onPermissionRequested: permission => { asked++; permission.grant() }
      }
      """
    When 2 seconds pass
    Then the property "title" of "view" becomes "denied" within 10000 milliseconds
    And the property "asked" of "view" is 1

  # As above: Qt lets a file's page show them, and Chromium as CEF builds it
  # does not.
  @qt-diverges @api-QtWebEngine.WebEnginePermission.grant
  Scenario: A page from a file nobody sees, granted notifications, still hears it was refused
    Given the text file "local.html":
      """
      <!doctype html>
      <html><head><title>waiting</title></head><body><script>
      Notification.requestPermission().then(answer => document.title = answer)
      </script></body></html>
      """
    And the QML:
      """qml
      import QtQuick
      import QtWebEngine
      WebEngineView {
        id: view; objectName: "view"
        width: 200; height: 100
        property int asked: 0
        url: Qt.resolvedUrl("local.html")
        onPermissionRequested: permission => { asked++; visible = false; permission.grant() }
      }
      """
    Then the property "title" of "view" becomes "denied" within 10000 milliseconds
    And the property "asked" of "view" is 1
