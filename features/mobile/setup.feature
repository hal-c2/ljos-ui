# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/968
#   docs/ARCHITECTURE.md (§3.3: side streams; §19.7: Android)
#   crates/ljos/src/app.rs (`App::run_with`, the desktop's form)
# An application that wires the shell's setup itself (`App::run_with` on a
# desktop: side streams, the user's reports, a root it makes) does the
# same on a phone with `ljos::run_android_with`: the builder's part first,
# then its setup, once per process. The scenarios' application
# (examples/android_scenarios) makes a side stream there, feeds it from a
# thread of its own, makes the root, and tells the root what its stream
# brought.
@ljos-only @android
Feature: An application's own setup on a phone
  An application that needs the shell's whole setup wires it on a phone
  as it does on a desktop, and makes its own root.

  Scenario: The root the setup made hears the setup's side stream
    Given the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"; visible: true
        property string heard: ""
      }
      """
    Then the property "heard" of "w" becomes "the setup's stream" within 5000 milliseconds
