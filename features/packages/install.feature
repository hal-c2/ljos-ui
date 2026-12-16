# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/1211
#   docs/ARCHITECTURE.md principle 9 (the application picks the kinds, folders and extensions)
#   https://specifications.freedesktop.org/basedir-spec/latest/ (XDG_DATA_HOME)
#   https://pubs.opengroup.org/onlinepubs/9799919799/functions/rename.html (one rename replaces a file whole)

@ljos-only @headless
Feature: A package installs into a folder of its version, and a pointer says which is current
  An application's packages live in its data directory, never in its
  configuration: `<data>/<app>/<kind>/<id>/<version>/`. A package is
  unpacked into a new folder of its version, and then one rename of the
  `current` file switches the application to it, so that a crash at any
  moment leaves the old version or the new one, never half of each. The
  version before stays on disk until the next switch, for one step back.
  `--root` names the folder that holds the kinds, in place of the
  application's data directory.

  Background:
    Given the file "hello/manifest.json":
      """json
      { "kind": "plugin", "id": "org.example.hello", "version": "1.0.0", "ljos": ">=0.0.0", "entry": "Main.ljos" }
      """
    And the file "hello/Main.ljos":
      """qml
      import Ljos.Ui
      Item {}
      """
    And the package "hello-1.ljplug" made of the directory "hello"
    And the file "hello/manifest.json":
      """json
      { "kind": "plugin", "id": "org.example.hello", "version": "1.1.0", "ljos": ">=0.0.0", "entry": "Main.ljos" }
      """
    And the package "hello-1.1.ljplug" made of the directory "hello"

  Rule: An install unpacks into a folder of its version and points at it

    Scenario: The first install is current
      When the author runs "ljos package install hello-1.ljplug --root packages"
      Then the command exits with status 0
      And the file "packages/plugin/org.example.hello/1.0.0/Main.ljos" mentions "Item {}"
      And the JSON file "packages/plugin/org.example.hello/current" has "/version" equal to "1.0.0"
      And the JSON file "packages/plugin/org.example.hello/current" has "/previous" equal to null

    Scenario: Without a root the package goes to the application's data directory
      # Each system's way of naming the data directory points into the
      # project, so that no run writes to the author's own.
      Given the author's environment has "XDG_DATA_HOME" set to "{project}/data"
      And the author's environment has "HOME" set to "{project}/home"
      And the author's environment has "APPDATA" set to "{project}/data"
      When the author runs "ljos package install hello-1.ljplug --app notes"
      Then the command exits with status 0
      And the command's output mentions "notes/plugin/org.example.hello/1.0.0"

    Scenario: An application is named by one folder's name on every system
      When the author runs "ljos package install hello-1.ljplug --app C:notes"
      Then the command exits with status 1
      And the command's output mentions "is not a folder's name"

    Scenario: An update switches to the new version and keeps the one before
      Given the author has run "ljos package install hello-1.ljplug --root packages"
      When the author runs "ljos package install hello-1.1.ljplug --root packages"
      Then the command exits with status 0
      And the JSON file "packages/plugin/org.example.hello/current" has "/version" equal to "1.1.0"
      And the JSON file "packages/plugin/org.example.hello/current" has "/previous" equal to "1.0.0"
      And the file "packages/plugin/org.example.hello/1.0.0/manifest.json" mentions "1.0.0"

    Scenario: Only the current version and the one before stay
      Given the file "hello/manifest.json":
        """json
        { "kind": "plugin", "id": "org.example.hello", "version": "1.2.0", "ljos": ">=0.0.0", "entry": "Main.ljos" }
        """
      And the package "hello-1.2.ljplug" made of the directory "hello"
      And the author has run "ljos package install hello-1.ljplug --root packages"
      And the author has run "ljos package install hello-1.1.ljplug --root packages"
      When the author runs "ljos package install hello-1.2.ljplug --root packages"
      Then the command exits with status 0
      And the project has no "packages/plugin/org.example.hello/1.0.0"
      And the JSON file "packages/plugin/org.example.hello/current" has "/previous" equal to "1.1.0"

    Scenario: The version that is current is not installed again
      Given the author has run "ljos package install hello-1.ljplug --root packages"
      When the author runs "ljos package install hello-1.ljplug --root packages"
      Then the command exits with status 1
      And the command's output mentions "org.example.hello 1.0.0 is already installed"

    Scenario: An older version is installed only when asked for
      Given the author has run "ljos package install hello-1.1.ljplug --root packages"
      When the author runs "ljos package install hello-1.ljplug --root packages"
      Then the command exits with status 1
      And the command's output mentions "older than the installed 1.1.0"
      And the JSON file "packages/plugin/org.example.hello/current" has "/version" equal to "1.1.0"

    Scenario: An older version installs with --downgrade
      Given the author has run "ljos package install hello-1.1.ljplug --root packages"
      When the author runs "ljos package install hello-1.ljplug --root packages --downgrade"
      Then the command exits with status 0
      And the JSON file "packages/plugin/org.example.hello/current" has "/version" equal to "1.0.0"

  Rule: The application maps extensions to kinds

    Scenario: A file whose extension names another kind is refused
      Given the author has run "ljos package install hello-1.ljplug --root packages --kind shell=.ljshell --kind plugin=.ljplug"
      When the author runs "ljos package install hello-1.1.ljplug --root packages --kind shell=.ljplug"
      Then the command exits with status 1
      And the command's output mentions "a .ljplug file holds a shell, but this package is a plugin"

    Scenario: A kind the application does not take is refused
      When the author runs "ljos package install hello-1.ljplug --root packages --kind shell=.ljshell"
      Then the command exits with status 1
      And the command's output mentions "takes no .ljplug file"
      And the project has no "packages/plugin"

  Rule: One step back, and removal

    Scenario: Rolling back makes the version before current again
      Given the author has run "ljos package install hello-1.ljplug --root packages"
      And the author has run "ljos package install hello-1.1.ljplug --root packages"
      When the author runs "ljos package rollback plugin org.example.hello --root packages"
      Then the command exits with status 0
      And the JSON file "packages/plugin/org.example.hello/current" has "/version" equal to "1.0.0"
      And the JSON file "packages/plugin/org.example.hello/current" has "/previous" equal to null
      And the project has no "packages/plugin/org.example.hello/1.1.0"

    Scenario: A package with nothing before it cannot roll back
      Given the author has run "ljos package install hello-1.ljplug --root packages"
      When the author runs "ljos package rollback plugin org.example.hello --root packages"
      Then the command exits with status 1
      And the command's output mentions "org.example.hello has no version before 1.0.0"

    Scenario: Listing names each package, its kind and current version
      Given the author has run "ljos package install hello-1.ljplug --root packages"
      And the author has run "ljos package install hello-1.1.ljplug --root packages"
      When the author runs "ljos package list --root packages"
      Then the command exits with status 0
      And the command's output mentions "plugin org.example.hello 1.1.0 (before: 1.0.0)"

    Scenario: Removing takes every version of the package away
      Given the author has run "ljos package install hello-1.ljplug --root packages"
      When the author runs "ljos package remove plugin org.example.hello --root packages"
      Then the command exits with status 0
      And the project has no "packages/plugin/org.example.hello"
