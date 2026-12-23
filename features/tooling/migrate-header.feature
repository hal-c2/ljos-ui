# Sources:
#   docs/DIALECT.md (§8, the compat pass and `ljos migrate`)
#   https://doc.qt.io/qt-6/qtqml-documents-structure.html#pragmas
#   https://doc.qt.io/qt-6/qtqml-syntax-imports.html
#   https://github.com/hal-c2/ljos-ui/issues/1707
#   https://github.com/hal-c2/ljos-ui/issues/1711
# `ljos migrate` is Ljós's own: Qt has nothing to compare it with. Each file
# migrated here is one Qt 6.12 loads.

@ljos-only @headless
Feature: `ljos migrate` writes a file's pragmas and imports one to a line
  A pragma's value may stand on the line below its name, and its list go on
  over several. However the header is broken into lines, the migrated file
  has each pragma and import on a line of its own, and says its scripts are
  JavaScript only where they are.

  Scenario: A pragma whose value is on the next line
    Given the file "Main.qml":
      """qml
      pragma ComponentBehavior:
        Bound
      import QtQuick
      Item { width: 3 }
      """
    When the author runs "ljos migrate --write ."
    Then the file "Main.ljos" is:
      """ljos
      pragma ComponentBehavior: Bound
      import Ljos.Ui
      Item { width: 3 }
      """

  Scenario: A pragma whose colon is on the next line too
    Given the file "Main.qml":
      """qml
      pragma ComponentBehavior
        : Bound
      import QtQuick
      Item { width: 3 }
      """
    When the author runs "ljos migrate --write ."
    Then the file "Main.ljos" is:
      """ljos
      pragma ComponentBehavior: Bound
      import Ljos.Ui
      Item { width: 3 }
      """

  Scenario: A pragma whose list goes on to the next line
    Given the file "Main.qml":
      """qml
      pragma ValueTypeBehavior: Addressable,
        Assertable
      import QtQuick
      Item { width: 3 }
      """
    When the author runs "ljos migrate --write ."
    Then the file "Main.ljos" is:
      """ljos
      pragma ValueTypeBehavior: Addressable, Assertable
      import Ljos.Ui
      Item { width: 3 }
      """

  Scenario: A pragma with a comment between its lines keeps them
    Given the file "Main.qml":
      """qml
      pragma ValueTypeBehavior: Addressable, // for the casts
        Assertable
      import QtQuick
      Item { width: 3 }
      """
    When the author runs "ljos migrate --write ."
    Then the file "Main.ljos" is:
      """ljos
      pragma ValueTypeBehavior: Addressable, // for the casts
        Assertable
      import Ljos.Ui
      Item { width: 3 }
      """

  Scenario: A file whose scripts stay JavaScript says so on a line of its own
    Given the file "Main.qml":
      """qml
      pragma ComponentBehavior:
        Bound
      import QtQuick
      Item {
        function twice(n) { var m = n * 2; return m }
      }
      """
    When the author runs "ljos migrate --write ."
    Then the file "Main.ljos" is:
      """ljos
      pragma ComponentBehavior: Bound
      pragma Scripts: JavaScript
      import Ljos.Ui
      Item {
        function twice(n) { var m = n * 2; return m }
      }
      """

  Scenario: What the pass writes out below such a header is laid out too
    Given the file "Main.qml":
      """qml
      pragma ComponentBehavior:
        Bound
      import QtQuick
      import QtQuick.Layouts
      ColumnLayout {
        Item { Layout.fillHeight: true }
      }
      """
    When the author runs "ljos migrate --write ."
    Then the file "Main.ljos" is:
      """ljos
      pragma ComponentBehavior: Bound
      import Ljos.Ui
      import Ljos.Layout
      Column {
        spacing: 5
        Item { Layout.fillHeight: true }
      }
      """

  Scenario: An import whose module is on the next line
    Given the file "Main.qml":
      """qml
      import
        QtQuick
      import
        QtQuick.Layouts
      ColumnLayout {
        Item { Layout.fillHeight: true }
      }
      """
    When the author runs "ljos migrate --write ."
    Then the file "Main.ljos" is:
      """ljos
      import Ljos.Ui
      import Ljos.Layout
      Column {
        spacing: 5
        Item { Layout.fillHeight: true }
      }
      """

  Scenario: An import whose version and name are on the lines below
    Given the file "Main.qml":
      """qml
      import QtQuick
        2.15
        as Q
      import QtQuick.
        Layouts 1.15
      Q.Item { width: 3 }
      """
    When the author runs "ljos migrate --write ."
    Then the file "Main.ljos" is:
      """ljos
      import Ljos.Ui
      import Ljos.Layout
      Item { width: 3 }
      """

  Scenario: Pragmas and imports that share a line each get their own
    Given the file "Main.qml":
      """qml
      /* A column. */ pragma ComponentBehavior: Bound; import QtQuick; import QtQuick.Layouts
      ColumnLayout {
        Item { Layout.fillHeight: true }
      }
      """
    When the author runs "ljos migrate --write ."
    Then the file "Main.ljos" is:
      """ljos
      /* A column. */ pragma ComponentBehavior: Bound
      import Ljos.Ui
      import Ljos.Layout
      Column {
        spacing: 5
        Item { Layout.fillHeight: true }
      }
      """
