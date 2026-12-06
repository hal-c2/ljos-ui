# Sources:
#   https://doc.qt.io/qt-6/qtquickcontrols-configuration.html
#   https://doc.qt.io/qt-6/qtquickcontrols-environment.html
#   https://doc.qt.io/qt-6/qtquickcontrols-material.html
#   https://github.com/hal-c2/ljos-ui/issues/1028
# A Qt program's build compiles its qtquickcontrols2.conf in at
# ":/qtquickcontrols2.conf", which it reads as it starts unless
# QT_QUICK_CONTROLS_CONF names another file (the configuration docs).
# `ljos run` runs a program from its files as its build would, so it reads
# the file beside the program's main file; qml6 reads no file beside the
# QML, so the oracle cannot run these.

@ljos-only @headless
Feature: An application's own controls configuration file
  A program's own qtquickcontrols2.conf, beside its main file or at the top
  of its project, chooses its style and gives each style's settings: the
  [Material] group's theme and colours are what the program starts with.
  `ljos run` reads it, and so does a program built from the files, which
  carries it. The environment comes first: QT_QUICK_CONTROLS_STYLE before
  the file's style, a QT_QUICK_CONTROLS_MATERIAL_ variable before the
  file's setting, and a file QT_QUICK_CONTROLS_CONF names in place of the
  program's own.

  # The button is in a file of its own that imports only QtQuick.Controls:
  # Main.qml imports QtQuick.Controls.Material for the attached settings,
  # which would give it Material's Button whatever style is chosen.
  Background:
    Given the file "Probe.qml":
      """qml
      import QtQuick.Controls
      Button { text: "Go" }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      import QtQuick.Controls
      import QtQuick.Controls.Material
      ApplicationWindow {
        Probe { id: button }
        Component.onCompleted: {
          console.warn("theme " + Material.theme + " accent " + Material.accent)
          console.warn("button " + button.implicitHeight)
          Qt.quit()
        }
      }
      """
    And the text file "qtquickcontrols2.conf":
      """
      [Controls]
      Style=Material

      [Material]
      Theme=Dark
      Accent=Red
      """
    And the author's environment has no "QT_QUICK_CONTROLS_STYLE"
    And the author's environment has no "QT_QUICK_CONTROLS_CONF"
    And the author's environment has no "QT_QUICK_CONTROLS_MATERIAL_THEME"
    And the author's environment has no "QT_QUICK_CONTROLS_MATERIAL_ACCENT"

  Rule: `ljos run` reads the program's own file

    Scenario: An app whose file says Material, Dark and Red runs dark with a red accent
      When the author runs "ljos run Main.qml --headless"
      Then the command exits with status 0
      And the command's output mentions "theme 1 accent #ef9a9a"
      And the command's output mentions "button 52"

    Scenario: The file beside a main file below the project is read
      Given the file "app/Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Item {
          Component.onCompleted: {
            console.warn("theme " + Material.theme + " accent " + Material.accent)
            Qt.quit()
          }
        }
        """
      And the text file "app/qtquickcontrols2.conf":
        """
        [Material]
        Accent=Teal
        """
      When the author runs "ljos run app/Main.qml --project . --headless"
      Then the command exits with status 0
      And the command's output mentions "theme 0 accent #009688"

    Scenario: The style the environment names comes before the file's
      Given the author's environment has "QT_QUICK_CONTROLS_STYLE" set to "Fusion"
      When the author runs "ljos run Main.qml --headless"
      Then the command exits with status 0
      And the command's output mentions "button 24"
      And the command's output mentions "theme 1 accent #ef9a9a"

    Scenario: A Material variable comes before the file's setting
      Given the author's environment has "QT_QUICK_CONTROLS_MATERIAL_ACCENT" set to "Teal"
      When the author runs "ljos run Main.qml --headless"
      Then the command exits with status 0
      And the command's output mentions "theme 1 accent #80cbc4"

    Scenario: A file the environment names is read in place of the program's own
      Given the text file "other.conf":
        """
        [Material]
        Theme=Light
        """
      And the author's environment has "QT_QUICK_CONTROLS_CONF" set to "{project}/other.conf"
      When the author runs "ljos run Main.qml --headless"
      Then the command exits with status 0
      And the command's output mentions "theme 0 accent #e91e63"
      And the command's output mentions "button 24"

  Rule: A program built from the files carries the file and reads it

    Scenario: A packed app whose file says Dark and Red starts dark with a red accent
      When the packed application runs
      Then the packed application ended within 10 seconds
      And the packed application's errors mention "theme 1 accent #ef9a9a"

    Scenario: A Material variable comes before the file a packed app carries
      When the packed application runs with "QT_QUICK_CONTROLS_MATERIAL_THEME" set to "Light"
      Then the packed application ended within 10 seconds
      And the packed application's errors mention "theme 0 accent #f44336"
