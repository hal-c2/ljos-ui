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
  # set that carries every module library the bundle makes (Lottie's), and
  # runs headless; what it loaded is read from its log and from the files
  # it maps.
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
      Then the log says "module \"Qt.labs.lottieqt\" loaded from lib/ljos/libljos_lottie.so"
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
      Then the log says "module \"Qt.labs.lottieqt\" loaded from lib/ljos/libljos_lottie.so"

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
