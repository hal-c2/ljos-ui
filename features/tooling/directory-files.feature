# Sources:
#   docs/ARCHITECTURE.md principle 9 (an application's glue lives in its own repository)
#   acceptance/README.md (what an external suite is, and why this is not one)
# The step is the ledger's own: Qt has nothing to compare it with.

@ljos-only
Feature: A scenario loads the files of a directory beside it
  A repository of its own, an application or a set of components, writes
  its scenarios in the ledger's words and runs them with
  `mise run features:run --input <its features>`. Its files are not under
  `examples/` or `bench/`, so a scenario names the directory they are in,
  from the feature file's own directory. The directory is given to the
  application under its own name, every file of it at its path there:
  QML and scripts as files to load, anything else as a file beside them.
  So the scenario's QML imports it as the application's own does.

  Scenario: The files of a directory are loaded under its name
    Given the files of the directory "directory-files/parts"
    And the file "Main.ljos":
      """
      import Ljos.Ui
      import "parts"

      Item {
          width: 200
          height: 100
          Greeting { objectName: "greeting" }
      }
      """
    When "Main.ljos" is loaded
    Then the property "text" of "greeting" is "Hello from a part"
