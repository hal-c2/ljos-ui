# Sources:
#   https://doc.qt.io/qt-6/qquickwindow.html#frameSwapped
#   https://doc.qt.io/qt-6/qml-qtquick-window.html#update-method
#   https://doc.qt.io/qt-6/qml-qttest-signalspy.html
# Verified on Qt 6.11.2 (qmltestrunner, offscreen).

@qt-parity @headless
Feature: A window with no screen still says when its picture was made
  A test, or any program that runs with no screen, shows a Window as
  well. It gets a picture all the same, and frameSwapped says when that
  picture is done, as it does on a screen: once for each new picture, and
  never while nothing changes or while the window is hidden.

  Rule: A shown window hears frameSwapped once it has a picture

    Scenario: A window shown in a test hears frameSwapped
      Given the file "tst_shown.qml":
        """qml
        import QtQuick
        import QtQuick.Window
        import QtTest
        TestCase {
          name: "Shown"
          Window { id: win; width: 100; height: 100 }
          SignalSpy { id: swapped; target: win; signalName: "frameSwapped" }
          function test_shown() {
            compare(swapped.count, 0)
            win.visible = true
            swapped.wait(2000)
            verify(swapped.count > 0)
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Shown::test_shown()
        """

    Scenario: Each picture of an animation is shown
      Given the file "tst_moving.qml":
        """qml
        import QtQuick
        import QtQuick.Window
        import QtTest
        TestCase {
          name: "Moving"
          Window {
            id: win; width: 100; height: 100
            Rectangle {
              width: 10; height: 10
              NumberAnimation on x { from: 0; to: 90; duration: 1000; loops: Animation.Infinite }
            }
          }
          SignalSpy { id: swapped; target: win; signalName: "frameSwapped" }
          function test_moving() {
            win.visible = true
            swapped.wait(2000)
            const before = swapped.count
            wait(500)
            verify(swapped.count - before >= 10)
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Moving::test_moving()
        """

    Scenario: The item a window is declared in does not hide it
      Given the file "tst_inside.qml":
        """qml
        import QtQuick
        import QtQuick.Window
        import QtTest
        TestCase {
          name: "Inside"
          Window {
            id: win; width: 100; height: 100
            Rectangle { id: box; width: 10; height: 10 }
          }
          function test_inside() {
            win.visible = true
            verify(!visible)
            verify(win.visible)
            verify(box.visible)
            verify(box.enabled)
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Inside::test_inside()
        """

    Scenario: A window inside another window's item is told of its own pictures alone
      Given the file "tst_nested.qml":
        """qml
        import QtQuick
        import QtTest
        TestCase {
          name: "Nested"
          Window {
            id: outer; width: 100; height: 100; visible: true
            Item {
              visible: false
              Window {
                id: inner; width: 50; height: 50; visible: true
                Rectangle { id: box; width: 10; height: 10; color: "red" }
              }
            }
          }
          SignalSpy { id: outerSwapped; target: outer; signalName: "frameSwapped" }
          SignalSpy { id: innerSwapped; target: inner; signalName: "frameSwapped" }
          function test_nested() {
            tryVerify(() => outerSwapped.count > 0 && innerSwapped.count > 0)
            wait(300)
            const [around, inside] = [outerSwapped.count, innerSwapped.count]
            for (let i = 1; i <= 3; i++) { box.width += 10; wait(100) }
            compare([outerSwapped.count, innerSwapped.count], [around, inside + 3])
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Nested::test_nested()
        """

    Scenario: The window a plain root is in hears of its pictures, in a container or not
      Given the file "tst_root.qml":
        """qml
        import QtQuick
        import QtTest
        Item {
          id: top
          width: 100; height: 100
          Rectangle { id: box; width: 10; height: 10; color: "red" }
          Window {
            width: 200; height: 200; visible: true
            WindowContainer { id: holder; width: 100; height: 100 }
          }
          SignalSpy { id: swapped; target: top.Window.window; signalName: "frameSwapped" }
          TestCase {
            name: "Root"
            when: windowShown
            function test_root() {
              for (const win of [null, top.Window.window, null]) {
                holder.window = win
                wait(300)
                const before = swapped.count
                for (let i = 1; i <= 3; i++) { box.width += 5; wait(100) }
                compare(swapped.count - before, 3)
              }
            }
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Root::test_root()
        """

  Rule: No new picture, no frameSwapped

    Scenario: A window at rest hears nothing
      Given the file "tst_rest.qml":
        """qml
        import QtQuick
        import QtQuick.Window
        import QtTest
        TestCase {
          name: "Rest"
          Window { id: win; width: 100; height: 100 }
          SignalSpy { id: swapped; target: win; signalName: "frameSwapped" }
          function test_rest() {
            win.visible = true
            swapped.wait(2000)
            wait(200)
            const before = swapped.count
            wait(500)
            compare(swapped.count, before)
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Rest::test_rest()
        """

    Scenario: update asks a window at rest for one more picture
      Given the file "tst_update.qml":
        """qml
        import QtQuick
        import QtQuick.Window
        import QtTest
        TestCase {
          name: "Update"
          Window { id: win; width: 100; height: 100 }
          SignalSpy { id: swapped; target: win; signalName: "frameSwapped" }
          function test_update() {
            win.visible = true
            swapped.wait(2000)
            wait(200)
            const before = swapped.count
            win.update()
            tryVerify(() => swapped.count > before, 2000)
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Update::test_update()
        """

    Scenario: A window that is never shown hears nothing
      Given the file "tst_hidden.qml":
        """qml
        import QtQuick
        import QtQuick.Window
        import QtTest
        TestCase {
          name: "Hidden"
          Window { id: shown; width: 100; height: 100 }
          Window { id: hidden; width: 100; height: 100 }
          SignalSpy { id: swapped; target: shown; signalName: "frameSwapped" }
          SignalSpy { id: unseen; target: hidden; signalName: "frameSwapped" }
          function test_hidden() {
            shown.visible = true
            swapped.wait(2000)
            hidden.update()
            wait(300)
            compare(unseen.count, 0)
          }
        }
        """
      When the tests are run
      Then the test report has the lines:
        """
        PASS   : Hidden::test_hidden()
        """
