# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-window.html#color-prop
# Verified on Qt 6.11.2: `qml6` opens a root `Window { color: "#ff0000" }`
# filled red where no item paints, and a `Window` that sets no colour
# white. `ljos run` clears its window the same way (crates/ljos_shell).
# The qtdoc gallery's qml6 pictures are `grabToImage` of a window's content
# item, which leaves the window's colour out (corpus/harness/reference.qml),
# so `mise run gallery` asks for the items alone.

@ljos-only @headless
Feature: A root Window's colour in the picture ljos render takes
  `ljos render` pictures a program as its window shows it: a root `Window`
  is filled with its own colour, or the default one, behind its items.
  `--without-window-colour` leaves that colour out, and where no item
  paints the picture is transparent, to compare with a picture of the
  items alone.

  Background:
    Given the file "Main.qml":
      """qml
      import QtQuick
      Window {
          width: 100; height: 100; visible: true
          color: "#ff0000"
          Rectangle { x: 50; y: 50; width: 50; height: 50; color: "#0000ff" }
      }
      """

  Scenario: A root Window's colour is behind its items
    When the author runs "ljos render . --entry Main.qml --size 100x100 --settle 0 --out win.png"
    Then the pixel at 5, 5 of the picture "win.png" is "#ff0000"
    And the pixel at 75, 75 of the picture "win.png" is "#0000ff"

  Scenario: A root Window that sets no colour is white behind its items
    Given the file "Plain.qml":
      """qml
      import QtQuick
      Window {
          width: 100; height: 100; visible: true
          Rectangle { x: 50; y: 50; width: 50; height: 50; color: "#0000ff" }
      }
      """
    When the author runs "ljos render . --entry Plain.qml --size 100x100 --settle 0 --out plain.png"
    Then the pixel at 5, 5 of the picture "plain.png" is "#ffffff"

  Scenario: Asked for the items alone, the picture is transparent where no item paints
    When the author runs "ljos render . --entry Main.qml --size 100x100 --settle 0 --without-window-colour --out items.png"
    Then the pixel at 5, 5 of the picture "items.png" is transparent
    And the pixel at 75, 75 of the picture "items.png" is "#0000ff"
