# Sources:
#   docs/research/15-runtime-modules.md (the layout, the seam, loading, platforms and the plan)
#   docs/ARCHITECTURE.md section 4 (crate rules), 5.5 (explicit registration), 12.2 (no native code downloaded)
#   https://doc.rust-lang.org/reference/linkage.html (dylib, cdylib, prefer-dynamic)
#   https://learn.microsoft.com/en-us/windows/win32/dlls/dynamic-link-library-search-order
# `mise run bundle` and a program's loaded modules are Ljós's own: Qt has nothing to compare them with.

@ljos-only @headless
Feature: A program shares one runtime and loads a module when a file imports it
  A program built with `--dylib` is a small executable beside a set of
  shared libraries: the runtime, which every program of the set shares,
  and one library per module that only some programs use (3D, the web
  engine, media, Lottie, the compiler). The runtime loads a module the
  first time a file imports it, says so where the inspector and the log
  can see it, and keeps it until the program ends. Nothing is loaded on
  a timer and nothing polls for libraries. A static build stays: it is
  the same program in one file, for a platform or a person that wants
  that.

  Rule: A program built against the shared runtime is laid out as a set

    # The set is laid out from examples/packed-app/qml by features:run
    # before the scenarios start, or named by LJOS_DYLIB_SET.
    Scenario: A dylib bundle is an executable, the runtime, Rust's standard library and the list of modules
      Given a set laid out by the bundle with "--dylib"
      Then the set holds "bin/<set>", "lib/libljos_dylib<hash>.so", "lib/libstd<hash>.so" and "lib/ljos/modules.json", and nothing else
      And the set's program finds the runtime through its own directory, not the system's

    Scenario: Two programs of one set share the runtime's pages
      Given a set laid out by the bundle with "--dylib"
      When two copies of the set's program run headless until both are idle
      Then each copy maps the set's runtime and is counted only part of its pages

    Scenario: A static build is still one file
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {}
        """
      When the author runs "mise-tasks/bundle . --dry --out app"
      Then the command exits with status 0
      And the command's output mentions "--profile small"
      And the command's output does not mention "dylib"
      And a program built on the facade without --dylib needs no library of Ljós's or of Rust's to start

  # Each program is built by the bundle from the scenario's files into a
  # set that carries every module library the bundle makes, and runs
  # headless; what it loaded is read from its log and from the files it
  # maps. A library with two names for its module (Qt's and Ljós's) logs
  # both.
  Rule: A module is loaded the first time a file imports it

    Scenario: A file that imports Lottie loads the Lottie module
      Given a program built with "--dylib"
      And the file "Main.qml":
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item { LottieAnimation { source: "spin.json" } }
        """
      When the program loads "Main.qml"
      Then the log says "modules \"Qt.labs.lottieqt\", \"Ljos.Lottie\" loaded from lib/ljos/libljos_lottie.so"
      And the program's loaded modules are "Qt.labs.lottieqt"

    Scenario: The library answers to both of the module's names
      Given a program built with "--dylib"
      And the file "Main.qml":
        """qml
        import QtQuick
        import Ljos.Lottie
        Item { LottieAnimation { source: "spin.json" } }
        """
      When the program loads "Main.qml"
      Then the log says "modules \"Qt.labs.lottieqt\", \"Ljos.Lottie\" loaded from lib/ljos/libljos_lottie.so"

    Scenario: A program that never imports a module never loads it
      Given a program built with "--dylib"
      And the file "Main.qml":
        """qml
        import QtQuick
        Item {}
        """
      When the program loads "Main.qml"
      Then the program's loaded modules are empty
      And no file under "lib/ljos" is mapped by the program

    Scenario Outline: A file that imports a small part loads its module and no other
      Given a program built with "--dylib"
      And the file "Main.qml":
        """qml
        import QtQuick
        import <import>
        Item {}
        """
      When the program loads "Main.qml"
      Then the program's loaded modules are "<import>"

      Examples:
        | import               |
        | QtQml.XmlListModel   |
        | QtQuick.LocalStorage |
        | QtQuick.Pdf          |
        | QtMultimedia         |
        | QtQuick3D            |

    Scenario: A video plays through the library that decodes it
      Given a program built with "--dylib"
      And the media file "clip.mp4"
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtMultimedia
        Item {
            MediaPlayer {
                source: "clip.mp4"
                videoOutput: output
                Component.onCompleted: play()
                onMediaStatusChanged: if (mediaStatus === MediaPlayer.EndOfMedia) console.log("played to the end")
            }
            VideoOutput {
                id: output
                width: 64; height: 48
                onSourceRectChanged: if (sourceRect.width > 0) console.log("a picture " + sourceRect.width + " by " + sourceRect.height)
            }
        }
        """
      When the program loads "Main.qml"
      Then the log says "a picture 64 by 48"
      And the log says "played to the end"
      And the program's loaded modules are "QtMultimedia"

    # The AudioOutput is an object of the media library. A second copy of
    # that library's code in WebRTC's would not know it for one, and would
    # say so.
    Scenario: A call's library plays on an output of the media library, which it has loaded first
      Given a program built with "--dylib"
      And the file "Peer.qml":
        """qml
        import QtQuick
        import Ljos.WebRtc
        PeerConnection {
            property var other
            property int offer: -1
            property int answer: -1
            onIceCandidate: candidate => other.addIceCandidate(candidate)
            onResolved: (request, value) => {
                if (request !== offer && request !== answer) return
                setLocalDescription(value)
                other.setRemoteDescription(value)
                if (request === offer) other.answer = other.createAnswer({})
            }
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtMultimedia
        import Ljos.WebRtc
        Item {
            id: root
            property RtpReceiver heard: null
            MediaTrack { id: voice; tone: 1000 }
            AudioOutput { id: speaker }
            Peer { id: alice; other: bob }
            Peer { id: bob; other: alice; onTrack: (receiver, track) => { track.audioOutput = speaker; root.heard = receiver } }
            Timer {
                interval: 50; repeat: true; running: true
                onTriggered: {
                    if (root.heard === null || root.heard.audioLevel < 0.2) return
                    console.log("bob hears the tone")
                    stop(); alice.close(); bob.close()
                }
            }
            Component.onCompleted: { alice.addTrack(voice, ["call"]); alice.offer = alice.createOffer({}) }
        }
        """
      When the program loads "Main.qml"
      Then the log says "bob hears the tone"
      And the log does not say "audioOutput"
      And the program's loaded modules are "QtMultimedia" and "Ljos.WebRtc"

    # A body is a node of the scene: a second copy of the scene's code in
    # the physics library would not know the node for one.
    Scenario: A body falls in a scene of the library that physics needs, which is loaded first
      Given a program built with "--dylib"
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Physics
        View3D {
            id: view
            width: 64; height: 48
            PhysicsWorld { scene: view.scene }
            PerspectiveCamera { z: 300 }
            DynamicRigidBody {
                id: ball
                collisionShapes: SphereShape {}
                onYChanged: if (y < -100) { console.log("the ball fell"); destroy() }
            }
        }
        """
      When the program loads "Main.qml"
      Then the log says "the ball fell"
      And the program's loaded modules are "QtQuick3D" and "QtQuick3D.Physics"

    # What a picture is shows in its bytes, so a file that imports nothing
    # of PDF can still come to need it.
    Scenario: A picture that is a PDF document loads the library that reads it
      Given a program built with "--dylib"
      And a PDF file "pages.pdf" of pages "300 by 200, 100 by 50" painted "#ff0000"
      And the file "Main.qml":
        """qml
        import QtQuick
        Item {
            Image { id: picture; source: "pages.pdf" }
            Component.onCompleted: console.log("pages: " + picture.frameCount + ", " + picture.implicitWidth + " wide")
        }
        """
      When the program loads "Main.qml"
      Then the log says "pages: 2, 300 wide"
      And the program's loaded modules are "QtQuick.Pdf"

    Scenario: A picture of an unknown format loads no library
      Given a program built with "--dylib"
      And the file "picture.png":
        """
        no picture at all
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Image { source: "picture.png" }
        """
      When the program loads "Main.qml"
      Then the log says "Unsupported image format"
      And the program's loaded modules are empty

    Scenario: A script that imports a module itself loads it when it first uses it
      Given a program built with "--dylib"
      And the file "store.js":
        """js
        .import QtQuick.LocalStorage as Sql
        function kept() { return typeof Sql.LocalStorage }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "store.js" as Store
        Item { Component.onCompleted: console.log("local storage: " + Store.kept()) }
        """
      When the program loads "Main.qml"
      Then the log says "local storage: object"
      And the program's loaded modules are "QtQuick.LocalStorage"

    # Ljos.Models is the runtime's own, with a type each from three
    # libraries. The import does not say which of them a file uses.
    Scenario: A library that adds a type to a module of the runtime's loads when the type is first made
      Given a program built with "--dylib"
      And the file "Main.qml":
        """qml
        import QtQuick
        import Ljos.Models
        Item { JsonListModel {} }
        """
      When the program loads "Main.qml"
      Then the log says "module \"Ljos.Models\" loaded from lib/ljos/libljos_jsonmodel.so"
      And the program's loaded modules are "jsonmodel"

    Scenario: A file that uses only the runtime's own types of such a module loads no library
      Given a program built with "--dylib"
      And the file "Main.qml":
        """qml
        import QtQuick
        import Ljos.Models
        Item { ListModel {} }
        """
      When the program loads "Main.qml"
      Then the program's loaded modules are empty

    # The compiler does not see such a name, so the running program looks
    # it up in what the file imports.
    Scenario: A type a script comes to by a name it works out loads its library
      Given a program built with "--dylib"
      And the file "Main.qml":
        """qml
        import QtQuick
        import Ljos.Models
        Item { Component.onCompleted: console.log("by name: " + (this["Json" + "ListModel"] !== undefined)) }
        """
      When the program loads "Main.qml"
      Then the log says "by name: true"
      And the log says "module \"Ljos.Models\" loaded from lib/ljos/libljos_jsonmodel.so"
      And the program's loaded modules are "jsonmodel"

    Scenario: A name no module has loads nothing
      Given a program built with "--dylib"
      And the file "Main.qml":
        """qml
        import QtQuick
        import Ljos.Models
        Item { Component.onCompleted: console.log("by name: " + (this["Json" + "Nothing"] !== undefined)) }
        """
      When the program loads "Main.qml"
      Then the log says "by name: false"
      And the program's loaded modules are empty

    Scenario: A module loaded once stays loaded when its last item goes
      Given a program built with "--dylib" that has loaded "Qt.labs.lottieqt"
      When the item that imported it is destroyed
      Then the program's loaded modules are "Qt.labs.lottieqt"

    Scenario: An idle program with modules loaded does no work
      Given a program built with "--dylib" that has loaded "Qt.labs.lottieqt"
      When the program is idle for 2 seconds
      Then the program used no CPU time while idle

  # Another build is the same library with another set id in its header:
  # what a module built from other sources, flags or compiler carries, and
  # the only thing the loader tells them apart by.
  Rule: A module that cannot be loaded says why

    Scenario: A module whose library is missing is not installed, and says where it looked
      Given a program built with "--dylib"
      And the file "lib/ljos/libljos_lottie.so" is removed
      And the file "Main.qml":
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {}
        """
      When the program loads "Main.qml"
      Then loading fails with "Main.qml: module \"Qt.labs.lottieqt\" is not installed: its library lib/ljos/libljos_lottie.so is missing"

    Scenario: A type whose library is missing says which library that is
      Given a program built with "--dylib"
      And the file "lib/ljos/libljos_jsonmodel.so" is removed
      And the file "Main.qml":
        """qml
        import QtQuick
        import Ljos.Models
        Item { JsonListModel {} }
        """
      When the program loads "Main.qml"
      Then loading fails with "type \"JsonListModel\" is not in module \"Ljos.Models\": module \"jsonmodel\" is not installed: its library lib/ljos/libljos_jsonmodel.so is missing"

    Scenario: A document in a picture whose library is missing says which library that is
      Given a program built with "--dylib"
      And the file "lib/ljos/libljos_pdf.so" is removed
      And a PDF file "pages.pdf" of pages "300 by 200" painted "#ff0000"
      And the file "Main.qml":
        """qml
        import QtQuick
        Image { source: "pages.pdf" }
        """
      When the program loads "Main.qml"
      Then the log says "module \"pdf\" is not installed: its library lib/ljos/libljos_pdf.so is missing"
      And the log says "pages.pdf: Unsupported image format"

    # The library is asked for between two pictures then, and not while one
    # is read.
    Scenario: A document read beside the program whose library is missing says it too, and the next picture is shown
      Given a program built with "--dylib"
      And the file "lib/ljos/libljos_pdf.so" is removed
      And a PDF file "pages.pdf" of pages "300 by 200" painted "#ff0000"
      And the file "Main.qml":
        """qml
        import QtQuick
        Item {
            Image { source: "pages.pdf"; asynchronous: true; onStatusChanged: if (status === Image.Error) after.source = "data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' width='8' height='8'/>" }
            Image { id: after; asynchronous: true; onStatusChanged: if (status === Image.Ready) console.log("the next picture is shown") }
        }
        """
      When the program loads "Main.qml"
      Then the log says "module \"pdf\" is not installed: its library lib/ljos/libljos_pdf.so is missing"
      And the log says "pages.pdf: Unsupported image format"
      And the log says "the next picture is shown"

    Scenario: A script that reads a type whose library is missing says which library that is
      Given a program built with "--dylib"
      And the file "lib/ljos/libljos_jsonmodel.so" is removed
      And the file "Main.qml":
        """qml
        import QtQuick
        import Ljos.Models
        Item { Component.onCompleted: console.log("read: " + typeof JsonListModel) }
        """
      When the program loads "Main.qml"
      Then the log says "read: undefined"
      And the log says "type \"JsonListModel\" is not in module \"Ljos.Models\": module \"jsonmodel\" is not installed: its library lib/ljos/libljos_jsonmodel.so is missing"

    # What a binding says is held while the file is made, and its next run
    # replaces it.
    Scenario: A binding that reads the type and runs again before the file is made still says which library is missing
      Given a program built with "--dylib"
      And the file "lib/ljos/libljos_jsonmodel.so" is removed
      And the file "Main.qml":
        """qml
        import QtQuick
        import Ljos.Models
        Item {
          property int tick: 0
          property string read: tick + typeof JsonListModel
          Component.onCompleted: { tick = 1; console.log("read: " + read) }
        }
        """
      When the program loads "Main.qml"
      Then the log says "read: 1undefined"
      And the log says "type \"JsonListModel\" is not in module \"Ljos.Models\": module \"jsonmodel\" is not installed: its library lib/ljos/libljos_jsonmodel.so is missing"

    Scenario: A script that imports a module whose library is missing says which library that is
      Given a program built with "--dylib"
      And the file "lib/ljos/libljos_localstorage.so" is removed
      And the file "store.js":
        """js
        .import QtQuick.LocalStorage as Sql
        function kept() { return typeof Sql.LocalStorage }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "store.js" as Store
        Item { Component.onCompleted: console.log("local storage: " + Store.kept()) }
        """
      When the program loads "Main.qml"
      Then the log says "type \"LocalStorage\" is not in module \"QtQuick.LocalStorage\": module \"localstorage\" is not installed: its library lib/ljos/libljos_localstorage.so is missing"

    Scenario: A module from another build of the runtime is refused before any of its code runs
      Given a program built with "--dylib"
      And "lib/ljos/libljos_lottie.so" is replaced by the same module from another build
      And the file "Main.qml":
        """qml
        import QtQuick
        import Qt.labs.lottieqt
        Item {}
        """
      When the program loads "Main.qml"
      Then loading fails with "Main.qml: module \"Qt.labs.lottieqt\" was built for another runtime"

  Rule: What is loaded can be seen

    # A set's program serves an inspector only when it is built with one.
    Scenario: The inspector lists the loaded modules with their libraries and load times
      Given a program built with "--dylib --inspector" that has loaded "Qt.labs.lottieqt"
      When an agent calls the inspector tool "app_modules"
      Then the answer lists "Qt.labs.lottieqt" with its library path, its runtime build and how long it took to load
      And the answer lists the runtime itself with its build

    # The XML list, the JSON model and the folder list are types of one
    # module, Ljos.Models, and libraries of their own.
    Scenario: The inspector lists each library the program could still load
      Given a program built with "--dylib --inspector" that has loaded "QtQml.XmlListModel"
      When an agent calls the inspector tool "app_modules"
      Then the answer says the program could still load "jsonmodel" for "Ljos.Models.JsonListModel"
      And the answer does not say the program could still load "xml"

  # The program is given a directory of its user's files (packed-app's
  # --user-dir), empty when it starts. The program and the runtime link no
  # parser: the set's compiler module (lib/ljos/libljos_compiler.so) is
  # loaded when the directory has a file. A static program links the
  # compiler and applies the same file without a module.
  Rule: The compiler is a module a program loads when its user changes it

    Scenario: A program its users may change loads the compiler only once they have a file
      Given a program built with "--dylib --with user-qml"
      And the user's directory is empty
      When the program starts
      Then the program's loaded modules are empty

    Scenario: The user's first file loads the compiler
      Given a program built with "--dylib --with user-qml"
      When the user writes "Main.qml" in their directory
      Then the program's loaded modules are "compiler"
      And the program shows the user's "Main.qml"

    Scenario: A static program its users may change applies their first file with the compiler it links
      Given a program built with "--with user-qml"
      When the user writes "Main.qml" in their directory
      Then the program shows the user's "Main.qml"
