# Sources:
#   docs/ARCHITECTURE.md (section 19.5, `ljos observe`)
#   docs/research/15-runtime-modules.md (section 4.5, what is loaded can be seen)
# The observer is a Ljós tool: Qt has nothing to compare it with.

@ljos-only @desktop
Feature: The observer lists the module libraries an application has loaded
  The observer's Modules page shows what the inspector's `app_modules`
  answers: the shared runtime the application runs on, each module
  library it has loaded with where from, when, how long that took and
  what it maps, and the modules it could still load. The page asks when
  it is shown, and again when the application logs that it loaded one;
  nothing asks on a timer. An application linked into one file has no
  runtime of its own to list, and the page says so.

  Scenario: An application linked statically says it has nothing loaded apart
    Given the QML:
      """qml
      import QtQuick
      Rectangle { width: 200; height: 100; color: "white" }
      """
    When the application is observed
    And the observer's "role=tab[name=\"Modules\"]" is clicked
    Then the observer shows "linked statically"

  # The program is built against the shared runtime with its inspector and
  # every module library the bundle makes, and run headless until it has
  # loaded Lottie's, as runtime-modules.feature's are; the observer is
  # then started on it.
  Scenario: An application on the shared runtime shows each module it loaded, from where and how fast
    Given a program built with "--dylib --inspector" that has loaded "Qt.labs.lottieqt"
    When the program is observed
    And the observer's "role=tab[name=\"Modules\"]" is clicked
    Then the observer shows "runtime lib/libljos_dylib"
    And the observer shows "Qt.labs.lottieqt"
    And the observer shows "lib/ljos/libljos_lottie"
    And the observer shows "loaded in"
    And the observer does not show "linked statically"
