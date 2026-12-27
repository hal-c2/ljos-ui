# Sources:
#   docs/DIALECT.md section 4.23 (`Form.ui.ljos` is `Form`, as Design Studio's `Form.ui.qml`)
#   https://doc.qt.io/qt-6/qtqml-uiforms.html
#   https://github.com/hal-c2/ljos-ui/issues/2067
# `ljos check` is Ljós's own: Qt has nothing to compare it with.

@ljos-only @headless
Feature: Checking a project that has .ui.qml and .ui.ljos files
  The component of `MeterForm.ui.qml` is `MeterForm` to every file that uses
  it, so that is what a message calls it, and what an import takes from
  `MeterForm.ui.ljos`.

  Scenario: A message names a form as the files that use it do
    Given the file "MeterForm.ui.qml":
      """qml
      import QtQuick
      Item { readonly property real energy: 1 }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      Item { MeterForm { energy: 9 } }
      """
    When the author runs "ljos check ."
    Then the command's output mentions "a read-only property of `MeterForm`"
    And the command's output does not mention "MeterForm.ui`"

  Scenario: A .ljos file imports a form by its name
    Given the file "MeterForm.ui.ljos":
      """ljos
      import Ljos.Ui
      Item { property real energy: 1 }
      """
    And the file "Main.ljos":
      """ljos
      import Ljos.Ui
      import { MeterForm } from "./MeterForm.ui.ljos"
      Item { MeterForm { energy: 9 } }
      """
    When the author runs "ljos check ."
    Then the command exits with status 0
    And the command's output mentions "2 files, 0 errors"

  Scenario: What a form does not export is listed by the form's name
    Given the file "MeterForm.ui.ljos":
      """ljos
      import Ljos.Ui
      Item { property real energy: 1 }
      """
    And the file "Main.ljos":
      """ljos
      import Ljos.Ui
      import { Gauge } from "./MeterForm.ui.ljos"
      Item { Gauge {} }
      """
    When the author runs "ljos check ."
    Then the command's output mentions "`Gauge` is not exported by `MeterForm.ui.ljos`, which exports `MeterForm`"
