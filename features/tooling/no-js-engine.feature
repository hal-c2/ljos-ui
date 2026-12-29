# Sources:
#   docs/ARCHITECTURE.md goal 1 (malleable software) and the script tiers (tier 0, tier 1, AOT, QuickJS)
#   docs/research/14-tree-shaking.md (a build carries only what its files reach)
# `mise run bundle` and a build without the JS engine are Ljós's own: Qt always carries its JS engine.

@ljos-only @headless
Feature: A program that does not need the JS engine carries none
  The compiler lowers a typed binding, handler or function to code that
  runs without a JS engine. What it does not lower, and the scripts a file
  imports, the program's build can write as Rust, compiled into the program,
  as long as nothing writes to what a script holds. A write to a member of
  what may be a value (a record, a `rect`) needs the engine too. A program
  all of whose QML runs in one of these ways can be built without the
  engine, and is then smaller, which matters most on a small device. Such a
  build never drops what it cannot run: a file with a binding only the JS
  engine can run is refused when it loads, and the refusal names the file,
  the line and the reason.

  `mise run bundle` reads whether anything a program carries needs the
  engine: its own QML as the pack carries it, and the toolkit's files it
  carries with it (a control's style is QML too). When nothing does, it
  builds the program without the JS engine, and its report weighs the
  program with the engine too, so that what leaving it out saves is seen.
  When something does, the first place is named. `--js` keeps the engine,
  and `--no-js` leaves it out whatever the QML needs. An update brings no
  Rust, so one made for a program built without the engine is refused when
  the compiler did not lower all of its own files.

  Background:
    # The author runs the task without mise, from the scenario's directory;
    # the `mise run` this suite runs under must not say they were elsewhere.
    Given the author's environment has no "MISE_ORIGINAL_CWD"

  Rule: The bundler leaves the JS engine out when nothing needs it

    Scenario: A fully typed program is bundled without the JS engine
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          width: 10
          height: width * 2
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "builds without the JS engine: nothing it carries needs it (--js keeps it)"
      And the command's output mentions "--no-default-features"

    Scenario: A program with a binding only the JS engine can run keeps it, and is told where
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          visible: /^a+$/.test("aaa")
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs the JS engine: Main.qml:3:"
      And the command's output mentions ": binding"
      And the command's output does not mention "without the JS engine"
      And the command's output does not mention "--no-default-features"

    Scenario: A program whose script is written as Rust is bundled without the JS engine
      Given the file "logic.js":
        """js
        export function twice(x) { return x * 2 }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "logic.js" as Logic
        Item {
          width: Logic.twice(5)
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "builds without the JS engine: nothing it carries needs it (--js keeps it)"
      And the command's output mentions "--no-default-features"

    Scenario: A program that writes to an object held in a constant is bundled without the JS engine
      # The property is declared to hold an object, so the constant is that
      # object. A `point` there is a copy, whose change goes back.
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property Item held: child
          Item { id: child }
          Component.onCompleted: { const it = held; it.width = 40 }
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "builds without the JS engine: nothing it carries needs it (--js keeps it)"
      And the command's output mentions "--no-default-features"

    Scenario: A program that writes to a member of an object it names is bundled without the JS engine
      # An id, also from a delegate, a property and a parameter declared to
      # hold an object, a group, and the argument of a signal.
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          id: root
          property Item held: child
          property int seen: 0
          signal picked(Item it)
          onPicked: it => { it.width = 20 }
          Repeater { model: 2; delegate: Item { Component.onCompleted: root.seen = 1 } }
          Rectangle { id: child; focus: true
            Keys.onPressed: event => { event.accepted = true }
          }
          function widen(it: Item) { it.width = 40 }
          Component.onCompleted: { held.width = 30; child.border.width = 2; widen(child) }
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "builds without the JS engine: nothing it carries needs it (--js keeps it)"
      And the command's output mentions "--no-default-features"

    Scenario: A program that writes to a member of a record keeps the JS engine, and is told where
      # What reads `state` gets a copy, so the write has to go back to it.
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property var state: ({ count: 0 })
          Component.onCompleted: state.count = 3
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs the JS engine: Main.qml:4:"
      And the command's output does not mention "--no-default-features"

    Scenario: A program that writes to a member of a rect keeps the JS engine, and is told where
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property rect area
          Component.onCompleted: area.width = 3
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs the JS engine: Main.qml:4:"
      And the command's output does not mention "--no-default-features"

    Scenario: A program that writes to a member of a parameter with no type keeps the JS engine
      # It may be given a record. With `it: Item` it is an object.
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          id: root
          function widen(it) { it.width = 40 }
          Component.onCompleted: widen(root)
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs the JS engine: Main.qml:4:"
      And the command's output does not mention "--no-default-features"

    Scenario: A program that asks Qt for a key it does not have keeps the JS engine
      # A script reads it as undefined. The compiler lowers the read, but no
      # number stands for the key, so only the engine gets past it.
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          visible: Qt.Nonesuch === undefined
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs the JS engine: Main.qml:3:"
      And the command's output does not mention "--no-default-features"

    Scenario: A program whose script has no export is bundled without the JS engine
      # A script as Qt has them, whose variables whoever imports it may
      # write. Nothing here writes `factor`.
      Given the file "logic.js":
        """js
        var factor = 2
        function times(x) { return x * factor }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "logic.js" as Logic
        Item {
          width: Logic.times(5)
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "builds without the JS engine: nothing it carries needs it (--js keeps it)"
      And the command's output mentions "--no-default-features"

    Scenario: A program that writes a variable of its script keeps the JS engine, and is told where
      Given the file "logic.js":
        """js
        var factor = 2
        function times(x) { return x * factor }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "logic.js" as Logic
        Item {
          width: Logic.times(5)
          Component.onCompleted: Logic.factor = 3
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs the JS engine: Main.qml:5:"
      And the command's output does not mention "--no-default-features"

    Scenario: A program whose script changes a record it holds keeps the JS engine
      # The Rust would change a copy, and the next read would miss it.
      Given the file "logic.js":
        """js
        export const state = { calls: 0 }
        export function next() { state.calls += 1; return state.calls }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "logic.js" as Logic
        Item {
          width: Logic.next()
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs the JS engine: Main.qml: script \"logic.js\""
      And the command's output does not mention "--no-default-features"

    Scenario: A program that takes signed updates keeps the JS engine for a script
      # An update brings no Rust: one with this very script would be refused.
      Given the file "logic.js":
        """js
        export function twice(x) { return x * 2 }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "logic.js" as Logic
        Item {
          width: Logic.twice(5)
        }
        """
      When the author runs "ljos update --new-key app.key"
      And the author runs "mise-tasks/bundle . --dry --update-key app.key.pub"
      Then the command exits with status 0
      And the command's output mentions "needs the JS engine: Main.qml: script \"logic.js\""
      And the command's output does not mention "--no-default-features"

    Scenario: A program whose script keeps a variable keeps the JS engine, and is told which
      # The variable is one every caller shares, which no Rust is written for.
      Given the file "logic.js":
        """js
        let calls = 0
        export function next() { calls += 1; return calls }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "logic.js" as Logic
        Item {
          width: Logic.next()
        }
        """
      When the author runs "mise-tasks/bundle . --dry"
      Then the command exits with status 0
      And the command's output mentions "needs the JS engine: Main.qml: script \"logic.js\""
      And the command's output does not mention "--no-default-features"

    Scenario: The report of a program built without the JS engine weighs it with the engine too
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          width: 10
        }
        """
      When the author runs "mise-tasks/bundle . --dry --report --out app"
      Then the command exits with status 0
      And the command's output mentions "would also build it with the JS engine"
      And the command's output mentions "/app.with-js.size.json, to say what leaving the engine out saves"

    Scenario: The author keeps the JS engine for a typed program
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          width: 10
        }
        """
      When the author runs "mise-tasks/bundle . --dry --js"
      Then the command exits with status 0
      And the command's output mentions "keeps the JS engine (--js)"
      And the command's output does not mention "--no-default-features"

    Scenario: A program its users change keeps the JS engine
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          width: 10
        }
        """
      When the author runs "mise-tasks/bundle . --dry --with user-qml"
      Then the command exits with status 0
      And the command's output mentions "keeps the JS engine: a program its users change, or one the inspector looks at, may be given QML that needs it"
      And the command's output does not mention "--no-default-features"

    Scenario: The JS engine is kept and left out at once
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { }
        """
      When the author runs "mise-tasks/bundle . --dry --js --no-js"
      Then the command exits with status 1
      And the command's output mentions "--js keeps the JS engine and --no-js leaves it out: one or the other"

  Rule: A program built without the JS engine takes no update that needs it

    A shaken program's kept set says whether it links the JS engine, as it
    says which other dependencies it links. An update made for a program
    built without the engine says up front, and writes nothing, when a
    file of it needs the engine: `ljos update --for` and `mise run bundle
    --update-for` refuse it with exit status 2, naming the first place as
    `ljos check --reaches` does. An update carries no Rust, so a script it
    imports needs the engine, though a program built with that script may
    not. The program refuses such an update too, and runs the pack it has:
    it knows itself whether it links the engine, whatever its build script
    said. `ljos check --kept` records the program as the bundle builds it:
    without the engine when nothing it carries needs it, unless `--with js`
    keeps it, as the bundle's `--js` does.

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          width: 10
          height: width * 2
        }
        """
      And the file "regex/Main.qml":
        """qml
        import QtQuick
        Item {
          visible: /^a+$/.test("aaa")
        }
        """
      And the file "typed/Main.qml":
        """qml
        import QtQuick
        Item {
          width: 20
          height: width / 2
        }
        """

    Scenario: An update that needs the JS engine is refused up front, naming where, and nothing is written
      When the author runs "ljos check . --reaches --shake types --kept app.kept.json"
      And the author runs "ljos update regex --for app.kept.json --out regex.pack"
      Then the command exits with status 2
      And the command's output mentions "does not fit app.kept.json"
      And the command's output mentions "the JS engine (Main.qml:3:"
      And the command's output mentions ": binding"
      And the command's output mentions "(--js)"
      And the command's output does not mention "the dependency js"
      And the command's output does not mention "wrote regex.pack"

    Scenario: An update that imports a script is refused by a program that runs its own as Rust
      Given the file "scripted/logic.js":
        """js
        export function twice(x) { return x * 2 }
        """
      And the file "scripted/Main.qml":
        """qml
        import QtQuick
        import "logic.js" as Logic
        Item {
          width: Logic.twice(5)
        }
        """
      When the author runs "ljos check scripted --reaches --shake types --kept app.kept.json"
      Then the command's output mentions "runs without the JS engine"
      When the author runs "ljos update scripted --for app.kept.json --out scripted.pack"
      Then the command exits with status 2
      And the command's output mentions "the JS engine (Main.qml: script \"logic.js\""
      And the command's output does not mention "wrote scripted.pack"

    Scenario: The bundle refuses an update that needs the JS engine for a program built without it
      When the author runs "ljos check . --reaches --shake types --kept app.kept.json"
      And the author runs "mise-tasks/bundle regex --update-for app.kept.json --dry"
      Then the command exits with status 2
      And the command's output mentions "app.kept.json: the update reaches what this program was built without: the JS engine"
      And the command's output mentions "the JS engine (Main.qml:3:"

    Scenario: An update whose every file is lowered fits a program built without the JS engine
      When the author runs "ljos check . --reaches --shake types --kept app.kept.json"
      And the author runs "ljos update typed --for app.kept.json --out typed.pack"
      Then the command exits with status 0
      And the command's output mentions "fits app.kept.json (shaken as types)"
      And the command's output mentions "wrote typed.pack"

    Scenario: A program built with the JS engine kept takes an update that needs it
      When the author runs "ljos check . --reaches --shake types --with js --kept app.kept.json"
      And the author runs "ljos update regex --for app.kept.json --out regex.pack"
      Then the command exits with status 0
      And the command's output mentions "fits app.kept.json (shaken as types)"
      And the command's output mentions "wrote regex.pack"

  Rule: The toolkit's own controls run without the JS engine

    Scenario: A program with a button needs no JS engine
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          Button { text: "Save" }
        }
        """
      When the author runs "ljos check --reaches ."
      Then the command exits with status 0
      And the command's output mentions "runs without the JS engine"

  Rule: A program without the JS engine refuses what only the engine runs

    Scenario: A binding only the JS engine can run is refused with the reason when the JS engine is left out
      Given the program is built without the JavaScript engine
      And the file "Main.qml":
        """qml
        import QtQuick
        Item {
          visible: /^a+$/.test("aaa")
        }
        """
      Then loading "Main.qml" is rejected
      And the message mentions "Main.qml:3:"
      And the message mentions "needs the `js` feature"
