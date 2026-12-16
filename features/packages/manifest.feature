# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/1211
#   docs/ARCHITECTURE.md principle 9 (the application picks the kinds, folders and extensions)
#   https://semver.org/spec/v2.0.0.html (a version, and the range of Ljós a package works with)
#   https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT (the zip format)

@ljos-only @headless
Feature: A package says what it is in its manifest
  A package is a zip file with `manifest.json` at its root. The manifest
  names the package's kind (what the application calls it: a shell, a
  plugin), its `id` and `version`, the range of Ljós it works with, the
  file it starts from, and the permissions it asks for. The extension
  of the file is the application's choice; the format is the same
  whatever it is. `ljos package pack` makes a package of a directory,
  and `ljos package inspect` reads one without installing it.

  Background:
    Given the file "hello/manifest.json":
      """json
      {
        "kind": "plugin",
        "id": "org.example.hello",
        "version": "1.2.0",
        "ljos": ">=0.0.0",
        "entry": "Main.ljos",
        "permissions": { "network": ["api.example.org"] }
      }
      """
    And the file "hello/Main.ljos":
      """qml
      import Ljos.Ui
      Item {}
      """

  Rule: A good manifest is read

    Scenario: Inspecting a package names its kind, id, version and entry
      Given the package "hello.ljplug" made of the directory "hello"
      When the author runs "ljos package inspect hello.ljplug"
      Then the command exits with status 0
      And the command's output mentions "plugin org.example.hello 1.2.0"
      And the command's output mentions "entry: Main.ljos"

    Scenario: A directory is packed into a package that inspects the same
      Given the author has run "ljos package pack hello -o packed.ljplug"
      When the author runs "ljos package inspect packed.ljplug"
      Then the command exits with status 0
      And the command's output mentions "plugin org.example.hello 1.2.0"

    Scenario: A directory packed with no name for the package is put beside it
      Given the author has run "ljos package pack hello/."
      When the author runs "ljos package inspect org.example.hello-1.2.0.zip"
      Then the command exits with status 0
      And the command's output mentions "plugin org.example.hello 1.2.0"

    Scenario: Any extension holds the same format
      Given the package "hello.zip" made of the directory "hello"
      When the author runs "ljos package inspect hello.zip"
      Then the command exits with status 0
      And the command's output mentions "plugin org.example.hello 1.2.0"

  Rule: A manifest that cannot be trusted is refused, and says why

    Scenario: A package without a manifest at its root is refused
      Given the file "bare/Main.ljos":
        """qml
        import Ljos.Ui
        Item {}
        """
      And the package "bare.ljplug" made of the directory "bare"
      When the author runs "ljos package inspect bare.ljplug"
      Then the command exits with status 1
      And the command's output mentions "has no manifest.json at its root"

    Scenario Outline: A manifest field that is wrong is named
      Given the file "bad/manifest.json":
        """json
        { "kind": "plugin", "id": <id>, "version": <version>, "ljos": ">=0.0.0", "entry": "Main.ljos" }
        """
      And the file "bad/Main.ljos":
        """qml
        import Ljos.Ui
        Item {}
        """
      And the package "bad.ljplug" made of the directory "bad"
      When the author runs "ljos package inspect bad.ljplug"
      Then the command exits with status 1
      And the command's output mentions "<says>"

      Examples:
        | id                   | version  | says                              |
        | "org.example.hello"  | "1.2"    | the version "1.2" is not semver   |
        | "../escape"          | "1.0.0"  | the id "../escape" is not         |
        | "Org Example"        | "1.0.0"  | the id "Org Example" is not       |

    Scenario: A manifest whose entry is not in the package is refused
      Given the file "hello/manifest.json":
        """json
        { "kind": "plugin", "id": "org.example.hello", "version": "1.0.0", "ljos": ">=0.0.0", "entry": "Missing.ljos" }
        """
      And the package "hello.ljplug" made of the directory "hello"
      When the author runs "ljos package inspect hello.ljplug"
      Then the command exits with status 1
      And the command's output mentions "the entry Missing.ljos is not in the package"
