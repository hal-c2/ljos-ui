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
