# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/1211
#   docs/DIALECT.md section 4.19 (what a script may read and write is granted by whoever starts it)
#   https://docs.deno.com/runtime/fundamentals/security/ (permissions named before a program runs)
#   https://developer.chrome.com/docs/extensions/develop/concepts/permission-warnings (an update that asks for more is asked again)

@ljos-only @headless
Feature: A package's permissions are shown before it is enabled
  A manifest names what the package may reach: folders of the user's
  (documents, pictures and the like) to read or write, hosts on the
  network, and MCP tools it offers agents. Installing shows them, and a
  package that asks for any is installed only once they are granted
  (`--yes`). An update that asks for nothing new keeps what was
  granted; one that asks for more is asked again. What was granted is
  kept beside the package, for the application to hold it to as it
  runs. Ljós records the grants and does not yet enforce them itself:
  consent to an install is not a sandbox.

  Background:
    Given the file "hello/manifest.json":
      """json
      {
        "kind": "plugin", "id": "org.example.hello", "version": "1.0.0", "ljos": ">=0.0.0", "entry": "Main.ljos",
        "permissions": {
          "files": { "documents": "read" },
          "network": ["api.example.org"],
          "mcp": ["hello_greet"]
        }
      }
      """
    And the file "hello/Main.ljos":
      """qml
      import Ljos.Ui
      Item {}
      """
    And the package "hello-1.ljplug" made of the directory "hello"

  Rule: Permissions are shown, and granted before the package is enabled

    Scenario: Inspecting a package names what it asks for
      When the author runs "ljos package inspect hello-1.ljplug"
      Then the command exits with status 0
      And the command's output mentions "reads the files in documents"
      And the command's output mentions "reaches api.example.org on the network"
      And the command's output mentions "offers agents the tool hello_greet"

    Scenario: A package that asks for permissions is not installed until they are granted
      When the author runs "ljos package install hello-1.ljplug --root packages"
      Then the command exits with status 1
      And the command's output mentions "reads the files in documents"
      And the command's output mentions "run again with --yes to grant them"
      And the project has no "packages/plugin"

    Scenario: Granting installs it, and what was granted is kept beside it
      When the author runs "ljos package install hello-1.ljplug --root packages --yes"
      Then the command exits with status 0
      And the JSON file "packages/plugin/org.example.hello/granted.json" has "/files/documents" equal to "read"
      And the JSON file "packages/plugin/org.example.hello/granted.json" has "/network/0" equal to "api.example.org"
      And the JSON file "packages/plugin/org.example.hello/granted.json" has "/mcp/0" equal to "hello_greet"

  Rule: An update is asked again only for what is new

    Scenario: An update that asks for nothing new installs without asking
      Given the author has run "ljos package install hello-1.ljplug --root packages --yes"
      And the file "hello/manifest.json":
        """json
        {
          "kind": "plugin", "id": "org.example.hello", "version": "1.1.0", "ljos": ">=0.0.0", "entry": "Main.ljos",
          "permissions": { "network": ["api.example.org"] }
        }
        """
      And the package "hello-1.1.ljplug" made of the directory "hello"
      When the author runs "ljos package install hello-1.1.ljplug --root packages"
      Then the command exits with status 0
      And the JSON file "packages/plugin/org.example.hello/current" has "/version" equal to "1.1.0"

    Scenario: An update that asks for more is asked again, and the old version stays current
      Given the author has run "ljos package install hello-1.ljplug --root packages --yes"
      And the file "hello/manifest.json":
        """json
        {
          "kind": "plugin", "id": "org.example.hello", "version": "1.1.0", "ljos": ">=0.0.0", "entry": "Main.ljos",
          "permissions": { "files": { "documents": "write" }, "network": ["api.example.org"] }
        }
        """
      And the package "hello-1.1.ljplug" made of the directory "hello"
      When the author runs "ljos package install hello-1.1.ljplug --root packages"
      Then the command exits with status 1
      And the command's output mentions "writes the files in documents"
      And the command's output does not mention "reaches api.example.org"
      And the JSON file "packages/plugin/org.example.hello/current" has "/version" equal to "1.0.0"
      And the project has no "packages/plugin/org.example.hello/1.1.0"

  Rule: A permission the manifest cannot name is refused

    Scenario: A folder that is not one of the user's named folders is refused
      Given the file "hello/manifest.json":
        """json
        {
          "kind": "plugin", "id": "org.example.hello", "version": "1.0.0", "ljos": ">=0.0.0", "entry": "Main.ljos",
          "permissions": { "files": { "/etc": "read" } }
        }
        """
      And the package "etc.ljplug" made of the directory "hello"
      When the author runs "ljos package inspect etc.ljplug"
      Then the command exits with status 1
      And the command's output mentions "the folder"
      And the command's output mentions "/etc"
      And the command's output mentions "is not one of"
