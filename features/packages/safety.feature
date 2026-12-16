# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/1211
#   https://security.snyk.io/research/zip-slip-vulnerability (entries that climb out of where they are unpacked)
#   https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT (the zip format: names, external attributes)
#   https://semver.org/spec/v2.0.0.html (the range of Ljós a package works with)
#   https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file (names Windows reads as devices)
#   docs/ARCHITECTURE.md section 12.2 (no native code is downloaded)

@ljos-only @headless
Feature: A package that could harm the application or the machine is refused before anything is installed
  A package comes from outside, so every entry is checked before it is
  written: none may name a place outside the package's folder or a
  name Windows reads as a device, none may be a link, and the package may not be bigger or hold more entries than
  the application allows. A package works only with the range of Ljós
  it names, and carries no native libraries. A refused package leaves
  nothing behind.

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

  Rule: No entry is written outside the package's folder, or to a device

    Scenario Outline: An entry that names a place outside, or a device, is refused
      Given the package "evil.ljplug" made of the directory "hello" and the entry "<name>"
      When the author runs "ljos package install evil.ljplug --root packages"
      Then the command exits with status 1
      And the command's output mentions "<says>"
      And the project has no "packages/plugin"
      And the project has no "outside.txt"

      Examples:
        | name                | says                                     |
        | ../outside.txt      | the entry "../outside.txt" climbs out    |
        | sub/../../outside.txt | the entry "sub/../../outside.txt" climbs out |
        | /tmp/outside.txt    | the entry "/tmp/outside.txt" is absolute |
        | C:/outside.txt      | the entry "C:/outside.txt" is absolute   |
        | sub\\outside.txt    | has a backslash                          |
        | nul.txt             | the entry "nul.txt" has a part Windows reads as a device |
        | sub/CON/x.txt       | the entry "sub/CON/x.txt" has a part Windows reads as a device |

    Scenario: An entry that is a link is refused
      Given the package "link.ljplug" made of the directory "hello" and the link "notes.txt" to "/etc/hostname"
      When the author runs "ljos package install link.ljplug --root packages"
      Then the command exits with status 1
      And the command's output mentions "the entry "notes.txt" is a link"
      And the project has no "packages/plugin"

    Scenario: Two entries whose names differ only in case are refused
      Given the package "case.ljplug" made of the directory "hello" and the entry "main.ljos"
      When the author runs "ljos package install case.ljplug --root packages"
      Then the command exits with status 1
      And the command's output mentions "differ only in case"

  Rule: The application caps a package's size and its number of entries

    Scenario: A package bigger than the cap is refused
      Given the package "hello.ljplug" made of the directory "hello"
      When the author runs "ljos package install hello.ljplug --root packages --max-bytes 64"
      Then the command exits with status 1
      And the command's output mentions "bigger than the 64 bytes this application allows"
      And the project has no "packages/plugin"

    Scenario: A package with more entries than the cap is refused
      Given the package "hello.ljplug" made of the directory "hello"
      When the author runs "ljos package install hello.ljplug --root packages --max-entries 1"
      Then the command exits with status 1
      And the command's output mentions "more than the 1 entries this application allows"

  Rule: A package works only with the Ljós it names

    Scenario: A package for a later Ljós is refused
      Given the file "hello/manifest.json":
        """json
        { "kind": "plugin", "id": "org.example.hello", "version": "1.0.0", "ljos": ">=99.0.0", "entry": "Main.ljos" }
        """
      And the package "later.ljplug" made of the directory "hello"
      When the author runs "ljos package install later.ljplug --root packages"
      Then the command exits with status 1
      And the command's output mentions "needs Ljós >=99.0.0"
      And the project has no "packages/plugin"

    Scenario: A range that is not a semver range is refused
      Given the file "hello/manifest.json":
        """json
        { "kind": "plugin", "id": "org.example.hello", "version": "1.0.0", "ljos": "newest", "entry": "Main.ljos" }
        """
      And the package "odd.ljplug" made of the directory "hello"
      When the author runs "ljos package inspect odd.ljplug"
      Then the command exits with status 1
      And the command's output mentions "the range of Ljós "newest" is not"

  Rule: A package carries no native code, and source only for an application that compiles it

    Scenario Outline: A native library is refused
      Given the file "hello/<file>":
        """
        not really a library
        """
      And the package "native.ljplug" made of the directory "hello"
      When the author runs "ljos package install native.ljplug --root packages"
      Then the command exits with status 1
      And the command's output mentions "is a native library"

      Examples:
        | file            |
        | libhello.so     |
        | hello.dylib     |
        | hello.dll       |

    Scenario: A file that starts as a native program does is refused whatever its name
      Given the file "hello/data.bin" of hexadecimal bytes:
        """
        7f 45 4c 46 02 01 01 00
        """
      And the package "native.ljplug" made of the directory "hello"
      When the author runs "ljos package install native.ljplug --root packages"
      Then the command exits with status 1
      And the command's output mentions "the entry "data.bin" is a native library"

    Scenario: Source is refused by an application that does not compile it
      Given the package "hello.ljplug" made of the directory "hello"
      When the author runs "ljos package install hello.ljplug --root packages --no-source"
      Then the command exits with status 1
      And the command's output mentions "carries source (Main.ljos)"

    Scenario Outline: A typed script is source too
      Given the file "hello/<file>":
        """ts
        export const n: number = 1
        """
      And the package "hello.ljplug" made of the directory "hello"
      When the author runs "ljos package install hello.ljplug --root packages --no-source"
      Then the command exits with status 1
      And the command's output mentions "<file>"
      And the project has no "packages/plugin"

      Examples:
        | file        |
        | lib/util.ts  |
        | lib/util.lts |

    Scenario: Source is compiled as the package installs
      Given the package "hello.ljplug" made of the directory "hello"
      When the author runs "ljos package install hello.ljplug --root packages"
      Then the command exits with status 0
      And the command's output mentions "compiled 1 file into qml.pack"

    Scenario: Source that does not compile is refused, and nothing is installed
      Given the file "hello/Main.ljos":
        """qml
        import Ljos.Ui
        Item {
        """
      And the package "broken.ljplug" made of the directory "hello"
      When the author runs "ljos package install broken.ljplug --root packages"
      Then the command exits with status 1
      And the command's output mentions "does not compile"
      And the project has no "packages/plugin"
