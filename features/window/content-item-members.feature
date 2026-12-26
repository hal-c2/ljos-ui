# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-window.html#contentItem-prop
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: What a file gives through the contentItem of a Window
  The contentItem of a Window is an item of its own, where the window's items
  are. What is given through it is that item's: the window keeps its name,
  its place, its size and how it shows.

  Rule: The window keeps what is its own

    Background:
      Given the QML:
        """qml
        import QtQuick
        Window {
          objectName: "win"
          width: 200; height: 100
          contentItem.objectName: "content"
          contentItem.opacity: 0.5
          contentItem.x: 9
          contentItem.width: 70
          contentItem.enabled: false
          property string given: [contentItem.objectName, contentItem.opacity, contentItem.x, contentItem.enabled].join(" ")
        }
        """

    Scenario: A name, a place, a size and an opacity given through the contentItem of a Window
      Then the property "width" of "win" is 200
      And the property "opacity" of "win" is 1
      And the property "x" of "win" is 0

    Scenario: They are the contentItem's
      Then the property "given" of "win" is "content 0.5 9 false"
      And the log has no warnings

  Rule: An alias of what the contentItem has is no way round it

    Background:
      Given the file "Faded.qml":
        """qml
        import QtQuick
        Window {
          id: window
          property alias fade: window.contentItem.opacity
          property alias shift: window.contentItem.x
        }
        """
      And the QML:
        """qml
        import QtQuick
        Faded {
          objectName: "win"
          property string given: contentItem.opacity + " " + contentItem.x
          function show(to) { fade = to }
          width: 200; height: 100
          fade: 0.5
          shift: 9
        }
        """

    Scenario: The window keeps its opacity and its place, whoever writes the alias
      Then the property "opacity" of "win" is 1
      And the property "x" of "win" is 0
      When the method "show" of "win" is called with 0.25
      Then the property "opacity" of "win" is 1

    Scenario: Such an alias is the contentItem's
      Then the property "given" of "win" is "0.5 9"
      When the method "show" of "win" is called with 0.25
      Then the property "given" of "win" is "0.25 9"
      And the log has no warnings

  Rule: The items go to the contentItem

    Scenario: Children given through the contentItem of a Window
      Given the QML:
        """qml
        import QtQuick
        Window {
          objectName: "win"
          property bool there: one.parent === contentItem && two.parent === contentItem
          width: 200; height: 100
          contentItem.data: [ Item { id: one } ]
          Item { id: two }
        }
        """
      Then the property "there" of "win" is true
      And the log has no warnings

    Scenario: A file around a Window passes its children on
      Given the file "Around.qml":
        """qml
        import QtQuick
        Window {
          id: window
          default property alias content: holder.content
          property QtObject holder: QtObject {
            id: holder
            property alias content: window.contentItem.data
          }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Around {
          objectName: "win"
          property bool there: child.parent === contentItem
          Item { id: child }
        }
        """
      Then the property "there" of "win" is true
      And the log has no warnings
