# Sources:
#   docs/ARCHITECTURE.md (the web facade: one Rust source for the desktop and wasm32)
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#mapToItem-method
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#mapToGlobal-method

# Blocked: the runner has no web surface yet. These scenarios are for wasm32 in
# a page of ljos-web whose scene's element is at 8, 16 on the page, where a
# native type built from Rust with `ljos_web` (Example.Pins below) asks
# `ljos::item::scene_rect`, `page_rect` and `watch_page_rect` about its
# `target` and keeps what they answer in the read-only properties the
# scenarios read: `measure` reads both rectangles, and a watch counts what it
# hears in `heard` and keeps the last rectangle in `lastRect`. A frame is
# 16 ms. The arithmetic under them (the box around mapped corners, a change
# heard once, one frame for many changes) is tested in
# crates/ljos_web/src/pure.rs.
@ljos-only @blocked
Feature: Where an item is drawn on a web page
  On the desktop, Rust asks where an item is drawn in its window with
  `scene_rect`. Built for the browser, the same call answers the same, and
  `page_rect` says where the item is on the page, in the CSS pixels a
  pointer event's `clientX` and `clientY` measure: its scene rectangle moved
  by where the scene is on the page. A watch hears the page rectangle when it
  changes: when the item or an item it is in moves or is resized, when the
  page or a box on it scrolls, and when the window is resized. It hears the
  first rectangle on the next frame, never inside the call that made it,
  hears many changes in one frame once, hears nothing while nothing moves,
  and nothing after it is dropped.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import Example.Pins
      Window {
        objectName: "root"
        width: 400; height: 300
        visible: true
        Flickable {
          id: view
          width: 300; height: 300
          contentHeight: 1000
          Item {
            id: box
            x: 10; y: 20; width: 200; height: 100
            Rectangle { id: tile; x: 30; y: 40; width: 60; height: 20 }
          }
        }
        Rectangle { id: corner; anchors.right: parent.right; width: 20; height: 20 }
        Pin { id: pin; objectName: "pin"; target: tile }
        function slide() { tile.x = 50 }
        function slideTwice() { tile.x = 70; box.y = 30 }
        function turn() { tile.rotation = 90 }
        function recolour() { corner.color = "blue" }
        function follow() { pin.target = corner }
        function stop() { pin.target = null }
      }
      """

  Scenario: An item's scene rectangle is where it is in its window, as on the desktop
    When the method "measure" of "pin" is called
    Then the property "sceneRect" of "pin" is "40,60 60x20"

  Scenario: A turned item's scene rectangle is the box around it
    When the method "turn" of "root" is called
    And the method "measure" of "pin" is called
    Then the property "sceneRect" of "pin" is "60,40 20x60"

  Scenario: An item's page rectangle is its scene rectangle moved by where the scene is
    When the method "measure" of "pin" is called
    Then the property "pageRect" of "pin" is "48,76 60x20"

  Scenario: A watch hears the first rectangle on the next frame
    Then the property "heard" of "pin" is 0
    When 16 milliseconds pass
    Then the property "heard" of "pin" is 1
    And the property "lastRect" of "pin" is "48,76 60x20"

  Scenario: A watch hears the item move
    When 16 milliseconds pass
    And the method "slide" of "root" is called
    And 16 milliseconds pass
    Then the property "heard" of "pin" is 2
    And the property "lastRect" of "pin" is "68,76 60x20"

  Scenario: A watch hears changes made in one frame once
    When 16 milliseconds pass
    And the method "slideTwice" of "root" is called
    And 16 milliseconds pass
    Then the property "heard" of "pin" is 2
    And the property "lastRect" of "pin" is "88,86 60x20"

  Scenario: A watch hears a box it is in scroll
    When 16 milliseconds pass
    And the user scrolls 30 pixels down at 100, 100
    And 16 milliseconds pass
    Then the property "heard" of "pin" is 2
    And the property "lastRect" of "pin" is "48,46 60x20"

  Scenario: A watch hears the window resized when that moves its item
    When the method "follow" of "root" is called
    And 16 milliseconds pass
    And the window is 600 by 300 pixels
    And 16 milliseconds pass
    Then the property "heard" of "pin" is 2
    And the property "lastRect" of "pin" is "588,16 20x20"

  Scenario: A watch hears nothing while nothing moves
    When 16 milliseconds pass
    And 1 second passes
    Then the property "heard" of "pin" is 1

  Scenario: A change that leaves the rectangle where it was is not heard
    When 16 milliseconds pass
    And the method "recolour" of "root" is called
    And 16 milliseconds pass
    Then the property "heard" of "pin" is 1

  Scenario: A dropped watch hears nothing more
    When 16 milliseconds pass
    And the method "stop" of "root" is called
    And the method "slide" of "root" is called
    And 16 milliseconds pass
    Then the property "heard" of "pin" is 1
