# Sources:
#   docs/research/14-tree-shaking.md section 7, step S1 (a size report and a budget)
#   docs/BENCHMARKS.md, "What a program weighs"
#   crates/ljos_bdd/src/steps/authoring.rs (the author's commands and the JSON files they write)
# `mise run bundle --report` and `mise run bench:size` weigh Ljós's own programs: Qt has nothing to
# compare them with. The budgets here are written by the scenario, so no program is built to check
# them; the sizes a real run measures are in docs/BENCHMARKS.md.

@ljos-only @headless
Feature: What a program weighs, and a budget it is held to
  `mise run bundle DIR --report` builds the program as `bundle` does and
  says what it weighs: its size stripped, its size under gzip -9, its
  sections, and its symbols by library and by family of libraries. It
  writes the same as JSON beside the program, so that a change can be
  compared with the one before it. `mise run bench:size` weighs a
  minimal application and two from the corpus; with `--check` it holds
  the minimal one to a budget that allows 2 % of growth, and with
  `--update` it writes a new budget, for a commit that says why.

  Background:
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {}
      """
    # The author runs the task without mise, from the scenario's directory;
    # the `mise run` this suite runs under must not say they were elsewhere.
    And the author's environment has no "MISE_ORIGINAL_CWD"

  Rule: A report says what it would weigh before anything is built

    Scenario: A dry report keeps the symbols the profile strips and names what it measures
      When the author runs "mise-tasks/bundle . --dry --report"
      Then the command exits with status 0
      And the command's output mentions "CARGO_PROFILE_SMALL_STRIP=false"
      And the command's output mentions ".size.json"
      And the command's output mentions "gzip -9"
      And the command's output mentions ".eh_frame"
      And the command's output does not mention "bytes"

    Scenario: The symbols are kept for the profile asked for
      When the author runs "mise-tasks/bundle . --dry --report --profile release"
      Then the command exits with status 0
      And the command's output mentions "CARGO_PROFILE_RELEASE_STRIP=false"

    Scenario: A program the report cannot read is refused before it is built
      When the author runs "mise-tasks/bundle . --dry --report --target aarch64-apple-darwin"
      Then the command exits with status 1
      And the command's output mentions "ELF"

    Scenario: The budget's check builds the minimal application alone
      When the author runs "mise-tasks/bench/size --check --dry"
      Then the command exits with status 0
      And the command's output mentions "bench/hello"
      And the command's output mentions "size_report.py check"
      And the command's output does not mention "calqlatr"

  Rule: The minimal application may grow by 2 % of its budget

    Background:
      Given the file "budget.json":
        """
        {"app": "bench/hello", "profile": "small", "target": "x86_64-unknown-linux-gnu",
         "measure": "stripped", "growth_percent": 2, "bytes": 1000000, "rustc": "rustc 1.98.1"}
        """

    Scenario: Growth past the budget fails, naming the budget, the size and the growth
      Given the file "size.json":
        """
        {"format": 1, "name": "hello", "profile": "small", "target": "x86_64-unknown-linux-gnu",
         "rustc": "rustc 1.98.1", "bytes": {"stripped": 1030000, "gzip9": 400000}}
        """
      When the author runs "mise-tasks/bench/size --check --from size.json --budget budget.json"
      Then the command exits with status 1
      And the command's output mentions "1030000 bytes"
      And the command's output mentions "3.00 % over"
      And the command's output mentions "1000000 bytes"
      And the command's output mentions "budget.json"
      And the command's output mentions "bench:size --update"

    Scenario: Growth within the budget passes and says how much
      Given the file "size.json":
        """
        {"format": 1, "name": "hello", "profile": "small", "target": "x86_64-unknown-linux-gnu",
         "rustc": "rustc 1.98.1", "bytes": {"stripped": 1015000, "gzip9": 400000}}
        """
      When the author runs "mise-tasks/bench/size --check --from size.json --budget budget.json"
      Then the command exits with status 0
      And the command's output mentions "1.50 % over"

    Scenario: A program built for another profile does not compare with the budget
      Given the file "size.json":
        """
        {"format": 1, "name": "hello", "profile": "release", "target": "x86_64-unknown-linux-gnu",
         "rustc": "rustc 1.98.1", "bytes": {"stripped": 900000, "gzip9": 400000}}
        """
      When the author runs "mise-tasks/bench/size --check --from size.json --budget budget.json"
      Then the command exits with status 1
      And the command's output mentions "do not compare"

    Scenario: An update writes the measured size into the budget
      Given the file "size.json":
        """
        {"format": 1, "name": "hello", "profile": "small", "target": "x86_64-unknown-linux-gnu",
         "rustc": "rustc 1.98.1", "bytes": {"stripped": 1015000, "gzip9": 400000}}
        """
      When the author runs "mise-tasks/bench/size --update --from size.json --budget budget.json"
      Then the command exits with status 0
      And the JSON file "budget.json" has "/bytes" equal to 1015000
      And the JSON file "budget.json" has "/growth_percent" equal to 2

  Rule: A budget nobody has measured fails

    Scenario: A budget without bytes says how to measure it
      Given the file "budget.json":
        """
        {"app": "bench/hello", "profile": "small", "target": "x86_64-unknown-linux-gnu",
         "measure": "stripped", "growth_percent": 2, "bytes": null, "rustc": null}
        """
      And the file "size.json":
        """
        {"format": 1, "name": "hello", "profile": "small", "target": "x86_64-unknown-linux-gnu",
         "rustc": "rustc 1.98.1", "bytes": {"stripped": 1015000, "gzip9": 400000}}
        """
      When the author runs "mise-tasks/bench/size --check --from size.json --budget budget.json"
      Then the command exits with status 1
      And the command's output mentions "has no bytes"
      And the command's output mentions "bench:size --update"
