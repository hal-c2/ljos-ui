# Sources:
#   https://doc.qt.io/qt-6/qml-qttest-testcase.html
#   https://doc.qt.io/qt-6/qtquicktest-index.html
#   docs/ARCHITECTURE.md sections 17 and 18.1
# Verified on Qt 6.11.2 (qmltestrunner, offscreen).

Feature: Test files, test cases and what they import
  A run takes a directory: every `tst_*.qml` file in it is a test file,
  every `TestCase` in a file is run when it is ready, and a test file
  imports what an application file can, plus modules that exist for the
  tests alone.

  Rule: The test files of a directory are found and run in the order of their paths

    @qt-parity
    Scenario: Files whose names start with tst_ are run, also in directories below
      Given the file "tst_b.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase { name: "B"; function test_it() {} }
        """
      And the file "deep/tst_a.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase { name: "A"; function test_it() {} }
        """
      And the file "other.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase { name: "Other"; function test_it() {} }
        """
      When the tests are run
      Then the test report is:
        """
        PASS   : A::initTestCase()
        PASS   : A::test_it()
        PASS   : A::cleanupTestCase()
        PASS   : B::initTestCase()
        PASS   : B::test_it()
        PASS   : B::cleanupTestCase()
        Totals: 6 passed, 0 failed, 0 skipped
        """

    @qt-parity
    Scenario: A run in which no test case ran reports nothing at all
      Given the file "tst_empty.qml":
        """qml
        import QtQuick
        Item {}
        """
      When the tests are run
      Then the test report is:
        """
        """
      And the test run exits with status 0

    @qt-parity
    Scenario: A file that cannot be compiled is a failed test, and the other files still run
      Given the file "tst_a.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase { name: "Good"; function test_it() {} }
        """
      And the file "tst_broken.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase { name: "Broken"; function test_it() {
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Good::test_it()
        PASS   : Good::cleanupTestCase()
        """
      And the test report has the lines:
        """
           Loc: [tst_broken.qml(4)]
        Totals: 3 passed, 1 failed, 0 skipped
        """
      And the test run exits with status 1

    @ljos-only
    Scenario: The compile failure says what the compiler said
      Given the file "tst_broken.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase {
          name: "Broken"
          nothing: 1
        }
        """
      When the tests are run
      Then the test report is:
        """
        FAIL!  : tst_broken::compile() Cannot assign to non-existent property "nothing"
           Loc: [tst_broken.qml(5)]
        Totals: 0 passed, 1 failed, 0 skipped
        """

    @ljos-only
    Scenario Outline: A test of a <file> that does not compile is told where the mistake is
      Given the file "<file>":
        """<language>
        <import>

        Item {
          property int n:
        }
        """
      And the file "tst_near.qml":
        """qml
        import QtQuick
        import QtTest
        Item { Twice { id: t } TestCase { name: "Near"; function test_it() { verify(t) } } }
        """
      When the tests are run
      Then the test report is:
        """
        FAIL!  : tst_near::compile() Unexpected token
           Loc: [<file>(5)]
        Totals: 0 passed, 1 failed, 0 skipped
        """
      And the test run exits with status 1

      Examples:
        | file       | language | import         |
        | Twice.qml  | qml      | import QtQuick |
        | Twice.ljos | ljos     | import Ljos    |

  Rule: The test cases of a file run when they are ready, the last one first

    @qt-parity
    Scenario: Several test cases in one file run from the last to the first
      Given the file "tst_cases.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          TestCase { name: "First"; function test_it() {} }
          TestCase { name: "Second"; function test_it() {} }
          TestCase { name: "Third"; function test_it() {} }
        }
        """
      When the tests are run
      Then the test report is:
        """
        PASS   : Third::initTestCase()
        PASS   : Third::test_it()
        PASS   : Third::cleanupTestCase()
        PASS   : Second::initTestCase()
        PASS   : Second::test_it()
        PASS   : Second::cleanupTestCase()
        PASS   : First::initTestCase()
        PASS   : First::test_it()
        PASS   : First::cleanupTestCase()
        Totals: 9 passed, 0 failed, 0 skipped
        """

    @qt-parity
    Scenario: A test case that waits for the window runs after the ones that do not
      Given the file "tst_shown.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          width: 100; height: 100
          TestCase {
            name: "Shown"
            when: windowShown
            function test_it() { verify(windowShown) }
          }
          TestCase {
            name: "AtOnce"
            function test_it() {}
          }
        }
        """
      When the tests are run
      Then the test report is:
        """
        PASS   : AtOnce::initTestCase()
        PASS   : AtOnce::test_it()
        PASS   : AtOnce::cleanupTestCase()
        PASS   : Shown::initTestCase()
        PASS   : Shown::test_it()
        PASS   : Shown::cleanupTestCase()
        Totals: 6 passed, 0 failed, 0 skipped
        """

    @qt-parity
    Scenario: A test case runs when what it waits for becomes true
      Given the file "tst_when.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          id: root
          property bool ready: false
          Timer { interval: 50; running: true; onTriggered: root.ready = true }
          TestCase {
            name: "Waits"
            when: root.ready
            function test_it() { verify(root.ready) }
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Waits::test_it()
        """

    @qt-parity
    Scenario: The state of a test case can be read while it runs and after
      Given the file "tst_state.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          TestCase {
            id: first
            name: "A"
            function test_it() {
              verify(running)
              verify(!completed)
            }
          }
          TestCase {
            name: "B"
            function test_it() {
              verify(!first.running)
              verify(!first.completed)
            }
          }
          TestCase {
            name: "C"
            when: first.completed
            function test_it() { verify(!first.running) }
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : B::test_it()
        PASS   : B::cleanupTestCase()
        PASS   : A::initTestCase()
        PASS   : A::test_it()
        PASS   : A::cleanupTestCase()
        PASS   : C::initTestCase()
        PASS   : C::test_it()
        """

    @qt-parity
    Scenario: An optional test case that never becomes ready is left out
      Given the file "tst_optional.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          TestCase {
            name: "Never"
            when: false
            optional: true
            function test_it() {}
          }
          TestCase { name: "Always"; function test_it() {} }
        }
        """
      When the tests are run
      Then the test report is:
        """
        PASS   : Always::initTestCase()
        PASS   : Always::test_it()
        PASS   : Always::cleanupTestCase()
        Totals: 3 passed, 0 failed, 0 skipped
        """
      And the test run exits with status 0

    # Qt's runner waits for such a test case for ever. A run that cannot end
    # is of no use to a build, so Ljós ends it and says which case it was.
    @qt-diverges
    Scenario: A test case that never becomes ready is a failed test
      Given the file "tst_stuck.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          TestCase {
            name: "Stuck"
            when: false
            function test_it() {}
          }
          TestCase { name: "Fine"; function test_it() {} }
        }
        """
      When the tests are run
      Then the test report is:
        """
        PASS   : Fine::initTestCase()
        PASS   : Fine::test_it()
        PASS   : Fine::cleanupTestCase()
        FAIL!  : Stuck::initTestCase() 'when' never became true
           Loc: [tst_stuck.qml(4)]
        Totals: 3 passed, 1 failed, 0 skipped
        """
      And the test run exits with status 1

  Rule: A run can be narrowed to the functions asked for

    Background:
      Given the file "tst_pick.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          TestCase {
            name: "One"
            function test_a() {}
            function test_b_data() { return [{ tag: "low", n: 1 }, { tag: "high", n: 9 }] }
            function test_b(data) { verify(data.n > 0) }
          }
          TestCase {
            name: "Two"
            function test_a() {}
          }
        }
        """

    @qt-parity
    Scenario: One function of one test case
      When the tests matching "One::test_a" are run
      Then the test report is:
        """
        PASS   : One::initTestCase()
        PASS   : One::test_a()
        PASS   : One::cleanupTestCase()
        Totals: 3 passed, 0 failed, 0 skipped
        """

    @qt-parity
    Scenario: One row of a function
      When the tests matching "One::test_b:high" are run
      Then the test report is:
        """
        PASS   : One::initTestCase()
        PASS   : One::test_b(high)
        PASS   : One::cleanupTestCase()
        Totals: 3 passed, 0 failed, 0 skipped
        """

    @qt-parity
    Scenario: A name that no function has runs nothing and reports nothing
      When the tests matching "One::test_z" are run
      Then the test report is:
        """
        """

    @ljos-only
    Scenario: The name of a test case alone runs all of its functions
      When the tests matching "Two" are run
      Then the test report is:
        """
        PASS   : Two::initTestCase()
        PASS   : Two::test_a()
        PASS   : Two::cleanupTestCase()
        Totals: 3 passed, 0 failed, 0 skipped
        """

    @ljos-only
    Scenario: The name of a function alone runs it in every test case
      When the tests matching "test_a" are run
      Then the test report is:
        """
        PASS   : Two::initTestCase()
        PASS   : Two::test_a()
        PASS   : Two::cleanupTestCase()
        PASS   : One::initTestCase()
        PASS   : One::test_a()
        PASS   : One::cleanupTestCase()
        Totals: 6 passed, 0 failed, 0 skipped
        """

  Rule: A test file imports its neighbours and the modules of the import paths given

    @qt-parity
    Scenario: A type in a file next to the test file needs no import
      Given the file "Doubler.qml":
        """qml
        import QtQuick
        QtObject {
          property int input: 0
          readonly property int output: input * 2
        }
        """
      And the file "tst_near.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase {
          name: "Near"
          Doubler { id: doubler; input: 4 }
          function test_it() { compare(doubler.output, 8) }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Near::test_it()
        """

    @qt-parity
    Scenario: A run of the tests' directory imports a directory above it by its relative path
      Given the file "qml/Doubler.qml":
        """qml
        import QtQuick
        QtObject {
          property int input: 0
          readonly property int output: input * 2
        }
        """
      And the file "tests/tst_up.qml":
        """qml
        import QtQuick
        import QtTest
        import "../qml"
        TestCase {
          name: "Up"
          Doubler { id: doubler; input: 5 }
          function test_it() { compare(doubler.output, 10) }
        }
        """
      When the tests in "tests" are run
      Then the test report has the lines:
        """
        PASS   : Up::test_it()
        """

    @qt-parity
    Scenario Outline: A file outside the directory of the tests has the scripts it imports
      Given the file "lib/js/small.js":
        """
        .pragma library
        .import "more.js" as More
        function path(n) { return "M0 0L" + More.tail(n) }
        """
      And the file "lib/js/more.js":
        """
        .pragma library
        function tail(n) { return n }
        """
      And the file "lib/A.qml":
        """qml
        import QtQuick
        import "js/small.js" as S
        Item { property string p: S.path("1") }
        """
      And the file "tests/near/N.qml":
        """qml
        import QtQuick
        import "../../lib/js/small.js" as S
        Item { property string p: S.path("1") }
        """
      And the file "tests/tst_far.qml":
        """qml
        import QtQuick
        import QtTest
        import "../lib"
        import "near"
        TestCase {
          name: "Far"
          <type> { id: made }
          function test_it() { compare(made.p, "M0 0L1") }
        }
        """
      When the tests in "tests" are run
      Then the test report has the lines:
        """
        PASS   : Far::test_it()
        """
      And the test run exits with status 0

      Examples:
        | type |
        | A    |
        | N    |

    # What a module takes types alone from is gone from what it runs, and it is still checked
    # against it (#1888). Qt has no TypeScript.
    @ljos-only
    Scenario Outline: A module outside the directory of the tests has the types it imports
      Given the file "lib/types.ts":
        """ts
        export interface Entry { title: string }
        """
      And the file "lib/<module>":
        """ts
        <import>
        export function entry(): <type> { return { title: "a" } }
        """
      And the file "tests/tst_far.ljos":
        """ljos
        import QtTest
        import "../lib/<module>" as Lib
        TestCase {
          name: "Far"
          function test_it() { const title: string = Lib.entry().title; compare(title, "a") }
        }
        """
      When the tests in "tests" are run
      Then the test report has the lines:
        """
        PASS   : Far::test_it()
        """
      And the test run exits with status 0

      Examples:
        | module | import                                                                           | type    |
        | a.ts   | import type { Entry } from "./types.ts"                                          | Entry   |
        | a.ts   | import { type Entry } from "./types.ts"                                          | Entry   |
        | a.ts   | import { Entry } from "./types.ts"                                               | Entry   |
        | a.ts   | import type * as T from "./types.ts"                                             | T.Entry |
        | a.ts   | import type { Entry } from "./types.ts"; export type { Entry } from "./types.ts" | Entry   |
        | a.lts  | import type { Entry } from "./types.ts"                                          | Entry   |

    @ljos-only
    Scenario: The types a module outside the directory of the tests imports have the types they import
      Given the file "lib/deep/title.ts":
        """ts
        export type Title = "a" | "b"
        """
      And the file "lib/types.ts":
        """ts
        import type { Title } from "./deep/title.ts"
        export interface Entry { title: Title }
        """
      And the file "lib/a.ts":
        """ts
        import type { Entry } from "./types.ts"
        export function entry(): Entry { return { title: "c" } }
        """
      And the file "tests/tst_far.ljos":
        """ljos
        import QtTest
        import "../lib/a.ts" as Lib
        TestCase {
          name: "Far"
          function test_it() { compare(Lib.entry().title, "a") }
        }
        """
      When the tests in "tests" are run
      Then the test report has the lines:
        """
        FAIL!  : tst_far::compile() `title` is `"a" | "b"`; this gives it `"c"`
        """
      And the test run exits with status 1

    @ljos-only
    Scenario Outline: A JavaScript file outside the directory of the tests has the declarations beside it
      Given the file "lib/<script>":
        """js
        export function entry() { return { title: "a" } }
        """
      And the file "lib/<declarations>":
        """ts
        import type { Entry } from "./types.ts"
        export function entry(): Entry
        """
      And the file "lib/types.ts":
        """ts
        export interface Entry { title: string }
        """
      And the file "lib/a.ts":
        """ts
        export { entry } from "./<script>"
        """
      And the file "tests/tst_far.ljos":
        """ljos
        import QtTest
        import "../lib/<imported>" as Lib
        TestCase {
          name: "Far"
          function test_it() { const title: string = Lib.entry().title; compare(title, "a") }
        }
        """
      When the tests in "tests" are run
      Then the test report has the lines:
        """
        PASS   : Far::test_it()
        """
      And the test run exits with status 0

      Examples:
        | script | declarations | imported |
        | b.js   | b.d.ts       | a.ts     |
        | b.js   | b.d.ts       | b.js     |
        | b.mjs  | b.d.mts      | a.ts     |

    @ljos-only
    Scenario: A Worker of a file outside the directory of the tests has the module it runs
      Given the file "lib/double.ts":
        """ts
        export function onMessage(message: number): number { return message * 2 }
        """
      And the file "lib/Twice.ljos":
        """ljos
        Item {
          id: root
          property int shown: 0
          function send(n: number) { worker.postMessage(n) }
          Worker { id: worker; module: "./double.ts"; onMessage: (n) => root.shown = n }
        }
        """
      And the file "tests/tst_far.ljos":
        """ljos
        import QtTest
        import "../lib"
        Item {
          Twice { id: twice }
          TestCase {
            name: "Far"
            function test_it() { twice.send(4); tryCompare(twice, "shown", 8) }
          }
        }
        """
      When the tests in "tests" are run
      Then the test report has the lines:
        """
        PASS   : Far::test_it()
        """
      And the test run exits with status 0

    # The runner's project does not hold a file outside the tests' directory, so one a test
    # loads by its address is compiled as it is reached. Its address says its dialect: a
    # `.ljos` file is Ljós's API, and its `import Ljos.Ui` is not refused as a `.qml` file's
    # would be (#1357).
    @ljos-only
    Scenario Outline: A Ljós file outside the directory of the tests that a test loads by its address is read as Ljós's API
      Given the file "ui/Header.ljos":
        """ljos
        import Ljos.Ui
        Item { property string title: "Hi" }
        """
      And the file "tests/tst_load.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase {
          name: "Load"
          Loader { id: loader }
          function test_it() {
            <load>
            verify(made !== null, "made")
            compare(made.title, "Hi")
          }
        }
        """
      When the tests in "tests" are run
      Then the test report has the lines:
        """
        PASS   : Load::test_it()
        """
      And the test run exits with status 0

      Examples:
        | load                                                                                     |
        | loader.source = Qt.resolvedUrl("../ui/Header.ljos"); const made = loader.item            |
        | loader.setSource(Qt.resolvedUrl("../ui/Header.ljos"), {}); const made = loader.item      |
        | const made = Qt.createComponent("../ui/Header.ljos").createObject(this)                  |

    @qt-parity
    Scenario: A file of a module in an import path has the script beside it
      Given the file "imports/Helpers/qmldir":
        """
        module Helpers
        Tripler 1.0 Tripler.qml
        """
      And the file "imports/Helpers/times.js":
        """
        function by(a, b) { return a * b }
        """
      And the file "imports/Helpers/Tripler.qml":
        """qml
        import QtQuick
        import "times.js" as Times
        QtObject { property int output: Times.by(4, 3) }
        """
      And the file "tests/tst_far.qml":
        """qml
        import QtQuick
        import QtTest
        import Helpers
        TestCase {
          name: "Far"
          Tripler { id: tripler }
          function test_it() { compare(tripler.output, 12) }
        }
        """
      When the tests in "tests" are run with the import path "imports"
      Then the test report has the lines:
        """
        PASS   : Far::test_it()
        """

    @qt-parity
    Scenario: A module in an import path given to the run can be imported
      Given the file "imports/Helpers/qmldir":
        """
        module Helpers
        Tripler 1.0 Tripler.qml
        """
      And the file "imports/Helpers/Tripler.qml":
        """qml
        import QtQuick
        QtObject {
          property int input: 0
          readonly property int output: input * 3
        }
        """
      And the file "tst_far.qml":
        """qml
        import QtQuick
        import QtTest
        import Helpers
        TestCase {
          name: "Far"
          Tripler { id: tripler; input: 4 }
          function test_it() { compare(tripler.output, 12) }
        }
        """
      When the tests are run with the import path "imports"
      Then the test report has the lines:
        """
        PASS   : Far::test_it()
        """

    @qt-parity
    Scenario: Without the import path the module is not found and the file fails
      Given the file "imports/Helpers/qmldir":
        """
        module Helpers
        Tripler 1.0 Tripler.qml
        """
      And the file "imports/Helpers/Tripler.qml":
        """qml
        import QtQuick
        QtObject {}
        """
      And the file "tst_far.qml":
        """qml
        import QtQuick
        import QtTest
        import Helpers
        TestCase { name: "Far"; function test_it() {} }
        """
      When the tests are run
      Then the test report has the lines:
        """
           Loc: [tst_far.qml(3)]
        Totals: 0 passed, 1 failed, 0 skipped
        """
      And the test run exits with status 1

  Rule: A test file imports the modules an application file can

    @qt-parity
    Scenario: A test keeps rows in a local database
      Given the file "tst_storage.qml":
        """qml
        import QtQuick
        import QtQuick.LocalStorage
        import QtTest
        TestCase {
          name: "Storage"
          function test_rows() {
            let db = LocalStorage.openDatabaseSync("Notes", "1.0", "notes")
            let names = []
            db.transaction(function (tx) {
              tx.executeSql("CREATE TABLE IF NOT EXISTS notes (title TEXT)")
              tx.executeSql("DELETE FROM notes")
              tx.executeSql("INSERT INTO notes VALUES (?)", ["milk"])
              tx.executeSql("INSERT INTO notes VALUES (?)", ["bread"])
              let rs = tx.executeSql("SELECT title FROM notes ORDER BY title")
              for (let i = 0; i < rs.rows.length; i++)
                names.push(rs.rows.item(i).title)
            })
            compare(names.join(","), "bread,milk")
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Storage::test_rows()
        """
      And the test run exits with status 0

    @qt-parity
    Scenario: A test reads the items of an XML file next to it
      Given the file "feed.xml":
        """
        <feed><item><title>First</title></item><item><title>Second</title></item></feed>
        """
      And the file "tst_xml.qml":
        """qml
        import QtQuick
        import QtQml.XmlListModel
        import QtTest
        TestCase {
          name: "Xml"
          XmlListModel {
            id: feed
            source: Qt.resolvedUrl("feed.xml")
            query: "/feed/item"
            XmlListModelRole { name: "title"; elementName: "title" }
          }
          function test_items() {
            tryCompare(feed, "status", XmlListModel.Ready)
            compare(feed.count, 2)
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Xml::test_items()
        """
      And the test run exits with status 0

    @qt-parity
    Scenario: A test lists the files of a folder next to it
      Given the file "notes/one.txt":
        """
        one
        """
      And the file "notes/two.txt":
        """
        two
        """
      And the file "notes/three.md":
        """
        three
        """
      And the file "tst_folder.qml":
        """qml
        import QtQuick
        import Qt.labs.folderlistmodel
        import QtTest
        TestCase {
          name: "Folder"
          FolderListModel {
            id: folder
            folder: Qt.resolvedUrl("notes")
            nameFilters: ["*.txt"]
          }
          function test_files() {
            tryCompare(folder, "status", FolderListModel.Ready)
            compare(folder.count, 2)
            compare(folder.get(0, "fileName"), "one.txt")
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Folder::test_files()
        """
      And the test run exits with status 0

  Rule: A test reaches the network

    @qt-parity
    Scenario: A test waits for what it fetched
      Given the web server serves the text file "act.json":
        """
        {"activity": "Read a book"}
        """
      And the file "tst_fetch.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase {
          name: "Fetch"
          function test_fetch() {
            let http = new XMLHttpRequest()
            let done = false
            http.onload = () => done = true
            http.open("GET", "$SERVER/act.json")
            http.send()
            tryVerify(() => done, 5000)
            compare(http.status, 200)
            compare(JSON.parse(http.responseText).activity, "Read a book")
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Fetch::test_fetch()
        """

    # A server answers on the machine's time and a test's clock does not run on it, so a wait
    # with a connection open is given as much of the machine's, and ends once what it waits
    # for holds (#2037). A hundred echoes are more than arrive while no time is given.
    @qt-parity
    Scenario Outline: <wait> sees what a server says on an open connection
      Given the file "tst_socket.qml":
        """qml
        import QtQuick
        import QtTest
        import QtWebSockets
        Item {
          id: root
          property int echoes: 0
          WebSocket {
            url: "$WS_SERVER/echo"; active: true
            onStatusChanged: if (status === WebSocket.Open) sendTextMessage("ping")
            onTextMessageReceived: (message) => { if (++root.echoes < 100) sendTextMessage(message) }
          }
          TestCase {
            name: "Socket"
            function test_it() { <wait>; compare(root.echoes, 100) }
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Socket::test_it()
        """

      Examples:
        | wait                                 |
        | tryCompare(root, "echoes", 100)      |
        | tryVerify(() => root.echoes === 100) |
        | wait(3000)                           |

    @qt-parity
    Scenario: A test case whose "when" a server brings about is run
      Given the file "tst_when.qml":
        """qml
        import QtQuick
        import QtTest
        import QtWebSockets
        Item {
          id: root
          property int echoes: 0
          WebSocket {
            url: "$WS_SERVER/echo"; active: true
            onStatusChanged: if (status === WebSocket.Open) sendTextMessage("ping")
            onTextMessageReceived: (message) => { if (++root.echoes < 100) sendTextMessage(message) }
          }
          TestCase { name: "When"; when: root.echoes === 100; function test_it() { compare(root.echoes, 100) } }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : When::test_it()
        """

    # The wait is a minute long; the scenario would not live through it.
    @ljos-only
    Scenario: A wait with a connection open ends once what it waits for holds
      Given the file "tst_soon.qml":
        """qml
        import QtQuick
        import QtTest
        import QtWebSockets
        Item {
          id: root
          property int echoes: 0
          WebSocket {
            url: "$WS_SERVER/echo"; active: true
            onStatusChanged: if (status === WebSocket.Open) sendTextMessage("ping")
            onTextMessageReceived: (message) => { if (++root.echoes < 100) sendTextMessage(message) }
          }
          TestCase {
            name: "Soon"
            function test_it() {
              const from = Date.now()
              tryCompare(root, "echoes", 100, 60000)
              verify(Date.now() - from < 30000, "it ended early")
            }
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Soon::test_it()
        """

  Rule: The results can be read by a program

    @ljos-only
    Scenario: The results are also written as data
      Given the file "tst_data.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase {
          name: "Data"
          function test_bad() { compare(1, 2) }
          function test_good() {}
          function test_later() { skip("not yet") }
        }
        """
      When the tests are run
      Then the test results' "/totals/passed" is 3
      And the test results' "/totals/failed" is 1
      And the test results' "/totals/skipped" is 1
      And the test results' "/tests/1/case" is "Data"
      And the test results' "/tests/1/function" is "test_bad"
      And the test results' "/tests/1/outcome" is "fail"
      And the test results' "/tests/1/messages/0/kind" is "fail"
      And the test results' "/tests/1/messages/0/message" is "Compared values are not the same"
      And the test results' "/tests/1/messages/0/actual" is "1"
      And the test results' "/tests/1/messages/0/expected" is "2"
      And the test results' "/tests/1/messages/0/line" is 5
      And the test results' "/tests/2/outcome" is "pass"
      And the test results' "/tests/3/outcome" is "skip"

  Rule: Waiting costs no time

    @ljos-only
    Scenario: An hour of the application's time passes in a moment
      Given the file "tst_hour.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase {
          id: root
          name: "Hour"
          property int ticks: 0
          Timer { interval: 60000; repeat: true; running: true; onTriggered: root.ticks += 1 }
          function test_wait() {
            const before = ticks
            wait(3600000)
            compare(ticks - before, 60)
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Hour::test_wait()
        """

  # A worker's thread runs on the machine's time and not on the application's. The clock of
  # a test stands still while a worker has something to answer, so how fast its thread is
  # started and scheduled decides nothing.
  Rule: A wait gives a worker the time it needs, up to as long as the wait is

    Background:
      Given the file "slow.js":
        """js
        WorkerScript.onMessage = function (n) {
          const until = Date.now() + 300
          while (Date.now() < until) { }
          WorkerScript.sendMessage(n * 2)
        }
        """

    @qt-parity
    Scenario Outline: <wait> sees what a worker says after 300 ms of work
      Given the file "tst_slow.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          id: root
          property int shown: 0
          WorkerScript { id: worker; source: "slow.js"; onMessage: (n) => root.shown = n }
          SignalSpy { id: spy; target: worker; signalName: "message" }
          TestCase {
            name: "Slow"
            function test_it() { worker.sendMessage(4); <wait>; compare(root.shown, 8) }
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Slow::test_it()
        """

      Examples:
        | wait                              |
        | tryCompare(root, "shown", 8)      |
        | tryVerify(() => root.shown === 8) |
        | spy.wait()                        |
        | wait(3000)                        |

    @qt-parity
    Scenario: What a timer sends a worker in the middle of a wait is answered in it
      Given the file "tst_later.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          id: root
          property int shown: 0
          WorkerScript { id: worker; source: "slow.js"; onMessage: (n) => root.shown = n }
          Timer { id: timer; interval: 100; onTriggered: worker.sendMessage(4) }
          TestCase {
            name: "Later"
            function test_it() { timer.start(); tryCompare(root, "shown", 8) }
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Later::test_it()
        """

    @qt-parity
    Scenario: A test case whose "when" a worker brings about is run
      Given the file "tst_when.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          id: root
          property int shown: 0
          WorkerScript { id: worker; source: "slow.js"; onMessage: (n) => root.shown = n }
          Component.onCompleted: worker.sendMessage(4)
          TestCase { name: "When"; when: root.shown === 8; function test_it() { compare(root.shown, 8) } }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : When::test_it()
        """

    # A script that says something and goes on is not waited for once it has said it.
    @ljos-only
    Scenario: A wait that ran out while a worker was at work says so
      Given the file "endless.js":
        """js
        WorkerScript.onMessage = function (n) { WorkerScript.sendMessage(n); for (;;) { } }
        """
      And the file "tst_endless.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          id: root
          property int shown: 0
          WorkerScript { id: worker; source: "endless.js"; onMessage: (n) => root.shown = n }
          TestCase {
            name: "Endless"
            function test_it() {
              worker.sendMessage(4)
              tryCompare(root, "shown", 4)
              tryCompare(root, "shown", 5, 50)
            }
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        FAIL!  : Endless::test_it() property shown
           Actual   (): 4
           Expected (): 5
           Loc: [tst_endless.qml(12)]
        INFO   : Endless::test_it() A Worker was still at work after the 50 ms waited
        """

    @ljos-only
    Scenario: What a wait checks as it goes on takes nothing from what it says at its end
      Given the file "endless.js":
        """js
        WorkerScript.onMessage = function (n) { for (;;) { } }
        """
      And the file "tst_checks.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          WorkerScript { id: worker; source: "endless.js" }
          TestCase {
            name: "Checks"
            function test_it() {
              worker.sendMessage(4)
              tryVerify(() => { compare(1, 1); return false }, 50, "it is never so")
            }
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        FAIL!  : Checks::test_it() 'it is never so' returned FALSE. ()
           Loc: [tst_checks.qml(9)]
        INFO   : Checks::test_it() A Worker was still at work after the 50 ms waited
        """
