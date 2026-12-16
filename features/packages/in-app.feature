# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/1211
#   docs/ARCHITECTURE.md principle 9 (the application picks the kinds, folders and extensions)
#   https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Promise
#   https://developer.chrome.com/docs/extensions/develop/concepts/permission-warnings (what a package asks for is shown before it is granted)
# `ljos run` registers Ljos.Packages with the compiler it links, as an
# application that lets its users change it does.

@ljos-only @headless
Feature: An application installs, rolls back and removes packages while it runs
  `Packages` (`Ljos.Packages`) is the installer an application holds: it
  names the folder its packages live in (`folder`, relative to the QML
  file, or `app`'s data directory) and the kinds it takes with the
  extension of each one's files (`kinds`). Every way a package arrives
  (a file dropped on a window, one the application was opened with, an
  agent's call of a tool the application offers) ends in one of its
  methods: `inspect`, `install`, `rollback` and `remove`. Each does its
  work away from the UI and answers with a promise. A package that asks
  for permissions installs only with `consent`, which the application
  gives once its user has seen `toGrant`; an agent's call grants
  nothing by itself. When a package's current version changes,
  `switched` says which file to load now, and `installed` lists what is
  installed.

  Background:
    Given the file "hello/manifest.json":
      """json
      {
        "kind": "plugin", "id": "org.example.hello", "version": "1.0.0", "ljos": ">=0.0.0", "entry": "Hello.ljos",
        "permissions": { "network": ["api.example.org"] }
      }
      """
    And the file "hello/Hello.ljos":
      """ljos
      import Ljos.Ui
      Item { Component.onCompleted: console.warn("hello 1.0.0 runs") }
      """
    And the package "hello-1.ljplug" made of the directory "hello"
    And the file "hello/manifest.json":
      """json
      {
        "kind": "plugin", "id": "org.example.hello", "version": "1.1.0", "ljos": ">=0.0.0", "entry": "Hello.ljos",
        "permissions": { "network": ["api.example.org"] }
      }
      """
    And the file "hello/Hello.ljos":
      """ljos
      import Ljos.Ui
      Item { Component.onCompleted: console.warn("hello 1.1.0 runs") }
      """
    And the package "hello-1.1.ljplug" made of the directory "hello"
    And the file "answers.ts":
      """ts
      export interface Package { kind: string; id: string; version: string; entry: string }
      export function isPackage(v: unknown): v is Package {
        return typeof v === "object" && v !== null && "kind" in v && typeof v.kind === "string" && "id" in v && typeof v.id === "string" && "version" in v && typeof v.version === "string" && "entry" in v && typeof v.entry === "string"
      }
      export function packageOf(v: unknown): Package {
        if (!isPackage(v)) { throw new Error("not a package") }
        return v
      }
      export function toGrant(v: unknown): string {
        if (typeof v !== "object" || v === null || !("toGrant" in v) || !Array.isArray(v.toGrant)) { throw new Error("no toGrant") }
        return v.toGrant.join("; ")
      }
      export function hasPrevious(v: unknown): boolean {
        return typeof v === "object" && v !== null && "previous" in v && v.previous !== null
      }
      export function reaches(v: unknown): string {
        if (typeof v !== "object" || v === null || !("permissions" in v)) { throw new Error("no permissions") }
        const granted = v.permissions
        if (granted === null) { return "null" }
        if (typeof granted !== "object" || !("network" in granted) || !Array.isArray(granted.network)) { throw new Error("no network") }
        return granted.network.join(",")
      }
      """

  Rule: What a package asks for is read before anything is installed

    Scenario: Inspecting a package says what it is and what would be granted
      Given the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Packages
        import "answers.ts" as Answers
        Item {
          Packages { id: packages; folder: "packages"; kinds: ({ plugin: ".ljplug" }) }
          Component.onCompleted: packages.inspect("hello-1.ljplug").then((given: unknown) => {
            const p = Answers.packageOf(given)
            console.warn(`inspected ${p.kind} ${p.id} ${p.version} ${p.entry}`)
            console.warn(`to grant: ${Answers.toGrant(given)}`)
            App.quit()
          })
        }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "inspected plugin org.example.hello 1.0.0 Hello.ljos"
      And the command's output mentions "to grant: reaches api.example.org on the network"
      And the project has no "packages/plugin"

    Scenario: A package of a kind the application does not take is refused
      Given the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Packages
        Item {
          Packages { id: packages; folder: "packages"; kinds: ({ shell: ".ljshell" }) }
          Component.onCompleted: packages.inspect("hello-1.ljplug").then(
            () => { console.warn("inspected"); App.quit() },
            (e: Error) => { console.warn(`refused: ${e.message}`); App.quit() })
        }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "refused: this application takes no .ljplug file"

  Rule: An install is granted by the application, never by the call alone

    Scenario: An install without consent is refused and names what it asks for
      Given the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Packages
        Item {
          Packages { id: packages; folder: "packages"; kinds: ({ plugin: ".ljplug" }) }
          Component.onCompleted: packages.install("hello-1.ljplug").then(
            () => { console.warn("installed"); App.quit() },
            (e: Error) => { console.warn(`refused: ${e.message}`); App.quit() })
        }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "refused: org.example.hello asks for permissions it has not been granted"
      And the command's output mentions "reaches api.example.org on the network"
      And the project has no "packages/plugin"

    Scenario: With consent it installs, says what to load, and is listed
      Given the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Packages
        import "answers.ts" as Answers
        Item {
          Packages {
            id: packages; folder: "packages"; kinds: ({ plugin: ".ljplug" })
            onSwitched: (kind: string, id: string, entry: string) => console.warn(`switched ${kind} ${id} to ${entry}`)
            onInstalledChanged: {
              const all = installed
              if (Array.isArray(all)) console.warn(`listed ${all.map(Answers.packageOf).map((p: Answers.Package) => `${p.id} ${p.version}`).join(", ")}`)
            }
          }
          Component.onCompleted: packages.install("hello-1.ljplug", { consent: true }).then((given: unknown) => {
            const p = Answers.packageOf(given)
            console.warn(`installed ${p.id} ${p.version} granted ${Answers.reaches(given)}`)
            App.quit()
          })
        }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "switched plugin org.example.hello to file://"
      And the command's output mentions "/packages/plugin/org.example.hello/1.0.0/Hello.ljos"
      And the command's output mentions "installed org.example.hello 1.0.0 granted api.example.org"
      And the command's output mentions "listed org.example.hello 1.0.0"
      And the JSON file "packages/plugin/org.example.hello/current" has "/version" equal to "1.0.0"

    Scenario: Two installs at once are both listed, whichever answers first
      Given the file "other/manifest.json":
        """json
        { "kind": "plugin", "id": "org.example.other", "version": "2.0.0", "ljos": ">=0.0.0", "entry": "Other.ljos" }
        """
      And the file "other/Other.ljos":
        """ljos
        import Ljos.Ui
        Item {}
        """
      And the package "other.ljplug" made of the directory "other"
      And the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Packages
        import "answers.ts" as Answers
        Item {
          Packages { id: packages; folder: "packages"; kinds: ({ plugin: ".ljplug" }) }
          Component.onCompleted: Promise.all([
            packages.install("hello-1.ljplug", { consent: true }),
            packages.install("other.ljplug"),
          ]).then(() => {
            const all = packages.installed
            const ids = Array.isArray(all) ? all.map(Answers.packageOf).map((p: Answers.Package) => p.id).sort().join(", ") : "no list"
            console.warn(`listed after both: ${ids}`)
            App.quit()
          })
        }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "listed after both: org.example.hello, org.example.other"

  Rule: The application loads what it is switched to

    Scenario: An update switches a Loader to the new version, and a rollback back to the old
      Given the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Packages
        import "answers.ts" as Answers
        Item {
          Packages {
            id: packages; folder: "packages"; kinds: ({ plugin: ".ljplug" })
            onSwitched: (kind: string, id: string, entry: string) => { plugin.source = entry }
          }
          Loader { id: plugin }
          Component.onCompleted: packages.install("hello-1.ljplug", { consent: true })
            .then(() => packages.install("hello-1.1.ljplug"))
            .then(() => packages.rollback("plugin", "org.example.hello"))
            .then((given: unknown) => { console.warn(`back at ${Answers.packageOf(given).version}, a step back left: ${Answers.hasPrevious(given)}`); App.quit() })
        }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "hello 1.0.0 runs"
      And the command's output mentions "hello 1.1.0 runs"
      And the command's output mentions "back at 1.0.0, a step back left: false"
      And the JSON file "packages/plugin/org.example.hello/current" has "/version" equal to "1.0.0"

    Scenario: Removing a package switches it to nothing
      Given the author has run "ljos package install hello-1.ljplug --root packages --yes"
      And the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Packages
        Item {
          Packages {
            id: packages; folder: "packages"; kinds: ({ plugin: ".ljplug" })
            onSwitched: (kind: string, id: string, entry: string) => console.warn(`switched ${id} to [${entry}]`)
          }
          Component.onCompleted: packages.remove("plugin", "org.example.hello").then(() => {
            const all = packages.installed
            console.warn(`left ${Array.isArray(all) ? all.length : "no list"}`)
            App.quit()
          })
        }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "switched org.example.hello to []"
      And the command's output mentions "left 0"
      And the project has no "packages/plugin/org.example.hello"

    Scenario: A change that was made is answered as made, though its record cannot be read back
      Given the author has run "ljos package install hello-1.ljplug --root packages --yes"
      And the author has run "ljos package install hello-1.1.ljplug --root packages --yes"
      And the file "packages/plugin/org.example.hello/granted.json":
        """
        not a record
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Packages
        import "answers.ts" as Answers
        Item {
          Packages {
            id: packages; folder: "packages"; kinds: ({ plugin: ".ljplug" })
            onSwitched: (kind: string, id: string, entry: string) => console.warn(`switched ${id}`)
          }
          Component.onCompleted: packages.rollback("plugin", "org.example.hello").then(
            (given: unknown) => { console.warn(`back at ${Answers.packageOf(given).version}, reaches ${Answers.reaches(given)}`); App.quit() },
            (e: Error) => { console.warn(`refused: ${e.message}`); App.quit() })
        }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "switched org.example.hello"
      And the command's output mentions "back at 1.0.0, reaches null"
      And the command's output mentions "what org.example.hello may reach is unknown"
      And the JSON file "packages/plugin/org.example.hello/current" has "/version" equal to "1.0.0"

  Rule: What the application names holds: where packages live, how big, which way

    Scenario: Packages kept for an app live in its data directory
      Given the author's environment has "XDG_DATA_HOME" set to "{project}/data"
      And the author's environment has "HOME" set to "{project}/home"
      And the author's environment has "APPDATA" set to "{project}/data"
      And the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Packages
        import "answers.ts" as Answers
        Item {
          Packages { id: packages; app: "notes"; kinds: ({ plugin: ".ljplug" }) }
          Component.onCompleted: packages.install("hello-1.ljplug", { consent: true }).then((given: unknown) => {
            console.warn(`installed at ${Answers.packageOf(given).entry}`)
            App.quit()
          })
        }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "/notes/plugin/org.example.hello/1.0.0/Hello.ljos"

    Scenario: An app named by more than one folder's name is refused
      Given the author's environment has "XDG_DATA_HOME" set to "{project}/data"
      And the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Packages
        Item {
          Packages { id: packages; app: "../notes"; kinds: ({ plugin: ".ljplug" }) }
          Component.onCompleted: packages.install("hello-1.ljplug", { consent: true }).then(
            () => { console.warn("installed"); App.quit() },
            (e: Error) => { console.warn(`refused: ${e.message}`); App.quit() })
        }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "refused: the app"
      And the command's output mentions "../notes"
      And the command's output mentions "is not a folder's name"
      And the project has no "notes"
      And the project has no "data/notes"

    Scenario: An older version replaces the current only when the application says so
      Given the author has run "ljos package install hello-1.1.ljplug --root packages --yes"
      And the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Packages
        import "answers.ts" as Answers
        Item {
          Packages { id: packages; folder: "packages"; kinds: ({ plugin: ".ljplug" }) }
          Component.onCompleted: packages.install("hello-1.ljplug").then(
            () => console.warn("downgraded unasked"),
            (e: Error) => console.warn(`refused: ${e.message}`))
            .then(() => packages.install("hello-1.ljplug", { downgrade: true }))
            .then((given: unknown) => { console.warn(`now at ${Answers.packageOf(given).version}`); App.quit() })
        }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "refused: org.example.hello 1.0.0 is older than the installed 1.1.0"
      And the command's output mentions "now at 1.0.0"
      And the command's output does not mention "downgraded unasked"
      And the JSON file "packages/plugin/org.example.hello/current" has "/version" equal to "1.0.0"

    Scenario Outline: A package bigger than the application allows is refused before anything is written
      Given the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Packages
        Item {
          Packages { id: packages; folder: "packages"; kinds: ({ plugin: ".ljplug" }); <limit> }
          Component.onCompleted: packages.install("hello-1.ljplug", { consent: true }).then(
            () => { console.warn("installed"); App.quit() },
            (e: Error) => { console.warn(`refused: ${e.message}`); App.quit() })
        }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "refused: <why>"
      And the project has no "packages/plugin"

      Examples:
        | limit         | why                                                               |
        | maxBytes: 64  | the package is bigger than the 64 bytes this application allows   |
        | maxEntries: 1 | the package holds more than the 1 entries this application allows |

  Rule: What would harm is refused, and the promise says why

    Scenario: A package with an entry that climbs out of its folder is refused
      Given the package "climb.ljplug" made of the directory "hello" and the entry "../outside.txt"
      And the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Packages
        Item {
          Packages { id: packages; folder: "packages"; kinds: ({ plugin: ".ljplug" }) }
          Component.onCompleted: packages.install("climb.ljplug", { consent: true }).then(
            () => { console.warn("installed"); App.quit() },
            (e: Error) => { console.warn(`refused: ${e.message}`); App.quit() })
        }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "refused: the entry"
      And the command's output mentions "../outside.txt"
      And the project has no "packages/plugin"
      And the project has no "outside.txt"

    Scenario: A package named by a remote URL is refused
      Given the file "Main.ljos":
        """ljos
        import Ljos.Core
        import Ljos.Ui
        import Ljos.Packages
        Item {
          Packages { id: packages; folder: "packages"; kinds: ({ plugin: ".ljplug" }) }
          Component.onCompleted: packages.inspect("https://example.org/hello-1.ljplug").then(
            () => { console.warn("inspected"); App.quit() },
            (e: Error) => { console.warn(`refused: ${e.message}`); App.quit() })
        }
        """
      When the author runs "ljos run Main.ljos --headless"
      Then the command exits with status 0
      And the command's output mentions "refused: https://example.org/hello-1.ljplug is not a file on this device"
