# Sources:
#   docs/DIALECT.md §8 (`ljos migrate`)
#   https://github.com/hal-c2/ljos-ui/issues/1964
#   https://github.com/hal-c2/ljos-ui/issues/1965
# `ljos migrate` is Ljós's own: Qt has nothing to compare it with.

@ljos-only @headless
Feature: `ljos migrate --write` loses nothing when it is interrupted
  A project of some hundred files takes a while to migrate, and its
  author goes on working. What they save in the meantime is theirs: the
  run writes a file only over the text it read. A run that is stopped, by
  Ctrl-C or by a machine that goes down, leaves the project as it was, or
  as the next run can put it back, and none of its own files.

  Background:
    Given the files "app/Part000.qml" to "app/Part099.qml", each:
      """qml
      import QtQuick
      Rectangle { color: "red" }
      """
    And the file "app/Main.qml":
      """qml
      import QtQuick
      Item {
        Part000 { }
        Part099 { color: "green" }
      }
      """

  Rule: An edit saved while it runs stays

    Scenario: A file is saved after it was read
      When the author runs "ljos migrate --write app" and saves the file "app/Part099.qml" as soon as "app/.ljos-migrate" is there:
        """qml
        import QtQuick
        Rectangle { color: "blue" }
        """
      Then the command exits with status 2
      And the command's output mentions "app/Part099.qml: it was changed after it was read, and is left with that change; run this again"
      And the command's output mentions "no file is lowered: what was written is put back as it was"
      And the project holds the files as they were given, and no others
      # The next run reads the edit.
      When the author runs "ljos migrate --write app"
      Then the command exits with status 0
      And the command's output mentions "101 files, 101 lowered, 0 kept"
      And the file "app/Part099.ljos" is:
        """ljos
        import Ljos.Ui
        Rectangle { fill: "blue" }
        """

  Rule: A run that is stopped is undone

    Scenario: Ctrl-C puts back what was written
      When the author runs "ljos migrate --write app" and ends it with SIGINT as soon as the file "app/Part000.qml" has changed
      Then the command exits with status 130
      And the command's output mentions "stopped by SIGINT"
      And the command's output mentions "no file is lowered: what was written is put back as it was"
      And the project holds the files as they were given, and no others

    Scenario: The next run puts back what one that was killed wrote
      When the author runs "ljos migrate --write app" and ends it with SIGKILL as soon as the file "app/Part000.qml" has changed
      Then the command exits with status 137
      # A dry run changes nothing, so it only says what is there.
      When the author runs "ljos migrate app"
      Then the command exits with status 2
      And the command's output mentions "a `ljos migrate --write` was stopped here; run `ljos migrate --write` again, which puts the files back first"
      When the author runs "ljos migrate --write app"
      Then the command exits with status 0
      And the command's output mentions "a `ljos migrate --write` was stopped here; what it had written is put back as it was"
      And the command's output mentions "101 files, 101 lowered, 0 kept"
      And the file "app/Part000.ljos" is:
        """ljos
        import Ljos.Ui
        Rectangle { fill: "red" }
        """
      And the project has no file whose name ends in ".qml"
      And the project has no file whose name ends in ".ljos-staged"
      And the project has no "app/.ljos-migrate"
