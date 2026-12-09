# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/967
#   https://developer.android.com/build/manage-manifests (merging a library's manifest)
#   https://developer.android.com/guide/components/broadcasts (manifest-declared receivers)
# An application adds to the package what the template does not have:
# its own Java, manifest entries and resources, in the directory its
# package's `[package.metadata.ljos.android] dir` names, built as a
# library the template's application depends on. The scenarios'
# application (examples/android_scenarios/android) declares a receiver
# that loads the application's library itself, since a process started
# for a broadcast has no activity, and hands it a string of its own
# resources over JNI; the library writes it to a file.
@ljos-only @android
Feature: An application's own Java, manifest entries and resources on a phone
  An application ships the Java, manifest entries and resources it needs
  beside the template's, and its own Java reaches its library.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Window { objectName: "w"; visible: true }
      """

  Scenario: The application's own receiver reaches its library with no screen
    When the system ends the application's process
    And the phone sends the application the broadcast "dev.ljos.scenarios.HEAR"
    Then a file of the application holds "heard by the receiver's library"
