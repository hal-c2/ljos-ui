# Sources:
#   docs/ARCHITECTURE.md (module types written in QML: a library crate
#   compiles its files to IR and registers each as a type of a module)
#   https://github.com/hal-c2/ljos-ui/issues/1547
# Ljós's own: Qt reads a module's QML files from disk as it finds them, and
# has no library compiled ahead of time whose file can fail on its own.
# The types are those of the scenarios' module `Fixtures`
# (crates/ljos_bdd/src/backend/ljos/fixtures.rs): `Matcher` has a binding
# only the JavaScript engine runs, `Stale` was compiled for an IR version
# the engine does not read.

@ljos-only @headless
Feature: A type of a library whose file does not load says why
  A library registers types of a module that are written in QML, and the
  file of one is read the first time the type is asked for. When that
  file does not load, the module no longer has the type, but whoever
  asked for it is told why the file did not load, with the file, the line
  and the reason, and not only that the module has no such type.

  Rule: A file that uses the type is refused with the reason

    Scenario: A type whose file needs the JavaScript engine is refused with its file's reason
      Given the program is built without the JavaScript engine
      And the file "Main.qml":
        """qml
        import QtQuick
        import Fixtures
        Item {
          Matcher { }
        }
        """
      Then loading "Main.qml" is rejected
      And the message mentions "Matcher"
      And the message mentions "Fixtures"
      And the message mentions "Matcher.qml:3:"
      And the message mentions "needs the `js` feature"

  Rule: A script that asks for the type by its name is told the reason

    Scenario: Qt.createComponent with the module and the name gives a component that says why
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property var made: Qt.createComponent("Fixtures", "Stale")
          property bool failed: made.status === Component.Error
          property string problem: made.errorString()
          property bool missing: problem.indexOf("Module \"Fixtures\" contains no type named \"Stale\"") >= 0
          property bool said: problem.indexOf("Stale.qml: compiled for IR version 0") >= 0
        }
        """
      Then the property "failed" of "root" is true
      And the property "missing" of "root" is true
      And the property "said" of "root" is true

    Scenario: A script that imports the module under a name is told why the type is not there
      Given the file "kit.js":
        """
        .pragma library
        .import Fixtures as Kit
        function stale() {
          try {
            return typeof Kit.Stale
          } catch (e) {
            return e.message
          }
        }
        function nothing() { return typeof Kit.Nothing }
        """
      And the QML:
        """qml
        import QtQuick
        import "kit.js" as Kit
        Item {
          objectName: "root"
          property string stale: Kit.stale()
          property bool said: stale.indexOf("compiled for IR version 0") >= 0
          property string nothing: Kit.nothing()
        }
        """
      Then the property "said" of "root" is true
      And the property "nothing" of "root" is "undefined"
