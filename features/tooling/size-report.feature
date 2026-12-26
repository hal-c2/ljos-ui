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
  the minimal one, and a smartwatch that has no control, each to a budget
  that allows 2 % of growth, and with `--update` it writes a new budget,
  for a commit that says why. `--app` names one of the two. With `--cli`
  it weighs the `ljos` command instead, as an author installs it, against
  a budget of its own. A report also says what `.rodata` holds, object by
  object, so a file a library embeds shows at its size.

  Background:
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {}
      """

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

    Scenario: The budgets' check builds the applications that have one, each against its own
      When the author runs "mise-tasks/bench/size --check --dry"
      Then the command exits with status 0
      And the command's output mentions "bench/hello"
      And the command's output mentions "hello.size.json --budget"
      And the command's output mentions "bench/baseline/size.json"
      And the command's output mentions "examples/smartwatch"
      And the command's output mentions "smartwatch.size.json --budget"
      And the command's output mentions "bench/baseline/smartwatch-size.json"
      And the command's output mentions "size_report.py check"
      And the command's output does not mention "calqlatr"

    Scenario: One application's check builds it alone, against its own budget
      When the author runs "mise-tasks/bench/size --app smartwatch --check --dry"
      Then the command exits with status 0
      And the command's output mentions "examples/smartwatch"
      And the command's output mentions "bench/baseline/smartwatch-size.json"
      And the command's output does not mention "bench/hello"
      And the command's output does not mention "bench/baseline/size.json"

    Scenario: An update without a name writes the minimal application's budget alone
      When the author runs "mise-tasks/bench/size --update --dry"
      Then the command exits with status 0
      And the command's output mentions "bench/baseline/size.json"
      And the command's output does not mention "smartwatch"

    Scenario: An application without a budget is refused
      When the author runs "mise-tasks/bench/size --app calqlatr --check --dry"
      Then the command exits with status 1
      And the command's output mentions "no application calqlatr has a budget"

    Scenario: The ljos command's check builds the command alone, as it is installed, against its own budget
      When the author runs "mise-tasks/bench/size --cli --check --dry"
      Then the command exits with status 0
      And the command's output mentions "build --release -p ljos_cli --bin ljos"
      And the command's output mentions "the largest in .rodata"
      And the command's output mentions "size_report.py check"
      And the command's output mentions "bench/baseline/cli-size.json"
      And the command's output does not mention "bench/hello"
      And the command's output does not mention "bench/baseline/size.json"

  Rule: A report says which objects fill .rodata

    Scenario: The largest object in .rodata is named with its size
      Given the file "ljos.size.json":
        """
        {"format": 1, "name": "ljos", "profile": "release", "target": "x86_64-unknown-linux-gnu",
         "rustc": "rustc 1.98.1", "bytes": {"stripped": 120000000, "gzip9": 40000000},
         "sections": {".text": 80000000, ".rodata": 21000000}, "families": {},
         "rodata": {"bytes": 21000000, "in_symbols": 9800000, "crates": {"ljos_styles": 5250000},
                    "largest": [{"name": "ljos_styles::PACK", "crate": "ljos_styles", "bytes": 5250000}]}}
        """
      When the author runs "mise-tasks/bench/size --from ljos.size.json"
      Then the command exits with status 0
      And the command's output mentions "Largest in .rodata"
      And the command's output mentions "ljos_styles::PACK 5.25 MB"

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

  Rule: An application with no control may grow by 2 % of its own budget

    Scenario: Growth past its budget fails, naming its own update
      Given the file "budget.json":
        """
        {"app": "examples/smartwatch", "profile": "small", "target": "x86_64-unknown-linux-gnu",
         "measure": "stripped", "growth_percent": 2, "bytes": 1000000, "rustc": "rustc 1.98.1"}
        """
      And the file "size.json":
        """
        {"format": 1, "name": "smartwatch", "profile": "small", "target": "x86_64-unknown-linux-gnu",
         "rustc": "rustc 1.98.1", "bytes": {"stripped": 1043000, "gzip9": 400000}}
        """
      When the author runs "mise-tasks/bench/size --app smartwatch --check --from size.json --budget budget.json"
      Then the command exits with status 1
      And the command's output mentions "4.30 % over"
      And the command's output mentions "bench:size --app smartwatch --update"

    Scenario: The minimal application's report does not compare with its budget
      Given the file "size.json":
        """
        {"format": 1, "name": "hello", "profile": "small", "target": "x86_64-unknown-linux-gnu",
         "rustc": "rustc 1.98.1", "bytes": {"stripped": 900000, "gzip9": 400000}}
        """
      When the author runs "mise-tasks/bench/size --app smartwatch --check --from size.json"
      Then the command exits with status 1
      And the command's output mentions "examples/smartwatch"
      And the command's output mentions "do not compare"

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

  Rule: The ljos command may grow by 2 % of its own budget

    Scenario: The command's growth past its budget fails, naming its budget
      Given the file "cli-budget.json":
        """
        {"app": "ljos", "profile": "release", "target": "x86_64-unknown-linux-gnu",
         "measure": "stripped", "growth_percent": 2, "bytes": 100000000, "rustc": "rustc 1.98.1"}
        """
      And the file "ljos.size.json":
        """
        {"format": 1, "name": "ljos", "profile": "release", "target": "x86_64-unknown-linux-gnu",
         "rustc": "rustc 1.98.1", "bytes": {"stripped": 105250000, "gzip9": 40000000}}
        """
      When the author runs "mise-tasks/bench/size --cli --check --from ljos.size.json --budget cli-budget.json"
      Then the command exits with status 1
      And the command's output mentions "5.25 % over"
      And the command's output mentions "cli-budget.json"
      And the command's output mentions "bench:size --cli --update --budget"

    Scenario: The minimal application's report does not compare with the command's budget
      Given the file "hello.size.json":
        """
        {"format": 1, "name": "hello", "profile": "small", "target": "x86_64-unknown-linux-gnu",
         "rustc": "rustc 1.98.1", "bytes": {"stripped": 33000000, "gzip9": 14000000}}
        """
      When the author runs "mise-tasks/bench/size --cli --check --from hello.size.json"
      Then the command exits with status 1
      And the command's output mentions "cli-size.json"
      And the command's output mentions "do not compare"
