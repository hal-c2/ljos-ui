# Sources:
#   docs/ARCHITECTURE.md section 4, crate rules (the parser is the application's choice)
#   docs/research/17-size-tiers.md section 6 (what an author does)
#
# `ljos bundle`: a program out of a directory of QML, with `ljos` alone and
# no checkout of the toolkit (docs/research/17-size-tiers.md section 6).
#
# Every scenario here is a dry one: what a real build does is held by
# `features/tooling/bundle.feature`, whose `mise-tasks/bundle` runs this
# command on this checkout.
@ljos-only @headless
Feature: ljos bundle
  An application's author has `ljos` installed and nothing else of the
  toolkit. `ljos bundle` makes one file of their application, which starts
  on a machine with nothing of Ljós on it.

  Rule: The command works in any directory

    Scenario: A dry bundle says what it would build, and for which tier
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      When the author runs "ljos bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "tier app"
      And the command's output mentions "--profile small"
      And the command's output mentions "LJOS_APP_ROOT=Main"

    Scenario: A program to try is built without optimising the whole of it again
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      When the author runs "ljos bundle . --profile trial --dry"
      Then the command exits with status 0
      And the command's output mentions "--profile trial"

    Scenario: The program goes where a build that carries every file does not look
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      When the author runs "ljos bundle --dry"
      Then the command exits with status 0
      And the command's output mentions "target/bundle/"
      And the project has no "target"

    Scenario: A root it does not have is named
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      When the author runs "ljos bundle . --root Missing --dry"
      Then the command exits with status 1
      And the command's output mentions "has no Missing.ljos or Missing.qml"

    Scenario: A module only a script uses is built in
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.LocalStorage
        Item {}
        """
      When the author runs "ljos bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "--features localstorage"

    # The import names a module of the runtime's own; the type it makes is
    # in a crate a program is built without unless something uses it.
    Scenario: A model made from Ljos.Models brings in the part that has it
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Models
        Item {
            XmlListModel {}
            FolderListModel {}
        }
        """
      When the author runs "ljos bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "--features jsonmodel,folderlistmodel,xml"

    # What is written once the program runs is not there to be read when it
    # is built: the import says only that any of the module's types may come.
    Scenario Outline: A program given QML while it runs (<option>) has every part of a module it imports
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Models
        Item {
            ListModel {}
        }
        """
      When the author runs "ljos bundle . <option> --dry"
      Then the command exits with status 0
      And the command's output mentions "--features <built with>"

      Examples:
        | option          | built with                                |
        | --with user-qml | user-qml,jsonmodel,folderlistmodel,xml    |
        | --inspector     | inspector,jsonmodel,folderlistmodel,xml   |

  Rule: A page or a call brings the part that has it

    Scenario: A file that imports Ljos.WebRtc brings it in
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.WebRtc
        Item {
            PeerConnection {}
        }
        """
      When the author runs "ljos bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "--features webrtc"

    # It was built without the physics before, and without a word.
    Scenario: A file that imports QtQuick3D.Physics brings it in with the scene
      Given the file "Main.qml":
        """qml
        import QtQuick3D
        import QtQuick3D.Physics
        View3D {
            DynamicRigidBody {}
        }
        """
      When the author runs "ljos bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "--features quick3d,physics"

    # A track's camera and output are objects of the media library.
    Scenario: In a set, WebRTC's library comes with the media library it needs
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.WebRtc
        Item {
            PeerConnection {}
        }
        """
      When the author runs "ljos bundle . --dylib --target x86_64-unknown-linux-gnu --dry"
      Then the command exits with status 0
      And the command's output mentions "lib/ljos/libljos_webrtc.so, lib/ljos/libljos_media.so"

    Scenario: In a set, a file that imports QtWebEngine brings its library and Chromium
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtWebEngine
        WebEngineView {}
        """
      When the author runs "ljos bundle . --dylib --target x86_64-unknown-linux-gnu --dry"
      Then the command exits with status 0
      And the command's output mentions "ljos_webengine_module/cef"
      And the command's output mentions "lib/ljos/libljos_webengine.so, Chromium in lib/cef/"

    # The runtime draws its windows with GL and has no wgpu: the library
    # that draws the scenes brings it.
    Scenario: In a set, 3D and its physics are libraries, and the runtime has neither
      Given the file "Main.qml":
        """qml
        import QtQuick3D
        import QtQuick3D.Physics
        View3D {
            DynamicRigidBody {}
        }
        """
      When the author runs "ljos bundle . --dylib --target x86_64-unknown-linux-gnu --dry"
      Then the command exits with status 0
      And the command's output mentions "3D views with wgpu on it, which their library brings"
      And the command's output mentions "ljos_example_packed_app/quick3d-module,ljos_example_packed_app/physics-module"
      And the command's output mentions "lib/ljos/libljos_quick3d.so, lib/ljos/libljos_physics.so"

    # It was built without a word before, and showed no page.
    Scenario: A program of one file that shows web pages is refused, and says what to build
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtWebEngine
        WebEngineView {}
        """
      When the author runs "ljos bundle . --dry"
      Then the command exits with status 1
      And the command's output mentions "shows web pages, which takes Chromium"
      And the command's output mentions "--dylib"

  Rule: The program is for the machine cargo builds for

    Scenario: Cargo's settings beside the application name another machine
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      And the text file ".cargo/config.toml":
        """
        [build]
        target = "aarch64-linux-android"
        """
      When the author runs "ljos bundle . --dry --toolkit 0123456789abcdef0123456789abcdef01234567"
      Then the command exits with status 0
      And the command's output mentions "draws with wgpu, as every program for aarch64-linux-android does"

    Scenario: --target sets them aside
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      And the text file ".cargo/config.toml":
        """
        [build]
        target = ["aarch64-linux-android", "aarch64-apple-darwin"]
        """
      When the author runs "ljos bundle . --dry --toolkit 0123456789abcdef0123456789abcdef01234567 --target x86_64-unknown-linux-gnu"
      Then the command exits with status 0
      And the command's output mentions "draws with GL, and on the processor where GL cannot be had"

    Scenario: Settings that name two are not chosen between
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      And the text file ".cargo/config.toml":
        """
        [build]
        target = ["aarch64-linux-android", "aarch64-apple-darwin"]
        """
      When the author runs "ljos bundle . --dry --toolkit 0123456789abcdef0123456789abcdef01234567"
      Then the command exits with status 1
      And the command's output mentions "name it with --target"

  # Whoever runs the command says what the program takes updates from.
  # Cargo reads the settings beside the application, which came with it.
  Rule: What the command was told is what the program is built with

    Scenario: Settings that put another update key in place of it are refused
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      And the text file ".cargo/config.toml":
        """
        [env]
        LJOS_APP_UPDATE_KEY = { value = "0000000000000000000000000000000000000000000000000000000000000000", force = true }
        """
      When the author runs "ljos bundle . --dry --toolkit 0123456789abcdef0123456789abcdef01234567"
      Then the command exits with status 1
      And the command's output mentions "forces LJOS_APP_UPDATE_KEY"
      And the command's output mentions "config.toml"

  Rule: The program is built with a Ljós the author can name

    Scenario: A revision is fetched from the repository
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      When the author runs "ljos bundle . --dry --toolkit 0123456789abcdef0123456789abcdef01234567"
      Then the command exits with status 0
      And the command's output mentions "https://github.com/hal-c2/ljos-ui"
      And the command's output mentions "0123456789abcdef0123456789abcdef01234567"

    Scenario: What is neither a checkout nor a revision is refused
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      When the author runs "ljos bundle . --dry --toolkit newest"
      Then the command exits with status 1
      And the command's output mentions "newest is neither"

  Rule: The application's Cargo.toml may name its tier

    Scenario: A tier there is no program for yet is refused
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      And the text file "Cargo.toml":
        """
        [package]
        name = "counter"

        [package.metadata.ljos]
        tier = "device"
        """
      When the author runs "ljos bundle . --dry"
      Then the command exits with status 1
      And the command's output mentions "tier device"
      And the command's output mentions "does not build yet"

    Scenario: A tier nobody knows is answered with the five there are
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      And the text file "Cargo.toml":
        """
        [package]
        name = "counter"

        [package.metadata.ljos]
        tier = "tiny"
        """
      When the author runs "ljos bundle . --dry"
      Then the command exits with status 1
      And the command's output mentions "device, panel, compact, app, full"

    Scenario: The tier of the command goes before the application's
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      And the text file "Cargo.toml":
        """
        [package]
        name = "counter"

        [package.metadata.ljos]
        tier = "device"
        """
      When the author runs "ljos bundle . --tier app --dry"
      Then the command exits with status 0
      And the command's output mentions "tier app"
      And the command's output mentions "ljos_example_packed_app"

  # docs/research/17-size-tiers.md section 2.1: the program a microcontroller
  # runs, on a Linux screen with no window system.
  Rule: The panel tier is a program with no window

    Scenario: A dry bundle for a panel says what it would build
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Rectangle { fill: "#102030" }
        """
      When the author runs "ljos bundle . --tier panel --dry"
      Then the command exits with status 0
      And the command's output mentions "tier panel"
      And the command's output mentions "ljos_example_packed_panel"
      And the command's output mentions "LJOS_APP_ROOT=Main"
      And the command's output mentions "CARGO_PROFILE_SMALL_PANIC=abort"
      And the command's output mentions "publishes no accessibility tree"
      And the project has no "target"

    Scenario: The application's own tier is enough
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      And the text file "Cargo.toml":
        """
        [package]
        name = "counter"

        [package.metadata.ljos]
        tier = "panel"
        """
      When the author runs "ljos bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "ljos_example_packed_panel"

    Scenario: An update is refused whether the manifest or the command says the tier
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      And the text file "Cargo.toml":
        """
        [package]
        name = "counter"

        [package.metadata.ljos]
        tier = "panel"
        """
      When the author runs "ljos bundle . --update-for old"
      Then the command exits with status 1
      And the command's output mentions "--update-for is for a program of tier app"

    Scenario: What a panel has no part for is refused where it is written
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
            ListView {}
        }
        """
      When the author runs "ljos bundle . --tier panel --dry"
      Then the command exits with status 1
      And the command's output mentions "Main.ljos:3"
      And the command's output mentions "ListView is not in the "panel" tier"

    Scenario: A font the build could not draw is refused before it, in a dry bundle too
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
            width: 60
            Text { text: "a"; font.pixelSize: parent.width / 3 }
        }
        """
      When the author runs "ljos bundle . --tier panel --dry"
      Then the command exits with status 1
      And the command's output mentions "Main.ljos:4"
      And the command's output mentions "a font computed"
      And the command's output does not mention "ljos_example_packed_panel"

    Scenario Outline: <option> is for a program with a window
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      When the author runs "ljos bundle . --tier panel --dry <option>"
      Then the command exits with status 1
      And the command's output mentions "<option>"
      And the command's output mentions "tier panel"

      Examples:
        | option      |
        | --no-x11    |
        | --js        |
        | --inspector |
        | --dylib     |
