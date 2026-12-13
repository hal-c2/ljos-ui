# Sources:
#   docs/DIALECT.md §4.23 (a file in Ljós's API is a `.ljos` file)
#   https://github.com/hal-c2/ljos-ui/issues/1293
#   https://github.com/hal-c2/ljos-ui/issues/1297
#   https://github.com/hal-c2/ljos-ui/issues/1299
# `ljos migrate` is Ljós's own: Qt has nothing to compare it with.

@ljos-only @headless
Feature: `ljos migrate` reports what is left to do
  A project moved file by file needs to know how much is left. `ljos
  migrate` says the first reason it keeps a file; `--all-reasons` says
  every one, and `--json` writes them all with their lines and columns,
  with the kept file that keeps another one apart from the reason. A
  file renamed to `.ljos` may be named by files the rename does not
  rewrite (a plugin's manifest, a build script): those are listed. A
  test is kept by design, and says so.

  Rule: Every reason a file is kept is said when asked for

    Scenario: Two reasons a file is kept are both said
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property string page: "Page"
          Loader { source: page + ".qml" }
          Loader { source: page + "s.qml" }
        }
        """
      When the author runs "ljos migrate --all-reasons ."
      Then the command prints:
        """
        kept ./Main.qml:4:12: a `Loader`'s `source` is made as it runs, so what it loads is not known
          and ./Main.qml:5:12: a `Loader`'s `source` is made as it runs, so what it loads is not known
        1 files, 0 lowered, 1 kept
        """
      And the command exits with status 0

    Scenario: Without it only the first reason is said
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property string page: "Page"
          Loader { source: page + ".qml" }
          Loader { source: page + "s.qml" }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:4:12: a `Loader`'s `source` is made as it runs, so what it loads is not known
        1 files, 0 lowered, 1 kept
        """

    Scenario: The JSON report holds every reason, and the file that keeps another apart
      Given the file "Page.qml":
        """qml
        import QtQuick
        Rectangle { color: "red" }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property string page: "Page"
          Page { }
          Loader { source: page + ".qml" }
          Loader { source: page + "s.qml" }
        }
        """
      When the author runs "ljos migrate --json report.json ."
      Then the command exits with status 0
      And the file "report.json" is:
        """
        {
          "files": 2,
          "kept": 2,
          "lowered": 0,
          "report": [
            {
              "file": "./Main.qml",
              "reasons": [
                {
                  "cascade": null,
                  "column": 12,
                  "line": 5,
                  "reason": "a `Loader`'s `source` is made as it runs, so what it loads is not known"
                },
                {
                  "cascade": null,
                  "column": 12,
                  "line": 6,
                  "reason": "a `Loader`'s `source` is made as it runs, so what it loads is not known"
                }
              ],
              "status": "kept"
            },
            {
              "file": "./Page.qml",
              "reasons": [
                {
                  "cascade": "Main.qml",
                  "column": 1,
                  "line": 1,
                  "reason": "a `Loader`'s `source` is made as it runs, so what it loads is not known"
                }
              ],
              "status": "kept"
            }
          ]
        }
        """

  Rule: Files the rename does not rewrite that name a renamed file are listed

    Scenario: A plugin's manifest naming a renamed file is listed
      Given the file "ui/Panel.qml":
        """qml
        import QtQuick
        Rectangle { color: "red" }
        """
      And the file "plugin.json":
        """
        { "entry": "ui/Panel.qml" }
        """
      And the file "README.txt":
        """
        Nothing here names it.
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        would lower ./ui/Panel.qml (2 edits)
        would rename ./ui/Panel.qml to Panel.ljos; files outside . were not looked in
        ./ui/Panel.qml is named in plugin.json, which are not rewritten: name Panel.ljos there
        1 files, 1 lowered, 0 kept
        """

    Scenario: Written, the manifest is listed and left as it was
      Given the file "ui/Panel.qml":
        """qml
        import QtQuick
        Rectangle { color: "red" }
        """
      And the file "plugin.json":
        """
        { "entry": "ui/Panel.qml" }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        lowered ./ui/Panel.qml (2 edits)
        renamed ./ui/Panel.qml to Panel.ljos; files outside . were not looked in
        ./ui/Panel.qml is named in plugin.json, which are not rewritten: name Panel.ljos there
        1 files, 1 lowered, 0 kept
        """
      And the file "plugin.json" is:
        """
        { "entry": "ui/Panel.qml" }
        """

  Rule: A test stays `.qml`, and the reason it is kept says so

    Scenario: A `TestCase` file is kept as a test, not as a gap
      Given the file "tst_sum.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase {
          name: "Sum"
          function test_sum() { compare(1 + 1, 2) }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "kept ./tst_sum.qml:2:1: it is a test (it imports `QtTest`): tests stay `.qml`, and `ljos test` runs them as written"
      And the command's output mentions "1 files, 0 lowered, 1 kept"
      And the command exits with status 0
