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
  runtime of its own to list (`runtime: null`), and the page says so. An
  answer with no runtime at all, an older inspector's say, tells nothing
  of how the application is linked, and the page says that instead.

  Scenario: An application linked statically says it has nothing loaded apart
    Given the QML:
      """qml
      import QtQuick
      Rectangle { width: 200; height: 100; color: "white" }
      """
    When the application is observed
    And the observer's "role=tab[name=\"Modules\"]" is clicked
    Then the observer shows "linked statically"
    And the observer does not show "does not tell how the application is linked"

  # The application is linked statically, so only the answer that leaves
  # the field out keeps the page from saying so.
  Scenario: An answer that leaves the runtime out does not say the application is linked statically
    Given the QML:
      """qml
      import QtQuick
      Rectangle { width: 200; height: 100; color: "white" }
      """
    When the application's inspector leaves "runtime" out of its "app_modules" answers
    And the application is observed
    And the observer's "role=tab[name=\"Modules\"]" is clicked
    Then the observer shows "does not tell how the application is linked"
    And the observer does not show "linked statically"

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
    And the observer shows "jsonmodel (Ljos.Models.JsonListModel)"
    And the observer does not show "linked statically"
