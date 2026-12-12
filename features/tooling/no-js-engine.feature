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

  # @backlog: the engine builds and refuses without its JS engine, but no
  # program is built that way yet, and the bundler does not yet tell when
  # it may leave the JS engine out.

  @backlog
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
    And the command's output mentions "without the JS engine"

  @backlog
  Scenario: A program with a binding only the JS engine can run keeps it
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        visible: /^a+$/.test("aaa")
      }
      """
    When the author runs "mise-tasks/bundle . --dry"
    Then the command exits with status 0
    And the command's output does not mention "without the JS engine"

  @backlog
  Scenario: A binding only the JS engine can run is refused with the reason when the JS engine is left out
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
        visible: /^a+$/.test("aaa")
      }
      """
    When the file is loaded by a program built without the JS engine
    Then loading fails with "Main.qml:3:"
    And the failure mentions "needs the `js` feature"
