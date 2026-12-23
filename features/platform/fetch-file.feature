# Sources:
#   https://fetch.spec.whatwg.org/ (fetch, Response, a network error is a TypeError)
#   https://www.rfc-editor.org/rfc/rfc9110#section-9.3.4 (PUT: 201 Created for a new resource, 204 No Content for a replaced one)
#   https://www.rfc-editor.org/rfc/rfc9110#section-13.1.2 (If-None-Match: * fails with 412 Precondition Failed when the resource is there)
#   https://www.rfc-editor.org/rfc/rfc8089 (the file URI scheme)
#   https://docs.deno.com/runtime/fundamentals/security/ (reading and writing files only where the run lets it)
#   docs/DIALECT.md §4.19 (fetch of a file: URL, what lets an application read and write), §5.1 (js-script)
# Qt's QML reads a local file with XMLHttpRequest when QML_XHR_ALLOW_FILE_READ is 1
# (features/platform/xml-http-request.feature); nothing here is compared with it.

@ljos-only
Feature: fetch of a file: URL reads and writes the application's files
  A script reads a local file as it fetches anything: `fetch` of a
  `file:` URL gives a Response, `GET` and `HEAD` read the file, `PUT`
  writes it whole and `DELETE` removes it. The file is read and written
  on a thread of the platform, and the application has nothing to do
  while it waits. An application reads and writes only under the
  directories it was let read and write, as whoever started it said
  (`ljos run --allow-read`, `--allow-write`); its own files it reads
  anyway. A file that is not there is a response that is not ok, as a
  name a server does not have is; a file the application may not reach
  rejects with a TypeError that says what lets it.

  Rule: A file the application may read is a Response

    Scenario: A script fetches a file it may read and decodes the JSON it holds
      Given the application may read files under "docs"
      And the text file "docs/act.json":
        """
        {"activity": "Read a book"}
        """
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          Component.onCompleted: {
            const load = async (): Promise<void> => {
              const reply = await fetch("file:///docs/act.json")
              const given: unknown = await reply.json()
              let activity = "none"
              if (typeof given === "object" && given !== null && "activity" in given && typeof given.activity === "string") { activity = given.activity }
              root.got = `${reply.status} ${reply.ok} ${reply.statusText} ${reply.headers.get("content-type")} ${activity}`
            }
            load()
          }
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "200 true OK application/json Read a book"
      And the application has nothing scheduled

    Scenario: A file that is not there is a response that is not ok
      Given the application may read files under "docs"
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          Component.onCompleted: fetch("file:///docs/missing.txt")
            .then(async (reply: Response) => { root.got = `${reply.status} ${reply.ok} ${reply.statusText} [${await reply.text()}]` })
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "404 false Not Found []"

    Scenario: HEAD says what the file is without reading it
      Given the application may read files under "docs"
      And the text file "docs/notes.txt":
        """
        inside
        """
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          Component.onCompleted: fetch("file:///docs/notes.txt", { method: "HEAD" })
            .then(async (head: Response) => {
              const file = await (await fetch("file:///docs/notes.txt")).arrayBuffer()
              root.got = `${head.status} ${head.headers.get("content-type")} ${head.headers.get("content-length") === String(file.byteLength)} [${await head.text()}]`
            })
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "200 text/plain true []"

    Scenario Outline: A file whose name says no type is application/octet-stream
      Given the application may read files under "docs"
      And the text file "docs/<name>":
        """
        bytes
        """
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          Component.onCompleted: fetch("file:///docs/<name>")
            .then(async (reply: Response) => {
              const head = await fetch("file:///docs/<name>", { method: "HEAD" })
              root.got = `${reply.headers.get("content-type")} ${head.headers.get("content-type")}`
            })
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "application/octet-stream application/octet-stream"

      Examples:
        | name          |
        | data.bin      |
        | README        |
        | backup.tar.gz |

    Scenario: The application reads its own files without being let
      Given the data file "words.txt" holds "hi there"
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          Component.onCompleted: fetch("file:///words.txt")
            .then((reply: Response) => reply.text())
            .then((text: string) => { root.got = text })
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "hi there"

    Scenario Outline: A file the application may not read rejects, and says what lets it
      Given the application may read files under "docs"
      And the text file "private/key.txt":
        """
        secret
        """
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          Component.onCompleted: fetch("<url>")
            .then((reply: Response) => reply.text())
            .then((text: string) => { root.got = text })
            .catch((e: Error) => { root.got = `${e.name}: ${e.message}` })
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "TypeError: fetch failed: the application may not read <url>: `ljos run --allow-read=DIR` lets it read the files under DIR"
      And the application has nothing scheduled

      Examples:
        | url                                |
        | file:///private/key.txt            |
        | file:///docs/../private/key.txt    |
        | file:///docs/%2e%2e/private/key.txt |

    Scenario: Without being let, an application reads no file but its own
      Given the text file "docs/notes.txt":
        """
        inside
        """
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          Component.onCompleted: fetch("file:///docs/notes.txt")
            .catch((e: Error) => { root.got = e.message })
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "fetch failed: the application may not read file:///docs/notes.txt: `ljos run --allow-read=DIR` lets it read the files under DIR"

  Rule: A file the application may write is written whole with PUT, and removed with DELETE

    Scenario Outline: PUT writes the file whole, Created when it is new and No Content when it replaces one
      Given the application may write files under "docs"
      And the text file "docs/old.txt":
        """
        old words
        """
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          Component.onCompleted: fetch("file:///docs/<name>", { method: "PUT", body: "new words" })
            .then((reply: Response) => { root.got = `${reply.status} ${reply.ok} ${reply.statusText}` })
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "<got>"
      And the text file "docs/<name>" has the line "new words"
      And the application has nothing scheduled

      Examples:
        | name    | got                 |
        | new.txt | 201 true Created    |
        | old.txt | 204 true No Content |

    Scenario Outline: PUT with If-None-Match: * makes the file only when none is there
      Given the application may write files under "docs"
      And the text file "docs/old.txt":
        """
        old words
        """
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          Component.onCompleted: fetch("file:///docs/<name>", {
              method: "PUT", headers: { "If-None-Match": "*" }, body: "new words" })
            .then((reply: Response) => { root.got = `${reply.status} ${reply.ok} ${reply.statusText}` })
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "<got>"
      And the text file "docs/<name>" has the line "<holds>"
      And the application has nothing scheduled

      Examples:
        | name    | got                            | holds     |
        | new.txt | 201 true Created               | new words |
        | old.txt | 412 false Precondition Failed  | old words |

    Scenario: Of two writes that each make the file only when none is there, one makes it
      Given the application may write files under "docs"
      And the text file "docs/old.txt":
        """
        old words
        """
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          function make(body: string): Promise<number> {
            return fetch("file:///docs/new.txt", { method: "PUT", headers: { "if-none-match": "*" }, body })
              .then((reply: Response) => reply.status)
          }
          Component.onCompleted: Promise.all([make("one"), make("two")])
            .then((got: number[]) => { root.got = got.sort((a: number, b: number) => a - b).join(" ") })
            .catch((e: Error) => { root.got = `${e.name}: ${e.message}` })
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "201 412"

    Scenario: Being let read a directory does not let a script write there
      Given the application may read files under "docs"
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          Component.onCompleted: fetch("file:///docs/out.txt", { method: "PUT", body: "x" })
            .catch((e: Error) => { root.got = `${e.name}: ${e.message}` })
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "TypeError: fetch failed: the application may not write file:///docs/out.txt: `ljos run --allow-write=DIR` lets it write the files under DIR"
      And the text file "docs/out.txt" does not exist

    Scenario: A file is written only into a directory that is there
      Given the application may write files under "docs"
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          Component.onCompleted: fetch("file:///docs/drafts/out.txt", { method: "PUT", body: "x" })
            .catch((e: Error) => { root.got = e.message })
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "fetch failed: file:///docs/drafts/out.txt cannot be written: its directory is not there"
      And the text file "docs/drafts/out.txt" does not exist

    Scenario: DELETE removes the file
      Given the application may write files under "docs"
      And the text file "docs/old.txt":
        """
        old words
        """
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          Component.onCompleted: fetch("file:///docs/old.txt", { method: "DELETE" })
            .then((reply: Response) => { root.got = `${reply.status}` })
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "204"
      And the text file "docs/old.txt" does not exist

    Scenario: DELETE of a file that is not there is Not Found
      Given the application may write files under "docs"
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          Component.onCompleted: fetch("file:///docs/old.txt", { method: "DELETE" })
            .then((reply: Response) => { root.got = `${reply.status} ${reply.ok}` })
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "404 false"

    Scenario: A method that is not one of a file's rejects
      Given the application may write files under "docs"
      And the QML:
        """ljos
        import Ljos.Ui; import Ljos.Core
        Item {
          id: root; objectName: "root"
          property string got: ""
          Component.onCompleted: fetch("file:///docs/out.txt", { method: "POST", body: "x" })
            .catch((e: Error) => { root.got = e.message })
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "fetch failed: a file: URL has no POST: GET and HEAD read the file, PUT writes it and DELETE removes it"
      And the text file "docs/out.txt" does not exist

  Rule: A Task reads a file as it fetches anything

    Scenario: A Task whose run fetches a file is done with what the file holds
      Given the application may read files under "docs"
      And the text file "docs/act.txt":
        """
        Read a book
        """
      And the QML:
        """ljos
        import Ljos.Core
        import Ljos.Ui
        Item {
          id: root; objectName: "root"
          property string name: "act.txt"
          Task {
            id: activity; objectName: "activity"
            args: [root.name]
            run: async (name: string, signal: AbortSignal): Promise<string> =>
              (await (await fetch(`file:///docs/${name}`, { signal })).text()).trim()
          }
          property string shown: activity.value ?? activity.status
        }
        """
      When 1 second passes
      Then the property "shown" of "root" is "Read a book"
      And the property "status" of "activity" is "done"
      And the application has nothing scheduled

  @headless
  Rule: ljos check holds the JavaScript a file of Ljós's API imports

    Scenario: A JavaScript file a Ljós file imports is said, and its XMLHttpRequest is an error
      Given the file "read.js" without its indentation:
        """js
        function load(path, done) {
          const http = new XMLHttpRequest()
          http.onload = function () { done(http.responseText) }
          http.open("GET", path)
          http.send()
        }
        """
      And the file "Main.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import "read.js" as Read
        Item {}
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:2:8: warning: `read.js` is JavaScript, which ljos check does not hold to Ljós's API: write it as `read.ts`, which it holds as it holds this file [js-script]
        read.js:2:20: error: `XMLHttpRequest` is not in Ljós's API: use `fetch` [ts-forbidden]
        2 files, 1 errors, 1 warnings
        ljos: 1 errors
        """

    # The cast looks the type up as the script runs, so it names what `new` does.
    Scenario: A cast to XMLHttpRequest in a JavaScript file is an error at the type's name
      Given the file "read.js" without its indentation:
        """js
        function reply(held) { return (held as XMLHttpRequest).responseText }
        function kept(held) {
          const http = held
            as XMLHttpRequest
          return http
        }
        """
      And the file "Main.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import "read.js" as Read
        Item {}
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:2:8: warning: `read.js` is JavaScript, which ljos check does not hold to Ljós's API: write it as `read.ts`, which it holds as it holds this file [js-script]
        read.js:1:40: error: `XMLHttpRequest` is not in Ljós's API: use `fetch` [ts-forbidden]
        read.js:4:8: error: `XMLHttpRequest` is not in Ljós's API: use `fetch` [ts-forbidden]
        2 files, 2 errors, 1 warnings
        ljos: 2 errors
        """

    Scenario: A cast to an XMLHttpRequest the JavaScript file declares is its own
      Given the file "read.js" without its indentation:
        """js
        function declared(held) {
          const XMLHttpRequest = function () { this.sent = false }
          return held as XMLHttpRequest
        }
        function passed(held, XMLHttpRequest) { return held as XMLHttpRequest }
        """
      And the file "Main.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import "read.js" as Read
        Item {}
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:2:8: warning: `read.js` is JavaScript, which ljos check does not hold to Ljós's API: write it as `read.ts`, which it holds as it holds this file [js-script]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A JavaScript file reached through another's .import is held too
      Given the file "read.js" without its indentation:
        """js
        function open() { return new XMLHttpRequest() }
        """
      And the file "mail.js" without its indentation:
        """js
        .import "read.js" as Read
        function load() { return Read.open() }
        """
      And the file "Main.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import "mail.js" as Mail
        Item {}
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:2:8: warning: `mail.js` is JavaScript, which ljos check does not hold to Ljós's API: write it as `mail.ts`, which it holds as it holds this file [js-script]
        read.js:1:30: error: `XMLHttpRequest` is not in Ljós's API: use `fetch` [ts-forbidden]
        2 files, 1 errors, 1 warnings
        ljos: 1 errors
        """

    Scenario: A JavaScript module reached through another's ECMAScript import is held too
      Given the file "helper.mjs" without its indentation:
        """js
        export function make() { return new XMLHttpRequest() }
        """
      And the file "entry.mjs" without its indentation:
        """js
        import { make } from "./helper.mjs"
        export function run() { return make() }
        """
      And the file "Main.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import "entry.mjs" as Entry
        Item {}
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:2:8: warning: `entry.mjs` is JavaScript, which ljos check does not hold to Ljós's API: write it as `entry.ts`, which it holds as it holds this file [js-script]
        helper.mjs:1:37: error: `XMLHttpRequest` is not in Ljós's API: use `fetch` [ts-forbidden]
        2 files, 1 errors, 1 warnings
        ljos: 1 errors
        """

    Scenario: A script's XMLHttpRequest is placed where it is after an .import of a name that is not ASCII
      Given the file "lés.js" without its indentation:
        """js
        function name() { return "lés" }
        """
      And the file "mail.js" without its indentation:
        """js
        .import "lés.js" as Les
        function open() { return new XMLHttpRequest() }
        """
      And the file "Main.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import "mail.js" as Mail
        Item {}
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:2:8: warning: `mail.js` is JavaScript, which ljos check does not hold to Ljós's API: write it as `mail.ts`, which it holds as it holds this file [js-script]
        mail.js:2:30: error: `XMLHttpRequest` is not in Ljós's API: use `fetch` [ts-forbidden]
        2 files, 1 errors, 1 warnings
        ljos: 1 errors
        """

    Scenario: A file of Qt's API imports the same JavaScript as it did
      Given the file "read.js" without its indentation:
        """js
        function open() { return new XMLHttpRequest() }
        """
      And the file "Main.qml" without its indentation:
        """qml
        import QtQuick
        import "read.js" as Read
        Item {}
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

  Rule: ljos migrate rewrites a request for a local file into fetch

    @headless
    Scenario: A request for a file: URL is a fetch of it
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
            property string got: ""
            function load(): void {
                const http = new XMLHttpRequest()
                http.onreadystatechange = function() {
                    if (http.readyState === XMLHttpRequest.DONE)
                        got = http.status + " " + http.responseText
                }
                http.open("GET", "file:///docs/act.txt")
                http.send()
            }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        lowered ./Main.qml (8 edits)
        renamed ./Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        Item {
            property string got: ""
            function load(): void {
                fetch("file:///docs/act.txt").catch(() => Response.error()).then(async (http: Response) => {
                        got = http.status + " " + (await http.text())
                })
            }
        }
        """

    # XMLHttpRequest reads a file when QML_XHR_ALLOW_FILE_READ is 1; the fetch
    # it is lowered to reads where the application is let read.
    Scenario Outline: A lowered request for a file reads it where the application may read
      Given <let>
      And the text file "docs/act.txt":
        """
        Read a book
        """
      And Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Item {
            id: root; objectName: "root"
            property string got: ""
            Component.onCompleted: {
                const http = new XMLHttpRequest()
                http.onreadystatechange = function() {
                    if (http.readyState === XMLHttpRequest.DONE)
                        root.got = http.status + " [" + http.responseText.trim() + "]"
                }
                http.open("GET", "file:///docs/act.txt")
                http.send()
            }
        }
        """
      When 1 second passes
      Then the property "got" of "root" is "<got>"

      Examples:
        | let                                                         | got               |
        | the application may read files under "docs"                 | 200 [Read a book] |
        | the application may read local files through XMLHttpRequest | 0 []              |
