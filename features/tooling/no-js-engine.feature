# Sources:
#   docs/ARCHITECTURE.md goal 1 (malleable software) and the script tiers (tier 0, tier 1, AOT, QuickJS)
#   docs/research/14-tree-shaking.md (a build carries only what its files reach)
# `mise run bundle` and a build without the JS engine are Ljós's own: Qt always carries its JS engine.

@ljos-only @headless
Feature: A program whose QML is fully typed carries no JS engine
  The compiler lowers a typed binding, handler or function to code that
  runs without a JS engine. A program all of whose QML is lowered that
  way can be built without one, and is then smaller, which matters most
  on a small device. Such a build never drops what it cannot run: a file
  with a binding only the JS engine can run is refused when it loads,
  and the refusal names the file, the line and the reason.

  `mise run bundle` reads whether every file a program carries is lowered:
  its own QML as the pack carries it, and the toolkit's files it carries
  with it (a control's style is QML too). When every one is, it builds
  the program without the JS engine, and its report weighs the program
  with the engine too, so that what leaving it out saves is seen. When one
  is not, the first place that needs the engine is named. `--js` keeps
  the engine, and `--no-js` leaves it out whatever the QML needs.

  Background:
    # The author runs the task without mise, from the scenario's directory;
    # the `mise run` this suite runs under must not say they were elsewhere.
    Given the author's environment has no "MISE_ORIGINAL_CWD"

  Rule: The bundler leaves the JS engine out when every file is lowered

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
      And the command's output mentions "builds without the JS engine: every file it carries is lowered (--js keeps it)"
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

    Scenario: A program that imports a script keeps the JS engine, and is told which
      Given the file "logic.js":
        """js
        function twice(x) { return x * 2 }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "logic.js" as Logic
        Item {
          width: 10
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
