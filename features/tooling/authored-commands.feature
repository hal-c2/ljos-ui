# Sources:
#   https://mise.jdx.dev/tasks/task-configuration.html (the variables mise sets for a task it runs)
#   https://usage.jdx.dev/spec/reference/arg (a task's arguments as usage_ variables)
#   mise-tasks/_lib/env.sh (asked_in: where a task was asked to run, from MISE_ORIGINAL_CWD)
# The ledger is Ljós's own: Qt has nothing to compare it with.
# "project.sh" stands in for the authoring server `mise-tasks/mcp` starts: it says which directory
# it was given to author, from the project's own, and where it was told mise was started, if it was.

@ljos-only @headless
Feature: A command a scenario authors does not run as part of the suite's mise task
  `mise run features:changed` runs the ledger as a task of mise's, and mise
  tells a task where it was started (`MISE_ORIGINAL_CWD`), which task it is
  (`MISE_TASK_NAME`, `MISE_TASK_FILE` and the rest of `MISE_TASK_`), where
  its configuration is (`MISE_CONFIG_ROOT`, `MISE_PROJECT_ROOT`) and what it
  was given (a `usage_` variable for each argument). Those are the suite's,
  and a command a scenario authors is the author's, run in the scenario's
  directory, so it is not given them: a task of `mise-tasks/` the author
  runs reads `.` as the scenario's directory, as the suite run without mise
  has it. A scenario that wants one of them sets it itself.

  Background:
    Given the file "project.sh":
      """sh
      #!/bin/sh
      root=$(cd "$(dirname "$0")" && pwd -P)
      echo "authoring .${3#"$root"}"
      [ -z "${MISE_ORIGINAL_CWD+set}" ] || echo "told mise was started in .${MISE_ORIGINAL_CWD#"$root"}"
      """
    And the file "elsewhere/README":
      """
      Where the suite's mise task was started.
      """
    And the author's environment has "LJOS_BIN" set to "{project}/project.sh"

  Scenario: A task the author runs reads "." where the author runs it, not where the suite's task was started
    Given the scenarios are run by the mise task "features:changed", started in "elsewhere"
    When the author runs "mise-tasks/mcp ."
    Then the command exits with status 0
    And the command's standard output is:
      """
      authoring .
      """

  Scenario: A task the author runs is not given the suite's task's arguments
    Given the scenarios are run by the mise task "features:changed", started in "elsewhere"
    And that task was given "elsewhere" for its argument "project"
    When the author runs "mise-tasks/mcp"
    Then the command exits with status 0
    And the command's standard output is:
      """
      authoring .
      """

  Scenario: A variable of mise's that the scenario sets reaches the command, and the rest of the suite's do not
    Given the scenarios are run by the mise task "features:changed", started in "elsewhere"
    And the author's environment has "MISE_ORIGINAL_CWD" set to "{project}/elsewhere"
    When the author runs "mise-tasks/mcp ."
    Then the command exits with status 0
    And the command's standard output is:
      """
      authoring .
      told mise was started in ./elsewhere
      """
